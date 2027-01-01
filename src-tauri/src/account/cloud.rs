use super::store::AccountCredentials;
use crate::hongguo::client::clean_url;
use crate::hongguo::models::SeriesItem;
use crate::hongguo::signer::{now_ms, process_state, sign_v3_request};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

const CLOUD_API_ORIGIN: &str = "https://api5-normal-sinfonlinea.fqnovel.com";
const MAX_CLOUD_BYTES: usize = 2 * 1024 * 1024;
const CLOUD_TIMEOUT_SECS: u64 = 12;
const FAVORITE_SHELF_LIST_PATH: &str = "/reading/bookapi/bookshelf/video/list/v1/";
const FAVORITE_SHELF_INFO_PATH: &str = "/reading/bookapi/bookshelf/video/info/v1/";
const FAVORITE_FOLDER_LIST_PATH: &str = "/reading/distribution/bookshelf_folder/list/v1/";
const FAVORITE_FOLDER_DETAIL_PATH: &str = "/reading/distribution/bookshelf_folder/detail/v1/";
const MAX_FAVORITE_FOLDER_PAGES: usize = 10;
const FAVORITE_FOLDER_PAGE_SIZE: u32 = 50;

#[derive(Debug, Clone)]
pub struct CloudProfile {
    pub user_id: String,
    pub nickname: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudFavorite {
    pub series: SeriesItem,
    pub added_at_ms: u64,
    pub folder_id: String,
    pub folder_name: String,
}

#[derive(Debug, Clone)]
pub struct CloudFavoriteFolder {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct CloudFavoriteFetch {
    pub items: Vec<CloudFavorite>,
    pub folders: Vec<CloudFavoriteFolder>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudHistoryEntry {
    pub series: SeriesItem,
    pub episode_id: String,
    pub episode_number: usize,
    pub episode_title: String,
    pub position_sec: f64,
    pub duration_sec: Option<f64>,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudReservation {
    pub series: SeriesItem,
    pub online: bool,
    pub publish_at_ms: u64,
    pub publish_text: String,
}

pub struct CloudAccountClient {
    http: reqwest::Client,
}

impl Default for CloudAccountClient {
    fn default() -> Self {
        Self::new()
    }
}

impl CloudAccountClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http }
    }

    fn device_params(creds: &AccountCredentials, is_post: bool) -> Vec<(String, String)> {
        let ver_code = if is_post { "73932" } else { "72232" };
        let ver_name = if is_post { "7.3.9.32" } else { "7.2.2.32" };
        let iid = if creds.install_id.is_empty() {
            "1905892595382586"
        } else {
            &creds.install_id
        };
        let did = if creds.device_id.is_empty() {
            "1905892595378490"
        } else {
            &creds.device_id
        };
        vec![
            ("iid".into(), iid.into()),
            ("device_id".into(), did.into()),
            ("ac".into(), "wifi".into()),
            ("channel".into(), "update_64".into()),
            ("aid".into(), "8662".into()),
            ("app_name".into(), "novelread".into()),
            ("version_code".into(), ver_code.into()),
            ("version_name".into(), ver_name.into()),
            ("device_platform".into(), "android".into()),
            ("os".into(), "android".into()),
            ("ssmix".into(), "a".into()),
            ("device_type".into(), "25053RT47C".into()),
            ("device_brand".into(), "Redmi".into()),
            ("language".into(), "zh".into()),
            ("os_api".into(), "36".into()),
            ("os_version".into(), "16".into()),
            ("manifest_version_code".into(), ver_code.into()),
            ("resolution".into(), "1280*2772".into()),
            ("dpi".into(), "520".into()),
            ("update_version_code".into(), ver_code.into()),
            ("host_abi".into(), "arm64-v8a".into()),
            ("dragon_device_type".into(), "phone".into()),
            ("pv_player".into(), ver_code.into()),
            ("compliance_status".into(), "0".into()),
            ("need_personal_recommend".into(), "1".into()),
            ("player_so_load".into(), "1".into()),
            ("is_android_pad_screen".into(), "0".into()),
        ]
    }

    async fn request_json(
        &self,
        creds: &AccountCredentials,
        path: &str,
        extra_params: &[(&str, &str)],
        body: Option<&[u8]>,
    ) -> Result<Value, String> {
        let mut params = Self::device_params(creds, body.is_some());
        for &(k, v) in extra_params {
            params.push((k.to_owned(), v.to_owned()));
        }
        let base_url = format!("{CLOUD_API_ORIGIN}{path}");
        let signed = sign_v3_request(&base_url, &params, body, now_ms(), process_state())?;
        let method = if body.is_some() {
            reqwest::Method::POST
        } else {
            reqwest::Method::GET
        };
        let mut request = self
            .http
            .request(method, &signed.url)
            .timeout(Duration::from_secs(CLOUD_TIMEOUT_SECS))
            .header("Cookie", creds.cookie.as_str());
        if body.is_some() {
            request = request.header("Content-Type", "application/json; charset=utf-8");
        }
        for (k, v) in &signed.headers {
            request = request.header(k, v);
        }
        if let Some(bytes) = body {
            request = request.body(bytes.to_vec());
        }
        let response = request
            .send()
            .await
            .map_err(|e| format!("账号网络请求失败: {}", e))?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(format!("账号请求失败: HTTP {}", status));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|e| format!("读取账号响应失败: {}", e))?;
        if bytes.len() > MAX_CLOUD_BYTES {
            return Err("账号响应体过大".to_string());
        }
        let text = String::from_utf8_lossy(&bytes);
        if text.trim().is_empty() {
            let stage = match path {
                "/reading/user/info/v1/" => "账号资料",
                "/reading/bookapi/read_progress/list/v1/" => "云历史列表",
                "/reading/bookapi/multi-detail/v1/" => "云端剧集详情",
                "/reading/bookapi/bookshelf/video/info/v1/" => "云收藏",
                "/reading/bookapi/bookshelf/video/list/v1/" => "云收藏",
                "/reading/distribution/bookshelf_folder/list/v1/"
                | "/reading/distribution/bookshelf_folder/detail/v1/" => "云收藏夹",
                "/reading/user/subscribe/list/v0/" => "云预约",
                _ => "账号",
            };
            return Err(format!("{}接口返回空响应，请稍后重试或重新登录", stage));
        }
        let root: Value =
            serde_json::from_str(text.trim()).map_err(|_| "账号接口返回格式异常".to_string())?;
        let code = root.get("code").and_then(Value::as_i64).unwrap_or(-1);
        if code != 0 {
            return Err(format!(
                "账号接口不可用（错误码 {}），请稍后重试或重新登录",
                code
            ));
        }
        Ok(root)
    }

    pub async fn profile(&self, creds: &AccountCredentials) -> Result<CloudProfile, String> {
        let root = self
            .request_json(creds, "/reading/user/info/v1/", &[], None)
            .await?;
        let data = root
            .get("data")
            .and_then(Value::as_object)
            .ok_or("账号资料为空")?;
        let user_id = obj_str(data, "biz_user_id");
        if user_id.is_empty() {
            return Err(
                "该账号还没有红果阅读业务数据，请先在手机端 App 登录一次后再扫码".to_string(),
            );
        }
        let nickname = {
            let raw = obj_str(data, "user_name");
            if raw.is_empty() {
                "红果用户".to_string()
            } else {
                sanitize_text(&raw, 40)
            }
        };
        Ok(CloudProfile { user_id, nickname })
    }

    pub async fn favorites(
        &self,
        creds: &AccountCredentials,
    ) -> Result<CloudFavoriteFetch, String> {
        let shelf = self.read_favorite_shelf(creds).await?;
        let (folders, folder_items, warning) = match self.read_favorite_folders(creds).await {
            Ok((folders, items, warning)) => (folders, items, warning),
            Err(err) if is_unsupported_folder_endpoint(&err) => (Vec::new(), Vec::new(), None),
            Err(err) => (
                Vec::new(),
                Vec::new(),
                Some(format!("读取云端收藏夹失败，已仅同步书架收藏: {err}")),
            ),
        };
        let items = merge_favorite_entries(shelf, folder_items);
        Ok(CloudFavoriteFetch {
            items,
            folders,
            warning,
        })
    }

    async fn read_favorite_shelf(
        &self,
        creds: &AccountCredentials,
    ) -> Result<Vec<CloudFavorite>, String> {
        let list_result = match self
            .request_json(creds, FAVORITE_SHELF_LIST_PATH, &[], None)
            .await
        {
            Ok(root) => parse_favorites(&root),
            Err(err) => Err(err),
        };
        match list_result {
            Ok(rows) if !rows.is_empty() => Ok(rows),
            Ok(_) => match self
                .request_json(creds, FAVORITE_SHELF_INFO_PATH, &[], None)
                .await
                .and_then(|root| parse_favorites(&root))
            {
                Ok(rows) => Ok(rows),
                Err(_) => Ok(Vec::new()),
            },
            Err(list_err) => match self
                .request_json(creds, FAVORITE_SHELF_INFO_PATH, &[], None)
                .await
                .and_then(|root| parse_favorites(&root))
            {
                Ok(rows) => Ok(rows),
                Err(_) => Err(list_err),
            },
        }
    }

    async fn read_favorite_folders(
        &self,
        creds: &AccountCredentials,
    ) -> Result<(Vec<CloudFavoriteFolder>, Vec<CloudFavorite>, Option<String>), String> {
        let mut folders = Vec::new();
        let mut seen_folders = HashSet::new();
        let mut offset = 0_i64;
        for _ in 0..MAX_FAVORITE_FOLDER_PAGES {
            let payload = json!({
                "offset": offset,
                "count": FAVORITE_FOLDER_PAGE_SIZE,
                "preview_items_limit": 4,
                "has_detail": true,
            })
            .to_string();
            let root = self
                .request_json(
                    creds,
                    FAVORITE_FOLDER_LIST_PATH,
                    &[],
                    Some(payload.as_bytes()),
                )
                .await?;
            for folder in parse_favorite_folders(&root)? {
                if seen_folders.insert(folder.id.clone()) {
                    folders.push(folder);
                }
            }
            match next_page_offset(&root, offset) {
                Some(next) => offset = next,
                None => break,
            }
        }

        let mut items = Vec::new();
        let mut warning: Option<String> = None;
        for folder in &folders {
            let Ok(folder_id) = folder.id.parse::<u64>() else {
                warning.get_or_insert_with(|| {
                    format!("收藏夹「{}」编号无效，已跳过其中的收藏", folder.name)
                });
                continue;
            };
            let mut item_offset = 0_i64;
            for _ in 0..MAX_FAVORITE_FOLDER_PAGES {
                let payload = json!({
                    "folder_id": folder_id,
                    "offset": item_offset,
                    "limit": FAVORITE_FOLDER_PAGE_SIZE,
                    "has_detail": true,
                })
                .to_string();
                let root = match self
                    .request_json(
                        creds,
                        FAVORITE_FOLDER_DETAIL_PATH,
                        &[],
                        Some(payload.as_bytes()),
                    )
                    .await
                {
                    Ok(root) => root,
                    Err(err) => {
                        warning.get_or_insert_with(|| {
                            format!("读取收藏夹「{}」内容失败: {err}", folder.name)
                        });
                        break;
                    }
                };
                match parse_favorite_folder_items(&root, folder) {
                    Ok(mut rows) => items.append(&mut rows),
                    Err(err) => {
                        warning.get_or_insert_with(|| {
                            format!("读取收藏夹「{}」内容失败: {err}", folder.name)
                        });
                        break;
                    }
                }
                match next_page_offset(&root, item_offset) {
                    Some(next) => item_offset = next,
                    None => break,
                }
            }
        }
        Ok((folders, items, warning))
    }

    pub async fn set_favorite(
        &self,
        creds: &AccountCredentials,
        raw_series_id: &str,
        add: bool,
    ) -> Result<(), String> {
        if !is_numeric_id(raw_series_id) {
            return Err("剧集 ID 无效".to_string());
        }
        let mut entry = json!({
            "book_id": raw_series_id,
            "book_type": 2,
            "modify_time": now_ms(),
            "video_shelf_operate_type": if add { 0 } else { 1 },
        });
        if !add {
            entry["group_name"] = Value::String(String::new());
        }
        let mut body = json!({
            "is_cancelled": false,
            "update_bookshelf_video_list": [entry],
        });
        if add {
            body["shark_extra"] = json!({
                "enter_from": "MainFragmentActivity",
                "previous_page": "",
                "page_list": "MainFragmentActivity",
                "is_active_behavior": "true",
                "inactive_type": "0",
            });
        }
        let payload = body.to_string();
        self.request_json(
            creds,
            "/reading/bookapi/bookshelf/video/update/v1/",
            &[],
            Some(payload.as_bytes()),
        )
        .await?;
        Ok(())
    }

    pub async fn history(
        &self,
        creds: &AccountCredentials,
    ) -> Result<Vec<CloudHistoryEntry>, String> {
        let root = self
            .request_json(
                creds,
                "/reading/bookapi/read_progress/list/v1/",
                &[("book_types", "2"), ("limit", "50")],
                None,
            )
            .await?;
        let rows = root
            .get("video_data")
            .or_else(|| root.get("data").and_then(|d| d.get("video_data")))
            .and_then(Value::as_array)
            .ok_or("云历史数据格式已变化")?;
        let mut entries = parse_history_rows(rows);
        if entries.is_empty() {
            return Ok(entries);
        }
        let book_ids = entries
            .iter()
            .map(|e| e.series.series_id.as_str())
            .filter(|id| is_numeric_id(id))
            .collect::<Vec<_>>()
            .join(",");
        if !book_ids.is_empty() {
            if let Ok(detail_root) = self
                .request_json(
                    creds,
                    "/reading/bookapi/multi-detail/v1/",
                    &[("book_id", &book_ids), ("book_type", "2")],
                    None,
                )
                .await
            {
                if let Some(arr) = detail_root.get("data").and_then(Value::as_array) {
                    let meta_map = parse_multi_detail_map(arr);
                    for entry in &mut entries {
                        if let Some(meta) = meta_map.get(&entry.series.series_id) {
                            let count = meta.episode_cnt.max(entry.series.episode_cnt);
                            let mut merged = meta.clone();
                            merged.episode_cnt = count;
                            let title = merged.title.clone();
                            entry.series = merged;
                            entry.episode_title =
                                format!("{} 第 {} 集", title, entry.episode_number);
                        }
                    }
                }
            }
        }
        Ok(entries)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn upload_progress(
        &self,
        creds: &AccountCredentials,
        raw_series_id: &str,
        episode_id: &str,
        episode_number: usize,
        position_ms: u64,
        duration_ms: u64,
        episode_count: usize,
        updated_at_ms: u64,
    ) -> Result<(), String> {
        if !is_numeric_id(raw_series_id) || !is_numeric_id(episode_id) {
            return Err("剧集或分集 ID 无效".to_string());
        }
        let progress_rate = if duration_ms > 0 {
            let ratio = (position_ms as f64 / duration_ms as f64).clamp(0.0, 1.0);
            format!("{ratio:.4}")
        } else {
            "0".to_string()
        };
        let body = json!({
            "books": [{
                "book_id": raw_series_id,
                "item_id": episode_id,
                "vid_index": episode_number.max(1),
                "current_play_time": position_ms,
                "current_total_time": duration_ms,
                "episode_count": episode_count,
                "read_timestamp_ms": updated_at_ms,
                "book_type": 2,
                "progress_rate": progress_rate,
                "player_cumulative_total_duration": position_ms,
            }],
            "write_mode": 1,
        });
        let payload = body.to_string();
        self.request_json(
            creds,
            "/reading/bookapi/read_progress/upload/v1/",
            &[],
            Some(payload.as_bytes()),
        )
        .await?;
        Ok(())
    }

    pub async fn reservations(
        &self,
        creds: &AccountCredentials,
        online: bool,
    ) -> Result<Vec<CloudReservation>, String> {
        let online_flag = if online { "true" } else { "false" };
        let root = self
            .request_json(
                creds,
                "/reading/user/subscribe/list/v0/",
                &[
                    ("offset", "0"),
                    ("limit", "20"),
                    ("is_online", online_flag),
                    ("tab_type", "13"),
                    ("subscribe_order_type", "0"),
                    ("swipe_type", "0"),
                    ("need_calendar_schema", "false"),
                    ("subscribe_offset", "0"),
                ],
                None,
            )
            .await?;
        let mut rows = parse_reservations(&root, online)?;
        if !online {
            return Ok(rows);
        }
        let missing: Vec<String> = rows
            .iter()
            .filter(|r| r.series.episode_cnt == 0)
            .map(|r| r.series.series_id.clone())
            .filter(|id| is_numeric_id(id))
            .collect();
        if missing.is_empty() {
            return Ok(rows);
        }
        if let Ok(detail_root) = self
            .request_json(
                creds,
                "/reading/bookapi/multi-detail/v1/",
                &[("book_id", &missing.join(",")), ("book_type", "2")],
                None,
            )
            .await
        {
            if let Some(arr) = detail_root.get("data").and_then(Value::as_array) {
                let meta_map = parse_multi_detail_map(arr);
                for row in &mut rows {
                    if let Some(meta) = meta_map.get(&row.series.series_id) {
                        if meta.episode_cnt > 0 {
                            row.series.episode_cnt = meta.episode_cnt;
                        }
                        if row.series.cover.is_empty() {
                            row.series.cover = meta.cover.clone();
                        }
                        if row.series.abstract_.is_empty() {
                            row.series.abstract_ = meta.abstract_.clone();
                        }
                    }
                }
            }
        }
        Ok(rows)
    }
}

fn is_numeric_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 30 && value.bytes().all(|b| b.is_ascii_digit())
}

fn sanitize_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect()
}

fn val_str(val: &Value, key: &str) -> String {
    match val.get(key) {
        Some(Value::String(s)) => s.trim().to_owned(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn obj_str(map: &serde_json::Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        Some(Value::String(s)) => s.trim().to_owned(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn val_u64(val: &Value, key: &str) -> u64 {
    match val.get(key) {
        Some(Value::Number(n)) => n
            .as_u64()
            .or_else(|| n.as_i64().map(|v| v.max(0) as u64))
            .unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse::<u64>().unwrap_or(0),
        _ => 0,
    }
}

fn normalize_timestamp_ms(raw: u64) -> u64 {
    if raw > 0 && raw <= 9_999_999_999 {
        raw.saturating_mul(1000)
    } else {
        raw
    }
}

fn extract_episode_count(val: &Value) -> usize {
    for key in ["episode_cnt", "episode_count", "drama_chapter_number"] {
        let count = val_u64(val, key) as usize;
        if count > 0 {
            return count;
        }
    }
    0
}

pub fn normalize_cover_url(raw: &str) -> Option<String> {
    let mut cleaned = clean_url(raw);
    if let Some(rest) = cleaned.strip_prefix("http://") {
        cleaned = format!("https://{rest}");
    }
    if cleaned.is_empty()
        || cleaned.len() > 2048
        || !cleaned.starts_with("https://")
        || cleaned.contains('#')
        || cleaned.contains('\\')
        || cleaned.bytes().any(|b| b <= 0x20 || b == 0x7f)
    {
        return None;
    }
    let after_scheme = &cleaned["https://".len()..];
    let (host, path_and_query) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => return Some(cleaned),
    };
    let host_lower = host.to_ascii_lowercase();
    let is_bytedance_pic = host_lower.ends_with(".fqnovelpic.com")
        || host_lower == "fqnovelpic.com"
        || host_lower.ends_with(".byteimg.com")
        || host_lower == "byteimg.com";
    let path_only = path_and_query.split('?').next().unwrap_or(path_and_query);
    if is_bytedance_pic
        && (host_lower.contains("sign") || path_only.to_ascii_lowercase().ends_with(".heic"))
    {
        if let Some(idx) = path_only.find("/novel-pic/") {
            let after = &path_only[idx + "/novel-pic/".len()..];
            let key = after.split(['~', '/', '.']).next().unwrap_or("").trim();
            if key.len() >= 8
                && key.len() <= 128
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Some(format!(
                    "https://p3-novel.byteimg.com/novel-pic/{key}~tplv-shrink:640:0.image"
                ));
            }
        }
    }
    Some(cleaned)
}

fn category_names(schema_json: &str) -> Vec<String> {
    let mut names = Vec::new();
    let Ok(value) = serde_json::from_str::<Value>(schema_json) else {
        return names;
    };
    let Some(items) = value.as_array() else {
        return names;
    };
    for item in items {
        let name = sanitize_text(&val_str(item, "name"), 20);
        if !name.is_empty() && !names.contains(&name) {
            names.push(name);
        }
        if names.len() >= 3 {
            break;
        }
    }
    names
}

fn make_series(
    raw_id: &str,
    title: String,
    cover: Option<String>,
    description: String,
    episode_cnt: usize,
    category: Vec<String>,
) -> SeriesItem {
    SeriesItem {
        series_id: raw_id.to_string(),
        title,
        episode_cnt: episode_cnt as i64,
        cover: cover.unwrap_or_default(),
        abstract_: description,
        category,
        tags: Vec::new(),
        play_cnt: 0,
        score: String::new(),
        copyright: String::new(),
        vid: String::new(),
        duration: 0,
        today: false,
    }
}

fn parse_multi_detail_map(rows: &[Value]) -> HashMap<String, SeriesItem> {
    let mut map = HashMap::new();
    for row in rows {
        let raw_id = val_str(row, "book_id");
        let title = sanitize_text(&val_str(row, "book_name"), 100);
        if !is_numeric_id(&raw_id) || title.is_empty() {
            continue;
        }
        let episode_count = extract_episode_count(row);
        let description = sanitize_text(&val_str(row, "abstract"), 280);
        let cover_url = normalize_cover_url(&val_str(row, "thumb_url"));
        map.insert(
            raw_id.clone(),
            make_series(
                &raw_id,
                title,
                cover_url,
                description,
                episode_count,
                Vec::new(),
            ),
        );
    }
    map
}

pub fn parse_favorites(root: &Value) -> Result<Vec<CloudFavorite>, String> {
    let data = match root.get("data") {
        Some(Value::Object(map)) => map,
        Some(Value::Null) => return Ok(Vec::new()),
        _ => return Err("云收藏数据格式已变化".to_string()),
    };
    let Some(shelf_val) = data.get("video_shelf_info") else {
        return Err("云收藏列表格式已变化".to_string());
    };
    if shelf_val.is_null() {
        return Ok(Vec::new());
    }
    let rows = shelf_val
        .as_array()
        .ok_or("云收藏列表格式已变化".to_string())?;

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for row in rows {
        let video = row
            .get("video_data")
            .filter(|v| v.is_object())
            .unwrap_or(row);
        let raw_id = [
            val_str(video, "series_id"),
            val_str(row, "series_id"),
            val_str(row, "book_id"),
        ]
        .into_iter()
        .find(|s| is_numeric_id(s));
        let Some(raw_id) = raw_id else { continue };
        let title = [
            val_str(row, "series_title"),
            val_str(video, "title"),
            val_str(row, "book_name"),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .map(|s| sanitize_text(&s, 100))
        .unwrap_or_default();
        if title.is_empty() || !seen.insert(raw_id.clone()) {
            continue;
        }

        let cover_raw = [
            val_str(row, "series_cover_url"),
            val_str(row, "series_cover"),
            val_str(video, "series_cover_url"),
            val_str(video, "series_cover"),
            val_str(video, "cover"),
            val_str(video, "cover_url"),
            val_str(video, "thumb_url"),
            val_str(row, "thumb_url"),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or_default();
        let cover_url = normalize_cover_url(&cover_raw);

        let episode_count = extract_episode_count(video).max(extract_episode_count(row));
        let description = [
            val_str(row, "series_intro"),
            val_str(video, "video_desc"),
            val_str(row, "abstract"),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .map(|s| sanitize_text(&s, 280))
        .unwrap_or_default();
        let genre = sanitize_text(&val_str(video, "category"), 40);
        let category = category_names(&val_str(row, "category_schema"));

        let added_at_ms = normalize_timestamp_ms(val_u64(row, "collect_time"));
        out.push(CloudFavorite {
            series: make_series(
                &raw_id,
                title,
                cover_url,
                description,
                episode_count,
                if category.is_empty() && !genre.is_empty() {
                    vec![genre]
                } else {
                    category
                },
            ),
            added_at_ms,
            folder_id: String::new(),
            folder_name: String::new(),
        });
    }

    if !rows.is_empty() && out.is_empty() {
        return Err("云收藏条目格式已变化".to_string());
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.added_at_ms));
    Ok(out)
}

fn is_unsupported_folder_endpoint(err: &str) -> bool {
    err.contains("HTTP 404") || err.contains("HTTP 405")
}

fn nullable_cloud_data<'a>(
    root: &'a Value,
    label: &str,
) -> Result<Option<&'a serde_json::Map<String, Value>>, String> {
    match root.get("data") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(map)) => Ok(Some(map)),
        _ => Err(format!("{label}数据格式已变化")),
    }
}

fn next_page_offset(root: &Value, current: i64) -> Option<i64> {
    let data = root.get("data").and_then(Value::as_object)?;
    let has_more = match data.get("has_more") {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_i64().is_some_and(|value| value != 0),
        _ => false,
    };
    if !has_more {
        return None;
    }
    let next = match data.get("next_offset") {
        Some(Value::Number(number)) => number.as_i64(),
        Some(Value::String(text)) => text.trim().parse::<i64>().ok(),
        _ => None,
    }?;
    (next > current).then_some(next)
}

fn parse_favorite_folders(root: &Value) -> Result<Vec<CloudFavoriteFolder>, String> {
    let Some(data) = nullable_cloud_data(root, "云收藏夹列表")? else {
        return Ok(Vec::new());
    };
    let Some(folders_val) = data.get("folders") else {
        return Ok(Vec::new());
    };
    if folders_val.is_null() {
        return Ok(Vec::new());
    }
    let rows = folders_val
        .as_array()
        .ok_or("云收藏夹列表格式已变化".to_string())?;
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for row in rows {
        let id = val_str(row, "folder_id");
        let name = sanitize_text(&val_str(row, "folder_name"), 100);
        if is_numeric_id(&id) && !name.is_empty() && seen.insert(id.clone()) {
            out.push(CloudFavoriteFolder { id, name });
        }
    }
    if !rows.is_empty() && out.is_empty() {
        return Err("云收藏夹条目格式已变化".to_string());
    }
    Ok(out)
}

fn parse_favorite_folder_items(
    root: &Value,
    folder: &CloudFavoriteFolder,
) -> Result<Vec<CloudFavorite>, String> {
    let Some(data) = nullable_cloud_data(root, "云收藏夹详情")? else {
        return Ok(Vec::new());
    };
    let Some(items_val) = data.get("items") else {
        return Ok(Vec::new());
    };
    if items_val.is_null() {
        return Ok(Vec::new());
    }
    let rows = items_val
        .as_array()
        .ok_or("云收藏夹详情格式已变化".to_string())?;
    Ok(rows
        .iter()
        .filter_map(|row| parse_favorite_folder_item(row, folder))
        .collect())
}

fn parse_favorite_folder_item(row: &Value, folder: &CloudFavoriteFolder) -> Option<CloudFavorite> {
    let video = row.get("video_detail").filter(|value| value.is_object());
    let video_data = video
        .and_then(|value| value.get("video_data"))
        .filter(|value| value.is_object());
    let levels = [video_data, video, Some(row)];
    let pick = |keys: &[&str]| -> String {
        for source in levels.into_iter().flatten() {
            for key in keys {
                let value = val_str(source, key);
                if !value.is_empty() {
                    return value;
                }
            }
        }
        String::new()
    };

    let raw_id = pick(&["series_id_str", "series_id", "book_id_str", "book_id"]);
    if !is_numeric_id(&raw_id) {
        return None;
    }
    let title = {
        let raw = pick(&["series_title", "book_name", "title"]);
        if raw.is_empty() {
            format!("短剧 {raw_id}")
        } else {
            sanitize_text(&raw, 100)
        }
    };
    let cover_raw = pick(&[
        "series_cover_url",
        "thumb_url",
        "cover_url",
        "cover",
        "series_cover",
    ]);
    let cover_url = normalize_cover_url(&cover_raw);
    let episode_count = levels
        .into_iter()
        .flatten()
        .map(extract_episode_count)
        .max()
        .unwrap_or(0);
    let description = {
        let raw = pick(&["series_intro", "video_desc", "abstract", "item_desc"]);
        sanitize_text(&raw, 280)
    };
    let category_schema = pick(&["category_schema"]);
    let category = category_names(&category_schema);
    let genre = sanitize_text(&pick(&["category"]), 40);
    let added_raw = levels
        .into_iter()
        .flatten()
        .map(|source| {
            val_u64(source, "collect_time")
                .max(val_u64(source, "modify_time"))
                .max(val_u64(source, "last_update_time"))
        })
        .max()
        .unwrap_or(0);
    let added_at_ms = normalize_timestamp_ms(added_raw);

    Some(CloudFavorite {
        series: make_series(
            &raw_id,
            title,
            cover_url,
            description,
            episode_count,
            if category.is_empty() && !genre.is_empty() {
                vec![genre]
            } else {
                category
            },
        ),
        added_at_ms,
        folder_id: folder.id.clone(),
        folder_name: folder.name.clone(),
    })
}

fn merge_favorite_entries(
    shelf_rows: Vec<CloudFavorite>,
    folder_rows: Vec<CloudFavorite>,
) -> Vec<CloudFavorite> {
    let mut merged = shelf_rows;
    let mut by_id: HashMap<String, usize> = merged
        .iter()
        .enumerate()
        .map(|(index, row)| (row.series.series_id.clone(), index))
        .collect();

    for row in folder_rows {
        let series_id = row.series.series_id.trim().to_string();
        if series_id.is_empty() {
            continue;
        }
        if let Some(&index) = by_id.get(&series_id) {
            let existing = &mut merged[index];
            if (existing.folder_id.is_empty() && !row.folder_id.is_empty())
                || (existing.folder_name.is_empty() && !row.folder_name.is_empty())
            {
                existing.folder_id = row.folder_id;
                existing.folder_name = row.folder_name;
            }
            if existing.series.cover.is_empty() && !row.series.cover.is_empty() {
                existing.series.cover = row.series.cover;
            }
            if existing.series.episode_cnt == 0 && row.series.episode_cnt > 0 {
                existing.series.episode_cnt = row.series.episode_cnt;
            }
            if existing.series.abstract_.is_empty() && !row.series.abstract_.is_empty() {
                existing.series.abstract_ = row.series.abstract_;
            }
            if existing.series.title.trim().is_empty() && !row.series.title.trim().is_empty() {
                existing.series.title = row.series.title;
            }
            if existing.series.category.is_empty() && !row.series.category.is_empty() {
                existing.series.category = row.series.category;
            }
            existing.added_at_ms = existing.added_at_ms.max(row.added_at_ms);
        } else {
            by_id.insert(series_id, merged.len());
            merged.push(row);
        }
    }

    merged.sort_by(|a, b| {
        b.added_at_ms
            .cmp(&a.added_at_ms)
            .then_with(|| a.series.series_id.cmp(&b.series.series_id))
    });
    merged
}

pub fn parse_history_rows(rows: &[Value]) -> Vec<CloudHistoryEntry> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for row in rows {
        let raw_id = {
            let s = val_str(row, "series_id");
            if !s.is_empty() {
                s
            } else {
                val_str(row, "book_id")
            }
        };
        let episode_id = val_str(row, "vid");
        if !is_numeric_id(&raw_id) || !is_numeric_id(&episode_id) || !seen.insert(raw_id.clone()) {
            continue;
        }
        let episode_number = (val_u64(row, "vid_index") as usize).max(1);
        let pos_ms = val_u64(row, "current_play_time");
        let dur_ms = val_u64(row, "current_total_time");
        let updated_at_ms = normalize_timestamp_ms(val_u64(row, "last_watch_time"));
        let episode_count = val_u64(row, "episode_count") as usize;
        let fallback_title = format!("短剧 {}", raw_id);
        out.push(CloudHistoryEntry {
            series: make_series(
                &raw_id,
                fallback_title.clone(),
                None,
                String::new(),
                episode_count,
                Vec::new(),
            ),
            episode_id,
            episode_number,
            episode_title: format!("{} 第 {} 集", fallback_title, episode_number),
            position_sec: pos_ms as f64 / 1000.0,
            duration_sec: (dur_ms > 0).then_some(dur_ms as f64 / 1000.0),
            updated_at_ms,
        });
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.updated_at_ms));
    out
}

pub fn parse_reservations(root: &Value, online: bool) -> Result<Vec<CloudReservation>, String> {
    let data = root
        .get("data")
        .and_then(Value::as_object)
        .ok_or("预约数据格式已变化，请稍后重试".to_string())?;
    let Some(items_val) = data.get("subscribe_items") else {
        return Err("预约列表格式已变化，请稍后重试".to_string());
    };
    if items_val.is_null() {
        return Ok(Vec::new());
    }
    let rows = items_val
        .as_array()
        .ok_or("预约列表格式已变化，请稍后重试".to_string())?;

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for row in rows {
        if let Some(flag) = row.get("is_online").and_then(Value::as_bool) {
            if flag != online {
                continue;
            }
        }
        let nested = row
            .get("subscribe_data")
            .filter(|v| v.is_object())
            .or_else(|| row.get("video_data").filter(|v| v.is_object()));
        let video = nested.unwrap_or(row);
        let raw_series_id = [
            val_str(video, "series_id"),
            val_str(row, "series_id"),
            val_str(row, "book_id"),
        ]
        .into_iter()
        .find(|s| is_numeric_id(s));

        let scoped_id = if let Some(sid) = raw_series_id {
            if online {
                sid
            } else {
                format!("reservation:{sid}")
            }
        } else if !online && nested.is_none() {
            let item_id = val_str(row, "item_id");
            if is_numeric_id(&item_id) {
                format!("reservation:{item_id}")
            } else {
                continue;
            }
        } else {
            continue;
        };

        if !seen.insert(scoped_id.clone()) {
            continue;
        }

        let title = [
            val_str(row, "series_title"),
            val_str(video, "title"),
            val_str(video, "book_name"),
            val_str(row, "name"),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .map(|s| sanitize_text(&s, 100))
        .unwrap_or_default();
        if title.is_empty() {
            continue;
        }

        let cover_raw = [
            val_str(row, "series_cover_url"),
            val_str(row, "series_cover"),
            val_str(video, "series_cover_url"),
            val_str(video, "series_cover"),
            val_str(video, "cover"),
            val_str(video, "cover_url"),
            val_str(video, "thumb_url"),
            val_str(row, "thumb_url"),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or_default();
        let cover_url = normalize_cover_url(&cover_raw);

        let episode_count = if online {
            extract_episode_count(video).max(extract_episode_count(row))
        } else {
            0
        };
        let description = [
            val_str(video, "video_desc"),
            val_str(row, "abstract"),
            val_str(row, "item_desc"),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .map(|s| sanitize_text(&s, 280))
        .unwrap_or_default();
        let genre = sanitize_text(&val_str(video, "category"), 40);
        let publish_at_ms = normalize_timestamp_ms(val_u64(row, "schedule_publish_time"));
        let publish_text = sanitize_text(&val_str(row, "expected_rec_text"), 60);

        out.push(CloudReservation {
            series: make_series(
                &scoped_id,
                title,
                cover_url,
                description,
                episode_count,
                if genre.is_empty() {
                    Vec::new()
                } else {
                    vec![genre]
                },
            ),
            online,
            publish_at_ms,
            publish_text,
        });
    }

    if !rows.is_empty() && out.is_empty() {
        return Err("预约条目格式已变化，请稍后重试".to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cloud_favorites_and_converts_heic_covers() {
        let raw = json!({
            "code": 0,
            "data": {
                "video_shelf_info": [
                    {
                        "series_id": "752291100123",
                        "series_title": "逆袭之都市至尊",
                        "series_cover_url": "https://p3-reading-sign.fqnovelpic.com/novel-pic/a316a85007de06165e04feb098bfad41~tplv-noop.heic?lk3s=45961287&x-expires=1800687117&x-signature=FN3ivFqzYoXkXMOAHgp2vbjfZio%3D",
                        "series_intro": "一场逆袭的故事",
                        "collect_time": 1730000000,
                        "category_schema": "[{\"name\":\"都市\"},{\"name\":\"逆袭\"}]",
                        "video_data": {
                            "episode_cnt": 80
                        }
                    }
                ]
            }
        });
        let favs = parse_favorites(&raw).unwrap();
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].series.series_id, "752291100123");
        assert_eq!(favs[0].series.title, "逆袭之都市至尊");
        assert_eq!(favs[0].series.episode_cnt, 80);
        assert_eq!(favs[0].series.category, vec!["都市", "逆袭"]);
        assert_eq!(favs[0].added_at_ms, 1_730_000_000_000);
        assert!(favs[0].folder_id.is_empty());
        assert!(favs[0].folder_name.is_empty());
        assert_eq!(
            favs[0].series.cover,
            "https://p3-novel.byteimg.com/novel-pic/a316a85007de06165e04feb098bfad41~tplv-shrink:640:0.image"
        );
    }

    #[test]
    fn parses_null_favorite_data_as_empty() {
        let root = json!({"code": 0, "data": null});
        assert!(parse_favorites(&root).unwrap().is_empty());
    }

    #[test]
    fn parses_favorite_folders_with_large_ids_and_pagination() {
        let root = json!({
            "code": 0,
            "data": {
                "folders": [
                    {
                        "folder_id": "7522911001234567890",
                        "folder_name": " 古装 ",
                        "item_count": 3
                    },
                    {
                        "folder_id": 7522911001234567891_u64,
                        "folder_name": "悬疑"
                    }
                ],
                "has_more": true,
                "next_offset": 2
            }
        });
        let folders = parse_favorite_folders(&root).unwrap();
        assert_eq!(folders.len(), 2);
        assert_eq!(folders[0].id, "7522911001234567890");
        assert_eq!(folders[0].name, "古装");
        assert_eq!(folders[1].id, "7522911001234567891");
        assert_eq!(folders[1].name, "悬疑");
        assert_eq!(next_page_offset(&root, 0), Some(2));
        assert_eq!(next_page_offset(&root, 2), None);
        let no_more = json!({"data": {"has_more": false, "next_offset": 99}});
        assert_eq!(next_page_offset(&no_more, 0), None);
        assert!(parse_favorite_folders(&json!({"data": null}))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn merges_folder_items_into_favorites_and_prefers_first_folder() {
        let shelf_root = json!({
            "code": 0,
            "data": {
                "video_shelf_info": [
                    {
                        "series_id": "7522911001234567890",
                        "series_title": "书架旧标题",
                        "collect_time": 1729990000,
                        "video_data": {"episode_cnt": 80}
                    }
                ]
            }
        });
        let shelf = parse_favorites(&shelf_root).unwrap();
        let costume = CloudFavoriteFolder {
            id: "7522911001234567890".into(),
            name: "古装".into(),
        };
        let detail_root = json!({
            "code": 0,
            "data": {
                "items": [
                    {
                        "video_detail": {
                            "video_data": {
                                "series_id": 7522911001234567890_u64,
                                "title": "收藏夹里的标题",
                                "cover": "https://example.com/folder-cover.jpg",
                                "episode_cnt": 60
                            }
                        },
                        "collect_time": 1730000000
                    },
                    {
                        "video_detail": {
                            "video_data": {
                                "series_id": "7522911001239999999",
                                "series_title": "收藏夹独有剧",
                                "series_cover_url": "https://example.com/new-cover.jpg",
                                "episode_cnt": 88
                            }
                        },
                        "collect_time": 1730000100
                    }
                ]
            }
        });
        let mut folder_items = parse_favorite_folder_items(&detail_root, &costume).unwrap();
        assert_eq!(folder_items.len(), 2);
        assert_eq!(folder_items[0].folder_id, costume.id);
        assert_eq!(folder_items[0].folder_name, "古装");

        let suspense = CloudFavoriteFolder {
            id: "7522911001234567892".into(),
            name: "悬疑".into(),
        };
        let duplicate_root = json!({
            "data": {
                "items": [{
                    "video_detail": {
                        "video_data": {
                            "series_id": "7522911001239999999",
                            "title": "重复条目"
                        }
                    }
                }]
            }
        });
        folder_items.extend(parse_favorite_folder_items(&duplicate_root, &suspense).unwrap());
        let merged = merge_favorite_entries(shelf, folder_items);
        assert_eq!(merged.len(), 2);

        let existing = merged
            .iter()
            .find(|row| row.series.series_id == "7522911001234567890")
            .expect("existing shelf favorite");
        assert_eq!(existing.series.title, "书架旧标题");
        assert_eq!(existing.series.episode_cnt, 80);
        assert_eq!(existing.folder_id, costume.id);
        assert_eq!(existing.folder_name, "古装");
        assert_eq!(existing.added_at_ms, 1_730_000_000_000);

        let folder_only = merged
            .iter()
            .find(|row| row.series.series_id == "7522911001239999999")
            .expect("folder-only favorite");
        assert_eq!(folder_only.series.title, "收藏夹独有剧");
        assert_eq!(folder_only.series.episode_cnt, 88);
        assert_eq!(folder_only.folder_id, costume.id);
        assert_eq!(folder_only.folder_name, "古装");
        assert_eq!(folder_only.added_at_ms, 1_730_000_100_000);

        assert!(
            parse_favorite_folder_items(&json!({"data": {"items": null}}), &costume)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn parses_cloud_history_and_reservations() {
        let hist_rows = vec![json!({
            "series_id": "752291100123",
            "vid": "752291100999",
            "vid_index": 5,
            "current_play_time": 45000,
            "current_total_time": 90000,
            "last_watch_time": 1730000500,
            "episode_count": 60
        })];
        let history = parse_history_rows(&hist_rows);
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].series.series_id, "752291100123");
        assert_eq!(history[0].episode_id, "752291100999");
        assert_eq!(history[0].episode_number, 5);
        assert!((history[0].position_sec - 45.0).abs() < 0.01);
        assert_eq!(history[0].duration_sec, Some(90.0));

        let res_upcoming = json!({
            "code": 0,
            "data": {
                "subscribe_items": [
                    {
                        "item_id": "99887766",
                        "name": "新的短剧来了",
                        "is_online": false,
                        "expected_rec_text": "预计今天 10:00 上线"
                    }
                ]
            }
        });
        let upcoming = parse_reservations(&res_upcoming, false).unwrap();
        assert_eq!(upcoming.len(), 1);
        assert_eq!(upcoming[0].series.series_id, "reservation:99887766");
        assert!(!upcoming[0].online);
        assert_eq!(upcoming[0].publish_text, "预计今天 10:00 上线");
    }
}
