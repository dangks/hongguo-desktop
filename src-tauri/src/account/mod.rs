pub mod cloud;
pub mod qr_login;
pub mod store;

use crate::hongguo::signer::now_ms;
use crate::store::{CloudFavoriteSyncRow, HistoryInput, Store};
use cloud::{CloudAccountClient, CloudFavorite, CloudHistoryEntry, CloudReservation};
use qr_login::{QrLoginManager, QrLoginStart, QrPollOutcome};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use store::AccountStore;

const UPLOAD_MIN_INTERVAL: Duration = Duration::from_secs(20);
const UPLOAD_MIN_DELTA_SEC: f64 = 5.0;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountStatusSnapshot {
    pub signed_in: bool,
    pub nickname: String,
    pub last_synced_ms: Option<u64>,
    pub favorites_count: usize,
    pub history_count: usize,
    pub reservations_count: usize,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QrPollSnapshot {
    pub status: String,
    pub account: Option<AccountStatusSnapshot>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudLibrarySnapshot {
    pub signed_in: bool,
    pub nickname: String,
    pub last_synced_ms: Option<u64>,
    pub favorites: Vec<CloudFavorite>,
    pub history: Vec<CloudHistoryEntry>,
    pub online_reservations: Vec<CloudReservation>,
    pub upcoming_reservations: Vec<CloudReservation>,
    pub last_error: Option<String>,
}

#[derive(Default)]
struct CachedCloudState {
    favorites: Vec<CloudFavorite>,
    history: Vec<CloudHistoryEntry>,
    online_reservations: Vec<CloudReservation>,
    upcoming_reservations: Vec<CloudReservation>,
    last_synced_ms: Option<u64>,
    last_error: Option<String>,
}

struct UploadMark {
    at: Instant,
    position_sec: f64,
}

pub struct AccountService {
    store: AccountStore,
    qr: QrLoginManager,
    cloud: Arc<CloudAccountClient>,
    http: reqwest::Client,
    cache: Mutex<CachedCloudState>,
    upload_marks: Mutex<HashMap<String, UploadMark>>,
}

impl AccountService {
    pub fn new(data_dir: &std::path::Path) -> Self {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            store: AccountStore::new(data_dir),
            qr: QrLoginManager::default(),
            cloud: Arc::new(CloudAccountClient::new()),
            http,
            cache: Mutex::new(CachedCloudState::default()),
            upload_marks: Mutex::new(HashMap::new()),
        }
    }

    pub fn credentials(&self) -> Option<crate::account::store::AccountCredentials> {
        self.store.get()
    }

    pub fn status(&self) -> AccountStatusSnapshot {
        let creds = self.store.get();
        let cache = self.cache.lock().ok();
        match creds {
            Some(c) => AccountStatusSnapshot {
                signed_in: true,
                nickname: c.nickname,
                last_synced_ms: cache.as_ref().and_then(|g| g.last_synced_ms),
                favorites_count: cache.as_ref().map(|g| g.favorites.len()).unwrap_or(0),
                history_count: cache.as_ref().map(|g| g.history.len()).unwrap_or(0),
                reservations_count: cache
                    .as_ref()
                    .map(|g| g.online_reservations.len() + g.upcoming_reservations.len())
                    .unwrap_or(0),
                last_error: cache.as_ref().and_then(|g| g.last_error.clone()),
            },
            None => AccountStatusSnapshot {
                signed_in: false,
                nickname: String::new(),
                last_synced_ms: None,
                favorites_count: 0,
                history_count: 0,
                reservations_count: 0,
                last_error: None,
            },
        }
    }

    pub fn cloud_library(&self) -> CloudLibrarySnapshot {
        let creds = self.store.get();
        let cache = self.cache.lock().ok();
        match creds {
            Some(c) => CloudLibrarySnapshot {
                signed_in: true,
                nickname: c.nickname,
                last_synced_ms: cache.as_ref().and_then(|g| g.last_synced_ms),
                favorites: cache
                    .as_ref()
                    .map(|g| g.favorites.clone())
                    .unwrap_or_default(),
                history: cache
                    .as_ref()
                    .map(|g| g.history.clone())
                    .unwrap_or_default(),
                online_reservations: cache
                    .as_ref()
                    .map(|g| g.online_reservations.clone())
                    .unwrap_or_default(),
                upcoming_reservations: cache
                    .as_ref()
                    .map(|g| g.upcoming_reservations.clone())
                    .unwrap_or_default(),
                last_error: cache.as_ref().and_then(|g| g.last_error.clone()),
            },
            None => CloudLibrarySnapshot::default(),
        }
    }

    pub async fn start_qr(&self) -> Result<QrLoginStart, String> {
        self.qr.start(&self.http).await
    }

    pub fn cancel_qr(&self) {
        self.qr.cancel();
    }

    pub async fn poll_qr(&self, session_id: u64) -> Result<QrPollSnapshot, String> {
        match self.qr.poll(session_id, &self.cloud, &self.http).await? {
            QrPollOutcome::Waiting => Ok(QrPollSnapshot {
                status: "waiting".into(),
                account: None,
            }),
            QrPollOutcome::Scanned => Ok(QrPollSnapshot {
                status: "scanned".into(),
                account: None,
            }),
            QrPollOutcome::Expired => Ok(QrPollSnapshot {
                status: "expired".into(),
                account: None,
            }),
            QrPollOutcome::Confirmed(creds) => {
                if let Ok(mut g) = self.cache.lock() {
                    *g = CachedCloudState::default();
                }
                if let Ok(mut m) = self.upload_marks.lock() {
                    m.clear();
                }
                self.store.save(creds)?;
                Ok(QrPollSnapshot {
                    status: "confirmed".into(),
                    account: Some(self.status()),
                })
            }
        }
    }

    pub fn logout(&self) -> Result<AccountStatusSnapshot, String> {
        self.qr.cancel();
        self.store.clear()?;
        if let Ok(mut g) = self.cache.lock() {
            *g = CachedCloudState::default();
        }
        if let Ok(mut m) = self.upload_marks.lock() {
            m.clear();
        }
        Ok(self.status())
    }

    pub async fn sync_now(&self, local: &Store) -> Result<CloudLibrarySnapshot, String> {
        let Some(creds) = self.store.get() else {
            return Err("请先扫码登录红果账号".to_string());
        };

        let mut errors: Vec<String> = Vec::new();
        let mut warnings: Vec<String> = Vec::new();
        let favorites = match self.cloud.favorites(&creds).await {
            Ok(mut fetch) => {
                if let Some(warning) = fetch.warning.take() {
                    warnings.push(warning);
                }
                Some(fetch)
            }
            Err(err) => {
                errors.push(err);
                None
            }
        };
        let history = match self.cloud.history(&creds).await {
            Ok(rows) => Some(rows),
            Err(err) => {
                errors.push(err);
                None
            }
        };
        let online_res = self.cloud.reservations(&creds, true).await.ok();
        let upcoming_res = self.cloud.reservations(&creds, false).await.ok();

        if favorites.is_none() && history.is_none() {
            let msg = errors
                .into_iter()
                .next()
                .unwrap_or_else(|| "同步云端片库失败，请稍后重试".to_string());
            if let Ok(mut g) = self.cache.lock() {
                g.last_error = Some(msg.clone());
            }
            return Err(msg);
        }

        if let Some(ref fetch) = favorites {
            let folder_names: Vec<String> = fetch
                .folders
                .iter()
                .map(|folder| folder.name.clone())
                .collect();
            match merge_cloud_favorites(local, &folder_names, &fetch.items) {
                Ok(mut notes) => warnings.append(&mut notes),
                Err(err) => warnings.push(err),
            }
        }
        if let Some(ref rows) = history {
            merge_cloud_history(local, rows);
        }

        if let Ok(mut g) = self.cache.lock() {
            if let Some(fetch) = favorites {
                g.favorites = fetch.items;
            }
            if let Some(rows) = history {
                g.history = rows;
            }
            if let Some(rows) = online_res {
                g.online_reservations = rows;
            }
            if let Some(rows) = upcoming_res {
                g.upcoming_reservations = rows;
            }
            g.last_synced_ms = Some(now_ms());
            g.last_error = errors.into_iter().chain(warnings).next();
        }
        Ok(self.cloud_library())
    }

    pub async fn sync_history_now(&self, local: &Store) -> Result<Vec<CloudHistoryEntry>, String> {
        let Some(creds) = self.store.get() else {
            return Err("请先扫码登录账号".to_string());
        };
        match self.cloud.history(&creds).await {
            Ok(rows) => {
                merge_cloud_history(local, &rows);
                if let Ok(mut g) = self.cache.lock() {
                    g.history = rows.clone();
                    g.last_synced_ms = Some(now_ms());
                    g.last_error = None;
                }
                Ok(rows)
            }
            Err(err) => {
                if let Ok(mut g) = self.cache.lock() {
                    g.last_error = Some(err.clone());
                }
                Err(err)
            }
        }
    }

    pub async fn set_cloud_favorite(&self, series_id: &str, add: bool) -> Result<(), String> {
        let raw_id = series_id.trim();
        if raw_id.is_empty() || !raw_id.bytes().all(|b| b.is_ascii_digit()) {
            return Ok(());
        }
        let Some(creds) = self.store.get() else {
            return Ok(());
        };
        self.cloud.set_favorite(&creds, raw_id, add).await?;
        if let Ok(updated) = self.cloud.favorites(&creds).await {
            if let Ok(mut g) = self.cache.lock() {
                g.favorites = updated.items;
                g.last_synced_ms = Some(now_ms());
            }
        }
        Ok(())
    }

    pub fn schedule_progress_upload(
        &self,
        input: &HistoryInput,
        episode_count: usize,
        force: bool,
    ) {
        let raw_series_id = input.series_id.trim().to_string();
        let episode_id = input.episode_vid.trim().to_string();
        if raw_series_id.is_empty()
            || episode_id.is_empty()
            || !raw_series_id.bytes().all(|b| b.is_ascii_digit())
            || !episode_id.bytes().all(|b| b.is_ascii_digit())
        {
            return;
        }
        let Some(creds) = self.store.get() else {
            return;
        };
        let position_sec = input.position_ms as f64 / 1000.0;
        if !position_sec.is_finite() || position_sec < 1.0 {
            return;
        }
        let key = format!("{}:{}", raw_series_id, episode_id);
        if let Ok(mut marks) = self.upload_marks.lock() {
            if let Some(prev) = marks.get(&key) {
                if !force
                    && (prev.at.elapsed() < UPLOAD_MIN_INTERVAL
                        || (position_sec - prev.position_sec).abs() < UPLOAD_MIN_DELTA_SEC)
                {
                    return;
                }
            }
            marks.insert(
                key,
                UploadMark {
                    at: Instant::now(),
                    position_sec,
                },
            );
        }
        let cloud = Arc::clone(&self.cloud);
        let episode_number = (input.episode_index.max(0) + 1) as usize;
        let position_ms = input.position_ms.max(0) as u64;
        let duration_ms = input.duration_ms.max(0) as u64;
        let updated_at_ms = now_ms();
        tauri::async_runtime::spawn(async move {
            let _ = cloud
                .upload_progress(
                    &creds,
                    &raw_series_id,
                    &episode_id,
                    episode_number,
                    position_ms,
                    duration_ms,
                    episode_count,
                    updated_at_ms,
                )
                .await;
        });
    }
}

fn merge_cloud_favorites(
    local: &Store,
    folder_names: &[String],
    rows: &[CloudFavorite],
) -> Result<Vec<String>, String> {
    let sync_rows: Vec<CloudFavoriteSyncRow> = rows
        .iter()
        .map(|row| CloudFavoriteSyncRow {
            series_id: row.series.series_id.trim().to_string(),
            title: row.series.title.clone(),
            cover: row.series.cover.clone(),
            meta_json: serde_json::to_string(&row.series).unwrap_or_default(),
            folder_name: (!row.folder_name.trim().is_empty())
                .then(|| row.folder_name.trim().to_string()),
            added_at_sec: (row.added_at_ms > 0).then_some((row.added_at_ms / 1000) as i64),
        })
        .collect();
    local.sync_cloud_favorites(folder_names, &sync_rows)
}

fn merge_cloud_history(local: &Store, rows: &[CloudHistoryEntry]) {
    let Ok(existing) = local.history_list(2000) else {
        return;
    };
    let known: HashMap<String, crate::store::HistoryItem> = existing
        .into_iter()
        .map(|h| (h.series_id.clone(), h))
        .collect();
    for row in rows {
        let series_id = row.series.series_id.trim();
        if series_id.is_empty() {
            continue;
        }
        let updated_at = (row.updated_at_ms / 1000) as i64;
        if let Some(known_row) = known.get(series_id) {
            if known_row.updated_at >= updated_at {
                if known_row.abstract_.is_empty() || known_row.episode_cnt <= 0 {
                    let _ = local.history_fill_meta(
                        series_id,
                        &row.series.abstract_,
                        row.series.episode_cnt,
                    );
                }
                continue;
            }
        }
        let episode_index = row.episode_number.saturating_sub(1) as i64;
        let position_ms = (row.position_sec * 1000.0).round().max(0.0) as i64;
        let duration_ms = row
            .duration_sec
            .map(|d| (d * 1000.0).round().max(0.0) as i64)
            .unwrap_or(0);
        let _ = local.history_save_at(
            &HistoryInput {
                series_id: series_id.to_string(),
                title: row.series.title.clone(),
                cover: row.series.cover.clone(),
                abstract_: row.series.abstract_.clone(),
                episode_cnt: row.series.episode_cnt,
                episode_vid: row.episode_id.clone(),
                episode_index,
                position_ms,
                duration_ms,
            },
            updated_at,
        );
        let _ = local.watched_mark_before(series_id, episode_index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hongguo::models::SeriesItem;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn cloud_entry(
        series_id: &str,
        episode_number: usize,
        position_sec: f64,
        updated_at_ms: u64,
    ) -> CloudHistoryEntry {
        CloudHistoryEntry {
            series: SeriesItem {
                series_id: series_id.to_string(),
                title: "云端短剧".into(),
                episode_cnt: 80,
                cover: "https://example.com/cloud.jpg".into(),
                abstract_: "云端简介".into(),
                category: Vec::new(),
                tags: Vec::new(),
                play_cnt: 0,
                score: String::new(),
                copyright: String::new(),
                vid: String::new(),
                duration: 0,
                today: false,
            },
            episode_id: format!("{}001", series_id),
            episode_number,
            episode_title: String::new(),
            position_sec,
            duration_sec: Some(90.0),
            updated_at_ms,
        }
    }

    fn local_input(series_id: &str, episode_index: i64, position_ms: i64) -> HistoryInput {
        HistoryInput {
            series_id: series_id.into(),
            title: "本地短剧".into(),
            cover: String::new(),
            abstract_: String::new(),
            episode_cnt: 0,
            episode_vid: format!("{}", 1000 + episode_index),
            episode_index,
            position_ms,
            duration_ms: 90_000,
        }
    }

    #[test]
    fn cloud_history_merge_prefers_newer_and_marks_watched_episodes() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("hongguo-cloud-history-{nanos}"));
        let store = Store::open(&dir).expect("open store");
        store
            .history_save_at(&local_input("1", 5, 10_000), 1_700_000_000)
            .expect("save local history");

        merge_cloud_history(
            &store,
            &[
                cloud_entry("1", 3, 30.0, 1_700_000_500_000),
                cloud_entry("2", 4, 5.0, 1_700_000_600_000),
            ],
        );
        let rows = store.history_list(10).expect("list history");
        let row_one = rows
            .iter()
            .find(|item| item.series_id == "1")
            .expect("merged row one");
        assert_eq!(row_one.episode_index, 2);
        assert_eq!(row_one.episode_vid, "1001");
        assert_eq!(row_one.position_ms, 30_000);
        assert_eq!(row_one.duration_ms, 90_000);
        assert_eq!(row_one.updated_at, 1_700_000_500);
        assert_eq!(row_one.title, "云端短剧");
        assert_eq!(row_one.abstract_, "云端简介");
        assert_eq!(row_one.episode_cnt, 80);
        assert_eq!(
            store.watched_list("1").expect("watched row one"),
            vec![0, 1]
        );
        let row_two = rows
            .iter()
            .find(|item| item.series_id == "2")
            .expect("merged row two");
        assert_eq!(row_two.episode_index, 3);
        assert_eq!(row_two.position_ms, 5_000);
        assert_eq!(
            store.watched_list("2").expect("watched row two"),
            vec![0, 1, 2]
        );

        store
            .history_save_at(&local_input("1", 7, 50_000), 1_700_001_000)
            .expect("save newer local history");
        merge_cloud_history(&store, &[cloud_entry("1", 2, 1.0, 1_700_000_900_000)]);
        let row_one = store
            .history_list(10)
            .expect("list after newer local")
            .into_iter()
            .find(|item| item.series_id == "1")
            .expect("kept local row");
        assert_eq!(row_one.episode_index, 7);
        assert_eq!(row_one.position_ms, 50_000);
        assert_eq!(row_one.updated_at, 1_700_001_000);
        assert_eq!(
            store.watched_list("1").expect("watched preserved"),
            vec![0, 1]
        );

        let _ = std::fs::remove_dir_all(dir);
    }
}
