//! SQLite 持久化保存历史，仅记录路径、时间、尺寸和来源。

use std::path::Path;
use std::sync::Mutex;

use rusqlite::Connection;

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("IO: {0}")]
    Io(#[from] std::io::Error),
}

/// 截图历史中的一条记录。
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenshotRecord {
    pub id: i64,
    pub created_at: String,
    pub file_path: String,
    pub width: i64,
    pub height: i64,
    /// 来源，如 `overlay`（覆盖层框选）。
    pub source: String,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS screenshot_history (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    created_at TEXT NOT NULL,
    file_path  TEXT NOT NULL,
    width      INTEGER NOT NULL,
    height     INTEGER NOT NULL,
    source     TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_screenshot_history_created
    ON screenshot_history (created_at);
";

pub struct Storage {
    conn: Mutex<Connection>,
}

impl Storage {
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// 追加一条截图历史，返回新记录 id。
    pub fn insert_screenshot(
        &self,
        file_path: &str,
        width: u32,
        height: u32,
        source: &str,
    ) -> Result<i64, StorageError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO screenshot_history (created_at, file_path, width, height, source)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![
                jiff::ZonedDateTime::now()
                    .strftime("%FT%T%.f%:z")
                    .to_string(),
                file_path,
                width as i64,
                height as i64,
                source
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// 按时间倒序列出最近 `limit` 条历史。
    pub fn recent_screenshots(&self, limit: u32) -> Result<Vec<ScreenshotRecord>, StorageError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT id, created_at, file_path, width, height, source
             FROM screenshot_history ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |row| {
            Ok(ScreenshotRecord {
                id: row.get(0)?,
                created_at: row.get(1)?,
                file_path: row.get(2)?,
                width: row.get(3)?,
                height: row.get(4)?,
                source: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("oxpin-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(format!("{name}.db"))
    }

    #[test]
    fn insert_and_query_roundtrip() {
        let path = temp_db("roundtrip");
        let _ = std::fs::remove_file(&path);
        let storage = Storage::open(&path).unwrap();

        let id1 = storage
            .insert_screenshot("a.png", 100, 50, "overlay")
            .unwrap();
        let id2 = storage
            .insert_screenshot("b.png", 200, 100, "overlay")
            .unwrap();
        assert!(id2 > id1);

        let recent = storage.recent_screenshots(10).unwrap();
        assert_eq!(recent.len(), 2);
        // 按 id 倒序
        assert_eq!(recent[0].file_path, "b.png");
        assert_eq!(recent[1].file_path, "a.png");
        assert_eq!(recent[0].width, 200);
        assert!(recent[0].created_at.parse::<jiff::Timestamp>().is_ok());
        assert_eq!(recent[1].source, "overlay");

        let limited = storage.recent_screenshots(1).unwrap();
        assert_eq!(limited.len(), 1);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn reopen_keeps_schema_and_data() {
        let path = temp_db("reopen");
        let _ = std::fs::remove_file(&path);
        {
            let storage = Storage::open(&path).unwrap();
            storage
                .insert_screenshot("x.png", 10, 10, "overlay")
                .unwrap();
        }
        {
            let storage = Storage::open(&path).unwrap();
            assert_eq!(storage.recent_screenshots(10).unwrap().len(), 1);
        }
        let _ = std::fs::remove_file(&path);
    }
}
