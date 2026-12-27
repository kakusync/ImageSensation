use super::{
    BackendCapabilities, BackendDiagnostics, BackendHealth, BackendLoraItem, BackendMemoryUsage,
    BackendModelItem, BackendVaeItem, BoxFuture, ForgeConnectConfig, GenerationBackend,
    GenerationProgress, RawGeneratedImage, Txt2ImgRequest,
};
use crate::error::{AppError, AppResult};
use crate::logger::{AppLogger, LogEntry};
use crate::paths::validate_loopback_url;
use base64::Engine;
use reqwest::Client;
use serde_json::{json, Value};
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

#[cfg(windows)]
struct JobObjectGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
unsafe impl Send for JobObjectGuard {}

#[cfg(windows)]
impl Drop for JobObjectGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn assign_child_to_kill_on_close_job(child: &Child) -> Option<JobObjectGuard> {
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_ALL_ACCESS};

    let pid = child.id()?;
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return None;
        }

        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const _,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if ok == 0 {
            windows_sys::Win32::Foundation::CloseHandle(job);
            return None;
        }

        let proc_handle = OpenProcess(PROCESS_ALL_ACCESS, 0, pid);
        if !proc_handle.is_null() {
            let _ = AssignProcessToJobObject(job, proc_handle);
            windows_sys::Win32::Foundation::CloseHandle(proc_handle);
        }
        Some(JobObjectGuard(job))
    }
}

struct ManagedProcess {
    child: Child,
    pid: u32,
    #[cfg(windows)]
    _job: Option<JobObjectGuard>,
}

struct ForgeState {
    url: String,
    mode: String, // "attached" | "managed" | "disconnected"
    managed: Option<ManagedProcess>,
    capabilities: BackendCapabilities,
    version: Option<String>,
    active_checkpoint: Option<String>,
    active_vae: Option<String>,
    last_error: Option<String>,
    batch_index: u32,
    batch_count: u32,
    gen_started_at: Option<Instant>,
}

#[derive(Clone)]
pub struct ForgeAdapter {
    http: Client,
    logger: AppLogger,
    state: Arc<Mutex<ForgeState>>,
    cancel_flag: Arc<AtomicBool>,
    is_generating: Arc<AtomicBool>,
}

impl ForgeAdapter {
    pub fn new(logger: AppLogger) -> Self {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(600))
            .no_proxy() // Strictly local 127.0.0.1 traffic; never leak to proxies
            .build()
            .unwrap_or_else(|_| Client::new());

        Self {
            http,
            logger,
            state: Arc::new(Mutex::new(ForgeState {
                url: "http://127.0.0.1:7860".to_string(),
                mode: "disconnected".to_string(),
                managed: None,
                capabilities: BackendCapabilities::default(),
                version: None,
                active_checkpoint: None,
                active_vae: None,
                last_error: None,
                batch_index: 0,
                batch_count: 1,
                gen_started_at: None,
            })),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            is_generating: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn set_batch_state(&self, idx: u32, count: u32) {
        if let Ok(mut g) = self.state.lock() {
            g.batch_index = idx;
            g.batch_count = count;
        }
    }

    pub fn is_generating(&self) -> bool {
        self.is_generating.load(Ordering::SeqCst)
    }

    pub fn cancel_requested(&self) -> bool {
        self.cancel_flag.load(Ordering::SeqCst)
    }

    pub fn clear_cancel(&self) {
        self.cancel_flag.store(false, Ordering::SeqCst);
    }

    /// Synchronous best-effort cleanup invoked on Tauri `RunEvent::Exit`.
    pub fn shutdown_managed_sync(&self) {
        let managed = {
            let Ok(mut g) = self.state.lock() else {
                return;
            };
            g.mode = "disconnected".to_string();
            g.managed.take()
        };

        if let Some(mut proc_info) = managed {
            self.logger.info(
                "forge",
                format!(
                    "Shutting down managed Forge child process (PID {})...",
                    proc_info.pid
                ),
            );
            #[cfg(windows)]
            {
                let _ = std::process::Command::new("taskkill")
                    .args(["/PID", &proc_info.pid.to_string(), "/T", "/F"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
            let _ = proc_info.child.start_kill();
            self.logger.info("forge", "Managed Forge process terminated.");
        }
    }

    fn current_url(&self) -> String {
        self.state
            .lock()
            .map(|g| g.url.clone())
            .unwrap_or_else(|_| "http://127.0.0.1:7860".to_string())
    }

    fn manual_launch_hint(url: &str) -> String {
        let port = reqwest::Url::parse(url)
            .ok()
            .and_then(|u| u.port())
            .unwrap_or(7860);
        format!(
            "Launch WebUI Forge or Forge Neo locally with: --api --nowebui --port {port} (bound to 127.0.0.1, do not add --listen unless LAN access is intended)."
        )
    }

    async fn probe_options(&self, url: &str) -> Result<(Value, u64), String> {
        let start = Instant::now();
        let endpoint = format!("{url}/sdapi/v1/options");
        let resp = self
            .http
            .get(&endpoint)
            .timeout(Duration::from_secs(3))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let body: Value = resp.json().await.map_err(|e| e.to_string())?;
        Ok((body, start.elapsed().as_millis() as u64))
    }

    async fn inspect_capabilities(&self, url: &str) -> BackendCapabilities {
        let mut caps = BackendCapabilities::default();
        caps.supports_txt2img = true;
        caps.supports_img2img = true;

        // Samplers
        if let Ok(resp) = self
            .http
            .get(format!("{url}/sdapi/v1/samplers"))
            .timeout(Duration::from_secs(4))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(arr) = resp.json::<Vec<Value>>().await {
                    caps.samplers = arr
                        .into_iter()
                        .filter_map(|v| v.get("name").and_then(|n| n.as_str()).map(String::from))
                        .collect();
                }
            }
        }

        // Schedulers (Forge / Forge Neo / newer A1111)
        if let Ok(resp) = self
            .http
            .get(format!("{url}/sdapi/v1/schedulers"))
            .timeout(Duration::from_secs(4))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(arr) = resp.json::<Vec<Value>>().await {
                    let list: Vec<String> = arr
                        .into_iter()
                        .filter_map(|v| {
                            v.get("label")
                                .or_else(|| v.get("name"))
                                .and_then(|n| n.as_str())
                                .map(String::from)
                        })
                        .collect();
                    if !list.is_empty() {
                        caps.supports_schedulers_api = true;
                        caps.schedulers = list;
                    }
                }
            }
        }

        // Check OpenAPI schema to verify routes reliably without mutating state
        if let Ok(resp) = self
            .http
            .get(format!("{url}/openapi.json"))
            .timeout(Duration::from_secs(5))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(schema) = resp.json::<Value>().await {
                    if let Some(paths) = schema.get("paths").and_then(|p| p.as_object()) {
                        caps.supports_unload_checkpoint =
                            paths.contains_key("/sdapi/v1/unload-checkpoint");
                        caps.supports_reload_checkpoint =
                            paths.contains_key("/sdapi/v1/reload-checkpoint");
                        caps.supports_server_kill = paths.contains_key("/sdapi/v1/server-kill");
                        caps.supports_memory_api = paths.contains_key("/sdapi/v1/memory");
                        caps.supports_controlnet = paths.contains_key("/controlnet/version")
                            || paths.contains_key("/controlnet/model_list");
                        caps.supports_adetailer = paths.contains_key("/adetailer/v1/ad_model");
                        caps.supports_txt2img = paths.contains_key("/sdapi/v1/txt2img");
                        caps.supports_img2img = paths.contains_key("/sdapi/v1/img2img");
                    }
                    let title = schema
                        .pointer("/info/title")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if title.contains("neo") {
                        caps.detected_flavor = "Forge Neo".into();
                    } else if title.contains("forge") {
                        caps.detected_flavor = "WebUI Forge".into();
                    } else if caps.supports_schedulers_api {
                        caps.detected_flavor = "Forge / A1111-compatible".into();
                    } else {
                        caps.detected_flavor = "A1111-compatible".into();
                    }
                }
            }
        }

        // Check cmd-flags if available
        if let Ok(resp) = self
            .http
            .get(format!("{url}/sdapi/v1/cmd-flags"))
            .timeout(Duration::from_secs(3))
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(flags) = resp.json::<Value>().await {
                    if let Some(obj) = flags.as_object() {
                        for (k, v) in obj {
                            if v.as_bool() == Some(true) {
                                caps.active_cmd_flags.push(format!("--{k}"));
                            }
                        }
                        if obj.contains_key("forge_ref_a1111_home")
                            || caps
                                .active_cmd_flags
                                .iter()
                                .any(|f| f.contains("pin-shared-memory") || f.contains("cuda-malloc"))
                        {
                            if caps.detected_flavor == "A1111-compatible"
                                || caps.detected_flavor == "Unknown"
                            {
                                caps.detected_flavor = "WebUI Forge".into();
                            }
                        }
                    }
                }
            }
        }

        // Optional direct checks if OpenAPI didn't advertise
        if !caps.supports_memory_api {
            if let Ok(r) = self
                .http
                .get(format!("{url}/sdapi/v1/memory"))
                .timeout(Duration::from_secs(2))
                .send()
                .await
            {
                caps.supports_memory_api = r.status().is_success();
            }
        }
        if !caps.supports_controlnet {
            if let Ok(r) = self
                .http
                .get(format!("{url}/controlnet/version"))
                .timeout(Duration::from_secs(2))
                .send()
                .await
            {
                caps.supports_controlnet = r.status().is_success();
            }
        }
        if !caps.supports_adetailer {
            if let Ok(r) = self
                .http
                .get(format!("{url}/adetailer/v1/ad_model"))
                .timeout(Duration::from_secs(2))
                .send()
                .await
            {
                caps.supports_adetailer = r.status().is_success();
            }
        }

        // Restore faces is supported in A1111/Forge when model option exists
        caps.supports_restore_faces = caps.supports_txt2img;
        caps
    }

    async fn launch_managed(&self, config: &ForgeConnectConfig, url: &str) -> AppResult<u32> {
        let dir = config.forge_dir.trim();
        let py = config.forge_python_path.trim();
        let script = config.forge_script_path.trim();

        if dir.is_empty() || py.is_empty() || script.is_empty() {
            return Err(AppError::new(
                "MANAGED_LAUNCH_NOT_CONFIGURED",
                "Managed Forge launch paths not configured",
                "No running Forge instance was found on 127.0.0.1, and Managed Launch requires verified Forge directory, Python executable, and launch script paths.",
                true,
                vec![
                    Self::manual_launch_hint(url),
                    "Or fill Forge Directory, Python Executable, and Launch Script in Settings > Backend.".to_string(),
                ],
            ));
        }

        let dir_path = Path::new(dir);
        let py_path = Path::new(py);
        let script_path = Path::new(script);

        if !dir_path.is_dir() || !py_path.is_file() || !script_path.is_file() {
            return Err(AppError::new(
                "MANAGED_LAUNCH_INVALID_PATHS",
                "Configured Forge paths were not found",
                "One or more configured Managed Launch paths (directory, Python executable, or script) do not exist.",
                true,
                vec![
                    "Verify Forge Directory, Python Executable, and launch.py / webui.py paths in Settings > Backend.",
                    &Self::manual_launch_hint(url),
                ],
            ));
        }

        let port = reqwest::Url::parse(url)
            .ok()
            .and_then(|u| u.port())
            .unwrap_or(7860);

        let mut args = vec![
            script_path.to_string_lossy().to_string(),
            "--api".to_string(),
            "--nowebui".to_string(),
            "--api-server-stop".to_string(),
        ];

        let extra_tokens: Vec<String> = config
            .forge_extra_args
            .split_whitespace()
            .map(String::from)
            .collect();

        if !extra_tokens.iter().any(|t| t == "--port") {
            args.push("--port".to_string());
            args.push(port.to_string());
        }

        // Append non-duplicate safe extra flags (never silently add --listen)
        for tok in extra_tokens {
            if tok == "--listen" {
                self.logger.warn(
                    "forge",
                    "Ignoring --listen in managed launch args to enforce 127.0.0.1-only binding.",
                );
                continue;
            }
            args.push(tok);
        }

        self.logger.info(
            "forge",
            format!("Starting managed Forge headless: {} {}", py_path.display(), args.join(" ")),
        );

        let mut cmd = Command::new(py_path);
        cmd.current_dir(dir_path)
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let mut child = cmd.spawn().map_err(|e| {
            AppError::new(
                "MANAGED_LAUNCH_FAILED",
                "Failed to spawn Forge process",
                format!("Could not start Python process: {e}"),
                true,
                vec![
                    "Verify the Python executable path points to Forge's embedded/venv python.exe.",
                    &Self::manual_launch_hint(url),
                ],
            )
        })?;

        let pid = child.id().unwrap_or(0);
        #[cfg(windows)]
        let job = assign_child_to_kill_on_close_job(&child);

        // Stream stdout/stderr into rotating redacted logger
        if let Some(stdout) = child.stdout.take() {
            let log = self.logger.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    log.info("forge-stdout", line);
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let log = self.logger.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    log.warn("forge-stderr", line);
                }
            });
        }

        if let Ok(mut g) = self.state.lock() {
            g.managed = Some(ManagedProcess {
                child,
                pid,
                #[cfg(windows)]
                _job: job,
            });
            g.mode = "managed".to_string();
        }

        // Wait up to 90s for Forge API server to start responding on 127.0.0.1
        let deadline = Instant::now() + Duration::from_secs(90);
        while Instant::now() < deadline {
            if self.probe_options(url).await.is_ok() {
                self.logger.info("forge", format!("Managed Forge API ready at {url} (PID {pid})"));
                return Ok(pid);
            }
            tokio::time::sleep(Duration::from_millis(1200)).await;
        }

        Err(AppError::new(
            "MANAGED_LAUNCH_TIMEOUT",
            "Forge did not respond within 90 seconds",
            format!("Started Forge process (PID {pid}), but {url}/sdapi/v1/options did not respond yet."),
            true,
            vec![
                "Check Activity > Backend Logs for Python/CUDA startup messages.",
                "First startup can take longer if Forge is initializing PyTorch or installing extensions.",
                "Click Reconnect once startup finishes.",
            ],
        ))
    }
}

impl GenerationBackend for ForgeAdapter {
    fn connect<'a>(
        &'a self,
        config: &'a ForgeConnectConfig,
    ) -> BoxFuture<'a, AppResult<BackendHealth>> {
        Box::pin(async move {
            let url = validate_loopback_url(&config.url)?;
            {
                if let Ok(mut g) = self.state.lock() {
                    g.url = url.clone();
                    g.last_error = None;
                }
            }

            // Priority 1: Probe already-running instance on 127.0.0.1 first
            match self.probe_options(&url).await {
                Ok((opts, latency_ms)) => {
                    let caps = self.inspect_capabilities(&url).await;
                    let ckpt = opts
                        .get("sd_model_checkpoint")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(String::from);
                    let vae = opts
                        .get("sd_vae")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(String::from);
                    let flavor = caps.detected_flavor.clone();

                    let (mode, managed_pid) = {
                        let mut g = self.state.lock().map_err(|_| {
                            AppError::invalid_input("Backend lock error", "State unavailable.")
                        })?;
                        if g.managed.is_none() {
                            g.mode = "attached".to_string();
                        }
                        g.capabilities = caps;
                        g.active_checkpoint = ckpt.clone();
                        g.active_vae = vae.clone();
                        g.version = Some(flavor.clone());
                        (g.mode.clone(), g.managed.as_ref().map(|m| m.pid))
                    };

                    self.logger.info(
                        "forge",
                        format!("Connected ({mode}) to {flavor} at {url} ({latency_ms} ms)"),
                    );

                    return Ok(BackendHealth {
                        connected: true,
                        mode,
                        url,
                        flavor,
                        version: None,
                        active_checkpoint: ckpt,
                        active_vae: vae,
                        managed_pid,
                        latency_ms: Some(latency_ms),
                        status_message: "Connected to local Forge API".to_string(),
                    });
                }
                Err(probe_err) => {
                    self.logger.warn(
                        "forge",
                        format!("No running Forge instance detected at {url}: {probe_err}"),
                    );

                    // Priority 2: Managed headless launch only when enabled
                    if config.managed_launch_enabled {
                        let pid = self.launch_managed(config, &url).await?;
                        let (opts, latency_ms) = self.probe_options(&url).await.map_err(|e| {
                            AppError::backend_offline(&url, e)
                        })?;
                        let caps = self.inspect_capabilities(&url).await;
                        let ckpt = opts
                            .get("sd_model_checkpoint")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                            .map(String::from);
                        let vae = opts
                            .get("sd_vae")
                            .and_then(|v| v.as_str())
                            .filter(|s| !s.is_empty())
                            .map(String::from);
                        let flavor = caps.detected_flavor.clone();

                        if let Ok(mut g) = self.state.lock() {
                            g.mode = "managed".to_string();
                            g.capabilities = caps;
                            g.active_checkpoint = ckpt.clone();
                            g.active_vae = vae.clone();
                            g.version = Some(flavor.clone());
                        }

                        return Ok(BackendHealth {
                            connected: true,
                            mode: "managed".to_string(),
                            url,
                            flavor,
                            version: None,
                            active_checkpoint: ckpt,
                            active_vae: vae,
                            managed_pid: Some(pid),
                            latency_ms: Some(latency_ms),
                            status_message: format!("Managed Forge started (PID {pid})"),
                        });
                    }

                    // Priority 3: Honest manual instructions & diagnostics
                    let err = AppError::backend_offline(&url, probe_err);
                    if let Ok(mut g) = self.state.lock() {
                        g.mode = "disconnected".to_string();
                        g.last_error = Some(err.message.clone());
                    }
                    Err(err)
                }
            }
        })
    }

    fn disconnect(&self) -> BoxFuture<'_, AppResult<()>> {
        Box::pin(async move {
            let (url, supports_kill, has_managed) = {
                let g = self.state.lock().map_err(|_| {
                    AppError::invalid_input("Backend lock error", "State unavailable.")
                })?;
                (
                    g.url.clone(),
                    g.capabilities.supports_server_kill,
                    g.managed.is_some(),
                )
            };

            if has_managed && supports_kill {
                let _ = self
                    .http
                    .post(format!("{url}/sdapi/v1/server-kill"))
                    .timeout(Duration::from_secs(3))
                    .send()
                    .await;
                tokio::time::sleep(Duration::from_millis(400)).await;
            }

            if has_managed {
                self.shutdown_managed_sync();
            } else if let Ok(mut g) = self.state.lock() {
                g.mode = "disconnected".to_string();
                g.active_checkpoint = None;
                g.active_vae = None;
            }
            self.logger.info("forge", "Disconnected from local backend.");
            Ok(())
        })
    }

    fn health_check(&self) -> BoxFuture<'_, AppResult<BackendHealth>> {
        Box::pin(async move {
            let url = self.current_url();
            match self.probe_options(&url).await {
                Ok((opts, latency_ms)) => {
                    let ckpt = opts
                        .get("sd_model_checkpoint")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(String::from);
                    let vae = opts
                        .get("sd_vae")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(String::from);

                    let (mode, flavor, managed_pid) = {
                        let mut g = self.state.lock().map_err(|_| {
                            AppError::invalid_input("Backend lock error", "State unavailable.")
                        })?;
                        if g.mode == "disconnected" {
                            g.mode = "attached".to_string();
                        }
                        g.active_checkpoint = ckpt.clone();
                        g.active_vae = vae.clone();
                        (
                            g.mode.clone(),
                            g.capabilities.detected_flavor.clone(),
                            g.managed.as_ref().map(|m| m.pid),
                        )
                    };

                    Ok(BackendHealth {
                        connected: true,
                        mode,
                        url,
                        flavor,
                        version: None,
                        active_checkpoint: ckpt,
                        active_vae: vae,
                        managed_pid,
                        latency_ms: Some(latency_ms),
                        status_message: "Online".to_string(),
                    })
                }
                Err(e) => {
                    let managed_pid = {
                        let mut g = self.state.lock().map_err(|_| {
                            AppError::invalid_input("Backend lock error", "State unavailable.")
                        })?;
                        if g.managed.is_none() {
                            g.mode = "disconnected".to_string();
                        }
                        g.last_error = Some(e.clone());
                        g.managed.as_ref().map(|m| m.pid)
                    };
                    Ok(BackendHealth {
                        connected: false,
                        mode: "disconnected".to_string(),
                        url,
                        flavor: "Unknown".to_string(),
                        version: None,
                        active_checkpoint: None,
                        active_vae: None,
                        managed_pid,
                        latency_ms: None,
                        status_message: format!("Offline ({e})"),
                    })
                }
            }
        })
    }

    fn get_capabilities(&self) -> BoxFuture<'_, AppResult<BackendCapabilities>> {
        Box::pin(async move {
            let url = self.current_url();
            let caps = self.inspect_capabilities(&url).await;
            if let Ok(mut g) = self.state.lock() {
                g.capabilities = caps.clone();
            }
            Ok(caps)
        })
    }

    fn list_models(&self) -> BoxFuture<'_, AppResult<Vec<BackendModelItem>>> {
        Box::pin(async move {
            let url = self.current_url();
            let resp = self
                .http
                .get(format!("{url}/sdapi/v1/sd-models"))
                .timeout(Duration::from_secs(10))
                .send()
                .await
                .map_err(|e| AppError::backend_offline(&url, e.to_string()))?;

            if !resp.status().is_success() {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                self.logger.warn(
                    "forge",
                    format!(
                        "/sdapi/v1/sd-models returned HTTP {status} (known Forge/Pydantic v2 bug if SDModelItem.config is missing); falling back to active checkpoint from /sdapi/v1/options. Details: {}",
                        body.chars().take(240).collect::<String>()
                    ),
                );
                if let Ok((opts, _)) = self.probe_options(&url).await {
                    if let Some(ckpt) = opts
                        .get("sd_model_checkpoint")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                    {
                        let model_name = ckpt
                            .rsplit_once('.')
                            .map(|(stem, _)| stem.to_string())
                            .unwrap_or_else(|| ckpt.to_string());
                        return Ok(vec![BackendModelItem {
                            title: ckpt.to_string(),
                            model_name,
                            hash: None,
                            sha256: None,
                            filename: None,
                            architecture_hint: None,
                        }]);
                    }
                }
                return Ok(Vec::new());
            }
            let arr: Vec<Value> = resp.json().await.map_err(|e| {
                AppError::invalid_input("Invalid Forge models payload", e.to_string())
            })?;

            Ok(arr
                .into_iter()
                .map(|v| BackendModelItem {
                    title: v
                        .get("title")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                    model_name: v
                        .get("model_name")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                    hash: v.get("hash").and_then(|s| s.as_str()).map(String::from),
                    sha256: v.get("sha256").and_then(|s| s.as_str()).map(String::from),
                    filename: v.get("filename").and_then(|s| s.as_str()).map(String::from),
                    architecture_hint: None,
                })
                .collect())
        })
    }

    fn list_loras(&self) -> BoxFuture<'_, AppResult<Vec<BackendLoraItem>>> {
        Box::pin(async move {
            let url = self.current_url();
            let resp = self
                .http
                .get(format!("{url}/sdapi/v1/loras"))
                .timeout(Duration::from_secs(10))
                .send()
                .await
                .map_err(|e| AppError::backend_offline(&url, e.to_string()))?;
            if !resp.status().is_success() {
                return Ok(Vec::new());
            }
            let arr: Vec<Value> = resp.json().await.unwrap_or_default();
            Ok(arr
                .into_iter()
                .map(|v| BackendLoraItem {
                    name: v
                        .get("name")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                    alias: v.get("alias").and_then(|s| s.as_str()).map(String::from),
                    path: v.get("path").and_then(|s| s.as_str()).map(String::from),
                })
                .collect())
        })
    }

    fn list_vaes(&self) -> BoxFuture<'_, AppResult<Vec<BackendVaeItem>>> {
        Box::pin(async move {
            let url = self.current_url();
            let resp = self
                .http
                .get(format!("{url}/sdapi/v1/sd-vae"))
                .timeout(Duration::from_secs(10))
                .send()
                .await
                .map_err(|e| AppError::backend_offline(&url, e.to_string()))?;
            if !resp.status().is_success() {
                return Ok(Vec::new());
            }
            let arr: Vec<Value> = resp.json().await.unwrap_or_default();
            Ok(arr
                .into_iter()
                .map(|v| BackendVaeItem {
                    model_name: v
                        .get("model_name")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                    filename: v.get("filename").and_then(|s| s.as_str()).map(String::from),
                })
                .collect())
        })
    }

    fn refresh_models(&self) -> BoxFuture<'_, AppResult<()>> {
        Box::pin(async move {
            let url = self.current_url();
            for endpoint in [
                "/sdapi/v1/refresh-checkpoints",
                "/sdapi/v1/refresh-loras",
                "/sdapi/v1/refresh-vae",
            ] {
                let res = self
                    .http
                    .post(format!("{url}{endpoint}"))
                    .timeout(Duration::from_secs(15))
                    .send()
                    .await;
                if let Err(e) = res {
                    self.logger
                        .warn("forge", format!("Model refresh {endpoint} failed: {e}"));
                }
            }
            self.logger.info("forge", "Triggered backend model refresh.");
            Ok(())
        })
    }

    fn load_model<'a>(&'a self, checkpoint_title: &'a str) -> BoxFuture<'a, AppResult<()>> {
        Box::pin(async move {
            let url = self.current_url();
            self.logger.info(
                "forge",
                format!("Loading checkpoint into VRAM on demand: {checkpoint_title}"),
            );
            let resp = self
                .http
                .post(format!("{url}/sdapi/v1/options"))
                .json(&json!({ "sd_model_checkpoint": checkpoint_title }))
                .timeout(Duration::from_secs(180))
                .send()
                .await
                .map_err(|e| AppError::backend_offline(&url, e.to_string()))?;

            if !resp.status().is_success() {
                let body = resp.text().await.unwrap_or_default();
                if is_oom_message(&body) {
                    return Err(AppError::gpu_oom(body));
                }
                return Err(AppError::new(
                    "LOAD_MODEL_FAILED",
                    "Failed to load checkpoint",
                    format!("Forge rejected checkpoint switch: {body}"),
                    true,
                    vec!["Verify the checkpoint exists in Forge's model folder and refresh models."],
                ));
            }

            if let Ok(mut g) = self.state.lock() {
                g.active_checkpoint = Some(checkpoint_title.to_string());
            }
            Ok(())
        })
    }

    fn unload_model(&self) -> BoxFuture<'_, AppResult<String>> {
        Box::pin(async move {
            let url = self.current_url();
            self.logger.info("forge", "Requesting model unload to free VRAM...");
            let resp = self
                .http
                .post(format!("{url}/sdapi/v1/unload-checkpoint"))
                .timeout(Duration::from_secs(30))
                .send()
                .await
                .map_err(|e| AppError::backend_offline(&url, e.to_string()))?;

            if !resp.status().is_success() {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(AppError::new(
                    "UNLOAD_UNSUPPORTED",
                    "Could not unload checkpoint",
                    format!(
                        "Forge returned HTTP {status} on /sdapi/v1/unload-checkpoint. This backend build may not expose checkpoint unloading."
                    ),
                    true,
                    vec![
                        "Verify you are running WebUI Forge or Forge Neo with --api.",
                        "Restarting Forge will also release allocated VRAM.",
                    ],
                )
                .with_details(body));
            }

            if let Ok(mut g) = self.state.lock() {
                g.active_checkpoint = None;
            }
            self.logger
                .info("forge", "Active checkpoint unloaded; VRAM release requested.");
            Ok("Checkpoint unloaded from VRAM.".to_string())
        })
    }

    fn generate<'a>(&'a self, req: &'a Txt2ImgRequest) -> BoxFuture<'a, AppResult<RawGeneratedImage>> {
        Box::pin(async move {
            let url = self.current_url();
            self.is_generating.store(true, Ordering::SeqCst);
            if let Ok(mut g) = self.state.lock() {
                g.gen_started_at = Some(Instant::now());
            }
            let started = Instant::now();

            let mut override_settings = serde_json::Map::new();
            if let Some(ckpt) = req.checkpoint_title.as_deref().filter(|s| !s.is_empty()) {
                override_settings.insert("sd_model_checkpoint".to_string(), json!(ckpt));
            }
            if let Some(vae) = req.vae_name.as_deref().filter(|s| !s.is_empty()) {
                override_settings.insert("sd_vae".to_string(), json!(vae));
            }
            if let Some(cs) = req.clip_skip {
                override_settings.insert("CLIP_stop_at_last_layers".to_string(), json!(cs));
            }

            // Directive 02: Always batch_size = 1; caller iterates batch_count sequentially.
            let mut payload = json!({
                "prompt": req.prompt,
                "negative_prompt": req.negative_prompt,
                "sampler_name": req.sampler,
                "steps": req.steps,
                "cfg_scale": req.cfg_scale,
                "seed": req.seed,
                "width": req.width,
                "height": req.height,
                "batch_size": 1,
                "n_iter": 1,
                "restore_faces": req.restore_faces,
                "save_images": false,
                "send_images": true
            });

            if !req.scheduler.is_empty() && req.scheduler != "Automatic" {
                payload["scheduler"] = json!(req.scheduler);
            }
            if !override_settings.is_empty() {
                payload["override_settings"] = Value::Object(override_settings);
                payload["override_settings_restore_afterwards"] = json!(false);
            }

            let resp = self
                .http
                .post(format!("{url}/sdapi/v1/txt2img"))
                .json(&payload)
                .timeout(Duration::from_secs(600))
                .send()
                .await;

            self.is_generating.store(false, Ordering::SeqCst);
            if let Ok(mut g) = self.state.lock() {
                g.gen_started_at = None;
            }

            let resp = resp.map_err(|e| AppError::backend_offline(&url, e.to_string()))?;
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();

            if !status.is_success() {
                self.logger
                    .error("forge", format!("txt2img failed (HTTP {status}): {text}"));
                if is_oom_message(&text) {
                    return Err(AppError::gpu_oom(text));
                }
                return Err(AppError::new(
                    "GENERATION_FAILED",
                    "Image generation failed",
                    format!("Forge returned HTTP {status} during txt2img generation. Prompts and settings were preserved."),
                    true,
                    vec![
                        "Inspect Activity > Backend Logs for the exact Forge traceback.",
                        "Verify the selected checkpoint and sampler/scheduler are supported by this backend.",
                    ],
                )
                .with_details(text));
            }

            let body: Value = serde_json::from_str(&text).map_err(|e| {
                AppError::invalid_input("Malformed Forge generation response", e.to_string())
            })?;

            let b64 = body
                .get("images")
                .and_then(|arr| arr.as_array())
                .and_then(|arr| arr.first())
                .and_then(|v| v.as_str())
                .ok_or_else(|| {
                    AppError::new(
                        "GENERATION_EMPTY",
                        "Generation returned no image",
                        "Forge completed the request without returning an image payload (it may have been interrupted).",
                        true,
                        vec!["Check if cancellation was triggered, then retry."],
                    )
                })?;

            // Strip optional data URI prefix if present
            let raw_b64 = b64.split_once(',').map(|(_, r)| r).unwrap_or(b64);
            let png_bytes = base64::engine::general_purpose::STANDARD
                .decode(raw_b64)
                .map_err(|e| AppError::invalid_input("Base64 image decode failed", e.to_string()))?;

            let info_json = body.get("info").and_then(|v| v.as_str()).map(String::from);
            let (resolved_seed, model_hash) = info_json
                .as_deref()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                .map(|v| {
                    let s = v.get("seed").and_then(|x| x.as_i64()).unwrap_or(req.seed);
                    let h = v
                        .get("sd_model_hash")
                        .and_then(|x| x.as_str())
                        .map(String::from);
                    (s, h)
                })
                .unwrap_or((req.seed, None));

            if let Some(ckpt) = req.checkpoint_title.as_deref().filter(|s| !s.is_empty()) {
                if let Ok(mut g) = self.state.lock() {
                    g.active_checkpoint = Some(ckpt.to_string());
                }
            }

            Ok(RawGeneratedImage {
                png_bytes,
                seed: resolved_seed,
                info_json,
                model_hash,
                elapsed_ms: started.elapsed().as_millis() as i64,
            })
        })
    }

    fn get_progress(&self) -> BoxFuture<'_, AppResult<GenerationProgress>> {
        Box::pin(async move {
            let (url, batch_index, batch_count, started_at) = {
                let g = self.state.lock().map_err(|_| {
                    AppError::invalid_input("Backend lock error", "State unavailable.")
                })?;
                (g.url.clone(), g.batch_index, g.batch_count, g.gen_started_at)
            };

            let resp = match self
                .http
                .get(format!("{url}/sdapi/v1/progress?skip_current_image=false"))
                .timeout(Duration::from_secs(3))
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r,
                _ => {
                    return Ok(GenerationProgress {
                        active: self.is_generating.load(Ordering::SeqCst),
                        progress: 0.0,
                        eta_seconds: None,
                        sampling_step: None,
                        sampling_steps: None,
                        job_name: None,
                        iterations_per_sec: None,
                        current_image_base64: None,
                        batch_index,
                        batch_count,
                    });
                }
            };

            let v: Value = resp.json().await.unwrap_or_else(|_| json!({}));
            let progress = v.get("progress").and_then(|x| x.as_f64()).unwrap_or(0.0);
            let eta_seconds = v.get("eta_relative").and_then(|x| x.as_f64());
            let sampling_step = v
                .pointer("/state/sampling_step")
                .and_then(|x| x.as_u64())
                .map(|x| x as u32);
            let sampling_steps = v
                .pointer("/state/sampling_steps")
                .and_then(|x| x.as_u64())
                .map(|x| x as u32);
            let job_name = v
                .pointer("/state/job")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .map(String::from);
            let current_image_base64 = v
                .get("current_image")
                .and_then(|x| x.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| format!("data:image/png;base64,{s}"));

            let active = self.is_generating.load(Ordering::SeqCst)
                || v.pointer("/state/job_count")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(0)
                    > 0;

            let iterations_per_sec = match (sampling_step, started_at) {
                (Some(step), Some(t0)) if step > 0 && active => {
                    let secs = t0.elapsed().as_secs_f64();
                    if secs > 0.25 {
                        Some(((step as f64 / secs) * 100.0).round() / 100.0)
                    } else {
                        None
                    }
                }
                _ => None,
            };

            Ok(GenerationProgress {
                active,
                progress,
                eta_seconds,
                sampling_step,
                sampling_steps,
                job_name,
                iterations_per_sec,
                current_image_base64,
                batch_index,
                batch_count,
            })
        })
    }

    fn cancel(&self) -> BoxFuture<'_, AppResult<()>> {
        Box::pin(async move {
            self.cancel_flag.store(true, Ordering::SeqCst);
            let url = self.current_url();
            let _ = self
                .http
                .post(format!("{url}/sdapi/v1/interrupt"))
                .timeout(Duration::from_secs(5))
                .send()
                .await;
            self.logger.info("forge", "Sent interrupt signal to local Forge backend.");
            Ok(())
        })
    }

    fn get_memory_usage(&self) -> BoxFuture<'_, AppResult<BackendMemoryUsage>> {
        Box::pin(async move {
            let url = self.current_url();
            let resp = self
                .http
                .get(format!("{url}/sdapi/v1/memory"))
                .timeout(Duration::from_secs(3))
                .send()
                .await
                .map_err(|e| AppError::backend_offline(&url, e.to_string()))?;

            if !resp.status().is_success() {
                return Err(AppError::invalid_input(
                    "Memory API unavailable",
                    format!("HTTP {}", resp.status()),
                ));
            }
            let v: Value = resp.json().await.map_err(|e| {
                AppError::invalid_input("Malformed memory payload", e.to_string())
            })?;

            let to_mib = |ptr: &str| v.pointer(ptr).and_then(|x| x.as_u64()).map(|b| b / (1024 * 1024));
            Ok(BackendMemoryUsage {
                vram_used_mib: to_mib("/cuda/system/used"),
                vram_total_mib: to_mib("/cuda/system/total"),
                vram_free_mib: to_mib("/cuda/system/free"),
                ram_used_mib: to_mib("/ram/used"),
                ram_total_mib: to_mib("/ram/total"),
                source: "forge_memory_api".to_string(),
            })
        })
    }

    fn get_logs(&self, limit: usize) -> Vec<LogEntry> {
        self.logger.recent(limit)
    }

    fn get_diagnostics(&self) -> BoxFuture<'_, AppResult<BackendDiagnostics>> {
        Box::pin(async move {
            let health = self.health_check().await?;
            let (url, mode, capabilities, recent_error) = {
                let g = self.state.lock().map_err(|_| {
                    AppError::invalid_input("Backend lock error", "State unavailable.")
                })?;
                (
                    g.url.clone(),
                    g.mode.clone(),
                    g.capabilities.clone(),
                    g.last_error.clone(),
                )
            };
            Ok(BackendDiagnostics {
                manual_launch_hint: Self::manual_launch_hint(&url),
                url,
                mode,
                health,
                capabilities,
                recent_error,
            })
        })
    }
}

fn is_oom_message(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("outofmemoryerror")
        || lower.contains("out of memory")
        || lower.contains("cuda error: out of memory")
        || lower.contains("tried to allocate") && lower.contains("gpu")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_oom_signatures() {
        assert!(is_oom_message("torch.cuda.OutOfMemoryError: CUDA out of memory."));
        assert!(!is_oom_message("ValueError: sampler not found"));
    }
}
