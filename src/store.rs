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

pub struct Store { db: Mutex<Connection>, mine: Mutex<Connection> }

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
                DROP TABLE IF EXISTS info; DROP TABLE IF EXISTS bird1; CREATE TABLE IF NOT EXISTS info2(k TEXT PRIMARY KEY, j TEXT);
                CREATE TABLE IF NOT EXISTS sharp1(k TEXT PRIMARY KEY, j TEXT);
                CREATE TABLE IF NOT EXISTS tag(p TEXT PRIMARY KEY);
                CREATE TABLE IF NOT EXISTS own(d TEXT PRIMARY KEY, j TEXT);
                CREATE TABLE IF NOT EXISTS kind1(k TEXT PRIMARY KEY, j TEXT, pic BLOB); CREATE TABLE IF NOT EXISTS face1(k TEXT PRIMARY KEY, j TEXT);
                CREATE TABLE IF NOT EXISTS facepic(k TEXT, n INTEGER, pic BLOB, PRIMARY KEY(k, n));")?;
            Ok(c)
        };
        // what the user has written himself is kept in its own file, which is never thrown away
        let mine = |c: Connection| -> rusqlite::Result<Connection> {
            c.busy_timeout(std::time::Duration::from_secs(4))?;
            c.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS bird(p TEXT PRIMARY KEY, id INTEGER);
                CREATE TABLE IF NOT EXISTS face(p TEXT, n INTEGER, name TEXT, v BLOB, PRIMARY KEY(p, n)); CREATE INDEX IF NOT EXISTS face_name ON face(name);")?;
            Ok(c)
        };
        // a damaged store is simply made new
        let c = Connection::open(&f).and_then(make).or_else(|_| { let _ = std::fs::remove_file(&f); Connection::open(&f).and_then(make) }).or_else(|_| Connection::open_in_memory().and_then(make)).expect("sqlite");
        let m = Connection::open(d.join("names-1.db")).and_then(mine).or_else(|e| { log(&format!("names-1.db: {e}")); Connection::open_in_memory().and_then(mine) }).expect("sqlite");
        Store { db: Mutex::new(c), mine: Mutex::new(m) }
    }
    fn db(&self) -> std::sync::MutexGuard<'_, Connection> { self.db.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn thumb(&self, k: &str) -> Option<Vec<u8>> { self.db().prepare_cached("SELECT j FROM thumb WHERE k=?").ok()?.query_row([k], |r| r.get(0)).optional().ok()? }
    pub fn put_thumb(&self, k: &str, j: &[u8]) { let _ = self.db().execute("INSERT OR REPLACE INTO thumb VALUES(?,?,strftime('%s','now'))", params![k, j]); }
    pub fn info(&self, k: &str) -> Option<Info> { let t: String = self.db().prepare_cached("SELECT j FROM info2 WHERE k=?").ok()?.query_row([k], |r| r.get(0)).optional().ok()??; serde_json::from_str(&t).ok() }
    pub fn put_info(&self, k: &str, i: &Info) { let _ = self.db().execute("INSERT OR REPLACE INTO info2 VALUES(?,?)", params![k, serde_json::to_string(i).unwrap_or_default()]); }
    /// Result of the focus check, made once for every file.
    pub fn sharp(&self, k: &str) -> Option<crate::focus::Short> { let t: String = self.db().prepare_cached("SELECT j FROM sharp1 WHERE k=?").ok()?.query_row([k], |r| r.get(0)).optional().ok()??; serde_json::from_str(&t).ok() }
    pub fn put_sharp(&self, k: &str, s: &crate::focus::Short) { let _ = self.db().execute("INSERT OR REPLACE INTO sharp1 VALUES(?,?)", params![k, serde_json::to_string(s).unwrap_or_default()]); }
    fn json<T: serde::de::DeserializeOwned>(&self, q: &str, k: &str) -> Option<T> { let t: String = self.db().prepare_cached(q).ok()?.query_row([k], |r| r.get(0)).optional().ok()??; serde_json::from_str(&t).ok() }
    pub fn bird(&self, k: &str) -> Option<crate::know::Seen> { self.json("SELECT j FROM kind1 WHERE k=?", k) }
    pub fn put_bird(&self, k: &str, s: &crate::know::Seen, pic: &[u8]) { let _ = self.db().execute("INSERT OR REPLACE INTO kind1 VALUES(?,?,?)", params![k, serde_json::to_string(s).unwrap_or_default(), pic]); }
    pub fn bird_pic(&self, k: &str) -> Option<Vec<u8>> { self.db().query_row("SELECT pic FROM kind1 WHERE k=?", [k], |r| r.get(0)).optional().ok()? }
    pub fn faces(&self, k: &str) -> Option<Vec<crate::know::Face>> { self.json("SELECT j FROM face1 WHERE k=?", k) }
    pub fn put_faces(&self, k: &str, v: &[(crate::know::Face, Vec<u8>)]) { let f: Vec<_> = v.iter().map(|x| &x.0).collect(); let c = self.db(); let _ = c.execute("INSERT OR REPLACE INTO face1 VALUES(?,?)", params![k, serde_json::to_string(&f).unwrap_or_default()]); for (n, x) in v.iter().enumerate() { let _ = c.execute("INSERT OR REPLACE INTO facepic VALUES(?,?,?)", params![k, n as i64, x.1]); } }
    pub fn face_pic(&self, k: &str, n: usize) -> Option<Vec<u8>> { self.db().query_row("SELECT pic FROM facepic WHERE k=? AND n=?", params![k, n as i64], |r| r.get(0)).optional().ok()? }
    /// A file was changed by this app, but its picture is the same: what is known about it stays.
    pub fn same_picture(&self, old: &str, new: &str) { let c = self.db(); for t in ["sharp1", "kind1", "face1", "facepic"] { let _ = c.execute(&format!("UPDATE OR REPLACE {t} SET k=? WHERE k=?"), [new, old]); } }
    fn my(&self) -> std::sync::MutexGuard<'_, Connection> { self.mine.lock().unwrap_or_else(|e| e.into_inner()) }
    /// Birds that the user has named himself.
    pub fn my_birds(&self) -> std::collections::HashMap<PathBuf, u32> { let c = self.my(); let Ok(mut s) = c.prepare("SELECT p, id FROM bird") else { return Default::default() }; let v = s.query_map([], |r| Ok((PathBuf::from(r.get::<_, String>(0)?), r.get::<_, i64>(1)? as u32))).map(|r| r.flatten().collect()).unwrap_or_default(); v }
    pub fn set_bird(&self, p: &Path, id: Option<u32>) { let p = p.to_string_lossy(); let _ = match id { Some(i) => self.my().execute("INSERT OR REPLACE INTO bird VALUES(?,?)", params![p, i as i64]), None => self.my().execute("DELETE FROM bird WHERE p=?", [p]) }; }
    /// Faces that the user has named: file, number of the face, name ("" is nobody he wants to see), numbers of the face.
    pub fn my_faces(&self) -> Vec<(PathBuf, usize, String, Vec<i8>)> { let c = self.my(); let Ok(mut s) = c.prepare("SELECT p, n, name, v FROM face") else { return vec![] }; let v = s.query_map([], |r| Ok((PathBuf::from(r.get::<_, String>(0)?), r.get::<_, i64>(1)? as usize, r.get(2)?, r.get::<_, Vec<u8>>(3)?.into_iter().map(|b| b as i8).collect()))).map(|r| r.flatten().collect()).unwrap_or_default(); v }
    pub fn set_faces(&self, l: &[(PathBuf, usize, Option<String>, Vec<i8>)]) { let mut c = self.my(); let Ok(t) = c.transaction() else { return }; for (p, n, name, v) in l { let p = p.to_string_lossy(); let _ = match name { Some(x) => t.execute("INSERT OR REPLACE INTO face VALUES(?,?,?,?)", params![p, *n as i64, x, v.iter().map(|b| *b as u8).collect::<Vec<u8>>()]), None => t.execute("DELETE FROM face WHERE p=? AND n=?", params![p, *n as i64]) }; } let _ = t.commit(); }
    pub fn rename_person(&self, old: &str, new: &str) { let _ = self.my().execute("UPDATE face SET name=? WHERE name=?", [new, old]); }
    pub fn forget_people(&self) { let _ = self.my().execute_batch("DELETE FROM face; VACUUM;"); let _ = self.db().execute_batch("DELETE FROM face1; DELETE FROM facepic;"); }
    /// Files that got another name or place.
    pub fn file_moved(&self, a: &Path, b: &Path) { let c = self.my(); for t in ["bird", "face"] { let _ = c.execute(&format!("UPDATE OR REPLACE {t} SET p=? WHERE p=?"), [b.to_string_lossy(), a.to_string_lossy()]); } }
    pub fn tags(&self) -> HashSet<PathBuf> { let c = self.db(); let Ok(mut s) = c.prepare("SELECT p FROM tag") else { return Default::default() }; let v = s.query_map([], |r| r.get::<_, String>(0)).map(|r| r.flatten().map(PathBuf::from).collect()).unwrap_or_default(); v }
    pub fn set_tag(&self, p: &Path, on: bool) { let _ = self.db().execute(if on { "INSERT OR IGNORE INTO tag VALUES(?)" } else { "DELETE FROM tag WHERE p=?" }, [p.to_string_lossy()]); }
    /// The user's own order of the files in a folder.
    pub fn own(&self, d: &Path) -> Option<Vec<String>> { let t: String = self.db().query_row("SELECT j FROM own WHERE d=?", [d.to_string_lossy()], |r| r.get(0)).optional().ok()??; serde_json::from_str(&t).ok() }
    pub fn put_own(&self, d: &Path, v: Option<&[String]>) { let _ = match v { Some(v) => self.db().execute("INSERT OR REPLACE INTO own VALUES(?,?)", params![d.to_string_lossy(), serde_json::to_string(v).unwrap_or_default()]), None => self.db().execute("DELETE FROM own WHERE d=?", [d.to_string_lossy()]) }; }
    pub fn size(&self) -> u64 { ["cache-1.db", "cache-1.db-wal"].iter().filter_map(|f| std::fs::metadata(data_dir().join(f)).ok()).map(|m| m.len()).sum() }
    pub fn clear(&self) { let _ = self.db().execute_batch("DELETE FROM thumb; DELETE FROM info2; DELETE FROM sharp1; DELETE FROM kind1; DELETE FROM face1; DELETE FROM facepic; VACUUM; PRAGMA wal_checkpoint(TRUNCATE);"); }
    /// Keeps the store below about 1 GB by dropping the oldest thumbnails.
    pub fn trim(&self) { if self.size() > 1_000_000_000 { let _ = self.db().execute_batch("DELETE FROM thumb WHERE rowid IN (SELECT rowid FROM thumb ORDER BY used LIMIT (SELECT count(*)/3 FROM thumb)); VACUUM;"); } }
}
