//! Remembers thumbnails, file information, tags and settings between starts.
use crate::meta::Info;
use rusqlite::{params, Connection, OptionalExtension};
use std::{collections::HashSet, path::{Path, PathBuf}, sync::Mutex};

/// Where the app keeps its own files. A folder "data" beside the program makes it portable.
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("PPV_DATA") { return d.into(); }
    if let Some(d) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("data"))) { if d.is_dir() { return d; } }
    let h = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let d = if cfg!(windows) { h("LOCALAPPDATA").map(|d| d.join("Pure Photo Viewer")) } else if cfg!(target_os = "macos") { h("HOME").map(|d| d.join("Library/Application Support/Pure Photo Viewer")) } else { h("XDG_DATA_HOME").or_else(|| h("HOME").map(|d| d.join(".local/share"))).map(|d| d.join("pure-photo-viewer")) };
    d.unwrap_or_else(std::env::temp_dir)
}
pub fn log(t: &str) {
    use std::io::Write;
    let f = data_dir().join("log.txt");
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 500_000) { let _ = std::fs::remove_file(&f); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) { let _ = writeln!(f, "{t}"); }
}

pub struct Store { db: Mutex<Connection> }

/// Name, size and date of a file: if one changes, the thumbnail is made again.
pub fn key(p: &Path, size: u64, date: i64) -> String { format!("{}|{size}|{date}", p.display()) }

impl Store {
    pub fn open() -> Store {
        let d = data_dir(); let _ = std::fs::create_dir_all(&d);
        let f = d.join("cache-1.db");
        let make = |c: Connection| -> rusqlite::Result<Connection> {
            c.busy_timeout(std::time::Duration::from_secs(4))?;
            c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=OFF;
                CREATE TABLE IF NOT EXISTS thumb(k TEXT PRIMARY KEY, j BLOB, used INTEGER);
                DROP TABLE IF EXISTS info; CREATE TABLE IF NOT EXISTS info2(k TEXT PRIMARY KEY, j TEXT);
                CREATE TABLE IF NOT EXISTS sharp1(k TEXT PRIMARY KEY, j TEXT);
                CREATE TABLE IF NOT EXISTS tag(p TEXT PRIMARY KEY);
                CREATE TABLE IF NOT EXISTS own(d TEXT PRIMARY KEY, j TEXT);")?;
            Ok(c)
        };
        // a damaged store is simply made new
        let c = Connection::open(&f).and_then(make).or_else(|_| { let _ = std::fs::remove_file(&f); Connection::open(&f).and_then(make) }).or_else(|_| Connection::open_in_memory().and_then(make)).expect("sqlite");
        Store { db: Mutex::new(c) }
    }
    fn db(&self) -> std::sync::MutexGuard<'_, Connection> { self.db.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn thumb(&self, k: &str) -> Option<Vec<u8>> { self.db().prepare_cached("SELECT j FROM thumb WHERE k=?").ok()?.query_row([k], |r| r.get(0)).optional().ok()? }
    pub fn put_thumb(&self, k: &str, j: &[u8]) { let _ = self.db().execute("INSERT OR REPLACE INTO thumb VALUES(?,?,strftime('%s','now'))", params![k, j]); }
    pub fn info(&self, k: &str) -> Option<Info> { let t: String = self.db().prepare_cached("SELECT j FROM info2 WHERE k=?").ok()?.query_row([k], |r| r.get(0)).optional().ok()??; serde_json::from_str(&t).ok() }
    pub fn put_info(&self, k: &str, i: &Info) { let _ = self.db().execute("INSERT OR REPLACE INTO info2 VALUES(?,?)", params![k, serde_json::to_string(i).unwrap_or_default()]); }
    /// Result of the focus check, made once for every file.
    pub fn sharp(&self, k: &str) -> Option<crate::focus::Short> { let t: String = self.db().prepare_cached("SELECT j FROM sharp1 WHERE k=?").ok()?.query_row([k], |r| r.get(0)).optional().ok()??; serde_json::from_str(&t).ok() }
    pub fn put_sharp(&self, k: &str, s: &crate::focus::Short) { let _ = self.db().execute("INSERT OR REPLACE INTO sharp1 VALUES(?,?)", params![k, serde_json::to_string(s).unwrap_or_default()]); }
    pub fn tags(&self) -> HashSet<PathBuf> { let c = self.db(); let Ok(mut s) = c.prepare("SELECT p FROM tag") else { return Default::default() }; let v = s.query_map([], |r| r.get::<_, String>(0)).map(|r| r.flatten().map(PathBuf::from).collect()).unwrap_or_default(); v }
    pub fn set_tag(&self, p: &Path, on: bool) { let _ = self.db().execute(if on { "INSERT OR IGNORE INTO tag VALUES(?)" } else { "DELETE FROM tag WHERE p=?" }, [p.to_string_lossy()]); }
    /// The user's own order of the files in a folder.
    pub fn own(&self, d: &Path) -> Option<Vec<String>> { let t: String = self.db().query_row("SELECT j FROM own WHERE d=?", [d.to_string_lossy()], |r| r.get(0)).optional().ok()??; serde_json::from_str(&t).ok() }
    pub fn put_own(&self, d: &Path, v: Option<&[String]>) { let _ = match v { Some(v) => self.db().execute("INSERT OR REPLACE INTO own VALUES(?,?)", params![d.to_string_lossy(), serde_json::to_string(v).unwrap_or_default()]), None => self.db().execute("DELETE FROM own WHERE d=?", [d.to_string_lossy()]) }; }
    pub fn size(&self) -> u64 { ["cache-1.db", "cache-1.db-wal"].iter().filter_map(|f| std::fs::metadata(data_dir().join(f)).ok()).map(|m| m.len()).sum() }
    pub fn clear(&self) { let _ = self.db().execute_batch("DELETE FROM thumb; DELETE FROM info2; DELETE FROM sharp1; VACUUM; PRAGMA wal_checkpoint(TRUNCATE);"); }
    /// Keeps the store below about 1 GB by dropping the oldest thumbnails.
    pub fn trim(&self) { if self.size() > 1_000_000_000 { let _ = self.db().execute_batch("DELETE FROM thumb WHERE rowid IN (SELECT rowid FROM thumb ORDER BY used LIMIT (SELECT count(*)/3 FROM thumb)); VACUUM;"); } }
}
