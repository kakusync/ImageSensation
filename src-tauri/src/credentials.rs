use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

const CRED_TARGET_PREFIX: &str = "AetherStudio::";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CredentialStatus {
    pub key: String,
    pub configured: bool,
    pub hint: Option<String>,
    pub backend: String,
    pub supported: bool,
}

pub fn validate_credential_key(key: &str) -> AppResult<&str> {
    match key {
        "civitai_api_token" | "civitai_red_api_token" => Ok(key),
        _ => Err(AppError::invalid_input(
            "Unknown credential key",
            format!("Unsupported credential slot '{key}'."),
        )),
    }
}

fn target_name(key: &str) -> String {
    format!("{CRED_TARGET_PREFIX}{key}")
}

fn make_hint(secret: &str) -> Option<String> {
    let trimmed = secret.trim();
    if trimmed.len() <= 4 {
        return Some("****".to_string());
    }
    let tail = &trimmed[trimmed.len() - 4..];
    Some(format!("••••{tail}"))
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::ptr;
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn set_secret(key: &str, secret: &str) -> AppResult<()> {
        let target = to_wide_null(&target_name(key));
        let user = to_wide_null("AetherStudio");
        let bytes = secret.trim().as_bytes();
        let mut blob = bytes.to_vec();

        let cred = CREDENTIALW {
            Flags: 0,
            Type: CRED_TYPE_GENERIC,
            TargetName: target.as_ptr() as *mut u16,
            Comment: ptr::null_mut(),
            LastWritten: unsafe { std::mem::zeroed() },
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: ptr::null_mut(),
            TargetAlias: ptr::null_mut(),
            UserName: user.as_ptr() as *mut u16,
        };

        let ok = unsafe { CredWriteW(&cred, 0) };
        // Wipe local buffer copy before returning
        for b in &mut blob {
            *b = 0;
        }
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            return Err(AppError::new(
                "CREDENTIAL_WRITE_FAILED",
                "Failed to save token in Windows Credential Manager",
                format!("Win32 CredWriteW failed: {err}"),
                true,
                vec![
                    "Confirm your Windows user session supports Credential Manager.",
                    "Avoid saving tokens to plain text files.",
                ],
            ));
        }
        Ok(())
    }

    pub fn get_secret(key: &str) -> AppResult<Option<String>> {
        let target = to_wide_null(&target_name(key));
        let mut cred_ptr: *mut CREDENTIALW = ptr::null_mut();

        let ok = unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut cred_ptr) };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            // ERROR_NOT_FOUND = 1168
            if err.raw_os_error() == Some(1168) {
                return Ok(None);
            }
            return Err(AppError::new(
                "CREDENTIAL_READ_FAILED",
                "Failed to read token from Windows Credential Manager",
                format!("Win32 CredReadW failed: {err}"),
                true,
                vec!["Re-enter the API token in Settings > Security & Credentials."],
            ));
        }

        let secret = unsafe {
            let cred = &*cred_ptr;
            if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
                None
            } else {
                let slice =
                    std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
                String::from_utf8(slice.to_vec()).ok()
            }
        };

        unsafe {
            CredFree(cred_ptr as *mut _);
        }
        Ok(secret)
    }

    pub fn delete_secret(key: &str) -> AppResult<()> {
        let target = to_wide_null(&target_name(key));
        let ok = unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() != Some(1168) {
                return Err(AppError::new(
                    "CREDENTIAL_DELETE_FAILED",
                    "Failed to remove token from Windows Credential Manager",
                    format!("Win32 CredDeleteW failed: {err}"),
                    true,
                    vec!["You can also remove 'AetherStudio::*' entries directly in Windows Credential Manager."],
                ));
            }
        }
        Ok(())
    }

    pub const BACKEND_NAME: &str = "windows_credential_manager";
    pub const SUPPORTED: bool = true;
}

#[cfg(not(windows))]
mod platform {
    use super::*;

    pub fn set_secret(_key: &str, _secret: &str) -> AppResult<()> {
        Err(AppError::new(
            "CREDENTIAL_UNSUPPORTED",
            "OS Credential Store unavailable",
            "Windows Credential Manager / DPAPI storage is only available on Windows 11 builds.",
            true,
            vec!["Run Aether Studio on Windows 11 x64 to store API tokens securely."],
        ))
    }

    pub fn get_secret(_key: &str) -> AppResult<Option<String>> {
        Ok(None)
    }

    pub fn delete_secret(_key: &str) -> AppResult<()> {
        Ok(())
    }

    pub const BACKEND_NAME: &str = "unsupported";
    pub const SUPPORTED: bool = false;
}

pub fn set_token(key: &str, value: &str) -> AppResult<CredentialStatus> {
    let valid_key = validate_credential_key(key)?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AppError::invalid_input(
            "Empty API token",
            "Enter a valid API token or click Remove to clear the saved credential.",
        ));
    }
    platform::set_secret(valid_key, trimmed)?;
    Ok(CredentialStatus {
        key: valid_key.to_string(),
        configured: true,
        hint: make_hint(trimmed),
        backend: platform::BACKEND_NAME.to_string(),
        supported: platform::SUPPORTED,
    })
}

pub fn get_token_status(key: &str) -> AppResult<CredentialStatus> {
    let valid_key = validate_credential_key(key)?;
    let secret = platform::get_secret(valid_key)?;
    Ok(CredentialStatus {
        key: valid_key.to_string(),
        configured: secret.as_deref().is_some_and(|s| !s.is_empty()),
        hint: secret.as_deref().and_then(make_hint),
        backend: platform::BACKEND_NAME.to_string(),
        supported: platform::SUPPORTED,
    })
}

pub fn delete_token(key: &str) -> AppResult<CredentialStatus> {
    let valid_key = validate_credential_key(key)?;
    platform::delete_secret(valid_key)?;
    Ok(CredentialStatus {
        key: valid_key.to_string(),
        configured: false,
        hint: None,
        backend: platform::BACKEND_NAME.to_string(),
        supported: platform::SUPPORTED,
    })
}

/// Internal Rust-only helper (never exposed directly over IPC) for Milestone 2 API clients.
#[allow(dead_code)]
pub fn read_token_internal(key: &str) -> AppResult<Option<String>> {
    let valid_key = validate_credential_key(key)?;
    platform::get_secret(valid_key)
}
