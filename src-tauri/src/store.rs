//! SQLite persistence for clipboard history, folders, snippets and settings.

use crate::model::{Clip, ClipKind, FolderCount, Settings};
use rusqlite::{params, Connection, Row};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Store {
    conn: Mutex<Connection>,
    pub blob_dir: PathBuf,
}

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA synchronous  = NORMAL;
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS clips (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    hash         TEXT    NOT NULL,
    kind         TEXT    NOT NULL,
    folder       TEXT    NOT NULL DEFAULT 'notes',
    content      TEXT,
    preview      TEXT    NOT NULL DEFAULT '',
    blob_path    TEXT,
    byte_size    INTEGER NOT NULL DEFAULT 0,
    source_app   TEXT,
    ocr_text     TEXT,
    pinned       INTEGER NOT NULL DEFAULT 0,
    locked       INTEGER NOT NULL DEFAULT 0,
    copy_count   INTEGER NOT NULL DEFAULT 0,
    created_at   INTEGER NOT NULL,
    updated_at   INTEGER NOT NULL,
    expires_at   INTEGER
);

CREATE INDEX IF NOT EXISTS idx_clips_created  ON clips(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_clips_folder   ON clips(folder);
CREATE INDEX IF NOT EXISTS idx_clips_hash     ON clips(hash);
CREATE UNIQUE INDEX IF NOT EXISTS idx_clips_hash_unique ON clips(hash);

CREATE TABLE IF NOT EXISTS folders (
    id         TEXT PRIMARY KEY,
    name       TEXT NOT NULL,
    colour     TEXT NOT NULL DEFAULT '#a6b0c4',
    icon       TEXT NOT NULL DEFAULT 'folder',
    auto       INTEGER NOT NULL DEFAULT 0,
    position   INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS snippets (
    id         TEXT PRIMARY KEY,
    trigger    TEXT NOT NULL UNIQUE,
    body       TEXT NOT NULL,
    label      TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

/// Auto folders that are always present, seeded on first run.
pub const AUTO_FOLDERS: &[(&str, &str, &str, &str)] = &[
    ("links", "Links", "#72a9ff", "link"),
    ("code", "Code", "#a995ff", "code"),
    ("images", "Images", "#f3a0cf", "image"),
    ("files", "Files", "#e5b474", "files"),
    ("contacts", "Contacts", "#76d5bc", "contact"),
    ("colours", "Colours", "#ef9b8c", "palette"),
    ("data", "Data", "#82b7ea", "database"),
    ("notes", "Notes", "#a6b0c4", "text"),
    ("quick", "Quick Copy", "#a995ff", "clipboard"),
    ("chats", "Chats", "#7fcfa5", "message"),
    ("web", "Web", "#8aaef3", "globe"),
    ("tables", "Tables", "#79c9b4", "table"),
    ("locked", "Locked", "#dbac73", "lock"),
];

impl Store {
    pub fn open(dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("create data dir: {e}"))?;
        let blob_dir = dir.join("blobs");
        std::fs::create_dir_all(&blob_dir).map_err(|e| format!("create blob dir: {e}"))?;

        let conn = Connection::open(dir.join("clipbord.db"))
            .map_err(|e| format!("open database: {e}"))?;
        conn.execute_batch(SCHEMA)
            .map_err(|e| format!("apply schema: {e}"))?;

        let store = Store { conn: Mutex::new(conn), blob_dir };
        store.seed_folders()?;
        Ok(store)
    }

    fn seed_folders(&self) -> Result<(), String> {
        let conn = self.lock()?;
        let now = crate::now_ms();
        for (i, (id, name, colour, icon)) in AUTO_FOLDERS.iter().enumerate() {
            conn.execute(
                "INSERT OR IGNORE INTO folders (id,name,colour,icon,auto,position,created_at)
                 VALUES (?1,?2,?3,?4,1,?5,?6)",
                params![id, name, colour, icon, i as i64, now],
            )
            .map_err(|e| format!("seed folder {id}: {e}"))?;
        }
        Ok(())
    }

    pub fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.conn.lock().map_err(|_| "database lock poisoned".to_string())
    }

    /// Insert a clip, or bump the copy count when the same content is seen again.
    /// Returns the row id and whether it was a new insert.
    pub fn insert_or_touch(&self, clip: &Clip) -> Result<(i64, bool), String> {
        let conn = self.lock()?;
        let existing: Option<i64> = conn
            .query_row("SELECT id FROM clips WHERE hash = ?1", params![clip.hash], |r| r.get(0))
            .ok();

        if let Some(id) = existing {
            conn.execute(
                "UPDATE clips SET copy_count = copy_count + 1, updated_at = ?1, pinned = MAX(pinned, ?2)
                 WHERE id = ?3",
                params![clip.updated_at, clip.pinned as i64, id],
            )
            .map_err(|e| format!("touch clip: {e}"))?;
            return Ok((id, false));
        }

        conn.execute(
            "INSERT INTO clips
             (hash,kind,folder,content,preview,blob_path,byte_size,source_app,ocr_text,
              pinned,locked,copy_count,created_at,updated_at,expires_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            params![
                clip.hash,
                clip.kind.as_str(),
                clip.folder,
                clip.content,
                clip.preview,
                clip.blob_path,
                clip.byte_size,
                clip.source_app,
                clip.ocr_text,
                clip.pinned as i64,
                clip.locked as i64,
                clip.copy_count,
                clip.created_at,
                clip.updated_at,
                clip.expires_at,
            ],
        )
        .map_err(|e| format!("insert clip: {e}"))?;
        Ok((conn.last_insert_rowid(), true))
    }

    pub fn list(&self, folder: Option<&str>, query: Option<&str>, limit: i64) -> Result<Vec<Clip>, String> {
        let conn = self.lock()?;
        let mut sql = String::from(
            "SELECT id,hash,kind,folder,content,preview,blob_path,byte_size,source_app,ocr_text,
                    pinned,locked,copy_count,created_at,updated_at,expires_at
             FROM clips WHERE 1=1",
        );
        let mut args: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        // Parameters are numbered explicitly so the search pattern can be bound
        // once and referenced three times.
        let mut next_index = 1usize;

        match folder {
            Some("pinned") => sql.push_str(" AND pinned = 1"),
            Some("locked") => sql.push_str(" AND locked = 1"),
            Some("recent") | None => {}
            Some(f) => {
                sql.push_str(&format!(" AND folder = ?{next_index}"));
                next_index += 1;
                args.push(Box::new(f.to_string()));
            }
        }
        if let Some(q) = query {
            if !q.trim().is_empty() {
                // The value is bound as a parameter, so this is not injectable, but
                // LIKE metacharacters must still be escaped or a query of "%" would
                // match every row.
                let idx = next_index;
                next_index += 1;
                sql.push_str(&format!(
                    " AND (preview LIKE ?{idx} ESCAPE '\\' OR content LIKE ?{idx} ESCAPE '\\' \
                       OR ocr_text LIKE ?{idx} ESCAPE '\\')"
                ));
                let escaped = q
                    .trim()
                    .replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_");
                args.push(Box::new(format!("%{escaped}%")));
            }
        }
        sql.push_str(&format!(
            " ORDER BY pinned DESC, updated_at DESC LIMIT ?{next_index}"
        ));
        args.push(Box::new(limit));

        let mut stmt = conn.prepare(&sql).map_err(|e| format!("prepare list: {e}"))?;
        let refs: Vec<&dyn rusqlite::ToSql> = args.iter().map(|b| b.as_ref()).collect();
        let rows = stmt
            .query_map(refs.as_slice(), row_to_clip)
            .map_err(|e| format!("query clips: {e}"))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("read clip row: {e}"))?);
        }
        Ok(out)
    }

    pub fn get_by_hash(&self, hash: &str) -> Result<Option<Clip>, String> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id,hash,kind,folder,content,preview,blob_path,byte_size,source_app,ocr_text,
                        pinned,locked,copy_count,created_at,updated_at,expires_at
                 FROM clips WHERE hash = ?1",
            )
            .map_err(|e| format!("prepare get_by_hash: {e}"))?;
        let mut rows = stmt
            .query_map(params![hash], row_to_clip)
            .map_err(|e| format!("get clip by hash: {e}"))?;
        match rows.next() {
            Some(r) => Ok(Some(r.map_err(|e| format!("read clip: {e}"))?)),
            None => Ok(None),
        }
    }

    pub fn get(&self, id: i64) -> Result<Option<Clip>, String> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id,hash,kind,folder,content,preview,blob_path,byte_size,source_app,ocr_text,
                        pinned,locked,copy_count,created_at,updated_at,expires_at
                 FROM clips WHERE id = ?1",
            )
            .map_err(|e| format!("prepare get: {e}"))?;
        let mut rows = stmt.query_map(params![id], row_to_clip).map_err(|e| format!("get clip: {e}"))?;
        match rows.next() {
            Some(r) => Ok(Some(r.map_err(|e| format!("read clip: {e}"))?)),
            None => Ok(None),
        }
    }

    pub fn delete(&self, id: i64) -> Result<Option<String>, String> {
        let conn = self.lock()?;
        let blob: Option<String> = conn
            .query_row("SELECT blob_path FROM clips WHERE id = ?1", params![id], |r| r.get(0))
            .ok()
            .flatten();
        conn.execute("DELETE FROM clips WHERE id = ?1", params![id])
            .map_err(|e| format!("delete clip: {e}"))?;
        Ok(blob)
    }

    pub fn set_pinned(&self, id: i64, pinned: bool) -> Result<(), String> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE clips SET pinned = ?1, updated_at = ?2 WHERE id = ?3",
            params![pinned as i64, crate::now_ms(), id],
        )
        .map_err(|e| format!("pin clip: {e}"))?;
        Ok(())
    }

    pub fn set_folder(&self, id: i64, folder: &str) -> Result<(), String> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE clips SET folder = ?1, updated_at = ?2 WHERE id = ?3",
            params![folder, crate::now_ms(), id],
        )
        .map_err(|e| format!("move clip: {e}"))?;
        Ok(())
    }

    pub fn set_ocr(&self, id: i64, text: &str) -> Result<(), String> {
        let conn = self.lock()?;
        conn.execute("UPDATE clips SET ocr_text = ?1 WHERE id = ?2", params![text, id])
            .map_err(|e| format!("set ocr: {e}"))?;
        Ok(())
    }

    /// Preserve payload/hash identity and image rendering; never overwrite a
    /// user's move, encryption or edit that occurred while a request was running.
    pub fn apply_ai(&self, original: &Clip, folder: &str, title: Option<&str>) -> Result<bool, String> {
        let kind = if original.kind == ClipKind::Image { ClipKind::Image } else {
            match folder {
                "links" => ClipKind::Link, "code" => ClipKind::Code,
                "contacts" => ClipKind::Contact, "colours" => ClipKind::Colour,
                "data" | "tables" => ClipKind::Data, _ => ClipKind::Text,
            }
        };
        let preview = if original.kind == ClipKind::Image {
            title.unwrap_or(&original.preview).to_string()
        } else {
            crate::classify::make_preview(kind, original.content.as_deref().unwrap_or(""), 180)
        };
        let conn = self.lock()?;
        conn.execute(
            "UPDATE clips SET folder=?1, kind=?2, preview=?3 WHERE id=?4 AND hash=?5
             AND folder=?6 AND kind=?7 AND updated_at=?8 AND locked=0",
            params![folder, kind.as_str(), preview, original.id, original.hash,
                original.folder, original.kind.as_str(), original.updated_at],
        ).map(|n| n > 0).map_err(|_| "Could not save AI classification.".into())
    }

    pub fn bump_copy(&self, id: i64) -> Result<(), String> {
        let conn = self.lock()?;
        conn.execute("UPDATE clips SET copy_count = copy_count + 1 WHERE id = ?1", params![id])
            .map_err(|e| format!("bump copy: {e}"))?;
        Ok(())
    }

    pub fn clear(&self, keep_pinned: bool) -> Result<Vec<String>, String> {
        let conn = self.lock()?;
        let where_clause = if keep_pinned { " WHERE pinned = 0" } else { "" };
        let mut blobs = Vec::new();
        {
            let mut stmt = conn
                .prepare(&format!("SELECT blob_path FROM clips{where_clause}"))
                .map_err(|e| format!("prepare clear: {e}"))?;
            let rows = stmt
                .query_map([], |r| r.get::<_, Option<String>>(0))
                .map_err(|e| format!("query blobs: {e}"))?;
            for r in rows {
                if let Ok(Some(b)) = r {
                    blobs.push(b);
                }
            }
        }
        conn.execute(&format!("DELETE FROM clips{where_clause}"), [])
            .map_err(|e| format!("clear clips: {e}"))?;
        Ok(blobs)
    }

    /// Remove unpinned clips older than `max_age_ms`, honouring the retention setting.
    pub fn prune(&self, max_items: i64, max_age_ms: Option<i64>) -> Result<Vec<String>, String> {
        let conn = self.lock()?;
        let mut blobs = Vec::new();

        if let Some(age) = max_age_ms {
            let cutoff = crate::now_ms() - age;
            collect_blobs(&conn, "pinned = 0 AND created_at < ?1", &[&cutoff as &dyn rusqlite::ToSql], &mut blobs)?;
            conn.execute("DELETE FROM clips WHERE pinned = 0 AND created_at < ?1", params![cutoff])
                .map_err(|e| format!("prune by age: {e}"))?;
        }

        // Keep at most `max_items` unpinned rows.
        if max_items > 0 {
            let overflow: Vec<i64> = {
                let mut stmt = conn
                    .prepare(
                        "SELECT id FROM clips WHERE pinned = 0
                         ORDER BY updated_at DESC LIMIT -1 OFFSET ?1",
                    )
                    .map_err(|e| format!("prepare prune: {e}"))?;
                let rows = stmt
                    .query_map(params![max_items], |r| r.get::<_, i64>(0))
                    .map_err(|e| format!("query prune: {e}"))?;
                rows.filter_map(Result::ok).collect()
            };
            for id in overflow {
                if let Ok(Some(b)) = conn
                    .query_row("SELECT blob_path FROM clips WHERE id = ?1", params![id], |r| {
                        r.get::<_, Option<String>>(0)
                    })
                {
                    blobs.push(b);
                }
                let _ = conn.execute("DELETE FROM clips WHERE id = ?1", params![id]);
            }
        }
        Ok(blobs)
    }

    pub fn folder_counts(&self) -> Result<Vec<FolderCount>, String> {
        let conn = self.lock()?;
        let mut out = Vec::new();
        {
            let mut stmt = conn
                .prepare("SELECT id,name,colour,icon,auto FROM folders ORDER BY position")
                .map_err(|e| format!("prepare folders: {e}"))?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, i64>(4)? != 0,
                    ))
                })
                .map_err(|e| format!("query folders: {e}"))?;
            for row in rows {
                let (id, name, colour, icon, auto) = row.map_err(|e| format!("read folder: {e}"))?;
                let count: i64 = match id.as_str() {
                    "locked" => conn
                        .query_row("SELECT COUNT(*) FROM clips WHERE locked = 1", [], |r| r.get(0))
                        .unwrap_or(0),
                    other => conn
                        .query_row("SELECT COUNT(*) FROM clips WHERE folder = ?1", params![other], |r| r.get(0))
                        .unwrap_or(0),
                };
                out.push(FolderCount { id, name, colour, icon, auto, count });
            }
        }
        Ok(out)
    }

    pub fn create_folder(&self, id: &str, name: &str, colour: &str) -> Result<(), String> {
        let conn = self.lock()?;
        let pos: i64 = conn
            .query_row("SELECT COALESCE(MAX(position),0)+1 FROM folders", [], |r| r.get(0))
            .unwrap_or(100);
        conn.execute(
            "INSERT INTO folders (id,name,colour,icon,auto,position,created_at)
             VALUES (?1,?2,?3,'folder',0,?4,?5)",
            params![id, name, colour, pos, crate::now_ms()],
        )
        .map_err(|e| format!("create folder: {e}"))?;
        Ok(())
    }

    pub fn delete_folder(&self, id: &str) -> Result<(), String> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM folders WHERE id = ?1 AND auto = 0", params![id])
            .map_err(|e| format!("delete folder: {e}"))?;
        conn.execute("UPDATE clips SET folder = 'notes' WHERE folder = ?1", params![id])
            .map_err(|e| format!("rehome clips: {e}"))?;
        Ok(())
    }

    pub fn list_snippets(&self) -> Result<Vec<crate::model::Snippet>, String> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT id,trigger,body,label FROM snippets ORDER BY trigger")
            .map_err(|e| format!("prepare snippets: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok(crate::model::Snippet {
                    id: r.get(0)?,
                    trigger: r.get(1)?,
                    body: r.get(2)?,
                    label: r.get(3)?,
                })
            })
            .map_err(|e| format!("query snippets: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("read snippet: {e}"))?);
        }
        Ok(out)
    }

    pub fn save_snippet(&self, s: &crate::model::Snippet) -> Result<(), String> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO snippets (id,trigger,body,label,created_at) VALUES (?1,?2,?3,?4,?5)
             ON CONFLICT(trigger) DO UPDATE SET body = excluded.body, label = excluded.label",
            params![s.id, s.trigger, s.body, s.label, crate::now_ms()],
        )
        .map_err(|e| format!("save snippet: {e}"))?;
        Ok(())
    }

    pub fn delete_snippet(&self, id: &str) -> Result<(), String> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM snippets WHERE id = ?1", params![id])
            .map_err(|e| format!("delete snippet: {e}"))?;
        Ok(())
    }

    /// Expand `;trigger` snippets at the start of a line into their stored bodies.
    pub fn expand_snippets(&self, text: &str) -> Result<String, String> {
        let snippets = self.list_snippets()?;
        if snippets.is_empty() {
            return Ok(text.to_string());
        }
        let mut out = text.to_string();
        for s in snippets {
            let needle = format!(";{}", s.trigger);
            if out.contains(&needle) {
                out = out.replace(&needle, &s.body);
            }
        }
        Ok(out)
    }

    pub fn settings(&self) -> Result<Settings, String> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT key,value FROM settings")
            .map_err(|e| format!("prepare settings: {e}"))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| format!("query settings: {e}"))?;

        let mut s = Settings::default();
        for row in rows {
            let (k, v) = row.map_err(|e| format!("read setting: {e}"))?;
            s.apply(&k, &v);
        }
        Ok(s)
    }

    pub fn save_settings(&self, s: &Settings) -> Result<(), String> {
        let conn = self.lock()?;
        for (k, v) in s.to_pairs() {
            conn.execute(
                "INSERT INTO settings (key,value) VALUES (?1,?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v],
            )
            .map_err(|e| format!("save setting {k}: {e}"))?;
        }
        Ok(())
    }

    pub fn stats(&self) -> Result<serde_json::Value, String> {
        let conn = self.lock()?;
        let total: i64 = conn.query_row("SELECT COUNT(*) FROM clips", [], |r| r.get(0)).unwrap_or(0);
        let pinned: i64 = conn
            .query_row("SELECT COUNT(*) FROM clips WHERE pinned = 1", [], |r| r.get(0))
            .unwrap_or(0);
        let bytes: i64 = conn
            .query_row("SELECT COALESCE(SUM(byte_size),0) FROM clips", [], |r| r.get(0))
            .unwrap_or(0);
        let copies: i64 = conn
            .query_row("SELECT COALESCE(SUM(copy_count),0) FROM clips", [], |r| r.get(0))
            .unwrap_or(0);
        let oldest: Option<i64> = conn
            .query_row("SELECT MIN(created_at) FROM clips", [], |r| r.get(0))
            .ok()
            .flatten();

        let mut by_kind = serde_json::Map::new();
        {
            let mut stmt = conn
                .prepare("SELECT kind, COUNT(*) FROM clips GROUP BY kind ORDER BY COUNT(*) DESC")
                .map_err(|e| format!("prepare kinds: {e}"))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                .map_err(|e| format!("query kinds: {e}"))?;
            for row in rows {
                if let Ok((k, c)) = row {
                    by_kind.insert(k, serde_json::json!(c));
                }
            }
        }

        Ok(serde_json::json!({
            "total": total,
            "pinned": pinned,
            "bytes": bytes,
            "copies": copies,
            "oldest": oldest,
            "byKind": by_kind,
        }))
    }

    /// All clips, used for exports and Fuse index construction.
    pub fn all_clips(&self, limit: i64) -> Result<Vec<Clip>, String> {
        self.list(None, None, limit)
    }

    pub fn exists_hash(&self, hash: &str) -> Result<bool, String> {
        let conn = self.lock()?;
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM clips WHERE hash = ?1", params![hash], |r| r.get(0))
            .map_err(|e| format!("hash lookup: {e}"))?;
        Ok(n > 0)
    }
}

fn collect_blobs(
    conn: &Connection,
    predicate: &str,
    args: &[&dyn rusqlite::ToSql],
    out: &mut Vec<String>,
) -> Result<(), String> {
    let mut stmt = conn
        .prepare(&format!("SELECT blob_path FROM clips WHERE {predicate}"))
        .map_err(|e| format!("prepare blob collect: {e}"))?;
    let rows = stmt
        .query_map(args, |r| r.get::<_, Option<String>>(0))
        .map_err(|e| format!("query blob collect: {e}"))?;
    for r in rows {
        if let Ok(Some(b)) = r {
            out.push(b);
        }
    }
    Ok(())
}

fn row_to_clip(r: &Row<'_>) -> rusqlite::Result<Clip> {
    Ok(Clip {
        id: r.get(0)?,
        hash: r.get(1)?,
        kind: ClipKind::from_str(&r.get::<_, String>(2)?),
        folder: r.get(3)?,
        content: r.get(4)?,
        preview: r.get(5)?,
        blob_path: r.get(6)?,
        byte_size: r.get(7)?,
        source_app: r.get(8)?,
        ocr_text: r.get(9)?,
        pinned: r.get::<_, i64>(10)? != 0,
        locked: r.get::<_, i64>(11)? != 0,
        copy_count: r.get(12)?,
        created_at: r.get(13)?,
        updated_at: r.get(14)?,
        expires_at: r.get(15)?,
    })
}
