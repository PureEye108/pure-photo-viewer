//! Background threads: folder lists, thumbnails, file information and large pictures. The window never waits.
use crate::{decode::{self, Pic, Shot}, meta::{self, Info}, save, store::{self, Store}};
use std::{collections::{HashSet, VecDeque}, path::{Path, PathBuf}, sync::{mpsc::Sender, Arc, Condvar, Mutex}};

#[derive(Clone)]
pub struct File { pub path: PathBuf, pub name: String, pub ext: String, pub size: u64, pub date: i64, pub info: Option<Info> }
impl File {
    pub fn key(&self) -> String { store::key(&self.path, self.size, self.date) }
    pub fn read(p: &Path) -> Option<File> { let m = std::fs::metadata(p).ok()?; Some(File { name: p.file_name()?.to_string_lossy().into_owned(), ext: decode::ext(p), size: m.len(), date: m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0), path: p.to_path_buf(), info: None }) }
    /// The date the picture was taken, or the file's date when the camera wrote none.
    pub fn when(&self) -> i64 { self.info.as_ref().map(|i| i.taken).filter(|t| *t != 0).unwrap_or_else(|| local(self.date)) }
    pub fn stars(&self) -> i8 { self.info.as_ref().map(|i| i.rating).unwrap_or(0) }
    pub fn label(&self) -> u8 { self.info.as_ref().map(|i| i.label).unwrap_or(0) }
}
pub fn local(t: i64) -> i64 { use chrono::{Offset, TimeZone}; t + chrono::Local.timestamp_opt(t, 0).single().map(|d| d.offset().fix().local_minus_utc() as i64).unwrap_or(0) }

pub enum Msg {
    List(u64, Result<Vec<File>, String>),
    Tree(PathBuf, Vec<PathBuf>),
    Thumb(PathBuf, Result<Pic, String>),
    Info(PathBuf, Info),
    View(ViewKey, Result<Arc<Shot>, String>),
    Sharp(PathBuf, bool, Pic),
    Call(Box<dyn FnOnce(&mut super::App) + Send>),
}
/// Which picture, how large (0 = all pixels), from the sensor data or not.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ViewKey { pub path: PathBuf, pub want: usize, pub develop: bool }

pub enum ViewJob { Open(ViewKey), Sharp(PathBuf, bool, Arc<Shot>, usize, usize) }

#[derive(Default)]
struct Queue { thumbs: Vec<File>, infos: VecDeque<File>, busy: HashSet<PathBuf>, views: VecDeque<ViewJob> }
pub struct Work { q: Mutex<Queue>, bell: Condvar, view_bell: Condvar, pub tx: Sender<Msg>, pub ctx: eframe::egui::Context, pub store: Arc<Store> }

pub const THUMB: usize = 360;

impl Work {
    pub fn start(tx: Sender<Msg>, ctx: eframe::egui::Context, store: Arc<Store>) -> Arc<Work> {
        let w = Arc::new(Work { q: Default::default(), bell: Condvar::new(), view_bell: Condvar::new(), tx, ctx, store });
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).saturating_sub(1).clamp(2, 8);
        for _ in 0..n { let w = w.clone(); std::thread::spawn(move || w.small_loop()); }
        for _ in 0..2 { let w = w.clone(); std::thread::spawn(move || w.view_loop()); }
        w
    }
    pub fn send(&self, m: Msg) { let _ = self.tx.send(m); self.ctx.request_repaint(); }
    fn lock(&self) -> std::sync::MutexGuard<'_, Queue> { self.q.lock().unwrap_or_else(|e| e.into_inner()) }
    /// The thumbnails that are needed now, most important first. Replaces the old list, so scrolling never leaves a backlog.
    pub fn want_thumbs(&self, mut v: Vec<File>) { let mut q = self.lock(); v.retain(|f| !q.busy.contains(&f.path)); v.reverse(); q.thumbs = v; drop(q); self.bell.notify_all(); }
    pub fn want_infos(&self, v: Vec<File>) { self.lock().infos = v.into(); self.bell.notify_all(); }
    /// New large pictures go to the front. Waiting ones that are no longer wanted are dropped.
    pub fn add_views(&self, v: Vec<ViewJob>, keep: impl Fn(&ViewKey) -> bool) { let mut q = self.lock(); q.views.retain(|j| if let ViewJob::Open(k) = j { keep(k) } else { true }); for j in v.into_iter().rev() { q.views.push_front(j); } drop(q); self.view_bell.notify_all(); }

    fn small_loop(&self) {
        loop {
            let mut q = self.lock();
            let (f, thumb) = loop {
                if let Some(f) = q.thumbs.pop() { break (f, true); }
                if let Some(f) = q.infos.pop_front() { break (f, false); }
                q = self.bell.wait(q).unwrap_or_else(|e| e.into_inner());
            };
            if thumb { q.busy.insert(f.path.clone()); }
            drop(q);
            let k = f.key();
            if f.info.is_none() {
                let i = self.store.info(&k);
                // stars can change in the small file beside the picture, so that file is always read
                let i = match i { Some(i) if decode::is_jpeg(&f.path) => i, Some(i) if !meta::sidecars(&f.path).iter().any(|s| s.exists()) && i.rating == 0 && i.label == 0 && i.words.is_empty() => i, _ => { let i = meta::read(&f.path); self.store.put_info(&k, &i); i } };
                self.send(Msg::Info(f.path.clone(), i));
            }
            if thumb {
                let r = match self.store.thumb(&k).and_then(|j| decode::open_bytes(&j, "jpg", 0, false).ok()) {
                    Some(s) => Ok(s.pic),
                    None => decode::thumbnail(&f.path, THUMB).map(|(p, _)| { if p.px.iter().skip(3).step_by(4).all(|a| *a == 255) { if let Ok(j) = save::jpeg(&p, 86) { self.store.put_thumb(&k, &j); } } p }),
                };
                self.send(Msg::Thumb(f.path.clone(), r));
                self.lock().busy.remove(&f.path);
            }
        }
    }
    fn view_loop(&self) {
        loop {
            let mut q = self.lock();
            let j = loop { if let Some(j) = q.views.pop_front() { break j; } q = self.view_bell.wait(q).unwrap_or_else(|e| e.into_inner()); };
            drop(q);
            match j {
                ViewJob::Open(k) => { let r = decode::open(&k.path, k.want, k.develop).map(Arc::new); self.send(Msg::View(k, r)); }
                ViewJob::Sharp(p, d, s, w, h) => { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.pic.resized(w, h))); if let Ok(r) = r { self.send(Msg::Sharp(p, d, r)); } }
            }
        }
    }
    pub fn list(self: &Arc<Self>, id: u64, dir: PathBuf, deep: bool) {
        let w = self.clone();
        std::thread::spawn(move || {
            let mut v = vec![]; let mut todo = vec![dir.clone()]; let mut first = true;
            while let Some(d) = todo.pop() {
                match std::fs::read_dir(&d) {
                    Ok(r) => for e in r.flatten() {
                        let p = e.path(); let n = e.file_name().to_string_lossy().into_owned();
                        if n.starts_with('.') || n.starts_with("$RECYCLE") { continue; }
                        let Ok(m) = e.metadata() else { continue };
                        let m = if m.is_symlink() { let Ok(m) = std::fs::metadata(&p) else { continue }; if m.is_dir() { continue; } m } else { m };
                        if m.is_dir() { if deep { todo.push(p); } } else if decode::is_picture(&p) { v.push(File { ext: decode::ext(&p), name: n, size: m.len(), date: m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0), path: p, info: None }); }
                        if v.len() >= 200_000 { break; }
                    },
                    Err(e) if first => { w.send(Msg::List(id, Err(e.to_string()))); return; }
                    Err(_) => {}
                }
                first = false;
            }
            w.send(Msg::List(id, Ok(v)));
        });
    }
    pub fn tree(self: &Arc<Self>, dir: PathBuf) {
        let w = self.clone();
        std::thread::spawn(move || {
            let mut v: Vec<PathBuf> = std::fs::read_dir(&dir).map(|r| r.flatten().filter(|e| { let n = e.file_name(); let n = n.to_string_lossy(); !n.starts_with('.') && !n.starts_with('$') && n != "System Volume Information" && e.path().is_dir() }).map(|e| e.path()).collect()).unwrap_or_default();
            v.sort_by(|a, b| natural(&a.to_string_lossy(), &b.to_string_lossy()));
            w.send(Msg::Tree(dir, v));
        });
    }
    /// Runs something long, then calls back in the window's thread.
    pub fn later<T: Send + 'static>(self: &Arc<Self>, f: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(&mut super::App, T) + Send + 'static) {
        let w = self.clone();
        std::thread::spawn(move || { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)); match r { Ok(r) => w.send(Msg::Call(Box::new(move |a| then(a, r)))), Err(_) => w.send(Msg::Call(Box::new(|a| a.fail("this did not work (perhaps not enough memory)")))) } });
    }
}

/// Order of names as people expect it: photo 2 before photo 10, capital letters make no difference.
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b), (None, _) => return std::cmp::Ordering::Less, (_, None) => return std::cmp::Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let n = |i: &mut std::iter::Peekable<std::str::Chars>| { let mut s = String::new(); while let Some(c) = i.peek().filter(|c| c.is_ascii_digit()) { s.push(*c); i.next(); } let t = s.trim_start_matches('0').to_string(); t };
                let (n, m) = (n(&mut x), n(&mut y));
                let o = n.len().cmp(&m.len()).then(n.cmp(&m)); if o.is_ne() { return o; }
            }
            (Some(c), Some(d)) => { let o = c.to_lowercase().cmp(d.to_lowercase()); if o.is_ne() { return o; } x.next(); y.next(); }
        }
    }
}
#[cfg(test)]
#[test]
fn natural_order() { let mut v = vec!["b10.jpg", "B2.jpg", "a.jpg", "b1.jpg", "b010.jpg"]; v.sort_by(|a, b| natural(a, b)); assert_eq!(v, ["a.jpg", "b1.jpg", "B2.jpg", "b010.jpg", "b10.jpg"]); }
