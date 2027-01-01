use crate::account::qr_login::QrLoginStart;
use crate::account::{AccountService, AccountStatusSnapshot, CloudLibrarySnapshot, QrPollSnapshot};
use crate::hongguo::client::HongguoClient;
use crate::hongguo::models::{
    DanmakuPage, PageResult, PlayInfo, QualityOption, RankPage, RecommendFeed, ReplyItem,
    ReplyPage, ReviewItem, ReviewPage, SeasonItem, SeriesDetail, SeriesItem,
};
use crate::hongguo::social::SocialClient;
use crate::media::service::{MediaService, PreparedMedia};
use crate::store::{
    FavoriteFolder, FavoriteInput, FavoriteItem, HistoryInput, HistoryItem, SearchHistoryItem,
    Store, WatchLaterInput, WatchLaterItem,
};
use std::path::Path;

const DETAIL_CACHE_TTL_SECS: i64 = 6 * 60 * 60;

pub struct AppState {
    pub client: HongguoClient,
    pub store: Store,
    pub media: MediaService,
    pub account: AccountService,
    pub social: SocialClient,
}

impl AppState {
    pub fn new(data_dir: &Path) -> Result<Self, String> {
        Ok(Self {
            client: HongguoClient::new(data_dir),
            store: Store::open(data_dir)?,
            media: MediaService::new(data_dir)?,
            account: AccountService::new(data_dir),
            social: SocialClient::new(),
        })
    }
}

#[tauri::command]
pub fn account_status(state: tauri::State<'_, AppState>) -> AccountStatusSnapshot {
    state.account.status()
}

#[tauri::command]
pub async fn account_qr_start(state: tauri::State<'_, AppState>) -> Result<QrLoginStart, String> {
    state.account.start_qr().await
}

#[tauri::command]
pub async fn account_qr_poll(
    state: tauri::State<'_, AppState>,
    session_id: u64,
) -> Result<QrPollSnapshot, String> {
    state.account.poll_qr(session_id).await
}

#[tauri::command]
pub fn account_qr_cancel(state: tauri::State<'_, AppState>) {
    state.account.cancel_qr();
}

#[tauri::command]
pub async fn account_sync(
    state: tauri::State<'_, AppState>,
) -> Result<CloudLibrarySnapshot, String> {
    state.account.sync_now(&state.store).await
}

#[tauri::command]
pub async fn account_sync_history(state: tauri::State<'_, AppState>) -> Result<usize, String> {
    let rows = state.account.sync_history_now(&state.store).await?;
    Ok(rows.len())
}

#[tauri::command]
pub fn account_cloud_library(state: tauri::State<'_, AppState>) -> CloudLibrarySnapshot {
    state.account.cloud_library()
}

#[tauri::command]
pub fn account_logout(state: tauri::State<'_, AppState>) -> Result<AccountStatusSnapshot, String> {
    state.account.logout()
}

#[tauri::command]
pub async fn hg_prepare_stream(
    state: tauri::State<'_, AppState>,
    vid: String,
    quality: Option<String>,
) -> Result<PreparedMedia, String> {
    let quality = quality.filter(|q| !q.trim().is_empty());
    state
        .media
        .prepare(&state.client, vid.trim(), quality.as_deref())
        .await
}

#[tauri::command]
pub async fn hg_prefetch_stream(
    state: tauri::State<'_, AppState>,
    vid: String,
    quality: Option<String>,
) -> Result<(), String> {
    let quality = quality.filter(|q| !q.trim().is_empty());
    state
        .media
        .prefetch(&state.client, vid.trim(), quality.as_deref())
        .await
}

#[tauri::command]
pub async fn hg_search(
    state: tauri::State<'_, AppState>,
    query: String,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<PageResult<SeriesItem>, String> {
    let query = query.trim().to_string();
    let offset = offset.unwrap_or(0).max(0);
    if query.is_empty() {
        return Ok(PageResult {
            items: Vec::new(),
            has_more: false,
            next_offset: offset,
        });
    }
    state
        .client
        .search(&query, limit.unwrap_or(20), offset)
        .await
}

#[tauri::command]
pub async fn hg_detail(
    state: tauri::State<'_, AppState>,
    series_id: String,
    refresh: Option<bool>,
) -> Result<SeriesDetail, String> {
    let series_id = series_id.trim().to_string();
    let cache_key = format!("detail:{}", series_id);
    if !refresh.unwrap_or(false) {
        if let Some(cached) = state.store.cache_get(&cache_key, DETAIL_CACHE_TTL_SECS) {
            if let Ok(detail) = serde_json::from_str::<SeriesDetail>(&cached) {
                return Ok(detail);
            }
        }
    }
    let detail = state.client.detail(&series_id).await?;
    if let Ok(text) = serde_json::to_string(&detail) {
        let _ = state.store.cache_set(&cache_key, &text);
    }
    Ok(detail)
}

#[tauri::command]
pub async fn hg_play(
    state: tauri::State<'_, AppState>,
    vid: String,
    quality: Option<String>,
) -> Result<PlayInfo, String> {
    let quality = quality.filter(|q| !q.trim().is_empty());
    state.client.play(vid.trim(), quality.as_deref()).await
}

#[tauri::command]
pub async fn hg_qualities(
    state: tauri::State<'_, AppState>,
    vid: String,
) -> Result<Vec<QualityOption>, String> {
    state.client.qualities(vid.trim()).await
}

#[tauri::command]
pub async fn hg_series_seasons(
    state: tauri::State<'_, AppState>,
    series_id: String,
) -> Result<Vec<SeasonItem>, String> {
    state.social.seasons(&state.client, series_id.trim()).await
}

#[tauri::command]
pub async fn hg_series_recommendations(
    state: tauri::State<'_, AppState>,
    series_id: String,
) -> Result<RecommendFeed, String> {
    state
        .social
        .recommendations(&state.client, series_id.trim())
        .await
}

#[tauri::command]
pub async fn hg_danmaku(
    state: tauri::State<'_, AppState>,
    series_id: String,
    vid: String,
    start_offset_ms: i64,
    window_ms: Option<i64>,
) -> Result<DanmakuPage, String> {
    let creds = state.account.credentials();
    state
        .social
        .danmaku(
            &state.client,
            creds.as_ref(),
            series_id.trim(),
            vid.trim(),
            start_offset_ms,
            window_ms.unwrap_or(120_000),
        )
        .await
}

#[tauri::command]
pub async fn hg_reviews(
    state: tauri::State<'_, AppState>,
    series_id: String,
    cursor: Option<String>,
    sort: Option<i32>,
) -> Result<ReviewPage, String> {
    let creds = state.account.credentials();
    state
        .social
        .reviews(
            &state.client,
            creds.as_ref(),
            series_id.trim(),
            cursor.as_deref().unwrap_or(""),
            sort.unwrap_or(1),
        )
        .await
}

#[tauri::command]
pub async fn hg_reviews_replies(
    state: tauri::State<'_, AppState>,
    series_id: String,
    comment_id: String,
    cursor: Option<String>,
) -> Result<ReplyPage, String> {
    let creds = state.account.credentials();
    state
        .social
        .replies(
            &state.client,
            creds.as_ref(),
            series_id.trim(),
            comment_id.trim(),
            cursor.as_deref().unwrap_or(""),
        )
        .await
}

#[tauri::command]
pub async fn hg_review_add(
    state: tauri::State<'_, AppState>,
    series_id: String,
    score: i64,
    text: String,
) -> Result<ReviewItem, String> {
    let creds = state.account.credentials();
    state
        .social
        .add_review(
            &state.client,
            creds.as_ref(),
            series_id.trim(),
            score,
            &text,
        )
        .await
}

#[tauri::command]
pub async fn hg_reply_add(
    state: tauri::State<'_, AppState>,
    series_id: String,
    comment_id: String,
    reply_to_user_id: Option<String>,
    text: String,
) -> Result<ReplyItem, String> {
    let creds = state.account.credentials();
    let target = reply_to_user_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    state
        .social
        .add_reply(
            &state.client,
            creds.as_ref(),
            series_id.trim(),
            comment_id.trim(),
            target,
            &text,
        )
        .await
}

#[tauri::command]
pub async fn hg_comment_like(
    state: tauri::State<'_, AppState>,
    series_id: String,
    target_id: String,
    object_type: i32,
    liked: bool,
) -> Result<(), String> {
    let creds = state.account.credentials();
    if object_type == 8 {
        state
            .social
            .set_reply_like(
                &state.client,
                creds.as_ref(),
                series_id.trim(),
                target_id.trim(),
                liked,
            )
            .await
    } else {
        state
            .social
            .set_review_like(
                &state.client,
                creds.as_ref(),
                series_id.trim(),
                target_id.trim(),
                liked,
            )
            .await
    }
}

#[tauri::command]
pub async fn hg_home(
    state: tauri::State<'_, AppState>,
    genre: Option<String>,
    only_today: Option<bool>,
    limit: Option<i64>,
    offset: Option<i64>,
    theme: Option<String>,
) -> Result<PageResult<SeriesItem>, String> {
    let theme = theme.filter(|value| !value.trim().is_empty());
    state
        .client
        .home_feed(
            genre.as_deref().unwrap_or("short_play"),
            only_today.unwrap_or(false),
            limit.unwrap_or(18),
            offset.unwrap_or(0),
            theme.as_deref(),
        )
        .await
}

#[tauri::command]
pub async fn hg_home_filters(
    state: tauri::State<'_, AppState>,
    genre: Option<String>,
) -> Result<Vec<crate::hongguo::models::FilterGroup>, String> {
    state
        .client
        .home_filters(genre.as_deref().unwrap_or("short_play"))
        .await
}

#[tauri::command]
pub async fn hg_rankings(
    state: tauri::State<'_, AppState>,
    board_id: Option<String>,
    page: Option<i64>,
    force_refresh: Option<bool>,
) -> Result<RankPage, String> {
    state
        .client
        .rankings(
            board_id.as_deref(),
            page.unwrap_or(1),
            force_refresh.unwrap_or(false),
        )
        .await
}

#[tauri::command]
pub fn hg_favorites_list(
    state: tauri::State<'_, AppState>,
    folder_id: Option<i64>,
    sort: Option<String>,
) -> Result<Vec<FavoriteItem>, String> {
    state.store.favorites_list(folder_id, sort.as_deref())
}

#[tauri::command]
pub fn hg_favorite_folders_list(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<FavoriteFolder>, String> {
    state.store.favorite_folders_list()
}

#[tauri::command]
pub fn hg_favorite_folder_create(
    state: tauri::State<'_, AppState>,
    name: String,
) -> Result<FavoriteFolder, String> {
    state.store.favorite_folder_create(&name)
}

#[tauri::command]
pub fn hg_favorite_folder_rename(
    state: tauri::State<'_, AppState>,
    id: i64,
    name: String,
) -> Result<FavoriteFolder, String> {
    state.store.favorite_folder_rename(id, &name)
}

#[tauri::command]
pub fn hg_favorite_folder_remove(state: tauri::State<'_, AppState>, id: i64) -> Result<(), String> {
    state.store.favorite_folder_remove(id)
}

#[tauri::command]
pub fn hg_favorite_move(
    state: tauri::State<'_, AppState>,
    series_id: String,
    folder_id: i64,
) -> Result<FavoriteItem, String> {
    state.store.favorite_move(&series_id, folder_id)
}

#[tauri::command]
pub async fn hg_favorite_save(
    state: tauri::State<'_, AppState>,
    item: FavoriteInput,
) -> Result<FavoriteItem, String> {
    let saved = state.store.favorite_save(&item)?;
    let _ = state
        .account
        .set_cloud_favorite(&saved.series_id, true)
        .await;
    Ok(saved)
}

#[tauri::command]
pub async fn hg_favorite_remove(
    state: tauri::State<'_, AppState>,
    series_id: String,
) -> Result<(), String> {
    state.store.favorite_remove(&series_id)?;
    let _ = state.account.set_cloud_favorite(&series_id, false).await;
    Ok(())
}

#[tauri::command]
pub fn hg_history_list(
    state: tauri::State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<HistoryItem>, String> {
    state.store.history_list(limit.unwrap_or(100))
}

#[tauri::command]
pub fn hg_history_save(
    state: tauri::State<'_, AppState>,
    mut item: HistoryInput,
    force: Option<bool>,
) -> Result<(), String> {
    if item.episode_cnt <= 0 {
        let fallback = state
            .store
            .favorites_list(None, None)
            .ok()
            .and_then(|list| {
                list.into_iter()
                    .find(|f| f.series_id == item.series_id)
                    .and_then(|f| serde_json::from_str::<serde_json::Value>(&f.meta_json).ok())
                    .and_then(|v| v.get("episode_cnt").and_then(|c| c.as_i64()))
            })
            .unwrap_or(0);
        item.episode_cnt = fallback.max(0);
    }
    state.store.history_save(&item)?;
    let episode_count = item.episode_cnt.max(0) as usize;
    state
        .account
        .schedule_progress_upload(&item, episode_count, force.unwrap_or(false));
    Ok(())
}

#[tauri::command]
pub fn hg_history_remove(
    state: tauri::State<'_, AppState>,
    series_id: String,
) -> Result<(), String> {
    state.store.history_remove(&series_id)
}

#[tauri::command]
pub fn hg_history_clear(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.store.history_clear()
}

#[tauri::command]
pub fn hg_watched_list(
    state: tauri::State<'_, AppState>,
    series_id: String,
) -> Result<Vec<i64>, String> {
    state.store.watched_list(&series_id)
}

#[tauri::command]
pub fn hg_watched_mark(
    state: tauri::State<'_, AppState>,
    series_id: String,
    episode_index: i64,
) -> Result<(), String> {
    state.store.watched_mark(&series_id, episode_index)
}

#[tauri::command]
pub fn hg_watch_later_list(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<WatchLaterItem>, String> {
    state.store.watch_later_list()
}

#[tauri::command]
pub fn hg_watch_later_save(
    state: tauri::State<'_, AppState>,
    item: WatchLaterInput,
) -> Result<WatchLaterItem, String> {
    state.store.watch_later_save(&item)
}

#[tauri::command]
pub fn hg_watch_later_remove(
    state: tauri::State<'_, AppState>,
    series_id: String,
) -> Result<(), String> {
    state.store.watch_later_remove(&series_id)
}

#[tauri::command]
pub fn hg_watch_later_clear(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.store.watch_later_clear()
}

#[tauri::command]
pub fn hg_search_history_list(
    state: tauri::State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<SearchHistoryItem>, String> {
    state.store.search_history_list(limit.unwrap_or(20))
}

#[tauri::command]
pub fn hg_search_history_add(
    state: tauri::State<'_, AppState>,
    query: String,
) -> Result<(), String> {
    state.store.search_history_add(&query)
}

#[tauri::command]
pub fn hg_search_history_remove(
    state: tauri::State<'_, AppState>,
    query: String,
) -> Result<(), String> {
    state.store.search_history_remove(&query)
}

#[tauri::command]
pub fn hg_search_history_clear(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state.store.search_history_clear()
}
