use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_SESSION_BYTES: u64 = 256 * 1024;
const SESSION_SCHEMA: u32 = 1;

#[cfg(windows)]
mod win_dpapi {
    use super::MAX_SESSION_BYTES;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x1;
    const DPAPI_ENTROPY: &[u8] = b"HongGuoDesktop-AccountSession-v1";

    #[repr(C)]
    struct CryptoApiBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            data_in: *const CryptoApiBlob,
            data_descr: *const u16,
            optional_entropy: *const CryptoApiBlob,
            reserved: *mut c_void,
            prompt_struct: *const c_void,
            flags: u32,
            data_out: *mut CryptoApiBlob,
        ) -> i32;
        fn CryptUnprotectData(
            data_in: *const CryptoApiBlob,
            data_descr: *mut *mut u16,
            optional_entropy: *const CryptoApiBlob,
            reserved: *mut c_void,
            prompt_struct: *const c_void,
            flags: u32,
            data_out: *mut CryptoApiBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(hmem: *mut c_void) -> *mut c_void;
    }

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
        if plain.is_empty() || plain.len() > MAX_SESSION_BYTES as usize {
            return Err("账号会话长度异常".to_string());
        }
        let input = CryptoApiBlob {
            cb_data: plain.len() as u32,
            pb_data: plain.as_ptr() as *mut u8,
        };
        let entropy = CryptoApiBlob {
            cb_data: DPAPI_ENTROPY.len() as u32,
            pb_data: DPAPI_ENTROPY.as_ptr() as *mut u8,
        };
        let mut output = CryptoApiBlob {
            cb_data: 0,
            pb_data: null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &input,
                null(),
                &entropy,
                null_mut(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return Err("加密账号会话失败".to_string());
        }
        let slice = unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize) };
        let protected = slice.to_vec();
        unsafe {
            LocalFree(output.pb_data.cast::<c_void>());
        }
        Ok(protected)
    }

    pub fn unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
        if cipher.is_empty() || cipher.len() > MAX_SESSION_BYTES as usize {
            return Err("加密会话文件大小无效".to_string());
        }
        let input = CryptoApiBlob {
            cb_data: cipher.len() as u32,
            pb_data: cipher.as_ptr() as *mut u8,
        };
        let entropy = CryptoApiBlob {
            cb_data: DPAPI_ENTROPY.len() as u32,
            pb_data: DPAPI_ENTROPY.as_ptr() as *mut u8,
        };
        let mut output = CryptoApiBlob {
            cb_data: 0,
            pb_data: null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                null_mut(),
                &entropy,
                null_mut(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pb_data.is_null() {
            return Err("解密账号会话失败".to_string());
        }
        let slice = unsafe { std::slice::from_raw_parts(output.pb_data, output.cb_data as usize) };
        let plain = slice.to_vec();
        unsafe {
            LocalFree(output.pb_data.cast::<c_void>());
        }
        Ok(plain)
    }
}

#[cfg(not(windows))]
mod win_dpapi {
    pub fn protect(_plain: &[u8]) -> Result<Vec<u8>, String> {
        Err("当前系统不支持 Windows DPAPI 加密保存".to_string())
    }

    pub fn unprotect(_cipher: &[u8]) -> Result<Vec<u8>, String> {
        Err("当前系统不支持 Windows DPAPI 解密".to_string())
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountCredentials {
    pub schema_version: u32,
    pub cookie: String,
    pub device_id: String,
    pub install_id: String,
    pub user_id: String,
    pub nickname: String,
    pub signed_in_at_ms: u64,
}

impl fmt::Debug for AccountCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountCredentials")
            .field("user_id", &"[redacted]")
            .field("nickname", &self.nickname)
            .field("cookie", &"[redacted]")
            .finish()
    }
}

impl AccountCredentials {
    pub fn new(
        cookie: String,
        device_id: String,
        install_id: String,
        user_id: String,
        nickname: String,
        signed_in_at_ms: u64,
    ) -> Self {
        Self {
            schema_version: SESSION_SCHEMA,
            cookie,
            device_id,
            install_id,
            user_id,
            nickname,
            signed_in_at_ms,
        }
    }
}

pub fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>, String> {
    win_dpapi::protect(plain)
}

pub fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
    win_dpapi::unprotect(cipher)
}

fn read_session(path: &Path) -> Option<AccountCredentials> {
    if !path.exists() {
        return None;
    }
    let meta = fs::metadata(path).ok()?;
    if meta.len() == 0 || meta.len() > MAX_SESSION_BYTES {
        return None;
    }
    let raw = fs::read(path).ok()?;
    let plain = dpapi_unprotect(&raw).ok()?;
    let creds: AccountCredentials = serde_json::from_slice(&plain).ok()?;
    if creds.schema_version != SESSION_SCHEMA
        || creds.cookie.trim().is_empty()
        || creds.device_id.trim().is_empty()
        || creds.install_id.trim().is_empty()
        || creds.user_id.trim().is_empty()
    {
        return None;
    }
    Some(creds)
}

fn write_session(path: &Path, creds: &AccountCredentials) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "无效的账号存储目录".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("创建账号目录失败: {}", e))?;
    let plain = serde_json::to_vec(creds).map_err(|e| format!("序列化账号会话失败: {}", e))?;
    let encrypted = dpapi_protect(&plain)?;
    let pending = path.with_extension("bin.pending");
    let mut file = File::create(&pending).map_err(|e| format!("写入账号会话失败: {}", e))?;
    file.write_all(&encrypted)
        .map_err(|e| format!("写入账号会话失败: {}", e))?;
    file.sync_all()
        .map_err(|e| format!("同步账号会话失败: {}", e))?;
    drop(file);
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&pending, path).map_err(|_| "保存加密会话失败".to_string())?;
    Ok(())
}

pub struct AccountStore {
    path: PathBuf,
    creds: Mutex<Option<AccountCredentials>>,
}

impl AccountStore {
    pub fn new(data_dir: &Path) -> Self {
        Self::from_path(data_dir.join("account-session.bin"))
    }

    pub fn from_path(path: PathBuf) -> Self {
        let loaded = read_session(&path);
        Self {
            path,
            creds: Mutex::new(loaded),
        }
    }

    pub fn get(&self) -> Option<AccountCredentials> {
        self.creds.lock().ok().and_then(|g| g.clone())
    }

    pub fn save(&self, creds: AccountCredentials) -> Result<(), String> {
        write_session(&self.path, &creds)?;
        if let Ok(mut g) = self.creds.lock() {
            *g = Some(creds);
        }
        Ok(())
    }

    pub fn clear(&self) -> Result<(), String> {
        if let Ok(mut g) = self.creds.lock() {
            *g = None;
        }
        if self.path.exists() {
            let _ = fs::remove_file(&self.path);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn dpapi_roundtrip_and_store_persistence_work() {
        let plain = b"synthetic-session-payload";
        let cipher = dpapi_protect(plain).expect("session protect");
        assert_ne!(cipher, plain);
        let decoded = dpapi_unprotect(&cipher).expect("session unprotect");
        assert_eq!(decoded, plain);

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("hgd-acct-{}-{unique}", std::process::id()));
        let path = dir.join("account-session.bin");
        let store = AccountStore::from_path(path.clone());
        assert!(store.get().is_none());

        let creds = AccountCredentials::new(
            "sessionid=synthetic".into(),
            "1234567890123456".into(),
            "9876543210987654".into(),
            "888888".into(),
            "测试用户".into(),
            1_800_000_000_000,
        );
        store.save(creds).unwrap();
        let reloaded = AccountStore::from_path(path.clone()).get().unwrap();
        assert_eq!(reloaded.user_id, "888888");
        assert_eq!(reloaded.nickname, "测试用户");
        assert_eq!(reloaded.cookie, "sessionid=synthetic");
        assert!(!format!("{reloaded:?}").contains("sessionid=synthetic"));

        store.clear().unwrap();
        assert!(!path.exists());
        let _ = fs::remove_dir_all(dir);
    }
}
