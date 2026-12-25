use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, TimeZone};
use rusqlite::{Connection, Result, params};

#[derive(Debug, Clone)]
pub struct StickyNote {
    pub id: i64,
    pub content: String,
    pub color: String,
    #[allow(dead_code)]
    pub created_at: i64,
    pub updated_at: i64,
}

impl StickyNote {
    /// First non-empty line, used as a crisp summary in the Mini Pill and Stack cards.
    pub fn first_line(&self) -> &str {
        self.content
            .lines()
            .map(str::trim)
            .find(|l| !l.is_empty())
            .unwrap_or("Empty note")
    }

    /// Second non-empty line preview for Stack cards.
    pub fn second_line(&self) -> Option<&str> {
        self.content
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .nth(1)
    }
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open_default() -> Result<Self> {
        let db_path = default_db_path();
        if let Some(parent) = db_path.parent() {
            let _ = fs::create_dir_all(parent);
        }

        let conn = Connection::open(&db_path)?;

        // WAL + FULL synchronous guarantees crash-safe local durability on sudden power loss.
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = FULL;
            PRAGMA foreign_keys = ON;
            ",
        )?;

        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS notes (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                content     TEXT NOT NULL DEFAULT '',
                color       TEXT NOT NULL DEFAULT 'gold',
                created_at  INTEGER NOT NULL,
                updated_at  INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )?;
        Ok(())
    }

    pub fn load_notes(&self) -> Result<Vec<StickyNote>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, content, color, created_at, updated_at
             FROM notes
             ORDER BY updated_at DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(StickyNote {
                id: row.get(0)?,
                content: row.get(1)?,
                color: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
            })
        })?;

        let mut notes = Vec::new();
        for n in rows {
            notes.push(n?);
        }
        Ok(notes)
    }

    pub fn create_note(&self, content: &str, color: &str) -> Result<StickyNote> {
        let now = now_epoch();
        self.conn.execute(
            "INSERT INTO notes (content, color, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params![content, color, now, now],
        )?;
        let id = self.conn.last_insert_rowid();
        Ok(StickyNote {
            id,
            content: content.to_string(),
            color: color.to_string(),
            created_at: now,
            updated_at: now,
        })
    }

    pub fn update_note_content(&self, id: i64, content: &str) -> Result<i64> {
        let now = now_epoch();
        self.conn.execute(
            "UPDATE notes SET content = ?1, updated_at = ?2 WHERE id = ?3",
            params![content, now, id],
        )?;
        Ok(now)
    }

    pub fn update_note_color(&self, id: i64, color: &str) -> Result<()> {
        let now = now_epoch();
        self.conn.execute(
            "UPDATE notes SET color = ?1, updated_at = ?2 WHERE id = ?3",
            params![color, now, id],
        )?;
        Ok(())
    }

    pub fn delete_note(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM notes WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .ok()
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        let _ = self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        );
    }
}

pub fn now_epoch() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn format_note_timestamp(epoch: i64) -> String {
    let today = Local::now().date_naive();
    if let Some(dt) = Local.timestamp_opt(epoch, 0).single() {
        let date = dt.date_naive();
        if date == today {
            return dt.format("%H:%M").to_string();
        }
        if let Some(yesterday) = today.pred_opt() {
            if date == yesterday {
                return "Yesterday".to_string();
            }
        }
        return dt.format("%b %d").to_string();
    }
    String::new()
}

pub fn default_db_path() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        let mut p = PathBuf::from(home);
        p.push("Library");
        p.push("Application Support");
        p.push("StandBySticky");
        p.push("notes.db");
        return p;
    }
    PathBuf::from("notes.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crud_notes_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        let n1 = db.create_note("Buy milk\nCall Alex", "gold").unwrap();
        assert_eq!(n1.first_line(), "Buy milk");
        assert_eq!(n1.second_line(), Some("Call Alex"));

        db.update_note_content(n1.id, "Updated note").unwrap();
        db.update_note_color(n1.id, "mint").unwrap();

        let loaded = db.load_notes().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].content, "Updated note");
        assert_eq!(loaded[0].color, "mint");

        db.delete_note(n1.id).unwrap();
        assert!(db.load_notes().unwrap().is_empty());
    }

    #[test]
    fn settings_persist_key_value() {
        let db = Database::open_in_memory().unwrap();
        db.set_setting("accent", "gold");
        assert_eq!(db.get_setting("accent").as_deref(), Some("gold"));
        db.set_setting("accent", "mint");
        assert_eq!(db.get_setting("accent").as_deref(), Some("mint"));
    }
}
