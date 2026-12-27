use serde::{Deserialize, Serialize};
use std::ffi::{c_char, c_void, CStr};
use std::sync::{Arc, Mutex};
use sysinfo::{Disks, System};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionProfileSpec {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub precision: String,
    pub attention: String,
    pub batch_size: u32,
    pub sequential_batching: bool,
    pub lazy_loading: bool,
    pub max_active_checkpoints: u32,
    pub vae_tiling: bool,
    pub vae_slicing: bool,
    pub attention_slicing: bool,
    pub cpu_offload: String,
    pub ram_cache_policy: String,
    pub speed_penalty_note: Option<String>,
}

pub fn execution_profiles() -> Vec<ExecutionProfileSpec> {
    vec![
        ExecutionProfileSpec {
            id: "automatic".into(),
            name: "Automatic".into(),
            summary: "Selects the safest profile from detected runtime VRAM and GPU capabilities.".into(),
            precision: "Auto (FP16 on Ampere+)".into(),
            attention: "SDPA".into(),
            batch_size: 1,
            sequential_batching: true,
            lazy_loading: true,
            max_active_checkpoints: 1,
            vae_tiling: true,
            vae_slicing: true,
            attention_slicing: false,
            cpu_offload: "Adaptive".into(),
            ram_cache_policy: "Bounded".into(),
            speed_penalty_note: None,
        },
        ExecutionProfileSpec {
            id: "balanced_8gb".into(),
            name: "Balanced 8GB".into(),
            summary: "Default for 8 GB NVIDIA Ampere / equivalent GPUs. Leaves headroom for Windows DWM.".into(),
            precision: "FP16".into(),
            attention: "PyTorch SDPA".into(),
            batch_size: 1,
            sequential_batching: true,
            lazy_loading: true,
            max_active_checkpoints: 1,
            vae_tiling: true,
            vae_slicing: true,
            attention_slicing: false,
            cpu_offload: "Selective on pressure".into(),
            ram_cache_policy: "Bounded system RAM cache".into(),
            speed_penalty_note: None,
        },
        ExecutionProfileSpec {
            id: "maximum_performance".into(),
            name: "Maximum Performance".into(),
            summary: "Prioritizes throughput when ample free VRAM is verified by NVML.".into(),
            precision: "FP16".into(),
            attention: "PyTorch SDPA / xFormers".into(),
            batch_size: 1,
            sequential_batching: false,
            lazy_loading: true,
            max_active_checkpoints: 1,
            vae_tiling: false,
            vae_slicing: false,
            attention_slicing: false,
            cpu_offload: "None".into(),
            ram_cache_policy: "Bounded warm cache".into(),
            speed_penalty_note: Some("Higher OOM risk on 8 GB GPUs at SDXL or high resolutions.".into()),
        },
        ExecutionProfileSpec {
            id: "low_vram".into(),
            name: "Low VRAM".into(),
            summary: "Attention slicing, aggressive VAE tiling, and sequential CPU offload to stay under tight VRAM budgets.".into(),
            precision: "FP16".into(),
            attention: "Attention Slicing".into(),
            batch_size: 1,
            sequential_batching: true,
            lazy_loading: true,
            max_active_checkpoints: 1,
            vae_tiling: true,
            vae_slicing: true,
            attention_slicing: true,
            cpu_offload: "Sequential CPU offload".into(),
            ram_cache_policy: "Bounded".into(),
            speed_penalty_note: Some("Noticeably slower generation (typically 2x–4x) due to CPU/GPU layer transfers.".into()),
        },
        ExecutionProfileSpec {
            id: "maximum_quality".into(),
            name: "Maximum Quality".into(),
            summary: "Full precision decode preferences with conservative tiling only when needed.".into(),
            precision: "FP16 (BF16 if verified)".into(),
            attention: "PyTorch SDPA".into(),
            batch_size: 1,
            sequential_batching: true,
            lazy_loading: true,
            max_active_checkpoints: 1,
            vae_tiling: true,
            vae_slicing: true,
            attention_slicing: false,
            cpu_offload: "Selective".into(),
            ram_cache_policy: "Bounded".into(),
            speed_penalty_note: Some("May require longer decode times on 8 GB VRAM.".into()),
        },
        ExecutionProfileSpec {
            id: "custom".into(),
            name: "Custom".into(),
            summary: "User-managed Forge launch flags and runtime overrides.".into(),
            precision: "User-defined".into(),
            attention: "User-defined".into(),
            batch_size: 1,
            sequential_batching: true,
            lazy_loading: true,
            max_active_checkpoints: 1,
            vae_tiling: true,
            vae_slicing: true,
            attention_slicing: false,
            cpu_offload: "User-defined".into(),
            ram_cache_policy: "Bounded".into(),
            speed_penalty_note: None,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareSnapshot {
    pub nvml_available: bool,
    pub nvml_status: String,
    pub gpu_name: Option<String>,
    pub vram_total_mib: Option<u64>,
    pub vram_used_mib: Option<u64>,
    pub vram_free_mib: Option<u64>,
    pub gpu_utilization_pct: Option<u32>,
    pub gpu_temp_c: Option<u32>,
    pub gpu_power_w: Option<f32>,
    pub cuda_driver_version: Option<String>,
    pub nvidia_driver_version: Option<String>,
    pub compute_capability: Option<String>,
    pub native_fp8_tensor_cores: Option<bool>,
    pub cpu_name: String,
    pub cpu_physical_cores: Option<usize>,
    pub cpu_logical_threads: usize,
    pub ram_total_mib: u64,
    pub ram_used_mib: u64,
    pub ram_available_mib: u64,
    pub recommended_profile: String,
    pub recommended_reason: String,
    pub dwm_headroom_note: String,
    pub non_intervention_note: String,
    pub available_disk_gb: Option<f64>,
}

#[repr(C)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

#[repr(C)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

#[cfg(windows)]
struct NvmlHandle {
    _lib: libloading::Library,
    init_ok: bool,
    device: *mut c_void,
    fn_shutdown: unsafe extern "C" fn() -> i32,
    fn_get_name: unsafe extern "C" fn(*mut c_void, *mut c_char, u32) -> i32,
    fn_get_mem: unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> i32,
    fn_get_util: unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> i32,
    fn_get_temp: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32,
    fn_get_power: unsafe extern "C" fn(*mut c_void, *mut u32) -> i32,
    fn_get_cc: Option<unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> i32>,
    fn_get_cuda_ver: Option<unsafe extern "C" fn(*mut i32) -> i32>,
    fn_get_driver_ver: Option<unsafe extern "C" fn(*mut c_char, u32) -> i32>,
}

#[cfg(windows)]
unsafe impl Send for NvmlHandle {}

#[cfg(windows)]
impl Drop for NvmlHandle {
    fn drop(&mut self) {
        if self.init_ok {
            unsafe {
                let _ = (self.fn_shutdown)();
            }
        }
    }
}

#[cfg(windows)]
impl NvmlHandle {
    fn load() -> Result<Self, String> {
        let lib = unsafe { libloading::Library::new("nvml.dll") }
            .or_else(|_| unsafe { libloading::Library::new(r"C:\Windows\System32\nvml.dll") })
            .map_err(|e| format!("nvml.dll unavailable: {e}"))?;

        unsafe {
            let fn_init: libloading::Symbol<unsafe extern "C" fn() -> i32> = lib
                .get(b"nvmlInit_v2\0")
                .or_else(|_| lib.get(b"nvmlInit\0"))
                .map_err(|e| format!("Missing nvmlInit: {e}"))?;
            let fn_shutdown = *lib
                .get::<unsafe extern "C" fn() -> i32>(b"nvmlShutdown\0")
                .map_err(|e| format!("Missing nvmlShutdown: {e}"))?;
            let fn_count: libloading::Symbol<unsafe extern "C" fn(*mut u32) -> i32> = lib
                .get(b"nvmlDeviceGetCount_v2\0")
                .or_else(|_| lib.get(b"nvmlDeviceGetCount\0"))
                .map_err(|e| format!("Missing nvmlDeviceGetCount: {e}"))?;
            let fn_by_idx: libloading::Symbol<unsafe extern "C" fn(u32, *mut *mut c_void) -> i32> =
                lib.get(b"nvmlDeviceGetHandleByIndex_v2\0")
                    .or_else(|_| lib.get(b"nvmlDeviceGetHandleByIndex\0"))
                    .map_err(|e| format!("Missing nvmlDeviceGetHandleByIndex: {e}"))?;
            let fn_get_name = *lib
                .get::<unsafe extern "C" fn(*mut c_void, *mut c_char, u32) -> i32>(
                    b"nvmlDeviceGetName\0",
                )
                .map_err(|e| format!("Missing nvmlDeviceGetName: {e}"))?;
            let fn_get_mem = *lib
                .get::<unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> i32>(
                    b"nvmlDeviceGetMemoryInfo\0",
                )
                .map_err(|e| format!("Missing nvmlDeviceGetMemoryInfo: {e}"))?;
            let fn_get_util = *lib
                .get::<unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> i32>(
                    b"nvmlDeviceGetUtilizationRates\0",
                )
                .map_err(|e| format!("Missing nvmlDeviceGetUtilizationRates: {e}"))?;
            let fn_get_temp = *lib
                .get::<unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32>(
                    b"nvmlDeviceGetTemperature\0",
                )
                .map_err(|e| format!("Missing nvmlDeviceGetTemperature: {e}"))?;
            let fn_get_power = *lib
                .get::<unsafe extern "C" fn(*mut c_void, *mut u32) -> i32>(
                    b"nvmlDeviceGetPowerUsage\0",
                )
                .map_err(|e| format!("Missing nvmlDeviceGetPowerUsage: {e}"))?;

            let fn_get_cc = lib
                .get::<unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> i32>(
                    b"nvmlDeviceGetCudaComputeCapability\0",
                )
                .ok()
                .map(|s| *s);
            let fn_get_cuda_ver = lib
                .get::<unsafe extern "C" fn(*mut i32) -> i32>(b"nvmlSystemGetCudaDriverVersion_v2\0")
                .or_else(|_| lib.get(b"nvmlSystemGetCudaDriverVersion\0"))
                .ok()
                .map(|s| *s);
            let fn_get_driver_ver = lib
                .get::<unsafe extern "C" fn(*mut c_char, u32) -> i32>(
                    b"nvmlSystemGetDriverVersion\0",
                )
                .ok()
                .map(|s| *s);

            let rc = fn_init();
            if rc != 0 {
                return Err(format!("nvmlInit failed with code {rc}"));
            }

            let mut count: u32 = 0;
            let rc = fn_count(&mut count);
            if rc != 0 || count == 0 {
                let _ = fn_shutdown();
                return Err(format!(
                    "No NVIDIA GPUs detected via NVML (rc={rc}, count={count})"
                ));
            }

            let mut device: *mut c_void = std::ptr::null_mut();
            let rc = fn_by_idx(0, &mut device);
            if rc != 0 || device.is_null() {
                let _ = fn_shutdown();
                return Err(format!("nvmlDeviceGetHandleByIndex failed (rc={rc})"));
            }

            Ok(Self {
                _lib: lib,
                init_ok: true,
                device,
                fn_shutdown,
                fn_get_name,
                fn_get_mem,
                fn_get_util,
                fn_get_temp,
                fn_get_power,
                fn_get_cc,
                fn_get_cuda_ver,
                fn_get_driver_ver,
            })
        }
    }

    fn read_gpu(&self) -> NvmlGpuReading {
        let mut reading = NvmlGpuReading::default();
        unsafe {
            let mut name_buf = [0i8; 128];
            if (self.fn_get_name)(self.device, name_buf.as_mut_ptr(), name_buf.len() as u32) == 0 {
                let s = CStr::from_ptr(name_buf.as_ptr()).to_string_lossy();
                reading.name = Some(s.trim().to_string());
            }

            let mut mem = NvmlMemory {
                total: 0,
                free: 0,
                used: 0,
            };
            if (self.fn_get_mem)(self.device, &mut mem) == 0 {
                reading.vram_total_mib = Some(mem.total / (1024 * 1024));
                reading.vram_used_mib = Some(mem.used / (1024 * 1024));
                reading.vram_free_mib = Some(mem.free / (1024 * 1024));
            }

            let mut util = NvmlUtilization { gpu: 0, memory: 0 };
            if (self.fn_get_util)(self.device, &mut util) == 0 {
                reading.gpu_util_pct = Some(util.gpu);
            }

            let mut temp: u32 = 0;
            if (self.fn_get_temp)(self.device, 0, &mut temp) == 0 {
                reading.temp_c = Some(temp);
            }

            let mut power_mw: u32 = 0;
            if (self.fn_get_power)(self.device, &mut power_mw) == 0 {
                reading.power_w = Some((power_mw as f32 / 100.0).round() / 10.0);
            }

            if let Some(f) = self.fn_get_cc {
                let (mut maj, mut min) = (0i32, 0i32);
                if f(self.device, &mut maj, &mut min) == 0 {
                    reading.compute_capability = Some(format!("{maj}.{min}"));
                    // Native FP8 Tensor Cores require Ada/Hopper (SM 8.9 / 9.0+). Ampere is SM 8.6.
                    reading.native_fp8_tensor_cores = Some(maj > 8 || (maj == 8 && min >= 9));
                }
            }

            if let Some(f) = self.fn_get_cuda_ver {
                let mut v = 0i32;
                if f(&mut v) == 0 && v > 0 {
                    let major = v / 1000;
                    let minor = (v % 1000) / 10;
                    reading.cuda_driver_version = Some(format!("{major}.{minor}"));
                }
            }

            if let Some(f) = self.fn_get_driver_ver {
                let mut drv_buf = [0i8; 80];
                if f(drv_buf.as_mut_ptr(), drv_buf.len() as u32) == 0 {
                    reading.nvidia_driver_version = Some(
                        CStr::from_ptr(drv_buf.as_ptr())
                            .to_string_lossy()
                            .trim()
                            .to_string(),
                    );
                }
            }
        }
        reading
    }
}

#[derive(Default)]
struct NvmlGpuReading {
    name: Option<String>,
    vram_total_mib: Option<u64>,
    vram_used_mib: Option<u64>,
    vram_free_mib: Option<u64>,
    gpu_util_pct: Option<u32>,
    temp_c: Option<u32>,
    power_w: Option<f32>,
    cuda_driver_version: Option<String>,
    nvidia_driver_version: Option<String>,
    compute_capability: Option<String>,
    native_fp8_tensor_cores: Option<bool>,
}

#[derive(Clone)]
pub struct HardwareMonitor {
    inner: Arc<Mutex<MonitorInner>>,
}

struct MonitorInner {
    sys: System,
    #[cfg(windows)]
    nvml: Option<NvmlHandle>,
    nvml_status: String,
}

impl HardwareMonitor {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_all();
        sys.refresh_memory();

        #[cfg(windows)]
        let (nvml, nvml_status) = match NvmlHandle::load() {
            Ok(h) => (Some(h), "NVML connected".to_string()),
            Err(e) => (None, e),
        };

        #[cfg(not(windows))]
        let nvml_status = "NVML binding is Windows-only in this build.".to_string();

        Self {
            inner: Arc::new(Mutex::new(MonitorInner {
                sys,
                #[cfg(windows)]
                nvml,
                nvml_status,
            })),
        }
    }

    pub fn snapshot(&self, data_path: Option<&std::path::Path>) -> HardwareSnapshot {
        let mut guard = match self.inner.lock() {
            Ok(g) => g,
            Err(_) => {
                return HardwareSnapshot {
                    nvml_available: false,
                    nvml_status: "Hardware monitor lock error".into(),
                    gpu_name: None,
                    vram_total_mib: None,
                    vram_used_mib: None,
                    vram_free_mib: None,
                    gpu_utilization_pct: None,
                    gpu_temp_c: None,
                    gpu_power_w: None,
                    cuda_driver_version: None,
                    nvidia_driver_version: None,
                    compute_capability: None,
                    native_fp8_tensor_cores: None,
                    cpu_name: "Unavailable".into(),
                    cpu_physical_cores: None,
                    cpu_logical_threads: 0,
                    ram_total_mib: 0,
                    ram_used_mib: 0,
                    ram_available_mib: 0,
                    recommended_profile: "low_vram".into(),
                    recommended_reason: "Hardware telemetry lock unavailable; defaulting conservatively.".into(),
                    dwm_headroom_note: "Windows DWM typically reserves ~0.6–1.2 GB VRAM.".into(),
                    non_intervention_note: "Aether Studio never modifies NVIDIA drivers, GPU wattage/TGP, MUX switch, BIOS, or Windows power plans.".into(),
                    available_disk_gb: None,
                };
            }
        };

        guard.sys.refresh_memory();
        let cpu_name = guard
            .sys
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown CPU".to_string());
        let cpu_physical_cores = guard.sys.physical_core_count();
        let cpu_logical_threads = guard.sys.cpus().len();
        let ram_total_mib = guard.sys.total_memory() / (1024 * 1024);
        let ram_used_mib = guard.sys.used_memory() / (1024 * 1024);
        let ram_available_mib = guard.sys.available_memory() / (1024 * 1024);

        #[cfg(windows)]
        let (nvml_available, reading) = match &guard.nvml {
            Some(h) => (true, h.read_gpu()),
            None => (false, NvmlGpuReading::default()),
        };

        #[cfg(not(windows))]
        let (nvml_available, reading) = (false, NvmlGpuReading::default());

        let (recommended_profile, recommended_reason) = recommend_profile(
            reading.vram_total_mib,
            reading.compute_capability.as_deref(),
            nvml_available,
        );

        let available_disk_gb = available_disk_space_gb(data_path);

        HardwareSnapshot {
            nvml_available,
            nvml_status: guard.nvml_status.clone(),
            gpu_name: reading.name,
            vram_total_mib: reading.vram_total_mib,
            vram_used_mib: reading.vram_used_mib,
            vram_free_mib: reading.vram_free_mib,
            gpu_utilization_pct: reading.gpu_util_pct,
            gpu_temp_c: reading.temp_c,
            gpu_power_w: reading.power_w,
            cuda_driver_version: reading.cuda_driver_version,
            nvidia_driver_version: reading.nvidia_driver_version,
            compute_capability: reading.compute_capability,
            native_fp8_tensor_cores: reading.native_fp8_tensor_cores,
            cpu_name,
            cpu_physical_cores,
            cpu_logical_threads,
            ram_total_mib,
            ram_used_mib,
            ram_available_mib,
            recommended_profile,
            recommended_reason,
            dwm_headroom_note:
                "Windows DWM & desktop apps typically reserve ~0.6–1.2 GB VRAM. Check real free VRAM before heavy runs.".into(),
            non_intervention_note:
                "Aether Studio never alters NVIDIA driver settings, GPU wattage/TGP, MUX switch, BIOS, or Windows power plans.".into(),
            available_disk_gb,
        }
    }
}

fn recommend_profile(
    vram_total_mib: Option<u64>,
    _cc: Option<&str>,
    nvml_available: bool,
) -> (String, String) {
    if !nvml_available {
        return (
            "low_vram".to_string(),
            "NVML did not detect an NVIDIA GPU; defaulting to conservative Low VRAM guidance."
                .to_string(),
        );
    }

    match vram_total_mib {
        Some(v) if v >= 11_000 => (
            "maximum_performance".to_string(),
            format!("Detected ~{:.1} GB VRAM; higher VRAM headroom available.", v as f64 / 1024.0),
        ),
        Some(v) if (7_000..11_000).contains(&v) => (
            "balanced_8gb".to_string(),
            format!(
                "Detected ~{:.1} GB VRAM; Balanced 8GB profile recommended (FP16, SDPA, Batch Size 1, VAE tiling/slicing, lazy loading).",
                v as f64 / 1024.0
            ),
        ),
        Some(v) => (
            "low_vram".to_string(),
            format!(
                "Detected ~{:.1} GB VRAM; Low VRAM profile recommended to avoid out-of-memory failures.",
                v as f64 / 1024.0
            ),
        ),
        None => (
            "balanced_8gb".to_string(),
            "Could not read total VRAM; defaulting to Balanced 8GB profile.".to_string(),
        ),
    }
}

fn available_disk_space_gb(target: Option<&std::path::Path>) -> Option<f64> {
    let target = target?;
    let disks = Disks::new_with_refreshed_list();
    let best = disks
        .iter()
        .filter(|d| target.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())?;
    let gb = best.available_space() as f64 / (1024.0 * 1024.0 * 1024.0);
    Some((gb * 10.0).round() / 10.0)
}
