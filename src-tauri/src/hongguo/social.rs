use crate::account::store::AccountCredentials;
use crate::cover::normalize_cover_url;
use crate::hongguo::client::{clean_url, HongguoClient};
use crate::hongguo::crypto::random_uuid_v4;
use crate::hongguo::models::{
    CommentUser, DanmakuItem, DanmakuPage, RecommendFeed, ReplyItem, ReplyPage, ReviewItem,
    ReviewPage, ReviewSummaryPoint, SeasonItem, SeriesItem,
};
use crate::hongguo::signer::{now_ms, process_state, sign_v3_request};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, CONTENT_TYPE, USER_AGENT};
use reqwest::Method;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::time::Duration;

const API_ORIGIN: &str = "https://api5-normal-sinfonlinea.fqnovel.com";
const APP_UA: &str =
    "com.phoenix.read/73932 (Linux; U; Android 16; zh_CN; 25053RT47C; Build/BP2A.250605.031.A3)";
const DEFAULT_DEVICE_ID: &str = "1905892595378490";
const DEFAULT_INSTALL_ID: &str = "1905892595382586";
const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;
const MAX_COMMENT_LIMIT: usize = 4000;
const MAX_IMAGE_COUNT: usize = 9;
const MAX_REVIEW_PAGE_SIZE: i64 = 20;
const MAX_REPLY_PAGE_SIZE: i64 = 20;
const MAX_DANMAKU_PAGE_SIZE: i64 = 90;
const MAX_DANMAKU_REQUESTS: usize = 8;
const MAX_DANMAKU_WINDOW_MS: i64 = 120_000;
const DANMAKU_CURSOR_GUARD: usize = 8;

const PATH_REVIEWS: &str = "/novel/commentapi/comment/list/";
const PATH_COMMENT_ADD: &str = "/novel/commentapi/comment/add/v1/";
const PATH_REPLY_ADD: &str = "/novel/commentapi/reply/add/v1/";
const PATH_REPLY_LIST: &str = "/novel/commentapi/reply/list/";
const PATH_DO_ACTION: &str = "/novel/commentapi/comment/do_action/v1/";
const PATH_PLAN: &str = "/reading/bookapi/plan/v1/";

const SHOW_TYPE_SERIES_SEASONS: i64 = 547;
const SHOW_TYPE_RECOMMEND: i64 = 160;
const SHOW_TYPE_FALLBACK_RECOMMEND: i64 = 401;

#[derive(Clone)]
struct RequestIdentity {
    device_id: String,
    install_id: String,
    cdid: Option<String>,
    cookie: Option<String>,
}

impl RequestIdentity {
    fn anonymous(device_id: &str, install_id: &str, cdid: &str) -> Self {
        Self {
            device_id: fallback_identity_value(device_id, DEFAULT_DEVICE_ID),
            install_id: fallback_identity_value(install_id, DEFAULT_INSTALL_ID),
            cdid: Some(cdid.to_string()).filter(|value| !value.is_empty()),
            cookie: None,
        }
    }

    fn account(creds: &AccountCredentials) -> Self {
        Self {
            device_id: fallback_identity_value(&creds.device_id, DEFAULT_DEVICE_ID),
            install_id: fallback_identity_value(&creds.install_id, DEFAULT_INSTALL_ID),
            cdid: None,
            cookie: Some(creds.cookie.trim().to_string()).filter(|value| !value.is_empty()),
        }
    }

    fn device_params(&self) -> Vec<(String, String)> {
        let mut params = vec![
            ("iid".into(), self.install_id.clone()),
            ("device_id".into(), self.device_id.clone()),
            ("ac".into(), "wifi".into()),
            ("channel".into(), "update_64".into()),
            ("aid".into(), "8662".into()),
            ("app_name".into(), "novelread".into()),
        ];
        if let Some(cdid) = self.cdid.as_deref() {
            params.push(("cdid".into(), cdid.into()));
        }
        params.extend([
            ("version_code".into(), "73932".into()),
            ("version_name".into(), "7.3.9.32".into()),
            ("device_platform".into(), "android".into()),
            ("os".into(), "android".into()),
            ("ssmix".into(), "a".into()),
            ("device_type".into(), "25053RT47C".into()),
            ("device_brand".into(), "Redmi".into()),
            ("language".into(), "zh".into()),
            ("os_api".into(), "36".into()),
            ("os_version".into(), "16".into()),
            ("manifest_version_code".into(), "73932".into()),
            ("resolution".into(), "1280*2772".into()),
            ("dpi".into(), "520".into()),
            ("update_version_code".into(), "73932".into()),
            ("host_abi".into(), "arm64-v8a".into()),
            ("dragon_device_type".into(), "phone".into()),
            ("pv_player".into(), "73932".into()),
            ("compliance_status".into(), "0".into()),
            ("need_personal_recommend".into(), "1".into()),
            ("player_so_load".into(), "1".into()),
            ("is_android_pad_screen".into(), "0".into()),
        ]);
        params
    }
}

fn fallback_identity_value(value: &str, fallback: &str) -> String {
    if value.trim().is_empty() {
        fallback.to_string()
    } else {
        value.trim().to_string()
    }
}

fn shark_param() -> Value {
    json!({
        "enter_from": "ShortSeriesActivity",
        "previous_page": "MainFragmentActivity",
        "page_list": "MainFragmentActivity,ShortSeriesActivity",
    })
}

#[derive(Clone, Copy)]
struct CommentHeaders {
    source: i32,
    channel: i32,
}

struct AddCommentPayload<'a> {
    commit_source: i32,
    text: &'a str,
    group_id: &'a str,
    group_type: i32,
    data_type: i32,
    comment_type: i32,
    score: i64,
    reply_to_comment_id: Option<&'a str>,
    reply_to_user_id: Option<&'a str>,
    book_id: &'a str,
    video_id: Option<&'a str>,
}

pub struct SocialClient {
    http: reqwest::Client,
}

impl Default for SocialClient {
    fn default() -> Self {
        Self::new()
    }
}

impl SocialClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http }
    }

    async fn read_identity(
        &self,
        client: &HongguoClient,
        creds: Option<&AccountCredentials>,
    ) -> Result<RequestIdentity, String> {
        if let Some(creds) = creds {
            let identity = RequestIdentity::account(creds);
            if identity.cookie.is_some() {
                return Ok(identity);
            }
        }
        let device = client.identity().await?;
        Ok(RequestIdentity::anonymous(
            &device.device_id,
            &device.iid,
            &device.cdid,
        ))
    }

    fn write_identity(
        &self,
        creds: Option<&AccountCredentials>,
        action: &str,
    ) -> Result<RequestIdentity, String> {
        let Some(creds) = creds else {
            return Err(format!("请先扫码登录红果账号后再{}", action));
        };
        let identity = RequestIdentity::account(creds);
        if identity.cookie.is_none() {
            return Err(format!("请先扫码登录红果账号后再{}", action));
        }
        Ok(identity)
    }

    #[allow(clippy::too_many_arguments)]
    async fn request_json(
        &self,
        identity: &RequestIdentity,
        method: Method,
        path: &str,
        extra_params: Vec<(String, String)>,
        body: Option<&Value>,
        comment: Option<CommentHeaders>,
    ) -> Result<Value, String> {
        let body_bytes = match body {
            Some(value) => Some(
                serde_json::to_vec(value).map_err(|err| format!("评论请求序列化失败：{}", err))?,
            ),
            None => None,
        };
        let mut params = identity.device_params();
        params.extend(extra_params);
        let base_url = format!("{API_ORIGIN}{path}");
        let signed = sign_v3_request(
            &base_url,
            &params,
            body_bytes.as_deref(),
            now_ms(),
            process_state(),
        )?;
        let mut headers = HeaderMap::new();
        for (key, value) in &signed.headers {
            let name = HeaderName::from_bytes(key.as_bytes())
                .map_err(|_| "评论请求头生成失败".to_string())?;
            let header_value =
                HeaderValue::from_str(value).map_err(|_| "评论请求头生成失败".to_string())?;
            headers.insert(name, header_value);
        }
        headers.insert(USER_AGENT, HeaderValue::from_static(APP_UA));
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Some(cookie) = identity.cookie.as_deref() {
            let value = HeaderValue::from_str(cookie)
                .map_err(|_| "账号登录状态异常，请重新登录红果账号".to_string())?;
            headers.insert(HeaderName::from_static("cookie"), value);
        }
        if let Some(comment) = comment {
            headers.insert(
                HeaderName::from_static("lc"),
                HeaderValue::from_static("101"),
            );
            headers.insert(
                HeaderName::from_static("comment-source"),
                HeaderValue::from_str(&comment.source.to_string())
                    .map_err(|_| "评论请求头生成失败".to_string())?,
            );
            headers.insert(
                HeaderName::from_static("server-channel"),
                HeaderValue::from_str(&comment.channel.to_string())
                    .map_err(|_| "评论请求头生成失败".to_string())?,
            );
            headers.insert(
                HeaderName::from_static("x-xs-from-web"),
                HeaderValue::from_static("0"),
            );
            headers.insert(
                HeaderName::from_static("sdk-version"),
                HeaderValue::from_static("2"),
            );
        }
        let mut request = self
            .http
            .request(method, &signed.url)
            .timeout(Duration::from_secs(18))
            .headers(headers);
        if let Some(bytes) = body_bytes {
            request = request.body(bytes);
        }
        let response = request
            .send()
            .await
            .map_err(|err| format!("评论服务请求失败：{}", err))?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(format!("评论服务返回 HTTP {}", status));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|err| format!("读取评论服务响应失败：{}", err))?;
        if bytes.len() > MAX_RESPONSE_BYTES {
            return Err("评论服务响应体过大".to_string());
        }
        let text = String::from_utf8_lossy(&bytes);
        if text.trim().is_empty() {
            return Err("评论服务返回空响应，请稍后重试".to_string());
        }
        let root: Value =
            serde_json::from_str(text.trim()).map_err(|_| "评论服务返回格式异常".to_string())?;
        ensure_api_ok(&root)?;
        Ok(root)
    }

    pub async fn reviews(
        &self,
        client: &HongguoClient,
        creds: Option<&AccountCredentials>,
        series_id: &str,
        cursor: &str,
        sort: i32,
    ) -> Result<ReviewPage, String> {
        let series_id = validate_id(series_id, "短剧 ID")?;
        let cursor = validate_cursor(cursor)?;
        let sort = if sort == 0 { 0 } else { 1 };
        let identity = self.read_identity(client, creds).await?;
        let body = json!({
            "comment_source": 1,
            "server_channel": 34,
            "group_id": series_id,
            "group_type": 1,
            "comment_type": 2,
            "count": MAX_REVIEW_PAGE_SIZE,
            "cursor": cursor,
            "sort": sort,
            "business_param": {
                "book_id": series_id,
                "need_count": cursor.is_empty(),
            },
        });
        let path = format!("{PATH_REVIEWS}{series_id}/v1/");
        let root = self
            .request_json(
                &identity,
                Method::POST,
                &path,
                Vec::new(),
                Some(&body),
                Some(CommentHeaders {
                    source: 1,
                    channel: 34,
                }),
            )
            .await?;
        let data = root.get("data").unwrap_or(&Value::Null);
        Ok(parse_review_page(data, series_id, sort))
    }

    pub async fn add_review(
        &self,
        client: &HongguoClient,
        creds: Option<&AccountCredentials>,
        series_id: &str,
        score: i64,
        text: &str,
    ) -> Result<ReviewItem, String> {
        let _ = client;
        let series_id = validate_id(series_id, "短剧 ID")?;
        if !(1..=10).contains(&score) {
            return Err("剧评评分必须在 1 到 10 分之间".to_string());
        }
        let text = normalize_text(text)?;
        let identity = self.write_identity(creds, "发布剧评")?;
        let payload = AddCommentPayload {
            commit_source: 12,
            text: &text,
            group_id: series_id,
            group_type: 1,
            data_type: 2,
            comment_type: 2,
            score,
            reply_to_comment_id: None,
            reply_to_user_id: None,
            book_id: series_id,
            video_id: Some(""),
        };
        let body = build_add_payload(&payload);
        let root = self
            .request_json(
                &identity,
                Method::POST,
                PATH_COMMENT_ADD,
                Vec::new(),
                Some(&body),
                Some(CommentHeaders {
                    source: 501,
                    channel: 34,
                }),
            )
            .await?;
        let data = root.get("data").unwrap_or(&Value::Null);
        let fallback_id = value_str(data, &["comment_id"]);
        let info = data.get("comment_info").unwrap_or(&Value::Null);
        Ok(map_review_comment(
            info,
            &fallback_id,
            &text,
            score,
            &CommentUser {
                id: String::new(),
                name: "我".to_string(),
                avatar_url: String::new(),
            },
        ))
    }

    pub async fn replies(
        &self,
        client: &HongguoClient,
        creds: Option<&AccountCredentials>,
        series_id: &str,
        comment_id: &str,
        cursor: &str,
    ) -> Result<ReplyPage, String> {
        let series_id = validate_id(series_id, "短剧 ID")?;
        let comment_id = validate_id(comment_id, "剧评 ID")?;
        let cursor = validate_cursor(cursor)?;
        let identity = self.read_identity(client, creds).await?;
        let body = json!({
            "comment_source": 501,
            "server_channel": 34,
            "comment_id": comment_id,
            "comment_type": 2,
            "group_id": series_id,
            "group_type": 1,
            "count": MAX_REPLY_PAGE_SIZE,
            "cursor": cursor,
            "aid": 8662,
            "compliance_status": 0,
            "business_param": {
                "book_id": series_id,
                "need_count": cursor.is_empty(),
                "real_level": 2,
            },
        });
        let path = format!("{PATH_REPLY_LIST}{comment_id}/v1");
        let root = self
            .request_json(
                &identity,
                Method::POST,
                &path,
                Vec::new(),
                Some(&body),
                Some(CommentHeaders {
                    source: 501,
                    channel: 34,
                }),
            )
            .await?;
        let data = root.get("data").unwrap_or(&Value::Null);
        Ok(parse_reply_page(data, comment_id))
    }

    pub async fn add_reply(
        &self,
        client: &HongguoClient,
        creds: Option<&AccountCredentials>,
        series_id: &str,
        comment_id: &str,
        reply_to_user_id: Option<&str>,
        text: &str,
    ) -> Result<ReplyItem, String> {
        let _ = client;
        let series_id = validate_id(series_id, "短剧 ID")?;
        let comment_id = validate_id(comment_id, "剧评 ID")?;
        let text = normalize_text(text)?;
        let reply_to_user_id = reply_to_user_id
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let identity = self.write_identity(creds, "回复剧评")?;
        let payload = AddCommentPayload {
            commit_source: 9,
            text: &text,
            group_id: series_id,
            group_type: 1,
            data_type: 2,
            comment_type: 2,
            score: 0,
            reply_to_comment_id: Some(comment_id),
            reply_to_user_id,
            book_id: series_id,
            video_id: None,
        };
        let body = build_add_payload(&payload);
        let root = self
            .request_json(
                &identity,
                Method::POST,
                PATH_REPLY_ADD,
                Vec::new(),
                Some(&body),
                Some(CommentHeaders {
                    source: 501,
                    channel: 34,
                }),
            )
            .await?;
        let data = root.get("data").unwrap_or(&Value::Null);
        let fallback_id = value_str(data, &["reply_id"]);
        let record = data.get("reply").unwrap_or(&Value::Null);
        Ok(map_created_reply(
            record,
            comment_id,
            &text,
            reply_to_user_id.unwrap_or(""),
            &fallback_id,
        ))
    }

    pub async fn set_review_like(
        &self,
        client: &HongguoClient,
        creds: Option<&AccountCredentials>,
        series_id: &str,
        review_id: &str,
        liked: bool,
    ) -> Result<(), String> {
        let _ = client;
        self.set_like(creds, series_id, review_id, 2, liked).await
    }

    pub async fn set_reply_like(
        &self,
        client: &HongguoClient,
        creds: Option<&AccountCredentials>,
        series_id: &str,
        reply_id: &str,
        liked: bool,
    ) -> Result<(), String> {
        let _ = client;
        self.set_like(creds, series_id, reply_id, 8, liked).await
    }

    async fn set_like(
        &self,
        creds: Option<&AccountCredentials>,
        series_id: &str,
        object_id: &str,
        object_type: i32,
        liked: bool,
    ) -> Result<(), String> {
        let series_id = validate_id(series_id, "短剧 ID")?;
        let object_id = validate_id(object_id, "评论 ID")?;
        let identity = self.write_identity(creds, if liked { "点赞" } else { "取消点赞" })?;
        let body = json!({
            "object_id": object_id,
            "object_type": object_type,
            "action_type": if liked { 8 } else { 9 },
            "comment_type": 4,
            "aid": 8662,
            "business_param": {
                "book_id": series_id,
                "shark_param": shark_param(),
            },
        });
        self.request_json(
            &identity,
            Method::POST,
            PATH_DO_ACTION,
            Vec::new(),
            Some(&body),
            Some(CommentHeaders {
                source: 501,
                channel: 34,
            }),
        )
        .await?;
        Ok(())
    }

    pub async fn danmaku(
        &self,
        client: &HongguoClient,
        creds: Option<&AccountCredentials>,
        series_id: &str,
        vid: &str,
        start_offset_ms: i64,
        window_ms: i64,
    ) -> Result<DanmakuPage, String> {
        let series_id = validate_id(series_id, "短剧 ID")?;
        let vid = validate_id(vid, "视频 ID")?;
        let start_ms = start_offset_ms.max(0);
        let duration_ms = window_ms.clamp(1_000, MAX_DANMAKU_WINDOW_MS);
        let end_ms = start_ms.saturating_add(duration_ms);
        let identity = self.read_identity(client, creds).await?;
        let path = format!("{PATH_REVIEWS}{vid}/v1/");
        let mut cursor = String::new();
        let mut seen_cursors = HashSet::new();
        let mut seen_ids = HashSet::new();
        let mut items = Vec::new();
        let mut has_more = false;
        for _ in 0..MAX_DANMAKU_REQUESTS {
            if !cursor.is_empty() && !seen_cursors.insert(cursor.clone()) {
                break;
            }
            if seen_cursors.len() >= DANMAKU_CURSOR_GUARD {
                break;
            }
            let body = json!({
                "comment_source": 601,
                "server_channel": 1000,
                "group_id": vid,
                "group_type": 30,
                "comment_type": 20,
                "sort": 1,
                "count": MAX_DANMAKU_PAGE_SIZE,
                "cursor": cursor,
                "business_param": {
                    "book_id": series_id,
                    "start_offset_time": start_ms,
                    "playlet_item_duration": duration_ms,
                },
            });
            let root = self
                .request_json(
                    &identity,
                    Method::POST,
                    &path,
                    Vec::new(),
                    Some(&body),
                    Some(CommentHeaders {
                        source: 601,
                        channel: 1000,
                    }),
                )
                .await?;
            let data = root.get("data").unwrap_or(&Value::Null);
            let records = data
                .get("data_list")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            for record in records {
                let comment = record.get("comment").unwrap_or(record);
                let common = comment.get("common").unwrap_or(&Value::Null);
                if value_str(common, &["status"]) != "1" {
                    continue;
                }
                let group_id = value_str(common, &["group_id"]);
                if !group_id.is_empty() && group_id != vid {
                    continue;
                }
                let Some(item) = map_comment(comment, "1", vid) else {
                    continue;
                };
                if !seen_ids.insert(item.id.clone()) {
                    continue;
                }
                let offset_ms =
                    value_i64(comment.get("expand").unwrap_or(&Value::Null), "offset_time");
                if offset_ms < start_ms || offset_ms > end_ms {
                    continue;
                }
                items.push(DanmakuItem {
                    id: item.id,
                    text: item.text,
                    offset_ms,
                });
            }
            let info = data.get("common_list_info").unwrap_or(&Value::Null);
            has_more = value_bool(info, "has_more");
            cursor = value_str(info, &["cursor"]);
            if !has_more || cursor.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
        }
        items.sort_by(|left, right| {
            left.offset_ms
                .cmp(&right.offset_ms)
                .then_with(|| left.id.cmp(&right.id))
        });
        Ok(DanmakuPage {
            items,
            next_offset_ms: end_ms.saturating_add(1),
            has_more,
        })
    }

    async fn plan_cells(
        &self,
        client: &HongguoClient,
        series_id: &str,
        from: &str,
        filter: bool,
    ) -> Result<(String, Vec<Value>), String> {
        let series_id = validate_id(series_id, "短剧 ID")?;
        let device = client.identity().await?;
        let identity = RequestIdentity::anonymous(&device.device_id, &device.iid, &device.cdid);
        let mut extra = vec![
            ("book_id".to_string(), series_id.to_string()),
            ("from".to_string(), from.to_string()),
            ("scene".to_string(), "10".to_string()),
            ("session_uuid".to_string(), random_uuid_v4()),
            ("user_is_login".to_string(), "0".to_string()),
        ];
        if filter {
            extra.push(("filter_ids".to_string(), series_id.to_string()));
        }
        let root = match self
            .request_json(&identity, Method::GET, PATH_PLAN, extra, None, None)
            .await
        {
            Ok(root) => root,
            Err(err) if err == "暂无更多内容" => return Ok((String::new(), Vec::new())),
            Err(err) => return Err(err),
        };
        let session_id = value_str(&root, &["session_id"]);
        let data = root.get("data").unwrap_or(&Value::Null);
        if let Some(cells) = data.as_array() {
            return Ok((session_id, cells.clone()));
        }
        if let Some(cells) = data.get("cell_data").and_then(Value::as_array) {
            return Ok((session_id, cells.clone()));
        }
        Err("短剧推荐接口未返回有效内容".to_string())
    }

    pub async fn seasons(
        &self,
        client: &HongguoClient,
        series_id: &str,
    ) -> Result<Vec<SeasonItem>, String> {
        let (_, cells) = self
            .plan_cells(client, series_id, "single_col_same_ip_series", true)
            .await?;
        Ok(parse_seasons(&cells))
    }

    pub async fn recommendations(
        &self,
        client: &HongguoClient,
        series_id: &str,
    ) -> Result<RecommendFeed, String> {
        let (_, cells) = self
            .plan_cells(client, series_id, "select_panel_recommend", false)
            .await?;
        Ok(parse_recommendations(&cells, series_id))
    }
}

fn build_add_payload(payload: &AddCommentPayload<'_>) -> Value {
    let mut business = serde_json::Map::new();
    business.insert("book_id".to_string(), json!(payload.book_id));
    if let Some(video_id) = payload.video_id {
        business.insert("video_id".to_string(), json!(video_id));
    }
    business.insert("offset".to_string(), json!(0));
    business.insert("score".to_string(), json!(payload.score));
    business.insert("ignore_urge_rule".to_string(), json!(false));
    business.insert("has_aigc_content".to_string(), json!(false));
    business.insert("shark_param".to_string(), shark_param());
    let mut body = serde_json::Map::new();
    body.insert("commit_source".to_string(), json!(payload.commit_source));
    body.insert("text".to_string(), json!(payload.text));
    body.insert("group_id".to_string(), json!(payload.group_id));
    body.insert("group_type".to_string(), json!(payload.group_type));
    body.insert("data_type".to_string(), json!(payload.data_type));
    body.insert("comment_type".to_string(), json!(payload.comment_type));
    body.insert("score".to_string(), json!(payload.score));
    body.insert("aid".to_string(), json!(8662));
    if let Some(value) = payload.reply_to_comment_id {
        body.insert("reply_to_comment_id".to_string(), json!(value));
    }
    if let Some(value) = payload.reply_to_user_id {
        body.insert("reply_to_user_id".to_string(), json!(value));
    }
    body.insert("ignore_urge_rule".to_string(), json!(false));
    body.insert("has_aigc_content".to_string(), json!(false));
    body.insert("preset_text_id".to_string(), json!(""));
    body.insert("add_one_parent_id".to_string(), json!(""));
    body.insert("business_param".to_string(), Value::Object(business));
    Value::Object(body)
}

fn ensure_api_ok(root: &Value) -> Result<(), String> {
    let code = root
        .get("code")
        .map(value_to_i64)
        .or_else(|| root.get("status_code").map(value_to_i64))
        .unwrap_or(0);
    if code == 0 {
        return Ok(());
    }
    let base = root.get("base_resp").unwrap_or(&Value::Null);
    let message = {
        let top = value_str(root, &["message", "msg", "status_msg"]);
        if top.is_empty() {
            clean_error_message(&value_str(base, &["status_msg", "message", "msg"]))
        } else {
            clean_error_message(&top)
        }
    };
    let hint = if code == 101116 {
        "暂无更多内容".to_string()
    } else if code == 8 || code == 10010 || message.contains("登录") || message.contains("login")
    {
        "请先扫码登录红果账号".to_string()
    } else {
        let suffix = if message.is_empty() {
            String::new()
        } else {
            format!("：{}", message)
        };
        format!("评论服务暂不可用（错误码 {}）{}", code, suffix)
    };
    Err(hint)
}

fn clean_error_message(message: &str) -> String {
    let cleaned: String = message
        .chars()
        .filter(|ch| !ch.is_control())
        .take(80)
        .collect();
    cleaned.trim().to_string()
}

fn validate_id<'a>(value: &'a str, label: &str) -> Result<&'a str, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(format!("{}不能为空", label));
    }
    if value.len() > 120
        || !value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
    {
        return Err(format!("{}格式无效", label));
    }
    Ok(value)
}

fn validate_cursor(value: &str) -> Result<String, String> {
    let value = value.trim();
    if value.len() > 8192
        || value
            .chars()
            .any(|ch| ch == '\r' || ch == '\n' || ch == '\0')
    {
        return Err("评论游标无效".to_string());
    }
    Ok(value.to_string())
}

fn normalize_text(value: &str) -> Result<String, String> {
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
    let cleaned: String = normalized
        .chars()
        .filter(|ch| *ch == '\n' || *ch == '\t' || !ch.is_control())
        .collect();
    let cleaned = cleaned.trim().to_string();
    if cleaned.is_empty() {
        return Err("内容不能为空".to_string());
    }
    if cleaned.chars().count() > MAX_COMMENT_LIMIT {
        return Err(format!("内容不能超过 {} 字", MAX_COMMENT_LIMIT));
    }
    Ok(cleaned)
}

fn sanitize_text(value: &str) -> String {
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
    let cleaned: String = normalized
        .chars()
        .filter(|ch| *ch == '\n' || *ch == '\t' || !ch.is_control())
        .take(MAX_COMMENT_LIMIT)
        .collect();
    cleaned.trim().to_string()
}

fn value_to_i64(value: &Value) -> i64 {
    match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|v| v as i64))
            .unwrap_or(0),
        Value::String(text) => text
            .trim()
            .parse::<i64>()
            .unwrap_or_else(|_| text.trim().parse::<f64>().map(|v| v as i64).unwrap_or(0)),
        Value::Bool(flag) => i64::from(*flag),
        _ => 0,
    }
}

fn value_to_f64(value: &Value) -> f64 {
    match value {
        Value::Number(number) => number.as_f64().unwrap_or(0.0),
        Value::String(text) => text.trim().parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn value_str(value: &Value, keys: &[&str]) -> String {
    for key in keys {
        let Some(found) = value.get(*key) else {
            continue;
        };
        match found {
            Value::String(text) => return text.clone(),
            Value::Number(number) => return number.to_string(),
            Value::Bool(flag) => return flag.to_string(),
            _ => {}
        }
    }
    String::new()
}

fn value_i64(value: &Value, key: &str) -> i64 {
    value.get(key).map(value_to_i64).unwrap_or(0)
}

fn value_i64_any(value: &Value, keys: &[&str]) -> i64 {
    keys.iter()
        .find_map(|key| value.get(*key).map(value_to_i64).filter(|v| *v != 0))
        .unwrap_or(0)
}

fn value_f64_any(value: &Value, keys: &[&str]) -> f64 {
    keys.iter()
        .find_map(|key| value.get(*key).map(value_to_f64).filter(|v| *v != 0.0))
        .unwrap_or(0.0)
}

fn value_bool(value: &Value, key: &str) -> bool {
    match value.get(key) {
        Some(Value::Bool(flag)) => *flag,
        Some(Value::Number(number)) => number.as_i64().unwrap_or(0) != 0,
        Some(Value::String(text)) => {
            let text = text.trim();
            text == "1" || text.eq_ignore_ascii_case("true")
        }
        _ => false,
    }
}

fn comment_user_from(user_info: &Value, fallback: Option<&Value>) -> CommentUser {
    let base = user_info.get("base_info").unwrap_or(&Value::Null);
    let mut id = value_str(user_info, &["user_id", "id"]);
    if id.is_empty() {
        id = value_str(base, &["user_id", "id"]);
    }
    let mut name = value_str(user_info, &["user_name", "name"]);
    if name.is_empty() {
        name = value_str(base, &["user_name", "name"]);
    }
    let mut avatar = clean_url(&value_str(
        user_info,
        &["user_avatar", "avatar_url", "avatar"],
    ));
    if avatar.is_empty() {
        avatar = clean_url(&value_str(base, &["user_avatar", "avatar_url", "avatar"]));
    }
    if let Some(other) = fallback {
        if id.is_empty() {
            id = value_str(other, &["user_id", "id"]);
        }
        if name.is_empty() {
            name = value_str(other, &["user_name", "name"]);
        }
        if avatar.is_empty() {
            avatar = clean_url(&value_str(other, &["user_avatar", "avatar_url", "avatar"]));
        }
    }
    CommentUser {
        id,
        name: if name.is_empty() {
            "红果用户".to_string()
        } else {
            name
        },
        avatar_url: avatar,
    }
}

fn push_image_url(out: &mut Vec<String>, url: &str) {
    if out.len() >= MAX_IMAGE_COUNT {
        return;
    }
    let url = clean_url(url.trim());
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.len() > 1500 {
        return;
    }
    if !out.iter().any(|existing| existing == &url) {
        out.push(url);
    }
}

fn collect_image_entries(value: &Value, out: &mut Vec<String>) {
    let Some(entries) = value.as_array() else {
        return;
    };
    for entry in entries {
        if out.len() >= MAX_IMAGE_COUNT {
            break;
        }
        for key in [
            "web_url",
            "expand_web_url",
            "web_uri",
            "url",
            "download_url",
            "origin_url",
        ] {
            let candidate = value_str(entry, &[key]);
            if !candidate.is_empty() {
                push_image_url(out, &candidate);
                break;
            }
        }
    }
}

fn collect_images_from_container(container: &Value, out: &mut Vec<String>) {
    if out.len() >= MAX_IMAGE_COUNT || !container.is_object() {
        return;
    }
    let data_list = container.get("image_data_list").unwrap_or(&Value::Null);
    if let Some(entries) = data_list.get("image_data") {
        collect_image_entries(entries, out);
    }
    if out.len() >= MAX_IMAGE_COUNT {
        return;
    }
    if let Some(entries) = container.get("image_list") {
        collect_image_entries(entries, out);
    }
}

fn map_comment(
    comment: &Value,
    fallback_text: &str,
    fallback_group_id: &str,
) -> Option<ReviewItem> {
    let id = value_str(comment, &["comment_id", "id"]);
    if id.is_empty() {
        return None;
    }
    let common = comment.get("common").unwrap_or(&Value::Null);
    let content = common.get("content").unwrap_or(&Value::Null);
    let group_id = value_str(common, &["group_id"]);
    if !fallback_group_id.is_empty() && !group_id.is_empty() && group_id != fallback_group_id {
        return None;
    }
    let text_raw = value_str(content, &["text"]);
    let text = if text_raw.is_empty() {
        sanitize_text(fallback_text)
    } else {
        sanitize_text(&text_raw)
    };
    let mut images = Vec::new();
    collect_images_from_container(content, &mut images);
    collect_images_from_container(common, &mut images);
    collect_images_from_container(comment, &mut images);
    if let Some(expand) = comment.get("expand") {
        collect_images_from_container(expand, &mut images);
    }
    let status = value_str(common, &["status"]);
    let expand = comment.get("expand").unwrap_or(&Value::Null);
    let stat = comment.get("stat").unwrap_or(&Value::Null);
    let user_info = common.get("user_info").unwrap_or(&Value::Null);
    Some(ReviewItem {
        id,
        text,
        author: comment_user_from(user_info, None),
        created_at: value_i64_any(common, &["create_timestamp", "created_at", "create_time"])
            .max(0),
        score: value_i64(expand, "score").max(0),
        score_suffix: value_str(expand, &["score_suffix_text"]),
        like_count: value_i64(stat, "digg_count").max(0),
        reply_count: value_i64(stat, "reply_count").max(0),
        images,
        liked: status == "2"
            || value_bool(stat, "user_digged")
            || value_bool(comment, "user_digged"),
    })
}

fn map_review_comment(
    info: &Value,
    fallback_id: &str,
    fallback_text: &str,
    fallback_score: i64,
    fallback_author: &CommentUser,
) -> ReviewItem {
    let common = info.get("common").unwrap_or(&Value::Null);
    let content = common.get("content").unwrap_or(&Value::Null);
    let expand = info.get("expand").unwrap_or(&Value::Null);
    let stat = info.get("stat").unwrap_or(&Value::Null);
    let id = {
        let value = value_str(info, &["comment_id", "id"]);
        if value.is_empty() {
            fallback_id.to_string()
        } else {
            value
        }
    };
    let text = {
        let value = sanitize_text(&value_str(content, &["text"]));
        if value.is_empty() {
            sanitize_text(fallback_text)
        } else {
            value
        }
    };
    let user = comment_user_from(common.get("user_info").unwrap_or(&Value::Null), None);
    let author = if user.id.is_empty() && user.name == "红果用户" {
        fallback_author.clone()
    } else {
        user
    };
    let mut images = Vec::new();
    collect_images_from_container(content, &mut images);
    collect_images_from_container(common, &mut images);
    collect_images_from_container(info, &mut images);
    collect_images_from_container(expand, &mut images);
    let score = {
        let value = value_i64(expand, "score");
        if value > 0 {
            value
        } else {
            fallback_score
        }
    };
    ReviewItem {
        id,
        text,
        author,
        created_at: value_i64_any(common, &["create_timestamp", "created_at", "create_time"])
            .max(0),
        score: score.clamp(0, 10),
        score_suffix: value_str(expand, &["score_suffix_text"]),
        like_count: value_i64(stat, "digg_count").max(0),
        reply_count: value_i64(stat, "reply_count").max(0),
        images,
        liked: value_bool(stat, "user_digged") || value_bool(info, "user_digged"),
    }
}

fn parse_review_page(data: &Value, series_id: &str, sort: i32) -> ReviewPage {
    let records = data
        .get("data_list")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for record in records {
        if record.is_null() {
            continue;
        }
        let comment = record.get("comment").unwrap_or(record);
        let common = comment.get("common").unwrap_or(&Value::Null);
        let group_id = value_str(common, &["group_id"]);
        if !group_id.is_empty() && group_id != series_id {
            continue;
        }
        if value_str(common, &["status"]) != "1" {
            continue;
        }
        let content = common.get("content").unwrap_or(&Value::Null);
        let text = sanitize_text(&value_str(content, &["text"]));
        let mut images = Vec::new();
        collect_images_from_container(content, &mut images);
        if text.is_empty() && images.is_empty() {
            continue;
        }
        let Some(item) = map_comment(comment, "", series_id) else {
            continue;
        };
        if !seen.insert(item.id.clone()) {
            continue;
        }
        items.push(item);
    }
    if sort == 0 && items.len() > 1 {
        items.sort_by_key(|item| std::cmp::Reverse(item.created_at));
    }
    let info = data.get("common_list_info").unwrap_or(&Value::Null);
    let extra = data.get("extra").unwrap_or(&Value::Null);
    let ai = extra.get("ai_summary").unwrap_or(&Value::Null);
    let ai_summary = sanitize_text(&value_str(ai, &["overall_summary"]));
    let mut ai_summary_items = Vec::new();
    if let Some(entries) = ai.get("items").and_then(Value::as_array) {
        for entry in entries {
            let dimension = value_str(entry, &["dimension"]);
            let text = sanitize_text(&value_str(entry, &["sub_comment", "comment", "text"]));
            if text.is_empty() {
                continue;
            }
            ai_summary_items.push(ReviewSummaryPoint { dimension, text });
        }
    }
    let drama_score = {
        let value = value_f64_any(extra, &["credibility_score"]);
        if value > 0.0 {
            Some(value)
        } else {
            None
        }
    };
    let score_count = value_i64_any(extra, &["credibility_score_count"]).max(0);
    let total = value_i64_any(info, &["total"]).max(items.len() as i64);
    ReviewPage {
        items,
        cursor: value_str(info, &["cursor"]),
        has_more: value_bool(info, "has_more"),
        total,
        drama_score,
        score_count,
        ai_summary,
        ai_summary_items,
    }
}

fn map_reply_record(record: &Value, fallback_comment_id: &str) -> Option<ReplyItem> {
    let reply = record.get("reply").unwrap_or(&Value::Null);
    let common = record
        .get("Common")
        .or_else(|| record.get("common"))
        .unwrap_or(&Value::Null);
    let id = {
        let value = value_str(record, &["reply_id"]);
        if value.is_empty() {
            value_str(reply, &["reply_id"])
        } else {
            value
        }
    };
    if id.is_empty() {
        return None;
    }
    let comment_id = {
        let value = value_str(record, &["reply_to_comment_id"]);
        if value.is_empty() {
            let from_reply = value_str(reply, &["comment_id", "reply_to_comment_id"]);
            if from_reply.is_empty() {
                fallback_comment_id.to_string()
            } else {
                from_reply
            }
        } else {
            value
        }
    };
    let to_info = record.get("reply_to_user_info").unwrap_or(&Value::Null);
    let to_base = to_info.get("base_info").unwrap_or(&Value::Null);
    let reply_to_user_id = {
        let value = value_str(to_base, &["user_id"]);
        if value.is_empty() {
            let from_reply = value_str(reply, &["reply_to_user_id"]);
            if from_reply.is_empty() {
                value_str(to_info, &["user_id"])
            } else {
                from_reply
            }
        } else {
            value
        }
    };
    let reply_to_name = {
        let mut name = value_str(to_base, &["user_name", "name"]);
        if name.is_empty() {
            name = value_str(to_info, &["user_name", "name"]);
        }
        if name.is_empty() {
            name = value_str(record, &["reply_to_user_name"]);
        }
        name
    };
    let content = common
        .get("content")
        .filter(|value| value.is_object())
        .unwrap_or_else(|| reply.get("content").unwrap_or(&Value::Null));
    let text = sanitize_text(&value_str(content, &["text"]));
    let user_info = common.get("user_info").unwrap_or(&Value::Null);
    let reply_user = reply.get("user_info").unwrap_or(&Value::Null);
    let author = if user_info.as_object().is_some_and(|map| !map.is_empty()) {
        comment_user_from(user_info, Some(reply_user))
    } else {
        comment_user_from(reply_user, None)
    };
    let created_at = {
        let from_common = value_i64_any(common, &["create_timestamp", "created_at"]);
        if from_common > 0 {
            from_common
        } else {
            value_i64_any(reply, &["create_timestamp", "created_at"])
        }
    }
    .max(0);
    let like_count = {
        let from_record =
            value_i64_any(record.get("stat").unwrap_or(&Value::Null), &["digg_count"]);
        if from_record > 0 {
            from_record
        } else {
            value_i64_any(reply, &["digg_count", "like_count"])
        }
    }
    .max(0);
    let mut images = Vec::new();
    collect_images_from_container(reply.get("content").unwrap_or(&Value::Null), &mut images);
    if let Some(common_content) = common.get("content") {
        collect_images_from_container(common_content, &mut images);
    }
    collect_images_from_container(reply, &mut images);
    collect_images_from_container(common, &mut images);
    collect_images_from_container(record, &mut images);
    Some(ReplyItem {
        id,
        comment_id,
        reply_to_user_id,
        reply_to_name,
        text,
        author,
        created_at,
        like_count,
        images,
        liked: value_bool(record.get("stat").unwrap_or(&Value::Null), "user_digged")
            || value_bool(reply, "user_digged")
            || value_bool(record, "user_digged"),
    })
}

fn map_created_reply(
    record: &Value,
    fallback_comment_id: &str,
    fallback_text: &str,
    fallback_reply_to_user: &str,
    fallback_id: &str,
) -> ReplyItem {
    if record.is_object() && !record.as_object().is_some_and(|map| map.is_empty()) {
        if let Some(mut mapped) = map_reply_record(record, fallback_comment_id) {
            if mapped.id.is_empty() {
                mapped.id = fallback_id.to_string();
            }
            if mapped.text.is_empty() {
                mapped.text = sanitize_text(fallback_text);
            }
            if mapped.comment_id.is_empty() {
                mapped.comment_id = fallback_comment_id.to_string();
            }
            if mapped.reply_to_user_id.is_empty() {
                mapped.reply_to_user_id = fallback_reply_to_user.to_string();
            }
            if mapped.author.name.is_empty() || mapped.author.name == "红果用户" {
                mapped.author.name = "我".to_string();
            }
            return mapped;
        }
    }
    ReplyItem {
        id: fallback_id.to_string(),
        comment_id: fallback_comment_id.to_string(),
        reply_to_user_id: fallback_reply_to_user.to_string(),
        reply_to_name: String::new(),
        text: sanitize_text(fallback_text),
        author: CommentUser {
            id: String::new(),
            name: "我".to_string(),
            avatar_url: String::new(),
        },
        created_at: 0,
        like_count: 0,
        images: Vec::new(),
        liked: false,
    }
}

fn parse_reply_page(data: &Value, fallback_comment_id: &str) -> ReplyPage {
    let reply_records = data
        .get("reply_list")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let items_records = data
        .get("data_list")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let records = if !reply_records.is_empty() {
        reply_records
    } else {
        items_records
    };
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for record in records {
        if record.is_null() {
            continue;
        }
        let Some(item) = map_reply_record(record, fallback_comment_id) else {
            continue;
        };
        if item.text.is_empty() && item.images.is_empty() {
            continue;
        }
        if !seen.insert(item.id.clone()) {
            continue;
        }
        items.push(item);
    }
    let list_info = data.get("comment_list_info").unwrap_or(&Value::Null);
    let common_info = data.get("common_list_info").unwrap_or(&Value::Null);
    let info = if value_i64_any(list_info, &["total"]) > 0
        || !value_str(list_info, &["cursor"]).is_empty()
        || value_bool(list_info, "has_more")
    {
        list_info
    } else {
        common_info
    };
    let total = value_i64_any(info, &["total"]).max(items.len() as i64);
    ReplyPage {
        items,
        cursor: value_str(info, &["cursor"]),
        has_more: value_bool(info, "has_more"),
        total,
    }
}

fn rows_from_cell(cell: &Value) -> Vec<Value> {
    if let Some(rows) = cell.get("video_data").and_then(Value::as_array) {
        return rows.clone();
    }
    if let Some(rows) = cell.get("cell_data").and_then(Value::as_array) {
        return rows.clone();
    }
    Vec::new()
}

fn normalized_cover(row: &Value) -> String {
    const KEYS: &[&str] = &[
        "series_cover_url",
        "series_cover",
        "cover_url",
        "cover",
        "thumb_url",
    ];
    let nested = ["video", "video_data", "item"]
        .into_iter()
        .filter_map(|key| row.get(key));
    for source in std::iter::once(row).chain(nested) {
        for key in KEYS {
            let raw = value_str(source, &[key]);
            if raw.is_empty() {
                continue;
            }
            if let Some(url) = normalize_cover_url(&raw) {
                return url;
            }
        }
    }
    String::new()
}

fn parse_seasons(cells: &[Value]) -> Vec<SeasonItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for cell in cells {
        if value_i64(cell, "show_type") != SHOW_TYPE_SERIES_SEASONS {
            continue;
        }
        for row in rows_from_cell(cell) {
            let series_id = {
                let id = value_str(&row, &["series_id"]);
                if id.is_empty() {
                    value_str(&row, &["series_id_str", "vid"])
                } else {
                    id
                }
            };
            if series_id.is_empty() || !seen.insert(series_id.clone()) {
                continue;
            }
            let title = {
                let value = value_str(&row, &["title", "series_title"]);
                if value.is_empty() {
                    format!("第 {} 季", value_i64(&row, "season_index"))
                } else {
                    value
                }
            };
            let status_raw = value_i64(&row, "series_status");
            let status = if status_raw == 1 {
                "已完结".to_string()
            } else if status_raw > 0 {
                "连载中".to_string()
            } else {
                value_str(&row, &["status_text", "status"])
            };
            items.push(SeasonItem {
                series_id,
                title,
                cover: normalized_cover(&row),
                episode_cnt: value_i64(&row, "episode_cnt").max(0),
                season_index: value_i64(&row, "season_index"),
                status,
            });
        }
    }
    items.sort_by(|left, right| {
        left.season_index
            .cmp(&right.season_index)
            .then_with(|| left.title.cmp(&right.title))
    });
    items
}

fn string_list(value: &Value) -> Vec<String> {
    let Some(entries) = value.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries {
        let text = match entry {
            Value::String(text) => text.trim().to_string(),
            Value::Object(_) => value_str(entry, &["name", "title", "text"]),
            _ => String::new(),
        };
        if !text.is_empty() && !out.iter().any(|existing| existing == &text) {
            out.push(text);
        }
    }
    out
}

fn row_to_series(row: &Value) -> Option<SeriesItem> {
    let series_id = {
        let mut id = value_str(row, &["series_id_str", "series_id", "vid"]);
        if id.is_empty() {
            id = value_str(row, &["book_id"]);
        }
        id
    };
    let title = value_str(row, &["series_title", "title", "book_name"]);
    if series_id.is_empty() || title.trim().is_empty() {
        return None;
    }
    let mut tags = string_list(row.get("tags").unwrap_or(&Value::Null));
    if tags.is_empty() {
        tags = string_list(row.get("tag_list").unwrap_or(&Value::Null));
    }
    let category = string_list(row.get("category").unwrap_or(&Value::Null));
    let score_value = row
        .get("score")
        .or_else(|| row.get("series_score"))
        .map(value_to_f64)
        .unwrap_or(0.0);
    let score = if score_value <= 0.0 {
        String::new()
    } else {
        format!("{:.1}", score_value)
    };
    Some(SeriesItem {
        series_id,
        title,
        episode_cnt: value_i64_any(row, &["episode_cnt", "episode_count"]).max(0),
        cover: normalized_cover(row),
        abstract_: sanitize_text(&value_str(
            row,
            &["series_intro", "abstract", "description"],
        )),
        category,
        tags,
        play_cnt: value_i64_any(row, &["play_cnt", "series_play_cnt"]).max(0),
        score,
        copyright: value_str(row, &["copyright"]),
        vid: value_str(row, &["vid"]),
        duration: value_i64(row, "duration").max(0),
        today: false,
    })
}

fn parse_recommendations(cells: &[Value], current_series_id: &str) -> RecommendFeed {
    let usable_cells: Vec<&Value> = cells
        .iter()
        .filter(|cell| {
            let show_type = value_i64(cell, "show_type");
            show_type == SHOW_TYPE_RECOMMEND || show_type == SHOW_TYPE_FALLBACK_RECOMMEND
        })
        .collect();
    let selected = usable_cells
        .iter()
        .find(|cell| {
            value_i64(cell, "show_type") == SHOW_TYPE_RECOMMEND && !rows_from_cell(cell).is_empty()
        })
        .or_else(|| {
            usable_cells.iter().find(|cell| {
                value_i64(cell, "show_type") == SHOW_TYPE_FALLBACK_RECOMMEND
                    && !rows_from_cell(cell).is_empty()
            })
        })
        .or_else(|| {
            usable_cells
                .iter()
                .find(|cell| !rows_from_cell(cell).is_empty())
        });
    let Some(cell) = selected else {
        return RecommendFeed::default();
    };
    let mut seen = HashSet::new();
    seen.insert(current_series_id.to_string());
    let mut items = Vec::new();
    for row in rows_from_cell(cell) {
        let Some(series) = row_to_series(&row) else {
            continue;
        };
        if !seen.insert(series.series_id.clone()) {
            continue;
        }
        items.push(series);
        if items.len() >= 30 {
            break;
        }
    }
    let mut title = value_str(cell, &["cell_name", "title"]);
    if title.is_empty() {
        title = "更多好剧".to_string();
    }
    RecommendFeed {
        title,
        session_id: value_str(cell, &["session_id"]),
        items,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIGNED_HEIC: &str = "https://p3-reading-sign.fqnovelpic.com/novel-pic/a316a85007de06165e04feb098bfad41~tplv-noop.heic?lk3s=45961287&x-expires=1800687117&x-signature=FN3ivFqzYoXkXMOAHgp2vbjfZio%3D";
    const PUBLIC_IMAGE: &str = "https://p3-novel.byteimg.com/novel-pic/a316a85007de06165e04feb098bfad41~tplv-shrink:640:0.image";

    #[test]
    fn recommendations_normalize_signed_heic_covers() {
        let cells = vec![json!({
            "show_type": SHOW_TYPE_RECOMMEND,
            "cell_name": "猜你喜欢",
            "video_data": [
                {
                    "series_id": "752291100123",
                    "series_title": "签名封面剧",
                    "series_cover": SIGNED_HEIC
                },
                {
                    "series_id": "752291100124",
                    "series_title": "嵌套封面剧",
                    "series_cover_url": "",
                    "video": {"cover_url": SIGNED_HEIC}
                }
            ]
        })];
        let feed = parse_recommendations(&cells, "0");
        assert_eq!(feed.title, "猜你喜欢");
        assert_eq!(feed.items.len(), 2);
        assert_eq!(feed.items[0].cover, PUBLIC_IMAGE);
        assert_eq!(feed.items[1].cover, PUBLIC_IMAGE);
    }

    #[test]
    fn seasons_normalize_signed_heic_covers() {
        let cells = vec![json!({
            "show_type": SHOW_TYPE_SERIES_SEASONS,
            "video_data": [
                {
                    "series_id": "752291100125",
                    "series_title": "第一季",
                    "season_index": 1,
                    "thumb_url": SIGNED_HEIC
                }
            ]
        })];
        let seasons = parse_seasons(&cells);
        assert_eq!(seasons.len(), 1);
        assert_eq!(seasons[0].cover, PUBLIC_IMAGE);
    }
}
