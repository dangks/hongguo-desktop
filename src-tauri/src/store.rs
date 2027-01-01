use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FavoriteItem {
    pub series_id: String,
    pub title: String,
    pub cover: String,
    pub meta_json: String,
    pub created_at: i64,
    pub folder_id: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FavoriteInput {
    pub series_id: String,
    pub title: String,
    pub cover: String,
    pub meta_json: String,
    #[serde(default)]
    pub folder_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FavoriteFolder {
    pub id: i64,
    pub name: String,
    pub is_default: bool,
    pub count: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchLaterItem {
    pub series_id: String,
    pub title: String,
    pub cover: String,
    pub meta_json: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WatchLaterInput {
    pub series_id: String,
    pub title: String,
    pub cover: String,
    pub meta_json: String,
}

#[derive(Debug, Clone)]
pub struct CloudFavoriteSyncRow {
    pub series_id: String,
    pub title: String,
    pub cover: String,
    pub meta_json: String,
    pub folder_name: Option<String>,
    pub added_at_sec: Option<i64>,
}

const DEFAULT_FOLDER_NAME: &str = "默认收藏夹";
const MAX_CUSTOM_FOLDERS: i64 = 50;

fn row_to_favorite(row: &rusqlite::Row<'_>) -> rusqlite::Result<FavoriteItem> {
    Ok(FavoriteItem {
        series_id: row.get(0)?,
        title: row.get(1)?,
        cover: row.get(2)?,
        meta_json: row.get(3)?,
        created_at: row.get(4)?,
        folder_id: row.get(5)?,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryItem {
    pub series_id: String,
    pub title: String,
    pub cover: String,
    #[serde(rename = "abstract")]
    pub abstract_: String,
    pub episode_cnt: i64,
    pub episode_vid: String,
    pub episode_index: i64,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct HistoryInput {
    pub series_id: String,
    pub title: String,
    pub cover: String,
    #[serde(rename = "abstract", default)]
    pub abstract_: String,
    #[serde(default)]
    pub episode_cnt: i64,
    pub episode_vid: String,
    pub episode_index: i64,
    pub position_ms: i64,
    pub duration_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHistoryItem {
    pub query: String,
    pub updated_at: i64,
}

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open(data_dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(data_dir).map_err(|e| format!("创建数据目录失败: {}", e))?;
        let conn = Connection::open(data_dir.join("hongguo.db"))
            .map_err(|e| format!("打开数据库失败: {}", e))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS kv_cache (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS history (
                series_id TEXT PRIMARY KEY,
                episode_vid TEXT NOT NULL DEFAULT '',
                episode_index INTEGER NOT NULL DEFAULT 0,
                title TEXT NOT NULL DEFAULT '',
                cover TEXT NOT NULL DEFAULT '',
                position_ms INTEGER NOT NULL DEFAULT 0,
                duration_ms INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS favorites (
                series_id TEXT PRIMARY KEY,
                title TEXT NOT NULL DEFAULT '',
                cover TEXT NOT NULL DEFAULT '',
                meta_json TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS favorite_folders (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE COLLATE NOCASE,
                is_default INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS search_history (
                query TEXT PRIMARY KEY,
                updated_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS watch_later (
                series_id TEXT PRIMARY KEY,
                title TEXT NOT NULL DEFAULT '',
                cover TEXT NOT NULL DEFAULT '',
                meta_json TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS watched_episodes (
                series_id TEXT NOT NULL,
                episode_index INTEGER NOT NULL,
                watched_at INTEGER NOT NULL,
                PRIMARY KEY (series_id, episode_index)
            );",
        )
        .map_err(|e| format!("初始化数据库失败: {}", e))?;
        Self::migrate_favorite_folders(&conn)?;
        Self::migrate_history(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn table_has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
        let mut stmt = conn
            .prepare(&format!("PRAGMA table_info({table})"))
            .map_err(|e| format!("读取 {table} 表结构失败: {e}"))?;
        let mut rows = stmt
            .query([])
            .map_err(|e| format!("读取 {table} 表结构失败: {e}"))?;
        while let Some(row) = rows
            .next()
            .map_err(|e| format!("读取 {table} 表结构失败: {e}"))?
        {
            let name: String = row
                .get(1)
                .map_err(|e| format!("读取 {table} 表结构失败: {e}"))?;
            if name == column {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn migrate_history(conn: &Connection) -> Result<(), String> {
        if !Self::table_has_column(conn, "history", "abstract")? {
            conn.execute(
                "ALTER TABLE history ADD COLUMN abstract TEXT NOT NULL DEFAULT ''",
                [],
            )
            .map_err(|e| format!("升级历史简介字段失败: {e}"))?;
        }
        if !Self::table_has_column(conn, "history", "episode_cnt")? {
            conn.execute(
                "ALTER TABLE history ADD COLUMN episode_cnt INTEGER NOT NULL DEFAULT 0",
                [],
            )
            .map_err(|e| format!("升级历史集数字段失败: {e}"))?;
        }
        Ok(())
    }

    fn migrate_favorite_folders(conn: &Connection) -> Result<(), String> {
        let has_folder_column = {
            let mut stmt = conn
                .prepare("PRAGMA table_info(favorites)")
                .map_err(|e| format!("读取收藏表结构失败: {}", e))?;
            let mut rows = stmt
                .query([])
                .map_err(|e| format!("读取收藏表结构失败: {}", e))?;
            let mut found = false;
            while let Some(row) = rows
                .next()
                .map_err(|e| format!("读取收藏表结构失败: {}", e))?
            {
                let name: String = row
                    .get(1)
                    .map_err(|e| format!("读取收藏表结构失败: {}", e))?;
                if name == "folder_id" {
                    found = true;
                    break;
                }
            }
            found
        };
        if !has_folder_column {
            conn.execute(
                "ALTER TABLE favorites ADD COLUMN folder_id INTEGER NOT NULL DEFAULT 0",
                [],
            )
            .map_err(|e| format!("升级收藏夹数据表失败: {}", e))?;
        }
        let default_id: i64 = match conn
            .query_row(
                "SELECT id FROM favorite_folders WHERE is_default = 1 ORDER BY id ASC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("读取默认收藏夹失败: {}", e))?
        {
            Some(id) => id,
            None => {
                conn.execute(
                    "INSERT INTO favorite_folders (name, is_default, created_at) VALUES (?1, 1, ?2)",
                    params![DEFAULT_FOLDER_NAME, Self::now_secs()],
                )
                .map_err(|e| format!("创建默认收藏夹失败: {}", e))?;
                conn.last_insert_rowid()
            }
        };
        conn.execute(
            "UPDATE favorites SET folder_id = ?1
             WHERE folder_id = 0 OR folder_id NOT IN (SELECT id FROM favorite_folders)",
            params![default_id],
        )
        .map_err(|e| format!("修复收藏夹数据失败: {}", e))?;
        Ok(())
    }

    fn default_folder_id(conn: &Connection) -> Result<i64, String> {
        conn.query_row(
            "SELECT id FROM favorite_folders WHERE is_default = 1 ORDER BY id ASC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("读取默认收藏夹失败: {}", e))?
        .ok_or_else(|| "默认收藏夹不存在".to_string())
    }

    fn validate_folder_name(name: &str) -> Result<String, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("收藏夹名称不能为空".to_string());
        }
        if name.chars().count() > 30 {
            return Err("收藏夹名称不能超过 30 个字".to_string());
        }
        Ok(name.to_string())
    }

    fn cloud_folder_name(name: &str) -> Option<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }
        let limited: String = trimmed.chars().take(30).collect();
        let limited = limited.trim();
        (!limited.is_empty()).then(|| limited.to_string())
    }

    fn now_secs() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    pub fn cache_get(&self, key: &str, max_age_secs: i64) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        let row: Option<(String, i64)> = conn
            .query_row(
                "SELECT value, updated_at FROM kv_cache WHERE key = ?1",
                params![key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .ok()?;
        let (value, updated_at) = row?;
        if max_age_secs <= 0 || Self::now_secs() - updated_at <= max_age_secs {
            Some(value)
        } else {
            None
        }
    }

    pub fn cache_set(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute(
            "INSERT INTO kv_cache (key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, Self::now_secs()],
        )
        .map_err(|e| format!("写入缓存失败: {}", e))?;
        Ok(())
    }

    #[allow(dead_code)]
    pub fn cache_remove(&self, key: &str) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute("DELETE FROM kv_cache WHERE key = ?1", params![key]);
        }
    }

    pub fn favorites_list(
        &self,
        folder_id: Option<i64>,
        sort: Option<&str>,
    ) -> Result<Vec<FavoriteItem>, String> {
        let order = match sort.unwrap_or("created_desc") {
            "created_asc" => "created_at ASC, series_id ASC",
            "title_asc" => "title COLLATE NOCASE ASC, created_at DESC, series_id ASC",
            "title_desc" => "title COLLATE NOCASE DESC, created_at DESC, series_id ASC",
            _ => "created_at DESC, series_id ASC",
        };
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let mut items = Vec::new();
        if let Some(folder_id) = folder_id {
            let sql = format!(
                "SELECT series_id, title, cover, meta_json, created_at, folder_id
                 FROM favorites WHERE folder_id = ?1 ORDER BY {}",
                order
            );
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| format!("读取收藏失败: {}", e))?;
            let rows = stmt
                .query_map(params![folder_id], row_to_favorite)
                .map_err(|e| format!("读取收藏失败: {}", e))?;
            for row in rows {
                items.push(row.map_err(|e| format!("读取收藏失败: {}", e))?);
            }
        } else {
            let sql = format!(
                "SELECT series_id, title, cover, meta_json, created_at, folder_id
                 FROM favorites ORDER BY {}",
                order
            );
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| format!("读取收藏失败: {}", e))?;
            let rows = stmt
                .query_map([], row_to_favorite)
                .map_err(|e| format!("读取收藏失败: {}", e))?;
            for row in rows {
                items.push(row.map_err(|e| format!("读取收藏失败: {}", e))?);
            }
        }
        Ok(items)
    }

    pub fn favorite_save(&self, input: &FavoriteInput) -> Result<FavoriteItem, String> {
        let series_id = input.series_id.trim();
        if series_id.is_empty() {
            return Err("剧集编号不能为空".to_string());
        }
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let existing: Option<(i64, i64)> = conn
            .query_row(
                "SELECT folder_id, created_at FROM favorites WHERE series_id = ?1",
                params![series_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("读取收藏失败: {}", e))?;
        let folder_id = match input.folder_id {
            Some(requested) => {
                let exists: Option<i64> = conn
                    .query_row(
                        "SELECT id FROM favorite_folders WHERE id = ?1",
                        params![requested],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| format!("读取收藏夹失败: {}", e))?;
                if exists.is_none() {
                    return Err("收藏夹不存在".to_string());
                }
                requested
            }
            None => match existing.and_then(|(folder_id, _)| {
                conn.query_row(
                    "SELECT id FROM favorite_folders WHERE id = ?1",
                    params![folder_id],
                    |row| row.get(0),
                )
                .optional()
                .ok()
                .flatten()
            }) {
                Some(id) => id,
                None => Self::default_folder_id(&conn)?,
            },
        };
        let created_at = existing
            .map(|(_, created_at)| created_at)
            .unwrap_or_else(Self::now_secs);
        conn.execute(
            "INSERT INTO favorites (series_id, title, cover, meta_json, created_at, folder_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(series_id) DO UPDATE SET
                title = excluded.title,
                cover = excluded.cover,
                meta_json = excluded.meta_json,
                folder_id = excluded.folder_id",
            params![
                series_id,
                input.title.trim(),
                input.cover.trim(),
                input.meta_json,
                created_at,
                folder_id
            ],
        )
        .map_err(|e| format!("保存收藏失败: {}", e))?;
        Ok(FavoriteItem {
            series_id: series_id.to_string(),
            title: input.title.trim().to_string(),
            cover: input.cover.trim().to_string(),
            meta_json: input.meta_json.clone(),
            created_at,
            folder_id,
        })
    }

    pub fn favorite_remove(&self, series_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute(
            "DELETE FROM favorites WHERE series_id = ?1",
            params![series_id.trim()],
        )
        .map_err(|e| format!("移除收藏失败: {}", e))?;
        Ok(())
    }

    pub fn favorite_move(&self, series_id: &str, folder_id: i64) -> Result<FavoriteItem, String> {
        let series_id = series_id.trim();
        if series_id.is_empty() {
            return Err("剧集编号不能为空".to_string());
        }
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let folder_exists: Option<i64> = conn
            .query_row(
                "SELECT id FROM favorite_folders WHERE id = ?1",
                params![folder_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("读取收藏夹失败: {}", e))?;
        if folder_exists.is_none() {
            return Err("收藏夹不存在".to_string());
        }
        let changed = conn
            .execute(
                "UPDATE favorites SET folder_id = ?1 WHERE series_id = ?2",
                params![folder_id, series_id],
            )
            .map_err(|e| format!("移动收藏失败: {}", e))?;
        if changed == 0 {
            return Err("收藏不存在".to_string());
        }
        let item = conn
            .query_row(
                "SELECT series_id, title, cover, meta_json, created_at, folder_id
                 FROM favorites WHERE series_id = ?1",
                params![series_id],
                row_to_favorite,
            )
            .map_err(|e| format!("读取收藏失败: {}", e))?;
        Ok(item)
    }

    pub fn favorite_folders_list(&self) -> Result<Vec<FavoriteFolder>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT f.id, f.name, f.is_default, f.created_at,
                        (SELECT COUNT(*) FROM favorites fav WHERE fav.folder_id = f.id)
                 FROM favorite_folders f
                 ORDER BY f.is_default DESC, f.created_at ASC, f.id ASC",
            )
            .map_err(|e| format!("读取收藏夹失败: {}", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(FavoriteFolder {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    is_default: row.get::<_, i64>(2)? != 0,
                    created_at: row.get(3)?,
                    count: row.get(4)?,
                })
            })
            .map_err(|e| format!("读取收藏夹失败: {}", e))?;
        let mut folders = Vec::new();
        for row in rows {
            folders.push(row.map_err(|e| format!("读取收藏夹失败: {}", e))?);
        }
        Ok(folders)
    }

    pub fn favorite_folder_create(&self, name: &str) -> Result<FavoriteFolder, String> {
        let name = Self::validate_folder_name(name)?;
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let custom_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM favorite_folders WHERE is_default = 0",
                [],
                |row| row.get(0),
            )
            .map_err(|e| format!("读取收藏夹失败: {}", e))?;
        if custom_count >= MAX_CUSTOM_FOLDERS {
            return Err(format!(
                "自定义收藏夹数量已达上限（{} 个）",
                MAX_CUSTOM_FOLDERS
            ));
        }
        let duplicate: Option<i64> = conn
            .query_row(
                "SELECT id FROM favorite_folders WHERE name = ?1 COLLATE NOCASE",
                params![name],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("读取收藏夹失败: {}", e))?;
        if duplicate.is_some() {
            return Err("收藏夹名称已存在".to_string());
        }
        let created_at = Self::now_secs();
        conn.execute(
            "INSERT INTO favorite_folders (name, is_default, created_at) VALUES (?1, 0, ?2)",
            params![name, created_at],
        )
        .map_err(|e| format!("创建收藏夹失败: {}", e))?;
        Ok(FavoriteFolder {
            id: conn.last_insert_rowid(),
            name,
            is_default: false,
            count: 0,
            created_at,
        })
    }

    pub fn favorite_folder_rename(&self, id: i64, name: &str) -> Result<FavoriteFolder, String> {
        let name = Self::validate_folder_name(name)?;
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let row: Option<(i64, i64)> = conn
            .query_row(
                "SELECT is_default, created_at FROM favorite_folders WHERE id = ?1",
                params![id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("读取收藏夹失败: {}", e))?;
        let Some((is_default, created_at)) = row else {
            return Err("收藏夹不存在".to_string());
        };
        if is_default != 0 {
            return Err("默认收藏夹不可重命名".to_string());
        }
        let duplicate: Option<i64> = conn
            .query_row(
                "SELECT id FROM favorite_folders WHERE name = ?1 COLLATE NOCASE AND id <> ?2",
                params![name, id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("读取收藏夹失败: {}", e))?;
        if duplicate.is_some() {
            return Err("收藏夹名称已存在".to_string());
        }
        conn.execute(
            "UPDATE favorite_folders SET name = ?1 WHERE id = ?2",
            params![name, id],
        )
        .map_err(|e| format!("重命名收藏夹失败: {}", e))?;
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM favorites WHERE folder_id = ?1",
                params![id],
                |row| row.get(0),
            )
            .map_err(|e| format!("读取收藏夹失败: {}", e))?;
        Ok(FavoriteFolder {
            id,
            name,
            is_default: false,
            count,
            created_at,
        })
    }

    pub fn favorite_folder_remove(&self, id: i64) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let row: Option<i64> = conn
            .query_row(
                "SELECT is_default FROM favorite_folders WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("读取收藏夹失败: {}", e))?;
        let Some(is_default) = row else {
            return Err("收藏夹不存在".to_string());
        };
        if is_default != 0 {
            return Err("默认收藏夹不可删除".to_string());
        }
        let default_id = Self::default_folder_id(&conn)?;
        conn.execute(
            "UPDATE favorites SET folder_id = ?1 WHERE folder_id = ?2",
            params![default_id, id],
        )
        .map_err(|e| format!("移动收藏夹内短剧失败: {}", e))?;
        conn.execute("DELETE FROM favorite_folders WHERE id = ?1", params![id])
            .map_err(|e| format!("删除收藏夹失败: {}", e))?;
        Ok(())
    }

    pub fn sync_cloud_favorites(
        &self,
        folder_names: &[String],
        rows: &[CloudFavoriteSyncRow],
    ) -> Result<Vec<String>, String> {
        let mut conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let tx = conn
            .transaction()
            .map_err(|e| format!("开始同步收藏事务失败: {}", e))?;
        let default_id = Self::default_folder_id(&tx)?;
        let mut custom_count: i64 = tx
            .query_row(
                "SELECT COUNT(*) FROM favorite_folders WHERE is_default = 0",
                [],
                |row| row.get(0),
            )
            .map_err(|e| format!("读取收藏夹失败: {}", e))?;
        let mut warnings = Vec::new();
        let mut names: Vec<String> = Vec::new();
        let mut seen_names = HashSet::new();
        for name in folder_names
            .iter()
            .filter_map(|name| Self::cloud_folder_name(name))
            .chain(
                rows.iter()
                    .filter_map(|row| row.folder_name.as_deref())
                    .filter_map(Self::cloud_folder_name),
            )
        {
            if seen_names.insert(name.clone()) {
                names.push(name);
            }
        }
        let mut warned_missing: HashSet<String> = HashSet::new();
        for name in names {
            let existing: Option<i64> = tx
                .query_row(
                    "SELECT id FROM favorite_folders WHERE name = ?1 COLLATE NOCASE",
                    params![name],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| format!("读取收藏夹失败: {}", e))?;
            if existing.is_some() {
                continue;
            }
            if custom_count >= MAX_CUSTOM_FOLDERS {
                if warned_missing.insert(name.clone()) {
                    warnings.push(format!(
                        "云端收藏夹「{}」未创建：本地收藏夹数量已达上限",
                        name
                    ));
                }
                continue;
            }
            tx.execute(
                "INSERT INTO favorite_folders (name, is_default, created_at) VALUES (?1, 0, ?2)",
                params![name, Self::now_secs()],
            )
            .map_err(|e| format!("创建收藏夹失败: {}", e))?;
            custom_count += 1;
        }

        for row in rows {
            let series_id = row.series_id.trim();
            if series_id.is_empty() {
                continue;
            }
            let explicit_folder =
                if let Some(name) = row.folder_name.as_deref().and_then(Self::cloud_folder_name) {
                    let folder_id: Option<i64> = tx
                        .query_row(
                            "SELECT id FROM favorite_folders WHERE name = ?1 COLLATE NOCASE",
                            params![name],
                            |row| row.get(0),
                        )
                        .optional()
                        .map_err(|e| format!("读取收藏夹失败: {}", e))?;
                    if folder_id.is_none() && warned_missing.insert(name.clone()) {
                        warnings.push(format!(
                            "云端收藏夹「{}」未创建，收藏《{}》保留在当前收藏夹",
                            name,
                            row.title.trim()
                        ));
                    }
                    folder_id
                } else {
                    None
                };
            let existing_folder: Option<i64> = tx
                .query_row(
                    "SELECT folder_id FROM favorites WHERE series_id = ?1",
                    params![series_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| format!("读取收藏失败: {}", e))?;
            if let Some(current_folder_id) = existing_folder {
                if let Some(folder_id) = explicit_folder {
                    if folder_id != current_folder_id {
                        tx.execute(
                            "UPDATE favorites SET folder_id = ?1 WHERE series_id = ?2",
                            params![folder_id, series_id],
                        )
                        .map_err(|e| format!("更新收藏夹分组失败: {}", e))?;
                    }
                }
                if let Some(added_at) = row.added_at_sec.filter(|value| *value > 0) {
                    tx.execute(
                        "UPDATE favorites SET created_at = ?1 WHERE series_id = ?2",
                        params![added_at, series_id],
                    )
                    .map_err(|e| format!("更新收藏时间失败: {}", e))?;
                }
                continue;
            }
            let folder_id = explicit_folder.unwrap_or(default_id);
            let created_at = row
                .added_at_sec
                .filter(|value| *value > 0)
                .unwrap_or_else(Self::now_secs);
            tx.execute(
                "INSERT INTO favorites (series_id, title, cover, meta_json, created_at, folder_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    series_id,
                    row.title.trim(),
                    row.cover.trim(),
                    row.meta_json,
                    created_at,
                    folder_id
                ],
            )
            .map_err(|e| format!("保存云端收藏失败: {}", e))?;
        }

        tx.commit()
            .map_err(|e| format!("提交收藏同步失败: {}", e))?;
        Ok(warnings)
    }

    pub fn history_list(&self, limit: i64) -> Result<Vec<HistoryItem>, String> {
        let limit = limit.clamp(1, 500);
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT series_id, title, cover, abstract, episode_cnt, episode_vid,
                        episode_index, position_ms, duration_ms, updated_at
                 FROM history ORDER BY updated_at DESC LIMIT ?1",
            )
            .map_err(|e| format!("读取历史失败: {}", e))?;
        let rows = stmt
            .query_map(params![limit], |row| {
                Ok(HistoryItem {
                    series_id: row.get(0)?,
                    title: row.get(1)?,
                    cover: row.get(2)?,
                    abstract_: row.get(3)?,
                    episode_cnt: row.get(4)?,
                    episode_vid: row.get(5)?,
                    episode_index: row.get(6)?,
                    position_ms: row.get(7)?,
                    duration_ms: row.get(8)?,
                    updated_at: row.get(9)?,
                })
            })
            .map_err(|e| format!("读取历史失败: {}", e))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|e| format!("读取历史失败: {}", e))?);
        }
        if items
            .iter()
            .any(|item| item.abstract_.is_empty() || item.episode_cnt <= 0)
        {
            let mut meta_stmt = conn
                .prepare("SELECT meta_json FROM favorites WHERE series_id = ?1")
                .map_err(|e| format!("读取收藏元数据失败: {}", e))?;
            for item in &mut items {
                if !item.abstract_.is_empty() && item.episode_cnt > 0 {
                    continue;
                }
                let meta_json: Option<String> = meta_stmt
                    .query_row(params![item.series_id], |row| row.get(0))
                    .optional()
                    .map_err(|e| format!("读取收藏元数据失败: {}", e))?;
                let Some(raw) = meta_json else { continue };
                let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
                    continue;
                };
                if item.abstract_.is_empty() {
                    if let Some(text) = value.get("abstract").and_then(|v| v.as_str()) {
                        item.abstract_ = text.to_string();
                    }
                }
                if item.episode_cnt <= 0 {
                    if let Some(count) = value.get("episode_cnt").and_then(|v| v.as_i64()) {
                        item.episode_cnt = count.max(0);
                    }
                }
            }
        }
        Ok(items)
    }

    pub fn history_fill_meta(
        &self,
        series_id: &str,
        abstract_: &str,
        episode_cnt: i64,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute(
            "UPDATE history SET
                abstract = CASE WHEN abstract = '' THEN ?2 ELSE abstract END,
                episode_cnt = CASE WHEN episode_cnt <= 0 THEN ?3 ELSE episode_cnt END
             WHERE series_id = ?1",
            params![series_id.trim(), abstract_.trim(), episode_cnt.max(0)],
        )
        .map_err(|e| format!("更新历史简介失败: {}", e))?;
        Ok(())
    }

    pub fn history_save(&self, input: &HistoryInput) -> Result<(), String> {
        self.history_save_at(input, Self::now_secs())
    }

    pub fn history_save_at(&self, input: &HistoryInput, updated_at: i64) -> Result<(), String> {
        let series_id = input.series_id.trim();
        if series_id.is_empty() {
            return Err("剧集编号不能为空".to_string());
        }
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute(
            "INSERT INTO history (series_id, episode_vid, episode_index, title, cover,
                                  abstract, episode_cnt, position_ms, duration_ms, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(series_id) DO UPDATE SET
                episode_vid = excluded.episode_vid,
                episode_index = excluded.episode_index,
                title = excluded.title,
                cover = excluded.cover,
                abstract = CASE WHEN excluded.abstract <> '' THEN excluded.abstract ELSE history.abstract END,
                episode_cnt = CASE WHEN excluded.episode_cnt > 0 THEN excluded.episode_cnt ELSE history.episode_cnt END,
                position_ms = excluded.position_ms,
                duration_ms = excluded.duration_ms,
                updated_at = excluded.updated_at",
            params![
                series_id,
                input.episode_vid.trim(),
                input.episode_index.max(0),
                input.title.trim(),
                input.cover.trim(),
                input.abstract_.trim(),
                input.episode_cnt.max(0),
                input.position_ms.max(0),
                input.duration_ms.max(0),
                updated_at.max(0)
            ],
        )
        .map_err(|e| format!("保存历史失败: {}", e))?;
        Ok(())
    }

    pub fn history_remove(&self, series_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute(
            "DELETE FROM history WHERE series_id = ?1",
            params![series_id.trim()],
        )
        .map_err(|e| format!("移除历史失败: {}", e))?;
        Ok(())
    }

    pub fn history_clear(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute("DELETE FROM history", [])
            .map_err(|e| format!("清空历史失败: {}", e))?;
        Ok(())
    }

    pub fn watched_mark(&self, series_id: &str, episode_index: i64) -> Result<(), String> {
        let series_id = series_id.trim();
        if series_id.is_empty() || episode_index < 0 {
            return Ok(());
        }
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute(
            "INSERT INTO watched_episodes (series_id, episode_index, watched_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(series_id, episode_index) DO UPDATE SET
                watched_at = excluded.watched_at",
            params![series_id, episode_index, Self::now_secs()],
        )
        .map_err(|e| format!("保存已看分集失败: {}", e))?;
        Ok(())
    }

    pub fn watched_mark_before(&self, series_id: &str, episode_index: i64) -> Result<(), String> {
        let series_id = series_id.trim();
        if series_id.is_empty() || episode_index <= 0 {
            return Ok(());
        }
        let mut conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let tx = conn
            .transaction()
            .map_err(|e| format!("开始已看分集事务失败: {}", e))?;
        let watched_at = Self::now_secs();
        for index in 0..episode_index {
            tx.execute(
                "INSERT OR IGNORE INTO watched_episodes (series_id, episode_index, watched_at)
                 VALUES (?1, ?2, ?3)",
                params![series_id, index, watched_at],
            )
            .map_err(|e| format!("保存已看分集失败: {}", e))?;
        }
        tx.commit()
            .map_err(|e| format!("提交已看分集失败: {}", e))?;
        Ok(())
    }

    pub fn watched_list(&self, series_id: &str) -> Result<Vec<i64>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT episode_index FROM watched_episodes
                 WHERE series_id = ?1 ORDER BY episode_index ASC",
            )
            .map_err(|e| format!("读取已看分集失败: {}", e))?;
        let rows = stmt
            .query_map(params![series_id.trim()], |row| row.get(0))
            .map_err(|e| format!("读取已看分集失败: {}", e))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|e| format!("读取已看分集失败: {}", e))?);
        }
        Ok(items)
    }

    pub fn watch_later_list(&self) -> Result<Vec<WatchLaterItem>, String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT series_id, title, cover, meta_json, created_at
                 FROM watch_later ORDER BY created_at DESC, series_id ASC",
            )
            .map_err(|e| format!("读取稍后再看失败: {}", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(WatchLaterItem {
                    series_id: row.get(0)?,
                    title: row.get(1)?,
                    cover: row.get(2)?,
                    meta_json: row.get(3)?,
                    created_at: row.get(4)?,
                })
            })
            .map_err(|e| format!("读取稍后再看失败: {}", e))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|e| format!("读取稍后再看失败: {}", e))?);
        }
        Ok(items)
    }

    pub fn watch_later_save(&self, input: &WatchLaterInput) -> Result<WatchLaterItem, String> {
        let series_id = input.series_id.trim();
        if series_id.is_empty() {
            return Err("剧集编号不能为空".to_string());
        }
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let existing_created: Option<i64> = conn
            .query_row(
                "SELECT created_at FROM watch_later WHERE series_id = ?1",
                params![series_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("读取稍后再看失败: {}", e))?;
        let created_at = existing_created.unwrap_or_else(Self::now_secs);
        conn.execute(
            "INSERT INTO watch_later (series_id, title, cover, meta_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(series_id) DO UPDATE SET
                title = excluded.title,
                cover = excluded.cover,
                meta_json = excluded.meta_json",
            params![
                series_id,
                input.title.trim(),
                input.cover.trim(),
                input.meta_json,
                created_at
            ],
        )
        .map_err(|e| format!("保存稍后再看失败: {}", e))?;
        Ok(WatchLaterItem {
            series_id: series_id.to_string(),
            title: input.title.trim().to_string(),
            cover: input.cover.trim().to_string(),
            meta_json: input.meta_json.clone(),
            created_at,
        })
    }

    pub fn watch_later_remove(&self, series_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute(
            "DELETE FROM watch_later WHERE series_id = ?1",
            params![series_id.trim()],
        )
        .map_err(|e| format!("移除稍后再看失败: {}", e))?;
        Ok(())
    }

    pub fn watch_later_clear(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute("DELETE FROM watch_later", [])
            .map_err(|e| format!("清空稍后再看失败: {}", e))?;
        Ok(())
    }

    pub fn search_history_list(&self, limit: i64) -> Result<Vec<SearchHistoryItem>, String> {
        let limit = limit.clamp(1, 100);
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT query, updated_at FROM search_history
                 ORDER BY updated_at DESC LIMIT ?1",
            )
            .map_err(|e| format!("读取搜索历史失败: {}", e))?;
        let rows = stmt
            .query_map(params![limit], |row| {
                Ok(SearchHistoryItem {
                    query: row.get(0)?,
                    updated_at: row.get(1)?,
                })
            })
            .map_err(|e| format!("读取搜索历史失败: {}", e))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|e| format!("读取搜索历史失败: {}", e))?);
        }
        Ok(items)
    }

    pub fn search_history_add(&self, query: &str) -> Result<(), String> {
        let query = query.trim();
        if query.is_empty() || query.chars().count() > 80 {
            return Ok(());
        }
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute(
            "INSERT INTO search_history (query, updated_at) VALUES (?1, ?2)
             ON CONFLICT(query) DO UPDATE SET updated_at = excluded.updated_at",
            params![query, Self::now_secs()],
        )
        .map_err(|e| format!("保存搜索历史失败: {}", e))?;
        let _ = conn.execute(
            "DELETE FROM search_history WHERE query NOT IN (
                SELECT query FROM search_history ORDER BY updated_at DESC LIMIT 30
            )",
            [],
        );
        Ok(())
    }

    pub fn search_history_remove(&self, query: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute(
            "DELETE FROM search_history WHERE query = ?1",
            params![query.trim()],
        )
        .map_err(|e| format!("移除搜索历史失败: {}", e))?;
        Ok(())
    }

    pub fn search_history_clear(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|_| "数据库锁不可用".to_string())?;
        conn.execute("DELETE FROM search_history", [])
            .map_err(|e| format!("清空搜索历史失败: {}", e))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str) -> (std::path::PathBuf, Store) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("hongguo-store-{name}-{nanos}"));
        let store = Store::open(&dir).expect("open store");
        (dir, store)
    }

    #[test]
    fn favorites_history_and_search_history_roundtrip() {
        let (dir, store) = temp_store("roundtrip");

        let fav = store
            .favorite_save(&FavoriteInput {
                series_id: " 123 ".into(),
                title: "测试短剧".into(),
                cover: "https://example.com/a.jpg".into(),
                meta_json: "{\"series_id\":\"123\"}".into(),
                folder_id: None,
            })
            .expect("save favorite");
        assert_eq!(fav.series_id, "123");
        assert_eq!(fav.folder_id, 1);
        let favorites = store.favorites_list(None, None).expect("list favorites");
        assert_eq!(favorites.len(), 1);
        assert_eq!(favorites[0].title, "测试短剧");

        store
            .favorite_save(&FavoriteInput {
                series_id: "123".into(),
                title: "更新标题".into(),
                cover: String::new(),
                meta_json: "{}".into(),
                folder_id: None,
            })
            .expect("update favorite");
        let updated = store.favorites_list(None, None).expect("list favorites");
        assert_eq!(updated.len(), 1);
        assert_eq!(updated[0].title, "更新标题");
        store.favorite_remove("123").expect("remove favorite");
        assert!(store.favorites_list(None, None).expect("list").is_empty());

        store
            .history_save(&HistoryInput {
                series_id: "123".into(),
                title: "测试短剧".into(),
                cover: String::new(),
                abstract_: "测试简介".into(),
                episode_cnt: 60,
                episode_vid: "456".into(),
                episode_index: 2,
                position_ms: 12_000,
                duration_ms: 90_000,
            })
            .expect("save history");
        store
            .history_save(&HistoryInput {
                series_id: "123".into(),
                title: "测试短剧".into(),
                cover: String::new(),
                abstract_: String::new(),
                episode_cnt: 0,
                episode_vid: "457".into(),
                episode_index: 3,
                position_ms: 3_000,
                duration_ms: 80_000,
            })
            .expect("update history");
        let history = store.history_list(10).expect("list history");
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].episode_vid, "457");
        assert_eq!(history[0].position_ms, 3_000);
        store.history_remove("123").expect("remove history");
        assert!(store.history_list(10).expect("list").is_empty());
        store
            .history_save(&HistoryInput {
                series_id: "9".into(),
                title: "x".into(),
                cover: String::new(),
                abstract_: String::new(),
                episode_cnt: 0,
                episode_vid: "1".into(),
                episode_index: 0,
                position_ms: 0,
                duration_ms: 0,
            })
            .expect("save history 2");
        store.history_clear().expect("clear history");
        assert!(store.history_list(10).expect("list").is_empty());

        store.search_history_add(" 红果 ").expect("add search");
        store.search_history_add("短剧").expect("add search 2");
        store.search_history_add("   ").expect("ignore blank");
        let searches = store.search_history_list(10).expect("list searches");
        assert_eq!(searches.len(), 2);
        store.search_history_remove("红果").expect("remove search");
        assert_eq!(store.search_history_list(10).expect("list").len(), 1);
        store.search_history_clear().expect("clear searches");
        assert!(store.search_history_list(10).expect("list").is_empty());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn favorite_folders_sort_move_and_remove_work() {
        let (dir, store) = temp_store("folders");

        let folders = store.favorite_folders_list().expect("list folders");
        assert_eq!(folders.len(), 1);
        assert!(folders[0].is_default);
        assert_eq!(folders[0].name, "默认收藏夹");
        assert_eq!(folders[0].count, 0);
        let default_id = folders[0].id;

        let custom = store
            .favorite_folder_create(" 喜剧 ")
            .expect("create folder");
        assert_eq!(custom.name, "喜剧");
        assert!(!custom.is_default);
        assert!(store.favorite_folder_create("喜剧").is_err());
        assert!(store.favorite_folder_create("   ").is_err());
        assert_eq!(
            store.favorite_folders_list().expect("list folders").len(),
            2
        );

        store
            .favorite_save(&FavoriteInput {
                series_id: "1".into(),
                title: "beta".into(),
                cover: String::new(),
                meta_json: "{}".into(),
                folder_id: None,
            })
            .expect("save 1");
        store
            .favorite_save(&FavoriteInput {
                series_id: "2".into(),
                title: "Alpha".into(),
                cover: String::new(),
                meta_json: "{}".into(),
                folder_id: None,
            })
            .expect("save 2");
        store
            .favorite_save(&FavoriteInput {
                series_id: "3".into(),
                title: "中文剧".into(),
                cover: String::new(),
                meta_json: "{}".into(),
                folder_id: Some(custom.id),
            })
            .expect("save 3");

        {
            let conn = store.conn.lock().expect("lock");
            conn.execute(
                "UPDATE favorites SET created_at = 100 WHERE series_id = '1'",
                [],
            )
            .expect("set created 1");
            conn.execute(
                "UPDATE favorites SET created_at = 200 WHERE series_id = '2'",
                [],
            )
            .expect("set created 2");
            conn.execute(
                "UPDATE favorites SET created_at = 300 WHERE series_id = '3'",
                [],
            )
            .expect("set created 3");
        }

        let desc = store
            .favorites_list(None, Some("created_desc"))
            .expect("sort desc");
        assert_eq!(
            desc.iter()
                .map(|f| f.series_id.as_str())
                .collect::<Vec<_>>(),
            vec!["3", "2", "1"]
        );
        let asc = store
            .favorites_list(None, Some("created_asc"))
            .expect("sort asc");
        assert_eq!(
            asc.iter().map(|f| f.series_id.as_str()).collect::<Vec<_>>(),
            vec!["1", "2", "3"]
        );
        let by_title = store
            .favorites_list(None, Some("title_asc"))
            .expect("sort title asc");
        assert_eq!(
            by_title
                .iter()
                .map(|f| f.title.as_str())
                .collect::<Vec<_>>(),
            vec!["Alpha", "beta", "中文剧"]
        );
        let by_title_desc = store
            .favorites_list(None, Some("title_desc"))
            .expect("sort title desc");
        assert_eq!(
            by_title_desc
                .iter()
                .map(|f| f.title.as_str())
                .collect::<Vec<_>>(),
            vec!["中文剧", "beta", "Alpha"]
        );

        let in_custom = store
            .favorites_list(Some(custom.id), None)
            .expect("list custom");
        assert_eq!(in_custom.len(), 1);
        assert_eq!(in_custom[0].series_id, "3");
        let in_default = store
            .favorites_list(Some(default_id), None)
            .expect("list default");
        assert_eq!(in_default.len(), 2);

        store
            .favorite_save(&FavoriteInput {
                series_id: "1".into(),
                title: "beta2".into(),
                cover: String::new(),
                meta_json: "{\"x\":1}".into(),
                folder_id: None,
            })
            .expect("update keeps folder and time");
        let updated = store
            .favorites_list(Some(default_id), Some("created_asc"))
            .expect("list default");
        assert_eq!(updated[0].series_id, "1");
        assert_eq!(updated[0].title, "beta2");
        assert_eq!(updated[0].created_at, 100);
        assert_eq!(updated[0].folder_id, default_id);

        let moved = store.favorite_move("2", custom.id).expect("move favorite");
        assert_eq!(moved.folder_id, custom.id);
        assert!(store.favorite_move("2", 9999).is_err());
        assert!(store.favorite_move("404", custom.id).is_err());
        let folders = store.favorite_folders_list().expect("list folders");
        let custom_row = folders.iter().find(|f| f.id == custom.id).expect("custom");
        assert_eq!(custom_row.count, 2);
        let default_row = folders
            .iter()
            .find(|f| f.id == default_id)
            .expect("default");
        assert_eq!(default_row.count, 1);

        let renamed = store
            .favorite_folder_rename(custom.id, " 悬疑 ")
            .expect("rename");
        assert_eq!(renamed.name, "悬疑");
        assert_eq!(renamed.count, 2);
        assert!(store.favorite_folder_rename(default_id, "新名字").is_err());
        assert!(store
            .favorite_folder_rename(custom.id, "默认收藏夹")
            .is_err());

        store
            .favorite_folder_remove(custom.id)
            .expect("remove custom folder");
        assert!(store.favorite_folder_remove(default_id).is_err());
        let folders = store.favorite_folders_list().expect("list folders");
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].count, 3);
        let all = store.favorites_list(None, None).expect("list all");
        assert!(all.iter().all(|f| f.folder_id == default_id));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cloud_favorite_sync_applies_remote_categories_without_deleting_local_data() {
        let (dir, store) = temp_store("cloud-sync");
        let default_id = store
            .favorite_folders_list()
            .expect("folders")
            .into_iter()
            .find(|folder| folder.is_default)
            .expect("default folder")
            .id;
        let local_folder = store
            .favorite_folder_create("本地收藏夹")
            .expect("local folder");
        let kept_empty = store
            .favorite_folder_create("保留空夹")
            .expect("kept folder");
        store
            .favorite_save(&FavoriteInput {
                series_id: "1".into(),
                title: "待同步分类".into(),
                cover: String::new(),
                meta_json: "{}".into(),
                folder_id: Some(local_folder.id),
            })
            .expect("save local favorite");
        store
            .favorite_save(&FavoriteInput {
                series_id: "9".into(),
                title: "本机独有".into(),
                cover: String::new(),
                meta_json: "{}".into(),
                folder_id: Some(local_folder.id),
            })
            .expect("save local only");
        let make_row = |id: &str, title: &str, folder: Option<&str>| CloudFavoriteSyncRow {
            series_id: id.into(),
            title: title.into(),
            cover: String::new(),
            meta_json: "{}".into(),
            folder_name: folder.map(str::to_string),
            added_at_sec: None,
        };
        let warnings = store
            .sync_cloud_favorites(
                &[
                    "手机分类".into(),
                    "手机关联空夹".into(),
                    "默认收藏夹".into(),
                ],
                &[
                    make_row("1", "待同步分类", Some("手机分类")),
                    make_row("2", "新云端未分类", None),
                    make_row("3", "新云端已分类", Some("手机分类")),
                ],
            )
            .expect("sync cloud favorites");
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");

        let folders = store.favorite_folders_list().expect("list folders");
        let phone_folder = folders
            .iter()
            .find(|folder| folder.name == "手机分类")
            .expect("phone folder");
        assert_eq!(phone_folder.count, 2);
        assert!(folders
            .iter()
            .any(|folder| folder.name == "手机关联空夹" && folder.count == 0));
        assert!(folders.iter().any(|folder| folder.name == "保留空夹"));
        assert_eq!(folders.len(), 5);

        let all = store.favorites_list(None, None).expect("list favorites");
        let folder_of = |id: &str| {
            all.iter()
                .find(|favorite| favorite.series_id == id)
                .map(|favorite| favorite.folder_id)
        };
        assert_eq!(folder_of("1"), Some(phone_folder.id));
        assert_eq!(folder_of("2"), Some(default_id));
        assert_eq!(folder_of("3"), Some(phone_folder.id));
        assert_eq!(folder_of("9"), Some(local_folder.id));
        assert_eq!(all.len(), 4);

        let warnings = store
            .sync_cloud_favorites(
                &["手机分类".into()],
                &[
                    make_row("1", "待同步分类", None),
                    make_row("2", "新云端未分类", Some("手机分类")),
                    make_row("4", "新云端未分类2", None),
                ],
            )
            .expect("second sync");
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        let all = store.favorites_list(None, None).expect("list favorites");
        let folder_of = |id: &str| {
            all.iter()
                .find(|favorite| favorite.series_id == id)
                .map(|favorite| favorite.folder_id)
        };
        assert_eq!(folder_of("1"), Some(phone_folder.id));
        assert_eq!(folder_of("2"), Some(phone_folder.id));
        assert_eq!(folder_of("4"), Some(default_id));
        assert_eq!(folder_of("9"), Some(local_folder.id));
        let folders = store.favorite_folders_list().expect("list folders");
        assert!(folders.iter().any(|folder| folder.id == kept_empty.id));
        assert_eq!(folders.len(), 5);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn cloud_favorite_sync_falls_back_when_folder_limit_is_reached() {
        let (dir, store) = temp_store("cloud-sync-limit");
        let default_id = store
            .favorite_folders_list()
            .expect("folders")
            .into_iter()
            .find(|folder| folder.is_default)
            .expect("default folder")
            .id;
        let mut first_folder_id = 0;
        for index in 0..MAX_CUSTOM_FOLDERS {
            let folder = store
                .favorite_folder_create(&format!("夹{index}"))
                .expect("create folder");
            if index == 0 {
                first_folder_id = folder.id;
            }
        }
        let warnings = store
            .sync_cloud_favorites(
                &["第51个收藏夹".into()],
                &[
                    CloudFavoriteSyncRow {
                        series_id: "100".into(),
                        title: "超限".into(),
                        cover: String::new(),
                        meta_json: "{}".into(),
                        folder_name: Some("第51个收藏夹".into()),
                        added_at_sec: None,
                    },
                    CloudFavoriteSyncRow {
                        series_id: "101".into(),
                        title: "已有收藏夹".into(),
                        cover: String::new(),
                        meta_json: "{}".into(),
                        folder_name: Some("夹0".into()),
                        added_at_sec: None,
                    },
                ],
            )
            .expect("sync with limit");
        assert!(warnings
            .iter()
            .any(|warning| warning.contains("第51个收藏夹")));
        let folders = store.favorite_folders_list().expect("list folders");
        assert!(!folders.iter().any(|folder| folder.name == "第51个收藏夹"));
        let all = store.favorites_list(None, None).expect("list favorites");
        let folder_of = |id: &str| {
            all.iter()
                .find(|favorite| favorite.series_id == id)
                .map(|favorite| favorite.folder_id)
        };
        assert_eq!(folder_of("100"), Some(default_id));
        assert_eq!(folder_of("101"), Some(first_folder_id));

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn watch_later_watched_and_history_metadata_work() {
        let (dir, store) = temp_store("watch-later");

        store
            .history_save(&HistoryInput {
                series_id: "7000000000000000001".into(),
                title: "测试剧".into(),
                cover: "https://example.com/cover.jpg".into(),
                abstract_: "一段简介".into(),
                episode_cnt: 145,
                episode_vid: "7000000000000000002".into(),
                episode_index: 4,
                position_ms: 12_000,
                duration_ms: 60_000,
            })
            .expect("save history");
        let history = store.history_list(10).expect("history");
        assert_eq!(history[0].abstract_, "一段简介");
        assert_eq!(history[0].episode_cnt, 145);

        store
            .history_save(&HistoryInput {
                series_id: "7000000000000000001".into(),
                title: "测试剧".into(),
                cover: String::new(),
                abstract_: String::new(),
                episode_cnt: 0,
                episode_vid: "7000000000000000003".into(),
                episode_index: 5,
                position_ms: 1_000,
                duration_ms: 60_000,
            })
            .expect("update history");
        let history = store.history_list(10).expect("history updated");
        assert_eq!(history[0].abstract_, "一段简介");
        assert_eq!(history[0].episode_cnt, 145);
        assert_eq!(history[0].episode_index, 5);

        store
            .favorite_save(&FavoriteInput {
                series_id: "7000000000000000009".into(),
                title: "元数据补齐".into(),
                cover: String::new(),
                meta_json: r#"{"abstract":"收藏里的简介","episode_cnt":88}"#.into(),
                folder_id: None,
            })
            .expect("save favorite for metadata");
        store
            .history_save(&HistoryInput {
                series_id: "7000000000000000009".into(),
                title: "元数据补齐".into(),
                cover: String::new(),
                abstract_: String::new(),
                episode_cnt: 0,
                episode_vid: "2".into(),
                episode_index: 1,
                position_ms: 1_000,
                duration_ms: 10_000,
            })
            .expect("save history without metadata");
        let enriched = store
            .history_list(10)
            .expect("enriched history")
            .into_iter()
            .find(|item| item.series_id == "7000000000000000009")
            .expect("history row");
        assert_eq!(enriched.abstract_, "收藏里的简介");
        assert_eq!(enriched.episode_cnt, 88);

        store
            .watched_mark("7000000000000000001", 1)
            .expect("mark watched");
        store
            .watched_mark_before("7000000000000000001", 3)
            .expect("mark before");
        assert_eq!(
            store
                .watched_list("7000000000000000001")
                .expect("watched list"),
            vec![0, 1, 2]
        );

        let cloud_row = |added_at: i64| CloudFavoriteSyncRow {
            series_id: "21".into(),
            title: "云端收藏时间".into(),
            cover: String::new(),
            meta_json: "{}".into(),
            folder_name: None,
            added_at_sec: Some(added_at),
        };
        store
            .sync_cloud_favorites(&[], &[cloud_row(1_700_000_000)])
            .expect("sync favorite timestamp");
        let favorite_time = |store: &Store| {
            store
                .favorites_list(None, None)
                .expect("favorites")
                .into_iter()
                .find(|item| item.series_id == "21")
                .map(|item| item.created_at)
        };
        assert_eq!(favorite_time(&store), Some(1_700_000_000));
        store
            .sync_cloud_favorites(&[], &[cloud_row(1_800_000_000)])
            .expect("update favorite timestamp");
        assert_eq!(favorite_time(&store), Some(1_800_000_000));

        let first = store
            .watch_later_save(&WatchLaterInput {
                series_id: "11".into(),
                title: "稍后再看一".into(),
                cover: String::new(),
                meta_json: "{\"series_id\":\"11\"}".into(),
            })
            .expect("save watch later");
        let updated = store
            .watch_later_save(&WatchLaterInput {
                series_id: "11".into(),
                title: "稍后再看一（更新）".into(),
                cover: String::new(),
                meta_json: "{\"series_id\":\"11\"}".into(),
            })
            .expect("update watch later");
        assert_eq!(updated.title, "稍后再看一（更新）");
        assert_eq!(updated.created_at, first.created_at);
        store
            .watch_later_save(&WatchLaterInput {
                series_id: "12".into(),
                title: "稍后再看二".into(),
                cover: String::new(),
                meta_json: "{\"series_id\":\"12\"}".into(),
            })
            .expect("save second watch later");
        assert_eq!(store.watch_later_list().expect("list").len(), 2);
        store.watch_later_remove("11").expect("remove");
        assert_eq!(
            store.watch_later_list().expect("list after remove").len(),
            1
        );
        store.watch_later_clear().expect("clear");
        assert!(store
            .watch_later_list()
            .expect("list after clear")
            .is_empty());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn legacy_favorites_are_migrated_into_default_folder() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("hongguo-store-legacy-{nanos}"));
        std::fs::create_dir_all(&dir).expect("mkdir");
        {
            let conn = Connection::open(dir.join("hongguo.db")).expect("open legacy");
            conn.execute_batch(
                "CREATE TABLE favorites (
                    series_id TEXT PRIMARY KEY,
                    title TEXT NOT NULL DEFAULT '',
                    cover TEXT NOT NULL DEFAULT '',
                    meta_json TEXT NOT NULL DEFAULT '',
                    created_at INTEGER NOT NULL
                );
                INSERT INTO favorites (series_id, title, created_at)
                VALUES ('42', '旧收藏', 123);",
            )
            .expect("seed legacy");
        }
        let store = Store::open(&dir).expect("open migrated");
        let favorites = store.favorites_list(None, None).expect("list");
        assert_eq!(favorites.len(), 1);
        assert_eq!(favorites[0].series_id, "42");
        assert_eq!(favorites[0].created_at, 123);
        let folders = store.favorite_folders_list().expect("folders");
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].id, favorites[0].folder_id);
        assert_eq!(folders[0].count, 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
