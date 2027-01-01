use super::crypto::{aes128_cbc_decrypt_nopad, base64_decode, gzip_compress, sha512};
use super::device::{register, DeviceIdentity};
use super::models::{
    Celebrity, Episode, FilterGroup, FilterOption, PageResult, PlayInfo, QualityOption, RankBoard,
    RankItem, RankPage, SeriesDetail, SeriesItem, SeriesMeta,
};
use super::signer::{self, QueryParams};
use super::spade::{is_valid_key, spade_to_key, unwrap_v1};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::Method;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

const API_HOST: &str = "api5-normal-sinfonlinea.fqnovel.com";
const SEARCH_PATH: &str = "/reading/bookapi/search/tab/v";
const DETAIL_PATH: &str = "/novel/player/video_detail/v1/";
const DETAIL_HOSTS: [&str; 4] = [
    "reading.snssdk.com",
    "api5-normal-sinfonlineb.fqnovel.com",
    "api5-normal-sinfonlinea.fqnovel.com",
    "api5-normal.fqnovel.com",
];
const LANDPAGE_PATH: &str = "/reading/distribution/category/landpage/v";
const SINGLE_MODEL_API: &str = "https://reading.snssdk.com/novel/player/video_model/v1/";
const V5_PLAYER_API: &str =
    "https://api5-normal-sinfonlinea.fqnovel.com/novel/player/multi_video_model/player/v1";
const VIDEO_TAB_API: &str =
    "https://api5-normal-sinfonlineb.fqnovel.com/reading/bookapi/video_tab/multi_video_model/v1/";

const VIDEO_UA: &str = "com.phoenix.read/71332 (Linux; U; Android 16; zh_CN; 25053RT47C; Build/BP2A.250605.031.A3; Cronet/TTNetVersion:04657795 2026-01-23 QuicVersion:c67e9834 2025-09-08)";
const V5_PLAYER_UA: &str = "com.phoenix.read/73932 (Linux; U; Android 12; zh_CN_#Hans; PGT-AN10; Build/V417IR;tt-ok/3.12.13.20)";
const API_UA: &str = "hongguo-web/1.0";
const URL_CONSTANTS_HEX: &str = "4dd4c2e6b83162090e52b3c7a6733ba41cb2462b829ab58a196b39db57177524f49baf7f08e8d68d26a72e37c1a95a2f1f05a51892aef2949732b62a38aadd58";
const API_DOMAINS: [&str; 2] = ["fqnovel.com", "snssdk.com"];
const VOD_DOMAINS: [&str; 3] = ["qznovelvod.com", "fqnovelvod.com", "douyinvod.com"];
const RANK_SITE: &str = "https://hongguoduanju.com";
const RANK_CACHE_TTL: Duration = Duration::from_secs(300);
const RANK_MAX_PAGE: i64 = 10;
const RANK_MAX_CACHED_PAGES: usize = 32;

#[derive(Debug, Clone, Copy)]
struct RankBoardDef {
    id: &'static str,
    title: &'static str,
    group: &'static str,
    subtitle: &'static str,
}

const RANK_BOARDS: [RankBoardDef; 10] = [
    RankBoardDef {
        id: "hot-drama",
        title: "热播榜",
        group: "hot",
        subtitle: "全站观看与互动综合热度排行",
    },
    RankBoardDef {
        id: "hot-real-drama",
        title: "真人剧榜",
        group: "hot",
        subtitle: "真人实拍短剧热播排行",
    },
    RankBoardDef {
        id: "hot-comic-drama",
        title: "漫剧榜",
        group: "hot",
        subtitle: "热门动态漫剧精选排行",
    },
    RankBoardDef {
        id: "hot-ai-drama",
        title: "AI剧榜",
        group: "hot",
        subtitle: "AI 创意短剧热门排行",
    },
    RankBoardDef {
        id: "new-drama",
        title: "新剧榜",
        group: "featured",
        subtitle: "近期上线高人气新剧",
    },
    RankBoardDef {
        id: "hot-search-drama",
        title: "热搜榜",
        group: "featured",
        subtitle: "全站实时热搜飙升短剧",
    },
    RankBoardDef {
        id: "must-watch-drama",
        title: "必看榜",
        group: "featured",
        subtitle: "高口碑高完播必看佳作",
    },
    RankBoardDef {
        id: "followed-drama",
        title: "收藏榜",
        group: "featured",
        subtitle: "全站追剧收藏人气排行",
    },
    RankBoardDef {
        id: "prestige-drama",
        title: "臻果榜",
        group: "featured",
        subtitle: "高分精选品质短剧榜单",
    },
    RankBoardDef {
        id: "subscribe-drama",
        title: "预约榜",
        group: "featured",
        subtitle: "即将上线热门预约新剧",
    },
];

#[derive(Debug, Clone)]
struct CachedRankPage {
    page: RankPage,
    saved_at: Instant,
}

pub struct HongguoClient {
    http: reqwest::Client,
    identity_path: PathBuf,
    identity: Mutex<Option<DeviceIdentity>>,
    register_lock: Mutex<()>,
    rank_cache: std::sync::Mutex<HashMap<(String, i64), CachedRankPage>>,
}

impl HongguoClient {
    pub fn new(data_dir: &Path) -> Self {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            http,
            identity_path: data_dir.join("anonymous.json"),
            identity: Mutex::new(None),
            register_lock: Mutex::new(()),
            rank_cache: std::sync::Mutex::new(HashMap::new()),
        }
    }

    pub async fn identity(&self) -> Result<DeviceIdentity, String> {
        if let Some(identity) = self.identity.lock().await.clone() {
            return Ok(identity);
        }
        let _guard = self.register_lock.lock().await;
        if let Some(identity) = self.identity.lock().await.clone() {
            return Ok(identity);
        }
        if let Some(identity) = DeviceIdentity::load(&self.identity_path) {
            *self.identity.lock().await = Some(identity.clone());
            return Ok(identity);
        }
        let identity = register(&self.http).await?;
        let _ = identity.save(&self.identity_path);
        *self.identity.lock().await = Some(identity.clone());
        Ok(identity)
    }

    async fn rotate_identity(&self) {
        *self.identity.lock().await = None;
        let _ = std::fs::remove_file(&self.identity_path);
    }

    fn base_query(&self) -> QueryParams {
        QueryParams::from_pairs([
            ("aid", "8662"),
            ("app_name", "novelread"),
            ("version_code", "72232"),
            ("version_name", "7.2.2.32"),
            ("channel", "audit"),
            ("device_platform", "android"),
            ("device_type", "audit-windows"),
            ("os_version", "12"),
            ("update_version_code", "72232"),
        ])
    }

    fn api_headers() -> Vec<(String, String)> {
        vec![
            ("user-agent".to_string(), API_UA.to_string()),
            ("x-tt-store-region".to_string(), "cn-sh".to_string()),
            ("x-tt-store-region-src".to_string(), "uid".to_string()),
            ("passport-sdk-version".to_string(), "5051452".to_string()),
            ("sdk-version".to_string(), "2".to_string()),
            (
                "content-type".to_string(),
                "application/json; charset=utf-8".to_string(),
            ),
        ]
    }

    async fn send_signed_raw(
        &self,
        method: Method,
        base: &str,
        mut values: QueryParams,
        body: Option<Vec<u8>>,
        extra_headers: &[(String, String)],
        auto_identity: bool,
    ) -> Result<(u16, String), String> {
        if auto_identity
            && (!values.contains_key("device_id")
                || !values.contains_key("iid")
                || !values.contains_key("cdid"))
        {
            let identity = self.identity().await?;
            values.set("device_id", identity.device_id);
            values.set("iid", identity.iid);
            values.set("cdid", identity.cdid);
        }
        let now = now_ms();
        let signed = signer::sign(base, &values, body.as_deref(), now)?;
        let mut headers = HeaderMap::new();
        for (key, value) in extra_headers {
            if let (Ok(name), Ok(val)) = (
                HeaderName::from_bytes(key.as_bytes()),
                HeaderValue::from_str(value),
            ) {
                headers.insert(name, val);
            }
        }
        for (key, value) in signed.headers() {
            if let (Ok(name), Ok(val)) = (
                HeaderName::from_bytes(key.as_bytes()),
                HeaderValue::from_str(&value),
            ) {
                headers.insert(name, val);
            }
        }
        let mut request = self.http.request(method, &signed.url).headers(headers);
        if let Some(bytes) = body {
            request = request.body(bytes);
        }
        let response = request
            .send()
            .await
            .map_err(|e| format!("网络请求失败: {}", e))?;
        let status = response.status().as_u16();
        let text = response
            .text()
            .await
            .map_err(|e| format!("读取响应失败: {}", e))?;
        Ok((status, text))
    }

    #[allow(clippy::too_many_arguments)]
    async fn signed_json_request(
        &self,
        method: Method,
        base: &str,
        values: QueryParams,
        body: Option<Value>,
        headers: &[(String, String)],
        auto_identity: bool,
        rotate_on_empty: bool,
    ) -> Result<Value, String> {
        let bytes = match &body {
            Some(value) => Some(serde_json::to_vec(value).map_err(|e| e.to_string())?),
            None => None,
        };
        let (status, text) = self
            .send_signed_raw(
                method.clone(),
                base,
                values.clone(),
                bytes.clone(),
                headers,
                auto_identity,
            )
            .await?;
        if status != 200 {
            return Err(format!("上游接口返回 HTTP {}", status));
        }
        if text.trim().is_empty() {
            if rotate_on_empty {
                self.rotate_identity().await;
                let (retry_status, retry_text) = self
                    .send_signed_raw(method, base, values, bytes, headers, auto_identity)
                    .await?;
                if retry_status != 200 {
                    return Err(format!("上游接口返回 HTTP {}", retry_status));
                }
                if retry_text.trim().is_empty() {
                    return Err("上游返回空响应".to_string());
                }
                return serde_json::from_str(&retry_text)
                    .map_err(|_| "上游未返回 JSON".to_string());
            }
            return Err("上游返回空响应".to_string());
        }
        serde_json::from_str(&text).map_err(|_| "上游未返回 JSON".to_string())
    }

    fn base_with(&self, extra: QueryParams) -> QueryParams {
        let mut values = self.base_query();
        values.merge(&extra);
        values
    }

    pub async fn search(
        &self,
        query: &str,
        limit: i64,
        skip: i64,
    ) -> Result<PageResult<SeriesItem>, String> {
        let limit = limit.clamp(1, 40);
        let skip = skip.max(0) as usize;
        let want = skip + limit as usize;
        let headers = Self::api_headers();
        let mut results: Vec<SeriesItem> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut offset: i64 = 0;
        let mut passback = String::new();
        let mut search_id = String::new();
        let mut has_more = false;
        for page in 0..60 {
            if results.len() >= want {
                break;
            }
            if page > 0 && !has_more {
                break;
            }
            let offset_text = offset.to_string();
            let mut extra = QueryParams::from_pairs([
                ("query", query),
                ("tab_name", "feed"),
                ("search_source", "1"),
                ("offset", offset_text.as_str()),
                ("use_correct", "true"),
            ]);
            if !passback.is_empty() {
                extra.set("passback", passback.clone());
            }
            if !search_id.is_empty() {
                extra.set("search_id", search_id.clone());
            }
            let values = self.base_with(extra);
            let base = format!("https://{}{}", API_HOST, SEARCH_PATH);
            let response = match self
                .signed_json_request(Method::GET, &base, values, None, &headers, true, page == 0)
                .await
            {
                Ok(value) => value,
                Err(err) => {
                    if results.is_empty() {
                        return Err(err);
                    }
                    break;
                }
            };
            let tabs = response
                .get("search_tabs")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            if tabs.is_empty() {
                has_more = false;
                break;
            }
            let tab = &tabs[0];
            let data = tab
                .get("data")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            for cell in &data {
                if let Some(item) = parse_search_cell(cell) {
                    if !item.series_id.is_empty() && seen.insert(item.series_id.clone()) {
                        results.push(item);
                    }
                }
            }
            let next_offset = tab
                .get("next_offset")
                .and_then(|v| v.as_i64())
                .unwrap_or(offset + data.len() as i64);
            if let Some(pb) = tab.get("passback").and_then(|v| v.as_str()) {
                if !pb.is_empty() {
                    passback = pb.to_string();
                }
            }
            if let Some(sid) = tab.get("search_id").and_then(|v| v.as_str()) {
                if !sid.is_empty() {
                    search_id = sid.to_string();
                }
            }
            has_more = tab
                .get("has_more")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
                && !data.is_empty();
            if next_offset <= offset {
                has_more = false;
            }
            offset = next_offset;
        }
        let from = skip.min(results.len());
        let to = (skip + limit as usize).min(results.len());
        let items = results[from..to].to_vec();
        let more = items.len() >= limit as usize && has_more;
        let next_offset = (skip + items.len()) as i64;
        Ok(PageResult {
            items,
            has_more: more,
            next_offset,
        })
    }

    pub async fn detail(&self, series_id: &str) -> Result<SeriesDetail, String> {
        if series_id.trim().is_empty() {
            return Err("剧集 ID 无效".to_string());
        }
        let headers = Self::api_headers();
        let mut last_error = String::new();
        for host in DETAIL_HOSTS {
            let base = format!("https://{}{}", host, DETAIL_PATH);
            for content_type in [None, Some(1002)] {
                let mut payload = json!({
                    "series_id": series_id,
                    "biz_param": {
                        "video_id_type": 1,
                        "source": 5,
                        "detail_page_version": 0
                    }
                });
                if let Some(ct) = content_type {
                    payload["content_type"] = json!(ct);
                }
                let values = self.base_query();
                match self
                    .signed_json_request(
                        Method::POST,
                        &base,
                        values,
                        Some(payload),
                        &headers,
                        true,
                        true,
                    )
                    .await
                {
                    Ok(response) => {
                        let code = response_code(&response);
                        let video_data = response
                            .get("data")
                            .and_then(|d| d.get("video_data"))
                            .cloned()
                            .unwrap_or(Value::Null);
                        let result = parse_episode_detail(series_id, &video_data);
                        if !result.episodes.is_empty() {
                            return Ok(result);
                        }
                        last_error = format!("上游未返回剧集列表 (code={})", code);
                        if content_type.is_some() {
                            continue;
                        }
                    }
                    Err(err) => {
                        last_error = err;
                    }
                }
            }
        }
        Err(if last_error.is_empty() {
            "未获取到剧集信息".to_string()
        } else {
            last_error
        })
    }

    pub async fn home_feed(
        &self,
        genre: &str,
        only_today: bool,
        limit: i64,
        offset: i64,
        theme: Option<&str>,
    ) -> Result<PageResult<SeriesItem>, String> {
        let genre = match genre {
            "comic_series" => "comic_series",
            "ai_series" => "ai_series",
            _ => "short_play",
        };
        let (req_scene, genre_name) = match genre {
            "short_play" => ("default", "short_play"),
            "comic_series" => ("comic_series", "comic_series"),
            _ => ("ai_series", "ai_series"),
        };
        let limit = limit.clamp(1, 60) as usize;
        let start_offset = offset.max(0);
        let want_today = genre == "short_play" && only_today;
        let online_time: Vec<&str> = if genre == "short_play" {
            Vec::new()
        } else {
            vec!["days_7"]
        };
        let theme_filter: Vec<&str> = theme
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .into_iter()
            .collect();
        let headers = Self::api_headers();
        let base = format!("https://{}{}", API_HOST, LANDPAGE_PATH);
        let mut out: Vec<SeriesItem> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut upstream_offset = start_offset;
        let mut has_more = false;
        for _ in 0..20 {
            if out.len() >= limit {
                break;
            }
            let body = json!({
                "filter_ids": "",
                "req_scene": req_scene,
                "offset": upstream_offset,
                "need_selector_panel": false,
                "limit": 18,
                "select_items": {
                    "category_dim_epoch": [],
                    "online_time": online_time,
                    "gender": [],
                    "category_dim_role": [],
                    "genre": [genre_name],
                    "sort": ["online_time"],
                    "category_dim_theme": theme_filter
                },
                "session_id": "",
                "req_type": "only_content",
                "client_req_type": 3
            });
            let values = self.base_with(QueryParams::new());
            let response = self
                .signed_json_request(
                    Method::POST,
                    &base,
                    values,
                    Some(body),
                    &headers,
                    true,
                    out.is_empty(),
                )
                .await?;
            let data = response.get("data").cloned().unwrap_or(Value::Null);
            let items = data
                .get("video_data")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            if items.is_empty() {
                break;
            }
            let mut page_today = 0usize;
            for it in &items {
                let sid = it.get("series_id").map(value_to_string).unwrap_or_default();
                if sid.is_empty() {
                    continue;
                }
                let mut subs: Vec<String> = Vec::new();
                if let Some(arr) = it.get("sub_title_list").and_then(|v| v.as_array()) {
                    for sub in arr {
                        if let Some(content) = sub.get("content") {
                            subs.push(value_to_string(content));
                        }
                    }
                }
                let is_today = subs.iter().any(|s| s == "今日上新");
                if is_today {
                    page_today += 1;
                }
                if !seen.insert(sid.clone()) {
                    continue;
                }
                if want_today && !is_today {
                    continue;
                }
                let mut cats = parse_categories_field(it.get("category_schema"));
                if cats.is_empty() {
                    for sub in &subs {
                        if sub.is_empty()
                            || sub == "今日上新"
                            || sub.contains("播放")
                            || sub.ends_with('集')
                            || has_number_prefix_unit(sub)
                        {
                            continue;
                        }
                        if !cats.contains(sub) {
                            cats.push(sub.clone());
                        }
                    }
                }
                let mut row = parse_feed_row(it, &sid);
                row.category = cats;
                row.today = is_today;
                let tag_text = it
                    .get("tag_info")
                    .and_then(|t| t.get("text"))
                    .map(value_to_string)
                    .unwrap_or_default();
                if !tag_text.is_empty() {
                    row.tags.push(tag_text);
                }
                out.push(row);
                if out.len() >= limit {
                    break;
                }
            }
            if want_today && page_today == 0 {
                break;
            }
            has_more = data
                .get("has_more")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            if !has_more {
                break;
            }
            upstream_offset += items.len() as i64;
        }
        let count = out.len() as i64;
        Ok(PageResult {
            items: out,
            has_more,
            next_offset: start_offset + count,
        })
    }

    pub async fn home_filters(&self, genre: &str) -> Result<Vec<FilterGroup>, String> {
        let genre = match genre {
            "comic_series" => "comic_series",
            "ai_series" => "ai_series",
            _ => "short_play",
        };
        let (req_scene, genre_name) = match genre {
            "short_play" => ("default", "short_play"),
            "comic_series" => ("comic_series", "comic_series"),
            _ => ("ai_series", "ai_series"),
        };
        let headers = Self::api_headers();
        let base = format!("https://{}{}", API_HOST, LANDPAGE_PATH);
        let body = json!({
            "filter_ids": "",
            "req_scene": req_scene,
            "offset": 0,
            "need_selector_panel": true,
            "limit": 1,
            "select_items": {
                "category_dim_epoch": [],
                "online_time": [],
                "gender": [],
                "category_dim_role": [],
                "genre": [genre_name],
                "sort": [],
                "category_dim_theme": []
            },
            "session_id": "",
            "req_type": "default",
            "client_req_type": 3
        });
        let values = self.base_with(QueryParams::new());
        let response = self
            .signed_json_request(
                Method::POST,
                &base,
                values,
                Some(body),
                &headers,
                true,
                false,
            )
            .await?;
        let data = response.get("data").cloned().unwrap_or(Value::Null);
        Ok(parse_filter_groups(&data))
    }

    pub async fn rankings(
        &self,
        board_id: Option<&str>,
        page: i64,
        force_refresh: bool,
    ) -> Result<RankPage, String> {
        let board = find_rank_board(board_id.unwrap_or(""))?;
        let page_num = page.clamp(1, RANK_MAX_PAGE);
        let cache_key = (board.id.to_string(), page_num);
        if !force_refresh {
            if let Ok(cache) = self.rank_cache.lock() {
                if let Some(entry) = cache.get(&cache_key) {
                    if entry.saved_at.elapsed() < RANK_CACHE_TTL {
                        return Ok(entry.page.clone());
                    }
                }
            }
        }
        let url = if page_num <= 1 {
            format!("{}/rank/{}", RANK_SITE, board.id)
        } else {
            format!("{}/rank/{}?page={}", RANK_SITE, board.id, page_num)
        };
        let response = self
            .http
            .get(&url)
            .header(reqwest::header::USER_AGENT, VIDEO_UA)
            .header(reqwest::header::ACCEPT_LANGUAGE, "zh-CN,zh;q=0.9")
            .header(reqwest::header::REFERER, format!("{}/", RANK_SITE))
            .timeout(Duration::from_secs(15))
            .send()
            .await
            .map_err(|err| format!("排行榜请求失败: {}", err))?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!("排行榜站点返回 HTTP {}", status.as_u16()));
        }
        let html = response
            .text()
            .await
            .map_err(|err| format!("排行榜页面读取失败: {}", err))?;
        let router_data = extract_router_data(&html)?;
        let parsed = parse_rank_page_data(&router_data, board, page_num)?;
        if let Ok(mut cache) = self.rank_cache.lock() {
            if cache.len() >= RANK_MAX_CACHED_PAGES && !cache.contains_key(&cache_key) {
                if let Some(oldest) = cache
                    .iter()
                    .min_by_key(|(_, entry)| entry.saved_at)
                    .map(|(key, _)| key.clone())
                {
                    cache.remove(&oldest);
                }
            }
            cache.insert(
                cache_key,
                CachedRankPage {
                    page: parsed.clone(),
                    saved_at: Instant::now(),
                },
            );
        }
        Ok(parsed)
    }

    pub async fn play(&self, vid: &str, quality: Option<&str>) -> Result<PlayInfo, String> {
        validate_vid(vid)?;
        let model = self.fetch_play_model(vid).await?;
        self.resolve_play_info(vid, quality, model).await
    }

    pub async fn qualities(&self, vid: &str) -> Result<Vec<QualityOption>, String> {
        validate_vid(vid)?;
        let model = self.fetch_play_model(vid).await?;
        let info = self.resolve_play_info_value(model).await?;
        let rows = rendition_rows(&info);
        let mut options: Vec<QualityOption> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for row in rows.iter().filter(|r| r.codec_rank < 2) {
            let label = row.quality.trim().to_string();
            if label.is_empty() || first_number(&label).is_none() || !seen.insert(label.clone()) {
                continue;
            }
            options.push(QualityOption {
                label,
                quality: row.quality.clone(),
                codec: row.codec.clone(),
                pixels: row.pixels,
            });
        }
        options.sort_by(|a, b| b.pixels.cmp(&a.pixels).then_with(|| a.codec.cmp(&b.codec)));
        Ok(options)
    }

    async fn fetch_play_model(&self, vid: &str) -> Result<Value, String> {
        let identity = self.identity().await?;
        let mut first_error: Option<String> = None;
        let mut model: Option<Value> = None;
        match self.fetch_single_model(vid, &identity).await {
            Ok(value) => model = Some(value),
            Err(err) => {
                first_error = Some(err);
                match self.fetch_video_tab_model(vid, &identity).await {
                    Ok(value) => model = Some(value),
                    Err(tab_err) => {
                        if first_error.is_none() {
                            first_error = Some(tab_err);
                        }
                        match self.fetch_player_v5_model(vid, &identity).await {
                            Ok(value) => model = Some(value),
                            Err(player_err) => {
                                if first_error.is_none() {
                                    first_error = Some(player_err);
                                }
                            }
                        }
                    }
                }
            }
        }
        model.ok_or_else(|| first_error.unwrap_or_else(|| "App 接口未返回播放片源".to_string()))
    }

    async fn fetch_single_model(
        &self,
        vid: &str,
        identity: &DeviceIdentity,
    ) -> Result<Value, String> {
        let headers = vec![
            ("User-Agent".to_string(), VIDEO_UA.to_string()),
            (
                "Accept".to_string(),
                "application/json; charset=utf-8,application/x-protobuf".to_string(),
            ),
            (
                "Content-Type".to_string(),
                "application/json; charset=UTF-8".to_string(),
            ),
            ("x-xs-from-web".to_string(), "0".to_string()),
            ("x-tt-request-tag".to_string(), "t=0;n=0".to_string()),
            ("sdk-version".to_string(), "2".to_string()),
            ("passport-sdk-version".to_string(), "50561".to_string()),
            (
                "x-vc-bdturing-sdk-version".to_string(),
                "3.7.2.cn".to_string(),
            ),
            ("x-tt-dt".to_string(), String::new()),
        ];
        let now = now_ms();
        let mut values = video_tab_device(identity);
        values.set("ts", (now / 1000).to_string());
        let body = serde_json::to_vec(&json!({
            "video_id": vid,
            "content_type": 1,
            "biz_param": {
                "detail_page_version": 0,
                "device_level": 3,
                "disable_digg_stat": false,
                "need_all_video_definition": true,
                "need_mp4_align": false,
                "use_os_player": false,
                "use_server_dns": false,
                "video_platform": 1024
            }
        }))
        .map_err(|e| e.to_string())?;
        let (status, text) = self
            .send_signed_raw(
                Method::POST,
                SINGLE_MODEL_API,
                values,
                Some(body),
                &headers,
                false,
            )
            .await?;
        if status != 200 {
            return Err(format!("App 接口 HTTP {}", status));
        }
        if text.trim().is_empty() {
            return Err("PLAYBACK_EMPTY_RESPONSE".to_string());
        }
        let json: Value =
            serde_json::from_str(&text).map_err(|_| "App 接口未返回 JSON".to_string())?;
        playback_check(&json)?;
        model_of_single(&json, vid)
    }

    async fn fetch_video_tab_model(
        &self,
        vid: &str,
        identity: &DeviceIdentity,
    ) -> Result<Value, String> {
        let headers = vec![
            ("User-Agent".to_string(), VIDEO_UA.to_string()),
            ("Accept-Language".to_string(), "zh-CN,zh;q=0.9".to_string()),
        ];
        let mut values = video_tab_device(identity);
        for (k, v) in [
            ("video_id", vid),
            ("video_id_type", "0"),
            ("device_level", "1"),
            ("need_all_video_definition", "1"),
            ("need_mp4_align", "0"),
            ("use_os_player", "0"),
            ("video_platform", "1024"),
            ("source", "0"),
            ("from_video_id", ""),
        ] {
            values.set(k, v);
        }
        let (status, text) = self
            .send_signed_raw(Method::GET, VIDEO_TAB_API, values, None, &headers, false)
            .await?;
        if status != 200 {
            return Err(format!("App 接口 HTTP {}", status));
        }
        if text.trim().is_empty() {
            return Err("App 接口返回空响应".to_string());
        }
        let json: Value =
            serde_json::from_str(&text).map_err(|_| "App 接口返回非 JSON".to_string())?;
        playback_check(&json)?;
        let data = json.get("data").cloned().unwrap_or(Value::Null);
        let rows = data
            .get("video_model_data")
            .filter(|v| v.is_object())
            .cloned()
            .unwrap_or(data);
        let entry = rows.get(vid).cloned().unwrap_or(Value::Null);
        let model = as_object(entry.get("video_model").unwrap_or(&Value::Null));
        if model.as_object().map(|m| m.is_empty()).unwrap_or(true) {
            return Err("App 接口未返回 video_model".to_string());
        }
        Ok(model)
    }

    async fn fetch_player_v5_model(
        &self,
        vid: &str,
        identity: &DeviceIdentity,
    ) -> Result<Value, String> {
        let headers = vec![
            ("User-Agent".to_string(), V5_PLAYER_UA.to_string()),
            ("Accept".to_string(), "application/json".to_string()),
            ("Content-Encoding".to_string(), "gzip".to_string()),
        ];
        let payload = json!({
            "biz_param": {
                "detail_page_version": 0,
                "device_level": 1,
                "disable_digg_stat": false,
                "disable_video_relate_book": false,
                "need_all_video_definition": true,
                "need_mp4_align": false,
                "use_os_player": false,
                "use_server_dns": false,
                "video_platform": 1024
            },
            "mixed_video_id_map": {
                "1004": [vid]
            },
            "dr_scene": "player"
        });
        let raw_body = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;
        let body = gzip_compress(&raw_body);
        let values = v5_player_device(identity);
        let (status, text) = self
            .send_signed_raw(
                Method::POST,
                V5_PLAYER_API,
                values,
                Some(body),
                &headers,
                false,
            )
            .await?;
        if status != 200 {
            return Err(format!("App 接口 HTTP {}", status));
        }
        if text.trim().is_empty() {
            return Err("PLAYBACK_EMPTY_RESPONSE".to_string());
        }
        let json: Value =
            serde_json::from_str(&text).map_err(|_| "App 接口未返回 JSON".to_string())?;
        playback_check(&json)?;
        model_of_player(&json, vid)
    }

    async fn resolve_play_info_value(&self, model: Value) -> Result<Value, String> {
        let mut info = model;
        let inline_list = info.get("video_list").cloned().unwrap_or(Value::Null);
        let has_inline = match &inline_list {
            Value::Array(items) => !items.is_empty(),
            Value::Object(map) => !map.is_empty(),
            _ => false,
        };
        if !has_inline {
            let fallback = parse_fallback(info.get("fallback_api"));
            if fallback.is_empty() {
                return Err("App 接口未返回备用片源地址".to_string());
            }
            let fallback_url = checked_url(&fallback, &API_DOMAINS)?;
            let response = self
                .http
                .get(&fallback_url)
                .timeout(Duration::from_secs(15))
                .header("User-Agent", VIDEO_UA)
                .send()
                .await
                .map_err(|e| format!("备用片源请求失败: {}", e))?;
            if response.status().as_u16() != 200 {
                return Err(format!("fallback HTTP {}", response.status().as_u16()));
            }
            let outer: Value = response
                .json()
                .await
                .map_err(|_| "备用片源响应无效".to_string())?;
            let outer_code = response_code(&outer);
            let video_info = outer.get("video_info").cloned().unwrap_or(Value::Null);
            let inner_code = video_info
                .get("Code")
                .or_else(|| video_info.get("code"))
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            if outer_code != 0 || inner_code != 0 {
                return Err("App 接口未提供可用播放信息".to_string());
            }
            info = video_info.get("data").cloned().unwrap_or(Value::Null);
        }
        if !info.is_object() {
            return Err("App 接口未返回播放片源模型".to_string());
        }
        Ok(info)
    }

    async fn resolve_play_info(
        &self,
        vid: &str,
        quality: Option<&str>,
        model: Value,
    ) -> Result<PlayInfo, String> {
        let info = self.resolve_play_info_value(model).await?;
        let seed = info
            .get("key_seed")
            .map(value_to_string)
            .filter(|s| !s.is_empty())
            .map(|s| base64_decode(&s));
        let rows = rendition_rows(&info);
        let quality_text = quality.unwrap_or("").trim();
        let auto = quality_text.is_empty() || quality_text == "best" || quality_text == "auto";
        let want_px = if auto {
            0
        } else {
            first_number(quality_text).unwrap_or(0)
        };
        let mut usable: Vec<Rendition> = rows
            .iter()
            .filter(|r| r.codec_rank < 2)
            .filter(|r| auto || want_px == 0 || r.short_side >= want_px)
            .cloned()
            .collect();
        if usable.is_empty() {
            if !rows.is_empty() && rows.iter().all(|r| r.codec == "bytevc2") {
                return Err("该剧仅提供 ByteVC2（H.266/VVC）片源，当前版本无法解码".to_string());
            }
            return Err("未找到可用的 H.264/HEVC 片源".to_string());
        }
        if auto {
            usable.sort_by(|a, b| {
                a.codec_rank
                    .cmp(&b.codec_rank)
                    .then_with(|| b.pixels.cmp(&a.pixels))
            });
        } else {
            usable.sort_by(|a, b| {
                a.short_side
                    .cmp(&b.short_side)
                    .then_with(|| a.codec_rank.cmp(&b.codec_rank))
            });
        }
        let mut last_error = String::new();
        for row in usable {
            let spade = row
                .item
                .get("spade_a")
                .map(value_to_string)
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    row.item
                        .get("encrypt_info")
                        .and_then(|e| e.get("spade_a"))
                        .map(value_to_string)
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or_default();
            let mut content_key: Option<String> = None;
            if !spade.is_empty() {
                let raw = base64_decode(&spade);
                let key = unwrap_v1(&raw, 0).filter(|k| is_valid_key(k));
                if key.is_none() {
                    if let Some((key, _)) = spade_to_key(&spade, 0) {
                        content_key = Some(key);
                    } else {
                        continue;
                    }
                } else {
                    content_key = key;
                }
            }
            for candidate in url_candidates(&row.item) {
                let media = if let Some(seed_bytes) = &seed {
                    decrypt_spade_url(&candidate, seed_bytes)
                } else {
                    Ok(clean_url(&candidate))
                };
                let media = match media {
                    Ok(value) => value,
                    Err(err) => {
                        last_error = err;
                        continue;
                    }
                };
                match checked_url(&media, &VOD_DOMAINS) {
                    Ok(url) => {
                        return Ok(PlayInfo {
                            vid: vid.to_string(),
                            url,
                            definition: if row.quality.is_empty() {
                                "?".to_string()
                            } else {
                                row.quality.clone()
                            },
                            size: row.size,
                            codec: row.codec.clone(),
                            encrypt: !spade.is_empty(),
                            spade_a: spade,
                            content_key,
                        });
                    }
                    Err(err) => last_error = err,
                }
            }
        }
        Err(format!(
            "播放片源地址或密钥无法解析: {}",
            if last_error.is_empty() {
                "无候选".to_string()
            } else {
                last_error
            }
        ))
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn video_tab_device(identity: &DeviceIdentity) -> QueryParams {
    let mut values = QueryParams::from_pairs([
        ("ac", "wifi"),
        ("channel", "update_64"),
        ("aid", "8662"),
        ("app_name", "novelread"),
        ("version_code", "73932"),
        ("version_name", "7.3.9.32"),
        ("device_platform", "android"),
        ("os", "android"),
        ("ssmix", "a"),
        ("device_type", "25053RT47C"),
        ("device_brand", "Redmi"),
        ("language", "zh"),
        ("os_api", "36"),
        ("os_version", "16"),
        ("manifest_version_code", "73932"),
        ("resolution", "1280*2772"),
        ("dpi", "520"),
        ("update_version_code", "73932"),
        ("host_abi", "arm64-v8a"),
        ("dragon_device_type", "phone"),
        ("pv_player", "73932"),
        ("compliance_status", "0"),
        ("need_personal_recommend", "1"),
        ("player_so_load", "1"),
        ("is_android_pad_screen", "0"),
    ]);
    values.set("iid", identity.iid.clone());
    values.set("cdid", identity.cdid.clone());
    values.set("device_id", identity.device_id.clone());
    values
}

fn v5_player_device(identity: &DeviceIdentity) -> QueryParams {
    let mut values = QueryParams::from_pairs([
        ("aid", "8662"),
        ("app_name", "novelread"),
        ("version_code", "74332"),
        ("version_name", "7.4.3.32"),
        ("channel", "vivo_8662_64"),
        ("device_platform", "android"),
        ("device_type", "PGT-AN10"),
        ("os_version", "12"),
        ("update_version_code", "74332"),
    ]);
    values.set("iid", identity.iid.clone());
    values.set("cdid", identity.cdid.clone());
    values.set("device_id", identity.device_id.clone());
    values
}

fn response_code(value: &Value) -> i64 {
    value
        .get("code")
        .or_else(|| value.get("Code"))
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        })
        .unwrap_or(0)
}

fn playback_check(value: &Value) -> Result<(), String> {
    let code = response_code(value);
    if code == 0 && value.get("data").map(|d| d.is_object()).unwrap_or(false) {
        Ok(())
    } else if code != 0 {
        Err(format!("BUSINESS_REJECTED: code={}", code))
    } else {
        Err("PLAYBACK_EMPTY_RESPONSE".to_string())
    }
}

fn as_object(value: &Value) -> Value {
    match value {
        Value::String(text) => serde_json::from_str::<Value>(text)
            .ok()
            .filter(|v| v.is_object())
            .unwrap_or_else(|| json!({})),
        Value::Object(map) => Value::Object(map.clone()),
        _ => json!({}),
    }
}

fn is_empty_object(value: &Value) -> bool {
    value.as_object().map(|m| m.is_empty()).unwrap_or(true)
}

fn model_of_player(response: &Value, vid: &str) -> Result<Value, String> {
    let data = response.get("data").cloned().unwrap_or(Value::Null);
    let map_1004 = data.get("1004").filter(|v| v.is_object()).cloned();
    let entries = map_1004.unwrap_or(data);
    let entry = entries.get(vid).cloned().unwrap_or(Value::Null);
    if is_empty_object(&entry) {
        return Err("App 接口未返回所选分集".to_string());
    }
    let model = as_object(entry.get("video_model").unwrap_or(&Value::Null));
    if is_empty_object(&model) {
        return Err("App 接口未返回 video_model".to_string());
    }
    Ok(model)
}

fn model_of_single(response: &Value, vid: &str) -> Result<Value, String> {
    let data = response.get("data").cloned().unwrap_or(Value::Null);
    if is_empty_object(&data) {
        return Err("App 接口未返回所选分集".to_string());
    }
    let model = as_object(data.get("video_model").unwrap_or(&Value::Null));
    if !is_empty_object(&model) {
        return Ok(model);
    }
    let has_inline = match data.get("video_list") {
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(map)) => !map.is_empty(),
        _ => false,
    };
    if has_inline || !parse_fallback(data.get("fallback_api")).is_empty() {
        return Ok(data);
    }
    model_of_player(response, vid)
}

fn parse_fallback(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => {
            if let Ok(parsed) = serde_json::from_str::<Value>(text) {
                if let Some(fb) = parsed.get("fallback_api").map(value_to_string) {
                    if !fb.is_empty() {
                        return fb;
                    }
                }
            }
            text.clone()
        }
        Some(Value::Array(items)) => items.first().map(value_to_string).unwrap_or_default(),
        Some(Value::Object(map)) => map
            .get("fallback_api")
            .map(value_to_string)
            .unwrap_or_default(),
        _ => String::new(),
    }
}

#[derive(Clone)]
struct Rendition {
    item: Value,
    codec: String,
    codec_rank: i64,
    quality: String,
    pixels: i64,
    short_side: i64,
    size: i64,
}

fn validate_vid(vid: &str) -> Result<(), String> {
    if vid.is_empty() || !vid.bytes().all(|b| b.is_ascii_digit()) {
        return Err("分集 ID 无效".to_string());
    }
    Ok(())
}

fn rendition_rows(info: &Value) -> Vec<Rendition> {
    let video_list = info.get("video_list").cloned().unwrap_or(Value::Null);
    let mut rows: Vec<Rendition> = Vec::new();
    match &video_list {
        Value::Object(map) => {
            for item in map.values() {
                if let Some(row) = to_row(item) {
                    rows.push(row);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                if let Some(row) = to_row(item) {
                    rows.push(row);
                }
            }
        }
        _ => {}
    }
    rows
}

fn codec_rank(codec: &str) -> i64 {
    match codec {
        "h264" | "avc" | "avc1" => 0,
        "hevc" | "h265" | "hvc1" | "hev1" | "bytevc1" => 1,
        _ => 2,
    }
}

fn first_number(text: &str) -> Option<i64> {
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}

fn pixels_of(text: &str) -> i64 {
    first_number(text).unwrap_or(0)
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

fn json_str(value: &Value, key: &str) -> String {
    value.get(key).map(value_to_string).unwrap_or_default()
}

fn json_i64(value: &Value, key: &str) -> i64 {
    match value.get(key) {
        Some(Value::Number(n)) => n
            .as_i64()
            .unwrap_or_else(|| n.as_f64().unwrap_or(0.0) as i64),
        Some(Value::String(s)) => s.trim().parse::<i64>().unwrap_or(0),
        Some(Value::Bool(b)) => i64::from(*b),
        _ => 0,
    }
}

fn strip_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    out
}

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

fn strip_and_truncate(text: &str, max: usize) -> String {
    truncate_chars(strip_html(text).trim(), max)
}

fn first_non_null_string(value: &Value, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(found) = value.get(*key) {
            let text = value_to_string(found);
            if !text.is_empty() {
                return Some(text);
            }
        }
    }
    None
}

fn cover_tags(item: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(list) = item.get("cover_tag_info_list").and_then(|v| v.as_array()) {
        for entry in list {
            let text = match entry {
                Value::Object(_) => {
                    first_non_null_string(entry, &["text", "content", "name", "tag_text", "title"])
                }
                Value::String(s) if !s.is_empty() => Some(s.clone()),
                _ => None,
            };
            if let Some(text) = text {
                out.push(strip_html(&text));
            }
        }
    }
    out
}

fn has_number_prefix_unit(text: &str) -> bool {
    let digits: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    digits.parse::<f64>().is_ok()
        && text.chars().count() > digits.chars().count()
        && text.contains('万')
}

fn parse_search_cell(cell: &Value) -> Option<SeriesItem> {
    if !cell.is_object() {
        return None;
    }
    let mut sid = json_str(cell, "book_id");
    if sid.is_empty() {
        sid = json_str(cell, "search_result_id");
    }
    if sid.is_empty() {
        return None;
    }
    let empty = json!({});
    let vd = cell
        .get("video_detail")
        .filter(|v| v.is_object())
        .unwrap_or(&empty);
    let mut vdata_value = cell.get("video_data").cloned().unwrap_or(Value::Null);
    if let Value::Array(items) = &vdata_value {
        vdata_value = items.first().cloned().unwrap_or(Value::Null);
    }
    let vdata = if vdata_value.is_object() {
        vdata_value
    } else {
        empty.clone()
    };
    let inner = vdata
        .get("video_detail")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| empty.clone());
    let mut ep = json_i64(vd, "episode_cnt");
    if ep == 0 {
        ep = json_i64(&vdata, "episode_cnt");
    }
    if ep == 0 {
        ep = json_i64(&inner, "episode_cnt");
    }
    if ep == 0 {
        return None;
    }
    let mut title = cell
        .get("search_high_light")
        .and_then(|h| h.get("title"))
        .map(|t| json_str(t, "text"))
        .unwrap_or_default();
    if title.is_empty() {
        title = json_str(vd, "series_title");
    }
    if title.is_empty() {
        title = json_str(&vdata, "title");
    }
    if title.is_empty() {
        title = json_str(&inner, "series_title");
    }
    let score = if vdata.get("score").is_some() {
        value_to_string(vdata.get("score").unwrap())
    } else if inner.get("score").is_some() {
        value_to_string(inner.get("score").unwrap())
    } else {
        String::new()
    };
    let play_cnt = if vdata.get("play_cnt").is_some() {
        json_i64(&vdata, "play_cnt")
    } else {
        json_i64(&inner, "series_play_cnt")
    };
    let mut cover = json_str(&vdata, "cover");
    if cover.is_empty() {
        cover = json_str(&inner, "series_cover");
    }
    let mut intro = json_str(&inner, "series_intro");
    if intro.is_empty() {
        intro = json_str(vd, "series_intro");
    }
    Some(SeriesItem {
        series_id: sid,
        title: strip_html(&title),
        episode_cnt: ep,
        cover,
        abstract_: strip_and_truncate(&intro, 60),
        category: Vec::new(),
        tags: cover_tags(&vdata),
        play_cnt,
        score,
        copyright: json_str(&vdata, "copyright"),
        vid: json_str(&vdata, "vid"),
        duration: json_i64(&vdata, "duration"),
        today: false,
    })
}

fn parse_feed_row(it: &Value, sid: &str) -> SeriesItem {
    SeriesItem {
        series_id: sid.to_string(),
        title: json_str(it, "title"),
        episode_cnt: json_i64(it, "episode_cnt"),
        cover: json_str(it, "cover"),
        abstract_: strip_and_truncate(&json_str(it, "video_desc"), 50),
        category: Vec::new(),
        tags: Vec::new(),
        play_cnt: json_i64(it, "play_cnt"),
        score: it.get("score").map(value_to_string).unwrap_or_default(),
        copyright: json_str(it, "copyright"),
        vid: json_str(it, "vid"),
        duration: 0,
        today: false,
    }
}

fn collect_category_names(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(name) = map.get("name").map(value_to_string) {
                if !name.is_empty() && !out.contains(&name) {
                    out.push(name);
                }
            }
            for child in map.values() {
                collect_category_names(child, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect_category_names(child, out);
            }
        }
        _ => {}
    }
}

fn scan_category_names(raw: &str, out: &mut Vec<String>) {
    let bytes = raw.as_bytes();
    let needle = b"\"name\"";
    let mut index = 0usize;
    while index + needle.len() < bytes.len() {
        if &bytes[index..index + needle.len()] == needle {
            let mut cursor = index + needle.len();
            while cursor < bytes.len() && (bytes[cursor] == b' ' || bytes[cursor] == b':') {
                cursor += 1;
            }
            if cursor < bytes.len() && bytes[cursor] == b'"' {
                cursor += 1;
                let start = cursor;
                while cursor < bytes.len() && bytes[cursor] != b'"' {
                    cursor += 1;
                }
                if cursor <= bytes.len() {
                    if let Ok(name) = std::str::from_utf8(&bytes[start..cursor]) {
                        if !name.is_empty() && !out.contains(&name.to_string()) {
                            out.push(name.to_string());
                        }
                    }
                }
            }
        }
        index += 1;
    }
}

fn parse_categories_field(value: Option<&Value>) -> Vec<String> {
    let raw = match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(_)) => serde_json::to_string(value.unwrap()).unwrap_or_default(),
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    if let Ok(parsed) = serde_json::from_str::<Value>(&raw) {
        collect_category_names(&parsed, &mut out);
    } else {
        scan_category_names(&raw, &mut out);
    }
    out
}

fn parse_episode_detail(sid: &str, vd: &Value) -> SeriesDetail {
    let empty = json!({});
    let vd = if vd.is_object() { vd } else { &empty };
    let intro = json_str(vd, "series_intro").trim().to_string();
    let mut episodes: Vec<Episode> = Vec::new();
    if let Some(list) = vd.get("video_list").and_then(|v| v.as_array()) {
        for entry in list {
            if !entry.is_object() {
                continue;
            }
            let mut title = json_str(entry, "title").trim().to_string();
            if !title.is_empty() && !intro.is_empty() && (title == intro || intro.contains(&title))
            {
                title.clear();
            }
            let mut cover = json_str(entry, "episode_cover");
            if cover.is_empty() {
                cover = json_str(entry, "cover");
            }
            let vid = match entry.get("vid") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Number(n)) => n.to_string(),
                _ => String::new(),
            };
            episodes.push(Episode {
                index: json_i64(entry, "vid_index"),
                vid,
                title: truncate_chars(&title, 30),
                duration: json_i64(entry, "duration"),
                cover,
                comment_count: json_i64(entry, "comment_count"),
                digged_count: json_i64(entry, "digged_count"),
            });
        }
    }
    episodes.sort_by_key(|e| e.index);
    let first_ep_cover = episodes
        .iter()
        .find(|e| !e.cover.is_empty())
        .map(|e| e.cover.clone())
        .unwrap_or_default();
    let mut celebrities = Vec::new();
    if let Some(list) = vd.get("celebrities").and_then(|v| v.as_array()) {
        for entry in list {
            if !entry.is_object() {
                continue;
            }
            celebrities.push(Celebrity {
                nickname: json_str(entry, "nickname"),
                role_name: json_str(entry, "role_name"),
                avatar: json_str(entry, "avatar"),
                intro: strip_and_truncate(&json_str(entry, "intro"), 80),
            });
        }
    }
    let title = json_str(vd, "series_title");
    let mut cover = json_str(vd, "series_cover");
    if cover.is_empty() {
        cover = first_ep_cover;
    }
    let episode_cnt = {
        let count = json_i64(vd, "episode_cnt");
        if count != 0 {
            count
        } else {
            episodes.len() as i64
        }
    };
    let status = if json_i64(vd, "series_status") == 1 {
        "完结".to_string()
    } else {
        "连载中".to_string()
    };
    SeriesDetail {
        meta: SeriesMeta {
            series_id: sid.to_string(),
            title: if title.is_empty() {
                sid.to_string()
            } else {
                title
            },
            abstract_: json_str(vd, "series_intro"),
            copyright: json_str(vd, "copyright"),
            episode_cnt,
            status,
            play_cnt: json_i64(vd, "series_play_cnt"),
            followed_cnt: json_i64(vd, "followed_cnt"),
            score: json_str(vd, "score"),
            create_time: json_i64(vd, "create_time"),
            cover,
            category: parse_categories_field(vd.get("category_schema")),
            tags: cover_tags(vd),
            celebrities,
        },
        episodes,
    }
}

fn to_row(item: &Value) -> Option<Rendition> {
    if is_empty_object(item) {
        return None;
    }
    let meta = item
        .get("video_meta")
        .filter(|v| v.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let mut codec = json_str(item, "codec_type");
    if codec.is_empty() {
        codec = json_str(&meta, "codec_type");
    }
    let codec = codec.to_lowercase();
    let quality = [
        json_str(item, "quality_desc"),
        json_str(item, "definition"),
        json_str(item, "height"),
        json_str(item, "vheight"),
        json_str(&meta, "definition"),
    ]
    .into_iter()
    .find(|s| !s.is_empty())
    .unwrap_or_default();
    let pixels = pixels_of(&quality);
    let mut width = 0i64;
    let mut height = 0i64;
    for (w, h) in [
        (json_i64(item, "vwidth"), json_i64(item, "vheight")),
        (json_i64(item, "width"), json_i64(item, "height")),
        (json_i64(&meta, "vwidth"), json_i64(&meta, "vheight")),
        (json_i64(&meta, "width"), json_i64(&meta, "height")),
    ] {
        if w > 0 && h > 0 {
            width = w;
            height = h;
            break;
        }
    }
    let mut size = json_i64(&meta, "size");
    if size == 0 {
        size = json_i64(item, "size");
    }
    Some(Rendition {
        item: item.clone(),
        codec_rank: codec_rank(&codec),
        codec,
        quality,
        pixels,
        short_side: width.min(height),
        size,
    })
}

fn url_candidates(item: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for key in ["main_url", "backup_url"] {
        if let Some(url) = item.get(key).and_then(|v| v.as_str()) {
            if !url.is_empty() && !out.contains(&url.to_string()) {
                out.push(url.to_string());
            }
        }
    }
    if let Some(list) = item.get("backup_url_list").and_then(|v| v.as_array()) {
        for entry in list {
            if let Some(url) = entry.as_str() {
                if !url.is_empty() && !out.contains(&url.to_string()) {
                    out.push(url.to_string());
                }
            }
        }
    }
    out
}

pub(crate) fn clean_url(value: &str) -> String {
    value
        .replace("\\/", "/")
        .replace("\\u0026", "&")
        .replace("&amp;", "&")
}

fn decrypt_spade_url(value: &str, seed: &[u8]) -> Result<String, String> {
    let raw = base64_decode(value);
    if raw.len() < 5 {
        return Err("spade URL 密文过短".to_string());
    }
    if raw[0] != 0xa8 || raw[2] != 0x01 || raw[3] != 0x00 {
        return Err("spade URL 头部格式不符".to_string());
    }
    let cipher_len = ((raw.len() - 4) / 16) * 16;
    if cipher_len == 0 {
        return Err("spade URL 密文长度无效".to_string());
    }
    let h1 = sha512(seed);
    let url_constants = hex::decode(URL_CONSTANTS_HEX).unwrap_or_default();
    let mut h2_input = Vec::with_capacity(64 + url_constants.len());
    h2_input.extend_from_slice(&h1);
    h2_input.extend_from_slice(&url_constants);
    let h2 = sha512(&h2_input);
    let mut key = [0u8; 16];
    let mut iv = [0u8; 16];
    key.copy_from_slice(&h2[..16]);
    iv.copy_from_slice(&h2[16..32]);
    let ciphertext = &raw[4..4 + cipher_len];
    let mut plain = aes128_cbc_decrypt_nopad(&key, &iv, ciphertext)
        .ok_or_else(|| "spade URL 解密失败".to_string())?;
    let mut end = plain.len();
    if end > 0 {
        let pad = plain[end - 1] as usize;
        if (1..=16).contains(&pad) && pad <= end {
            end -= pad;
        }
    }
    while end > 0 && plain[end - 1] == 0 {
        end -= 1;
    }
    plain.truncate(end);
    String::from_utf8(plain).map_err(|_| "spade URL 不是有效 UTF-8".to_string())
}

fn checked_url(value: &str, domains: &[&str]) -> Result<String, String> {
    let parsed = reqwest::Url::parse(value).map_err(|_| "播放地址格式无效".to_string())?;
    let host = parsed.host_str().unwrap_or("").to_lowercase();
    let port_ok = parsed.port().is_none() || parsed.port() == Some(443);
    let host_ok = domains
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{}", domain)));
    if parsed.scheme() != "https"
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || !port_ok
        || !host_ok
    {
        return Err(format!("不支持的播放地址: {}", value));
    }
    Ok(parsed.to_string())
}

fn find_rank_board(raw_id: &str) -> Result<RankBoardDef, String> {
    let trimmed = raw_id.trim();
    if trimmed.is_empty() {
        return Ok(RANK_BOARDS[0]);
    }
    RANK_BOARDS
        .iter()
        .copied()
        .find(|board| board.id == trimmed)
        .ok_or_else(|| "不支持的榜单".to_string())
}

fn all_rank_boards() -> Vec<RankBoard> {
    RANK_BOARDS
        .iter()
        .map(|board| RankBoard {
            id: board.id.to_string(),
            title: board.title.to_string(),
            group: board.group.to_string(),
            subtitle: board.subtitle.to_string(),
        })
        .collect()
}

fn rank_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect::<String>()
        .trim()
        .chars()
        .take(max_chars)
        .collect()
}

fn rank_string_vec(obj: &Value, key: &str, max_items: usize, max_chars: usize) -> Vec<String> {
    obj.get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let raw = match item {
                        Value::String(value) => Some(value.as_str()),
                        Value::Object(entry) => entry.get("name").and_then(Value::as_str),
                        _ => None,
                    }?;
                    let text = rank_text(raw, max_chars);
                    (!text.is_empty()).then_some(text)
                })
                .take(max_items)
                .collect()
        })
        .unwrap_or_default()
}

fn is_numeric_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 30 && value.bytes().all(|b| b.is_ascii_digit())
}

fn valid_remote_cover(raw: &str) -> String {
    let cleaned = raw.trim();
    if cleaned.is_empty() || cleaned.len() > 2048 {
        return String::new();
    }
    let Ok(parsed) = reqwest::Url::parse(cleaned) else {
        return String::new();
    };
    let host = parsed.host_str().unwrap_or("");
    let port_ok = parsed.port().is_none() || parsed.port() == Some(443);
    if parsed.scheme() != "https"
        || host.is_empty()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || !port_ok
        || host.parse::<std::net::IpAddr>().is_ok()
    {
        return String::new();
    }
    parsed.to_string()
}

fn extract_router_data(html: &str) -> Result<Value, String> {
    let start = html
        .find("_ROUTER_DATA")
        .ok_or_else(|| "hg_rank: 页面未包含路由数据".to_string())?;
    let bytes = html.as_bytes();
    let mut first = start;
    while first < bytes.len() && bytes[first] != b'{' {
        first += 1;
    }
    if first >= bytes.len() {
        return Err("hg_rank: 路由数据格式异常".to_string());
    }
    let mut depth: i32 = 0;
    let mut in_quote = false;
    let mut escaped = false;
    for index in first..bytes.len() {
        let ch = bytes[index];
        if in_quote {
            if escaped {
                escaped = false;
            } else if ch == b'\\' {
                escaped = true;
            } else if ch == b'"' {
                in_quote = false;
            }
            continue;
        }
        match ch {
            b'"' => in_quote = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    let slice = &html[first..=index];
                    return serde_json::from_str(slice)
                        .map_err(|_| "hg_rank: 路由 JSON 解析失败".to_string());
                }
            }
            _ => {}
        }
    }
    Err("hg_rank: 路由数据不完整".to_string())
}

fn parse_rank_page_data(
    router_data: &Value,
    board: RankBoardDef,
    requested_page: i64,
) -> Result<RankPage, String> {
    let loader_data = router_data
        .get("loaderData")
        .and_then(Value::as_object)
        .ok_or_else(|| "hg_rank: 榜单页面缺少路由数据".to_string())?;
    let page_obj = loader_data
        .values()
        .find(|value| {
            value
                .get("content")
                .and_then(|content| content.get("rankList"))
                .and_then(Value::as_array)
                .is_some()
        })
        .ok_or_else(|| "hg_rank: 榜单页面未找到榜单数据".to_string())?;
    let content = page_obj
        .get("content")
        .ok_or_else(|| "hg_rank: 榜单数据节点缺失".to_string())?;
    let rank_list = content
        .get("rankList")
        .and_then(Value::as_array)
        .ok_or_else(|| "hg_rank: 榜单列表字段缺失".to_string())?;

    let updated_text = rank_text(&json_str(page_obj, "updatedText"), 120);
    let pagination = content.get("pagination");
    let page_num = pagination
        .map(|value| json_i64(value, "pageNum"))
        .filter(|&value| value > 0)
        .or_else(|| {
            let value = json_i64(page_obj, "pageNum");
            (value > 0).then_some(value)
        })
        .unwrap_or(requested_page)
        .clamp(1, RANK_MAX_PAGE);
    let total_pages = pagination
        .map(|value| json_i64(value, "totalPages"))
        .filter(|&value| value > 0)
        .unwrap_or(page_num)
        .max(page_num)
        .min(RANK_MAX_PAGE);

    let mut seen = HashSet::new();
    let mut items = Vec::with_capacity(rank_list.len());
    for (index, row) in rank_list.iter().enumerate() {
        let series_id = ["seriesId", "id"]
            .into_iter()
            .map(|key| json_str(row, key).trim().to_string())
            .find(|value| is_numeric_id(value));
        let Some(series_id) = series_id else {
            continue;
        };
        if !seen.insert(series_id.clone()) {
            continue;
        }
        let title = rank_text(&json_str(row, "title"), 100);
        if title.is_empty() {
            continue;
        }
        let rank = {
            let value = json_i64(row, "rank");
            if value > 0 {
                value
            } else {
                (page_num - 1) * 20 + index as i64 + 1
            }
        };
        let reservation_only = row
            .get("reservationOnly")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let episode_count = json_i64(row, "episodeCount").max(0);
        let status_tags = rank_string_vec(row, "statusTags", 4, 24);
        let tags = rank_string_vec(row, "tags", 5, 36);
        let description = rank_text(&json_str(row, "description"), 400);
        let cover = valid_remote_cover(&json_str(row, "cover"));
        let primary_metric_text = [
            rank_text(&json_str(row, "primaryMetricText"), 40),
            rank_text(&json_str(row, "heatText"), 40),
            rank_text(&json_str(row, "scoreText"), 40),
        ]
        .into_iter()
        .find(|value| !value.is_empty())
        .unwrap_or_default();
        let score_text = rank_text(&json_str(row, "scoreText"), 24);
        let favorite_text = rank_text(&json_str(row, "favoriteText"), 32);
        let like_text = rank_text(&json_str(row, "likeText"), 32);
        let category = tags.first().cloned().into_iter().collect();
        items.push(RankItem {
            rank,
            series: SeriesItem {
                series_id,
                title,
                episode_cnt: episode_count,
                cover,
                abstract_: description,
                category,
                tags: tags.clone(),
                play_cnt: 0,
                score: score_text.clone(),
                copyright: String::new(),
                vid: String::new(),
                duration: 0,
                today: false,
            },
            primary_metric_text,
            score_text,
            favorite_text,
            like_text,
            status_tags,
            tags,
            reservation_only,
        });
    }

    Ok(RankPage {
        board_id: board.id.to_string(),
        board_title: board.title.to_string(),
        updated_text,
        page_num,
        total_pages,
        boards: all_rank_boards(),
        items,
    })
}

fn parse_filter_groups(data: &Value) -> Vec<FilterGroup> {
    let rows = data
        .get("selector_rows")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    let mut groups = Vec::new();
    for row in &rows {
        let Some(obj) = row.as_object() else {
            continue;
        };
        let row_type = obj.get("type").map(value_to_string).unwrap_or_default();
        let row_name = obj.get("row_name").map(value_to_string).unwrap_or_default();
        let selection_type = obj
            .get("selection_type")
            .map(value_to_string)
            .unwrap_or_default();
        let mut items = Vec::new();
        if let Some(list) = obj.get("items").and_then(|value| value.as_array()) {
            for item in list {
                let Some(entry) = item.as_object() else {
                    continue;
                };
                let id = entry
                    .get("selector_item_id")
                    .map(value_to_string)
                    .unwrap_or_default();
                let name = entry
                    .get("show_name")
                    .map(value_to_string)
                    .unwrap_or_default();
                if id.trim().is_empty() || name.trim().is_empty() {
                    continue;
                }
                items.push(FilterOption {
                    id: id.trim().to_string(),
                    name: name.trim().to_string(),
                });
            }
        }
        if !items.is_empty() {
            groups.push(FilterGroup {
                row_type,
                row_name,
                selection_type,
                items,
            });
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_helper_number_prefix() {
        assert!(has_number_prefix_unit("12.3万播放"));
        assert!(!has_number_prefix_unit("都市"));
        assert!(!has_number_prefix_unit("100集"));
    }

    #[test]
    fn parses_selector_panel_filter_groups() {
        let data = json!({
            "selector_rows": [
                {
                    "type": "category_dim_theme",
                    "row_name": "题材",
                    "selection_type": "1",
                    "items": [
                        {"selector_item_id": "1001", "show_name": "都市"},
                        {"selector_item_id": 1002, "show_name": "古装"},
                        {"selector_item_id": "", "show_name": "无效"},
                        {"selector_item_id": "1003", "show_name": "  "}
                    ]
                },
                {
                    "type": "category_dim_role",
                    "row_name": "角色",
                    "selection_type": "1",
                    "items": []
                }
            ]
        });
        let groups = parse_filter_groups(&data);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].row_type, "category_dim_theme");
        assert_eq!(groups[0].row_name, "题材");
        assert_eq!(groups[0].selection_type, "1");
        assert_eq!(groups[0].items.len(), 2);
        assert_eq!(groups[0].items[0].id, "1001");
        assert_eq!(groups[0].items[0].name, "都市");
        assert_eq!(groups[0].items[1].id, "1002");
        assert_eq!(groups[0].items[1].name, "古装");
    }

    #[test]
    fn extracts_router_data_from_script() {
        let html = r#"<html><script>window._ROUTER_DATA = {"loaderData":{"rank_hot":{"content":{"rankList":[]}}}};</script></html>"#;
        let data = extract_router_data(html).expect("router data");
        assert!(data.get("loaderData").is_some());
        assert!(extract_router_data("<html></html>").is_err());
    }

    #[test]
    fn rejects_unknown_rank_board() {
        assert!(find_rank_board("unknown-board").is_err());
        assert_eq!(find_rank_board("").expect("default board").id, "hot-drama");
        assert_eq!(all_rank_boards().len(), 10);
    }

    #[test]
    fn parses_rank_page_items_and_pagination() {
        let router = json!({
            "loaderData": {
                "rank_hot-drama": {
                    "updatedText": "10月1日已更新",
                    "content": {
                        "pagination": {"pageNum": 2, "totalPages": 10},
                        "rankList": [
                            {
                                "seriesId": "7724346383913716798",
                                "rank": 21,
                                "title": "觉醒伪神",
                                "cover": "https://p6-novel.byteimg.com/cover.image",
                                "episodeCount": 80,
                                "primaryMetricText": "8481万热度",
                                "scoreText": "9.1",
                                "favoriteText": "72.9万收藏",
                                "likeText": "292.9万点赞",
                                "statusTags": ["新剧"],
                                "tags": ["漫剧", "奇幻"],
                                "description": "测试简介",
                                "reservationOnly": false
                            },
                            {
                                "id": "7724346383913716799",
                                "title": "预约新剧",
                                "cover": "javascript:alert(1)",
                                "reservationOnly": true,
                                "tags": ["都市"]
                            },
                            {"id": "bad-id", "title": "忽略非数字"},
                            {"id": "7724346383913716798", "title": "忽略重复"},
                            {"id": "7724346383913716800", "title": " "}
                        ]
                    }
                }
            }
        });
        let board = find_rank_board("hot-drama").expect("board");
        let page = parse_rank_page_data(&router, board, 2).expect("rank page");
        assert_eq!(page.board_id, "hot-drama");
        assert_eq!(page.board_title, "热播榜");
        assert_eq!(page.updated_text, "10月1日已更新");
        assert_eq!(page.page_num, 2);
        assert_eq!(page.total_pages, 10);
        assert_eq!(page.boards.len(), 10);
        assert_eq!(page.items.len(), 2);

        let first = &page.items[0];
        assert_eq!(first.rank, 21);
        assert_eq!(first.series.series_id, "7724346383913716798");
        assert_eq!(first.series.title, "觉醒伪神");
        assert_eq!(first.series.episode_cnt, 80);
        assert_eq!(first.primary_metric_text, "8481万热度");
        assert_eq!(first.score_text, "9.1");
        assert_eq!(first.favorite_text, "72.9万收藏");
        assert_eq!(first.status_tags, vec!["新剧"]);
        assert_eq!(first.tags, vec!["漫剧", "奇幻"]);
        assert_eq!(first.series.category, vec!["漫剧"]);
        assert!(!first.reservation_only);
        assert!(first.series.cover.starts_with("https://"));

        let second = &page.items[1];
        assert_eq!(second.rank, 22);
        assert!(second.reservation_only);
        assert!(second.series.cover.is_empty());
    }

    #[tokio::test]
    #[ignore]
    async fn live_search_detail_play() {
        let dir = std::env::temp_dir().join("hongguo-desktop-live-test");
        let _ = std::fs::remove_dir_all(&dir);
        let client = HongguoClient::new(&dir);
        let page = client.search("总裁", 5, 0).await.expect("search");
        assert!(!page.items.is_empty(), "search should return items");
        let first = &page.items[0];
        println!("search first: {} {}", first.series_id, first.title);
        let detail = client.detail(&first.series_id).await.expect("detail");
        assert!(!detail.episodes.is_empty(), "detail should return episodes");
        println!(
            "detail: {} episodes={}",
            detail.meta.title,
            detail.episodes.len()
        );
        let ep = detail
            .episodes
            .iter()
            .find(|e| !e.vid.is_empty())
            .expect("episode vid");
        let play = client.play(&ep.vid, Some("best")).await.expect("play");
        println!(
            "play: definition={} codec={} encrypt={} key={} url_host={}",
            play.definition,
            play.codec,
            play.encrypt,
            play.content_key.is_some(),
            reqwest::Url::parse(&play.url)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.to_string()))
                .unwrap_or_default()
        );
        let home = client
            .home_feed("short_play", false, 12, 0, None)
            .await
            .expect("home");
        assert!(!home.items.is_empty(), "home should return items");
        println!(
            "home first: {} {}",
            home.items[0].series_id, home.items[0].title
        );
    }
}
