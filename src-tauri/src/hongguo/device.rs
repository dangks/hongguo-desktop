use super::crypto::{
    aes128_cbc_encrypt_pkcs7, gzip_compress, md5_hex_upper, random_uuid_v4, sha512,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const REGISTER_URL: &str = "https://log5-applog-lf.fqnovel.com/service/2/device_register/?tt_data=a&cronet_version=8d40f833_2026-03-03&ttnet_version=4.2.243.31-douyin&use_store_region_cookie=1";

const KDF_SALT_HEX: &str = "4dd4c2e6b83162090e52b3c7a6733ba41cb2462b829ab58a196b39db57177524f49baf7f08e8d68d26a72e37c1a95a2f1f05a51892aef2949732b62a38aadd58";

const REGISTER_UA: &str =
    "com.phoenix.read/72232 (Linux; U; Android 16; zh_CN; 25053RT47C; Build/BP2A.250605.031.A3)";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceIdentity {
    pub device_id: String,
    pub iid: String,
    pub cdid: String,
}

impl DeviceIdentity {
    pub fn load(path: &Path) -> Option<Self> {
        let raw = std::fs::read_to_string(path).ok()?;
        let identity: DeviceIdentity = serde_json::from_str(&raw).ok()?;
        if is_valid_numeric(&identity.device_id)
            && is_valid_numeric(&identity.iid)
            && !identity.cdid.is_empty()
        {
            Some(identity)
        } else {
            None
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, data)
    }
}

fn is_valid_numeric(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 30
        && bytes.iter().all(|b| b.is_ascii_digit())
        && value.bytes().any(|b| b != b'0')
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn build_register_body(now: u64, cdid: &str) -> Vec<u8> {
    let openudid = hex::encode(super::crypto::random_bytes(8));
    let header = json!({
        "display_name": "红果免费短剧",
        "update_version_code": 73932,
        "manifest_version_code": 73932,
        "app_version_minor": "7.3.9.32",
        "aid": 8662,
        "channel": "update_64",
        "package": "com.phoenix.read",
        "app_version": "7.3.9.32",
        "version_code": 73932,
        "sdk_version": "3.7.0-rc.34-fanqie-xiaoshuo",
        "sdk_target_version": 29,
        "git_hash": "3a88f4e",
        "os": "Android",
        "os_version": "16",
        "os_api": 36,
        "device_model": "25053RT47C",
        "device_brand": "Redmi",
        "device_manufacturer": "Redmi",
        "cpu_abi": "arm64-v8a",
        "release_build": "b5e187f",
        "density_dpi": 520,
        "display_density": "mdpi",
        "resolution": "1280x2772",
        "language": "zh",
        "timezone": 8,
        "access": "wifi",
        "not_request_sender": 0,
        "carrier": "CHINA MOBILE",
        "mcc_mnc": "46000",
        "rom": "eng.root.20231116.160340",
        "rom_version": "W528JS release-keys",
        "cdid": cdid,
        "sig_hash": "56a962410c494bbaf0b58dba20cae56f",
        "openudid": openudid,
        "clientudid": random_uuid_v4(),
        "ipv6_list": [],
        "region": "CN",
        "tz_name": "Asia/Shanghai",
        "tz_offset": 28800,
        "sim_region": "cn",
        "sim_serial_number": [],
        "oaid_may_support": false,
        "req_id": random_uuid_v4(),
        "device_platform": "android",
        "custom": {
            "account_region_src": "fallback",
            "account_region": "cn",
            "host_bit": 64,
            "dragon_device_type": "phone"
        },
        "pre_installed_channel": "",
        "apk_first_install_time": now,
        "is_system_app": 0,
        "sdk_flavor": "china",
        "guest_mode": 0
    });
    let payload = json!({
        "magic_tag": "ss_app_log",
        "header": header,
        "_gen_time": now
    });
    let payload_bytes = serde_json::to_vec(&payload).unwrap_or_default();
    let compressed = gzip_compress(&payload_bytes);
    let salt = hex::decode(KDF_SALT_HEX).unwrap_or_default();
    let random = super::crypto::random_bytes(32);
    let random_hash = sha512(&random);
    let mut kdf_input = Vec::with_capacity(64 + salt.len());
    kdf_input.extend_from_slice(&random_hash);
    kdf_input.extend_from_slice(&salt);
    let derived = sha512(&kdf_input);
    let mut key = [0u8; 16];
    let mut iv = [0u8; 16];
    key.copy_from_slice(&derived[..16]);
    iv.copy_from_slice(&derived[16..32]);
    let compressed_hash = sha512(&compressed);
    let mut plaintext = Vec::with_capacity(64 + compressed.len());
    plaintext.extend_from_slice(&compressed_hash);
    plaintext.extend_from_slice(&compressed);
    let encrypted = aes128_cbc_encrypt_pkcs7(&key, &iv, &plaintext);
    let mut body = Vec::with_capacity(6 + 32 + encrypted.len());
    body.extend_from_slice(&[0x74, 0x63, 0x05, 0x10, 0x00, 0x00]);
    body.extend_from_slice(&random);
    body.extend_from_slice(&encrypted);
    body
}

fn response_id(response: &Value, name: &str) -> String {
    let preferred = response.get(format!("{}_str", name));
    let value = match preferred {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    }
    .or_else(|| match response.get(name) {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    });
    match value {
        Some(v) if v.len() <= 30 && is_valid_numeric(&v) => v,
        _ => String::new(),
    }
}

pub async fn register(client: &reqwest::Client) -> Result<DeviceIdentity, String> {
    let now = now_ms();
    let cdid = random_uuid_v4();
    let body = build_register_body(now, &cdid);
    let stub = md5_hex_upper(&body);
    let response = client
        .post(REGISTER_URL)
        .timeout(std::time::Duration::from_secs(8))
        .header("User-Agent", REGISTER_UA)
        .header("Accept", "application/json")
        .header("Content-Type", "application/octet-stream;tt-data=a")
        .header("log-encode-type", "gzip")
        .header("x-ss-dp", "8662")
        .header("x-ss-req-ticket", now.to_string())
        .header("x-vc-bdturing-sdk-version", "4.0.3.cn")
        .header("lc", "101")
        .header("sdk-version", "2")
        .header("passport-sdk-version", "5051452")
        .header("x-neptune", "-8|50:51:59:30:40:47:49:39")
        .header("x-ss-stub", stub)
        .body(body)
        .send()
        .await
        .map_err(|e| format!("匿名设备注册请求失败: {}", e))?;
    let status = response.status();
    if status.as_u16() != 200 {
        return Err(format!("匿名设备注册失败: HTTP {}", status.as_u16()));
    }
    let text = response
        .text()
        .await
        .map_err(|e| format!("读取注册响应失败: {}", e))?;
    let json: Value =
        serde_json::from_str(&text).map_err(|_| "匿名设备注册响应不是有效 JSON".to_string())?;
    let device_id = response_id(&json, "device_id");
    let iid = response_id(&json, "install_id");
    let code = json
        .get("code")
        .or_else(|| json.get("Code"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    if device_id.is_empty() || iid.is_empty() || code != 0 {
        return Err("匿名设备注册响应无效".to_string());
    }
    Ok(DeviceIdentity {
        device_id,
        iid,
        cdid,
    })
}
