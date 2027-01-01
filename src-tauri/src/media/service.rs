use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex as AsyncMutex;

use super::decrypt;
use super::proxy::ProxyServer;
use crate::hongguo::client::HongguoClient;

const CACHE_MAX_FILES: usize = 30;

#[derive(Debug, Clone, Serialize)]
pub struct PreparedMedia {
    pub url: String,
    pub definition: String,
    pub codec: String,
    pub size: u64,
    pub cached: bool,
    pub stripped: bool,
}

pub struct MediaService {
    cache_dir: PathBuf,
    client: reqwest::Client,
    locks: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
    active: Mutex<Option<PathBuf>>,
    proxy: ProxyServer,
}

fn sanitize(value: &str, fallback: &str) -> String {
    let cleaned: String = value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(64)
        .collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

impl MediaService {
    pub fn new(data_dir: &Path) -> Result<Self, String> {
        let cache_dir = data_dir.join("stream-cache");
        std::fs::create_dir_all(&cache_dir).map_err(|e| format!("创建缓存目录失败: {}", e))?;
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(180))
            .build()
            .map_err(|e| format!("初始化下载客户端失败: {}", e))?;
        let proxy = ProxyServer::start()?;
        Ok(Self {
            cache_dir,
            client,
            locks: Mutex::new(HashMap::new()),
            active: Mutex::new(None),
            proxy,
        })
    }

    fn lock_for(&self, key: &str) -> Arc<AsyncMutex<()>> {
        let mut guard = self.locks.lock().unwrap_or_else(|e| e.into_inner());
        guard
            .entry(key.to_string())
            .or_insert_with(|| Arc::new(AsyncMutex::new(())))
            .clone()
    }

    fn existing_file(paths: [&PathBuf; 3]) -> Option<PathBuf> {
        for path in paths {
            if let Ok(meta) = std::fs::metadata(path) {
                if meta.is_file() && meta.len() > 0 {
                    return Some(path.clone());
                }
            }
        }
        None
    }

    async fn download_to_file(&self, url: &str, dest: &Path) -> Result<u64, String> {
        let mut response = self
            .client
            .get(url)
            .header("User-Agent", "Mozilla/5.0")
            .send()
            .await
            .map_err(|e| format!("下载视频失败: {}", e))?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!("下载视频失败: HTTP {}", status.as_u16()));
        }
        let mut file = tokio::fs::File::create(dest)
            .await
            .map_err(|e| format!("创建视频缓存失败: {}", e))?;
        let mut total = 0u64;
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if let Err(e) = file.write_all(&chunk).await {
                        drop(file);
                        let _ = tokio::fs::remove_file(dest).await;
                        return Err(format!("写入视频缓存失败: {}", e));
                    }
                    total += chunk.len() as u64;
                }
                Ok(None) => break,
                Err(e) => {
                    drop(file);
                    let _ = tokio::fs::remove_file(dest).await;
                    return Err(format!("读取视频下载响应失败: {}", e));
                }
            }
        }
        if let Err(e) = file.flush().await {
            drop(file);
            let _ = tokio::fs::remove_file(dest).await;
            return Err(format!("写入视频缓存失败: {}", e));
        }
        Ok(total)
    }

    async fn ensure_cached(
        &self,
        client: &HongguoClient,
        vid: &str,
        quality: Option<&str>,
    ) -> Result<CachedMedia, String> {
        let safe_vid = sanitize(vid, "video");
        let safe_q = sanitize(quality.unwrap_or(""), "best");
        let base = format!("{}_{}", safe_vid, safe_q);
        let out_path = self.cache_dir.join(format!("{}.mp4", base));
        let play_path = self.cache_dir.join(format!("{}.play.mp4", base));
        let raw_path = self.cache_dir.join(format!("{}.raw.mp4", base));
        let meta_path = self.cache_dir.join(format!("{}.meta.json", base));

        let lock = self.lock_for(&base);
        let _guard = lock.lock().await;

        if let Some(hit) = Self::existing_file([&play_path, &out_path, &raw_path]) {
            let stripped = hit == play_path;
            let meta = read_cache_meta(&meta_path);
            return Ok(CachedMedia {
                path: hit,
                definition: meta.definition,
                codec: meta.codec,
                cached: true,
                stripped,
            });
        }

        let info = client.play(vid, quality).await?;
        let (playable, stripped) = if info.encrypt {
            let part = self.cache_dir.join(format!("{}.raw.mp4.part", base));
            self.download_to_file(&info.url, &part).await?;
            tokio::fs::rename(&part, &raw_path)
                .await
                .map_err(|e| format!("保存视频缓存失败: {}", e))?;
            let spade = info.spade_a.clone();
            let raw = raw_path.clone();
            let play = play_path.clone();
            let result = tokio::task::spawn_blocking(move || {
                decrypt::decrypt_encrypted_mp4(&spade, &raw, &play)
            })
            .await
            .map_err(|e| format!("解密任务失败: {}", e))?;
            let outcome = result?;
            (outcome.path, outcome.stripped)
        } else {
            let part = self.cache_dir.join(format!("{}.mp4.part", base));
            self.download_to_file(&info.url, &part).await?;
            tokio::fs::rename(&part, &out_path)
                .await
                .map_err(|e| format!("保存视频缓存失败: {}", e))?;
            (out_path.clone(), false)
        };

        write_cache_meta(
            &meta_path,
            &CacheMeta {
                definition: info.definition.clone(),
                codec: info.codec.clone(),
            },
        )
        .await;

        let cache_dir = self.cache_dir.clone();
        let active = self.active.lock().ok().and_then(|guard| guard.clone());
        let _ = tokio::task::spawn_blocking(move || {
            prune_cache(&cache_dir, CACHE_MAX_FILES, active.as_deref())
        })
        .await;

        Ok(CachedMedia {
            path: playable,
            definition: info.definition,
            codec: info.codec,
            cached: false,
            stripped,
        })
    }

    pub async fn prepare(
        &self,
        client: &HongguoClient,
        vid: &str,
        quality: Option<&str>,
    ) -> Result<PreparedMedia, String> {
        let cached = self.ensure_cached(client, vid, quality).await?;
        if let Ok(mut active) = self.active.lock() {
            *active = Some(cached.path.clone());
        }
        let size = std::fs::metadata(&cached.path)
            .map(|m| m.len())
            .unwrap_or(0);
        let url = self.proxy.register(&cached.path);
        Ok(PreparedMedia {
            url,
            definition: cached.definition,
            codec: cached.codec,
            size,
            cached: cached.cached,
            stripped: cached.stripped,
        })
    }

    pub async fn prefetch(
        &self,
        client: &HongguoClient,
        vid: &str,
        quality: Option<&str>,
    ) -> Result<(), String> {
        self.ensure_cached(client, vid, quality).await.map(|_| ())
    }
}

struct CachedMedia {
    path: PathBuf,
    definition: String,
    codec: String,
    cached: bool,
    stripped: bool,
}

#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
struct CacheMeta {
    #[serde(default)]
    definition: String,
    #[serde(default)]
    codec: String,
}

fn read_cache_meta(path: &Path) -> CacheMeta {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

async fn write_cache_meta(path: &Path, meta: &CacheMeta) {
    if let Ok(text) = serde_json::to_string(meta) {
        let _ = tokio::fs::write(path, text).await;
    }
}

fn prune_cache(dir: &Path, limit: usize, protect: Option<&Path>) -> usize {
    if limit == 0 {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".mp4") || name.ends_with(".part") || name.ends_with(".enc") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        files.push((modified, path));
    }
    if files.len() <= limit {
        return 0;
    }
    files.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut deleted = 0;
    for (_, path) in files.into_iter().skip(limit) {
        if protect == Some(path.as_path()) {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            deleted += 1;
        }
    }
    deleted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore]
    async fn live_prepare_stream() {
        let dir = std::env::temp_dir().join(format!("hongguo-media-live-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let client = HongguoClient::new(&dir);
        let media = MediaService::new(&dir).unwrap();
        let page = client.search("总裁", 5, 0).await.expect("search");
        let sid = page.items.first().expect("item").series_id.clone();
        let detail = client.detail(&sid).await.expect("detail");
        let ep = detail
            .episodes
            .iter()
            .find(|e| !e.vid.is_empty())
            .expect("episode");
        let prepared = media
            .prepare(&client, &ep.vid, None)
            .await
            .expect("prepare");
        println!(
            "prepared: definition={} codec={} size={} cached={} stripped={} url={}",
            prepared.definition,
            prepared.codec,
            prepared.size,
            prepared.cached,
            prepared.stripped,
            prepared.url
        );
        let resp = reqwest::Client::new()
            .get(&prepared.url)
            .header("Range", "bytes=0-31")
            .send()
            .await
            .expect("range request");
        println!(
            "range status={} content-range={:?} content-type={:?}",
            resp.status().as_u16(),
            resp.headers().get("content-range"),
            resp.headers().get("content-type")
        );
        assert_eq!(resp.status().as_u16(), 206);
        let body = resp.bytes().await.unwrap();
        assert_eq!(body.len(), 32);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
