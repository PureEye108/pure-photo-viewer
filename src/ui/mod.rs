//! The window: browser, full view, comparing, slide show. Editing is in `edit.rs`, other windows in `dialogs.rs`.
mod browse; mod deep; mod dialogs; mod edit; mod full; mod groups; mod import; mod layout; mod more; pub mod style; mod view; mod work;
pub use work::local as local_time;
use crate::{batch, decode, extra, lang, lang::t, meta, save, store::{self, Store}, sys};
use eframe::egui::{self, Color32, Key, Modifiers, TextureHandle};
use std::{collections::{BTreeSet, HashMap, HashSet}, path::{Path, PathBuf}, sync::{mpsc, Arc}, time::Instant};
use style::{ic, Theme};
use work::{natural, File, Msg, Work};

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Sort { Name, Taken, Changed, Size, Kind, Stars, Pixels, /// the user's own order of a folder
    Own, Mixed }

/// Everything that is remembered for the next start.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Cfg {
    pub lang: usize, /// ask when a memory card is put in
    pub card_ask: bool, pub theme: Theme, pub scale: f32, pub thumb: f32, pub sort: Sort, pub desc: bool, pub deep: bool, pub names: bool,
    pub develop: bool, pub grow: bool, pub around: bool, pub wheel_zoom: bool, pub jpeg_inside: bool, pub ask_delete: bool, pub go_on: bool, pub facts: bool, pub windowed: bool,
    pub slide_secs: f32, pub slide_fx: usize, pub slide_mixed: bool, pub slide_names: bool, pub music: Vec<PathBuf>,
    pub programs: Vec<PathBuf>, pub favs: Vec<PathBuf>, pub last: Option<PathBuf>, pub targets: Vec<PathBuf>,
    /// the language was chosen
    pub asked: bool, pub layout: u8, pub layout_before: u8, pub style: u8, pub left: f32, pub split: f32, pub split2: f32, pub folders: bool, pub pixels: bool, pub hist: bool, pub history: Vec<PathBuf>, pub start: Option<PathBuf>,
    /// focus marks. 0 area, 1 point, 2 both
    pub mark_spot: u8, pub mark_subject: bool, pub mark_text: bool, /// magnifier: 0 whole screen, 1 round, 2 square
    pub lens: u8, pub lens_power: f32, pub lens_size: f32, pub slide_info: bool, pub wall_how: u8,
    pub import: extra::Import, pub show: extra::Show, pub paper: more::Paper,
    /// keywords used last
    pub words: Vec<String>, /// groups: 0 people, 1 birds, 2 shots; the country for bird names (nothing: that of the computer); names as keywords: 1 English, 2 Vietnamese, 4 Latin
    pub group_tab: u8, pub shots_how: u8, pub once: bool, pub country: Option<String>, pub bird_words: u8,
    pub job: batch::Job, pub presets: std::collections::BTreeMap<String, batch::Job>, pub sheet: batch::Sheet, pub save: save::SaveOpt,
}
impl Default for Cfg { fn default() -> Self { Cfg { lang: lang::system(), card_ask: true, theme: Theme::Dark, scale: 1.0, thumb: 190.0, sort: Sort::Name, desc: false, deep: false, names: true, develop: false, grow: false, around: true, wheel_zoom: false, jpeg_inside: true, ask_delete: true, go_on: false, facts: false, windowed: false, slide_secs: 5.0, slide_fx: 0, slide_mixed: false, slide_names: false, music: vec![], programs: vec![], favs: vec![], last: None, targets: vec![], asked: false, layout: 3, layout_before: 3, style: 0, left: 290.0, split: 0.42, split2: 0.24, folders: true, pixels: false, hist: false, history: vec![], start: None, mark_spot: 0, mark_subject: true, mark_text: true, lens: 0, lens_power: 1.0, lens_size: 340.0, slide_info: false, wall_how: 0, import: Default::default(), show: Default::default(), paper: Default::default(), words: vec![], group_tab: 1, shots_how: 1, once: false, country: None, bird_words: if lang::system() == 1 { 3 } else { 1 }, job: Default::default(), presets: Default::default(), sheet: Default::default(), save: Default::default() } } }

#[derive(Clone, PartialEq, Default)]
pub struct Filter { pub text: String, pub stars: i8, pub exact: bool, pub labels: u8, pub tagged: bool, pub kind: u8, /// 0 off, 1 the subject is in focus, 2 also a little soft, 3 not in focus, 4 no subject found
    pub sharp: u8, /// 0 any subject, 1 birds, 2 other animals, 3 people
    pub who: u8, /// all these keywords
    pub words: Vec<String>, /// only the files of a group
    pub group: Option<Arc<HashSet<PathBuf>>> }
impl Filter { pub fn sharp_ok(&self, s: Option<&crate::focus::Short>) -> bool {
    use crate::{focus::{verdict, Verdict::*}, subject::Kind}; if self.sharp == 0 { return true; } let Some(s) = s else { return false };
    if self.sharp == 4 { return s.kind.is_none(); }
    if !matches!((self.who, s.kind), (0, Some(_)) | (1, Some(Kind::Bird)) | (2, Some(Kind::Animal)) | (3, Some(Kind::Person))) { return false; }
    match (self.sharp, verdict(s.blur)) { (1, Sharp) | (2, Sharp | Soft) | (3, Soft | Blurred | Unknown) => true, _ => false }
} }

#[derive(PartialEq, Clone, Copy)]
pub enum Mode { Browse, Full, Compare, Edit, Slides }

pub struct App {
    pub cfg: Cfg, saved: String, pub work: Arc<Work>, rx: mpsc::Receiver<Msg>,
    pub dir: Option<PathBuf>, list_id: u64, pub loading: bool, pub dir_error: Option<String>, focus_on: Option<PathBuf>,
    pub files: Vec<File>, index: HashMap<PathBuf, usize>, pub shown: Vec<usize>, pub cur: usize, pub sel: BTreeSet<PathBuf>, anchor: usize, pub filter: Filter, stale: bool, last_sort: Instant,
    pub tags: HashSet<PathBuf>, pub thumbs: HashMap<PathBuf, (Option<TextureHandle>, u64)>, frame: u64, wanted: Vec<PathBuf>,
    pub tree: HashMap<PathBuf, Option<Vec<PathBuf>>>, pub open: HashSet<PathBuf>, places: Vec<(String, PathBuf)>, editors: Vec<PathBuf>, pub sharp_mode: u8, sharp: HashMap<PathBuf, Option<Arc<crate::focus::Report>>>, sharp_busy: Option<PathBuf>, shorts: HashMap<PathBuf, crate::focus::Short>, measuring: HashSet<PathBuf>, shorts_for: Option<(u64, usize)>, back: Vec<PathBuf>,
    pub mode: Mode, pub views: view::Views, pub cam: view::Cam, pub full: full::State, pub compare: Vec<PathBuf>, pub focus: usize, came_from: Mode, pub scroll_to: bool, pub tree_to: bool, cols: usize,
    pub edit: Option<edit::Editor>, pub dlg: Option<dialogs::Dialog>, pub toasts: Vec<(String, bool, Instant)>, pub busy: Option<(String, Arc<batch::Progress>)>, /// a card that was just put in, and the one that came last
    pub card: Option<(PathBuf, String)>, pub newest: Option<PathBuf>,
    writing: usize, had_focus: bool, shown_frames: u32, asked_fullscreen: bool, close_after: bool, undo_name: Vec<Vec<(PathBuf, PathBuf)>>,
    #[cfg(windows)] hwnd: isize, last_seen: Option<PathBuf>, fwd: Vec<PathBuf>, pub covers: HashMap<PathBuf, layout::Cover>, cover_busy: usize, wall: Vec<egui::Rect>, drag: Option<Vec<PathBuf>>, drop_to: Option<layout::Drop>, own: HashMap<String, usize>, seed: u64, clip: Option<(Vec<PathBuf>, bool)>, v_was: bool,
    /// comparing: one picture zoomed (times) and moved by itself
    alone: HashMap<PathBuf, (f32, egui::Vec2)>, solo: bool, pub groups: groups::Groups,
}

pub fn run(start: Option<PathBuf>) -> Result<(), String> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon.png")).map_err(|e| e.to_string())?;
    let d3d = std::env::var_os("PPV_D3D").is_some();
    let o = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Pure Photo Viewer").with_app_id("pure-photo-viewer").with_inner_size([1360.0, 860.0]).with_min_inner_size([920.0, 520.0]).with_icon(icon).with_drag_and_drop(true),
        #[cfg(windows)] renderer: if d3d { eframe::Renderer::Wgpu } else { eframe::Renderer::Glow },
        persist_window: true, persistence_path: None, ..Default::default()
    };
    let _ = d3d;
    eframe::run_native("Pure Photo Viewer", o, Box::new(move |c| { let mut a = App::new(&c.egui_ctx, start); #[cfg(windows)] { use raw_window_handle::{HasWindowHandle, RawWindowHandle}; if let Ok(RawWindowHandle::Win32(h)) = c.window_handle().map(|h| h.as_raw()) { a.hwnd = h.hwnd.get(); } } a.frame = 0; Ok(Box::new(a)) })).map_err(|e| e.to_string())
}

/// A number for the mixed order that looks random but stays the same for a name.
fn mixed(n: &str, seed: u64) -> u64 { n.bytes().fold(seed ^ 0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)).wrapping_mul(0x9e3779b97f4a7c15) }
fn cfg_file() -> PathBuf { store::data_dir().join("settings.json") }

impl App {
    fn new(ctx: &egui::Context, start: Option<PathBuf>) -> App {
        let store = Arc::new(Store::open());
        let cfg: Cfg = std::fs::read(cfg_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        lang::set(cfg.lang); style::fonts(ctx); style::apply(ctx, cfg.theme, cfg.scale);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let (tx, rx) = mpsc::channel();
        let tags = store.tags();
        { let s = store.clone(); std::thread::spawn(move || s.trim()); }
        let work = Work::start(tx, ctx.clone(), store);
        let mut a = App {
            saved: serde_json::to_string(&cfg).unwrap_or_default(), cfg, work, rx, dir: None, list_id: 0, loading: false, dir_error: None, focus_on: None, files: vec![], index: HashMap::new(), shown: vec![], cur: 0, sel: BTreeSet::new(), anchor: 0, filter: Filter::default(), stale: false, last_sort: Instant::now(),
            tags, thumbs: HashMap::new(), frame: 0, wanted: vec![], tree: HashMap::new(), open: HashSet::new(), places: sys::places(), editors: vec![], sharp_mode: 0, sharp: HashMap::new(), sharp_busy: None, shorts: HashMap::new(), measuring: HashSet::new(), shorts_for: None, back: vec![],
            mode: Mode::Browse, views: Default::default(), cam: Default::default(), full: Default::default(), compare: vec![], focus: 0, came_from: Mode::Browse, scroll_to: false, tree_to: true, cols: 1,
            edit: None, dlg: None, toasts: vec![], busy: None, card: None, newest: None, writing: 0, had_focus: true, shown_frames: 0, asked_fullscreen: false, close_after: false, undo_name: vec![],
            #[cfg(windows)] hwnd: 0, last_seen: None, fwd: vec![], covers: HashMap::new(), cover_busy: 0, wall: vec![], drag: None, drop_to: None, own: HashMap::new(), seed: 1, clip: None, v_was: false, alone: HashMap::new(), solo: false, groups: Default::default(),
        };
        { let w = a.work.clone(); sys::watch(move |e| w.send(work::Msg::Call(Box::new(move |a: &mut App| a.plugged(e))))); }
        if !a.cfg.asked { a.dlg = Some(dialogs::Dialog::More(more::More::Welcome)); }
        a.name_places();
        a.work.later(sys::editors, |a, v| a.editors = v);
        match start {
            Some(p) if p.is_dir() => { let p = std::path::absolute(&p).unwrap_or(p); a.go(p); }
            Some(p) if p.is_file() => { let p = std::path::absolute(&p).unwrap_or(p); a.open_file(p); }
            _ => { let d = a.cfg.start.clone().filter(|d| d.is_dir()).or_else(|| a.cfg.last.clone().filter(|d| d.is_dir())).or_else(|| a.places.first().map(|p| p.1.clone())); if let Some(d) = d { a.go(d); } }
        }
        a
    }
    pub fn open_file(&mut self, p: PathBuf) { if let Some(d) = p.parent() { self.go_to(d.to_path_buf(), Some(p.clone())); } if decode::is_picture(&p) { if let Some(f) = File::read(&p) { self.files = vec![f]; self.reindex(); self.refilter(); } self.set_mode(Mode::Full); } }
    pub fn say(&mut self, s: impl Into<String>) { self.toasts.push((s.into(), false, Instant::now())); }
    pub fn fail(&mut self, s: impl Into<String>) { let s = s.into(); store::log(&s); self.toasts.push((s, true, Instant::now())); }

    // ---------- folders and lists ----------
    pub fn go(&mut self, d: PathBuf) { self.go_to(d, None); }
    pub fn go_to(&mut self, d: PathBuf, focus: Option<PathBuf>) {
        if let Some(o) = &self.dir { if *o != d { self.back.push(o.clone()); if self.back.len() > 50 { self.back.remove(0); } self.fwd.clear(); } }
        self.cfg.history.retain(|x| *x != d); self.cfg.history.insert(0, d.clone()); self.cfg.history.truncate(25); self.own = self.work.store.own(&d).unwrap_or_default().into_iter().enumerate().map(|(i, n)| (n, i)).collect(); if self.covers.len() > 600 { self.covers.clear(); }
        let mut p = d.parent(); while let Some(q) = p { self.open.insert(q.to_path_buf()); p = q.parent(); }
        if self.groups.open.take().is_some() { self.filter = Filter::default(); } self.groups.list.clear();
        self.dir = Some(d.clone()); self.cfg.last = Some(d.clone()); self.files.clear(); self.index.clear(); self.shown.clear(); self.sel.clear(); self.cur = 0; self.anchor = 0; self.thumbs.clear(); self.focus_on = focus; self.dir_error = None; self.wanted.clear(); self.tree_to = true;
        self.refresh();
        self.need_tree(&d);
    }
    pub fn go_back(&mut self) { if let Some(d) = self.back.pop() { let f = std::mem::take(&mut self.fwd); let old = self.dir.clone(); self.go(d); self.back.pop(); self.fwd = f; self.fwd.extend(old); } }
    pub fn go_forward(&mut self) { if let Some(d) = self.fwd.pop() { let f = std::mem::take(&mut self.fwd); self.go(d); self.fwd = f; } }
    pub fn refresh(&mut self) { if let Some(d) = self.dir.clone() { self.list_id += 1; self.loading = true; self.work.list(self.list_id, d.clone(), self.cfg.deep); if self.tree.get(&d).is_some_and(|x| x.is_some()) { self.work.tree(d); } } }
    pub fn need_tree(&mut self, d: &Path) { if !self.tree.contains_key(d) { self.tree.insert(d.into(), None); self.work.tree(d.into()); } }
    fn reindex(&mut self) { self.index = self.files.iter().enumerate().map(|(i, f)| (f.path.clone(), i)).collect(); }
    pub fn file(&self, p: &Path) -> Option<&File> { self.index.get(p).map(|i| &self.files[*i]) }
    pub fn at(&self, i: usize) -> Option<&File> { self.shown.get(i).map(|k| &self.files[*k]) }
    pub fn current(&self) -> Option<PathBuf> { self.at(self.cur).map(|f| f.path.clone()) }

    pub fn refilter(&mut self) {
        let keep = self.focus_on.clone().or_else(|| self.current()).or_else(|| self.last_seen.take()); let seen = keep.clone();
        let old = self.cur;
        let f = &self.filter; let q = f.text.to_lowercase();
        let ok = |x: &File| (q.is_empty() || q.split_whitespace().all(|w| x.name.to_lowercase().contains(w) || x.info.as_ref().is_some_and(|i| i.model.to_lowercase().contains(w) || i.lens.to_lowercase().contains(w) || i.words.iter().any(|k| k.to_lowercase().contains(w)))))
            && f.group.as_ref().is_none_or(|g| g.contains(&x.path)) && f.words.iter().all(|w| x.info.as_ref().is_some_and(|i| i.words.contains(w)))
            && (match f.stars { 0 => true, -1 => x.stars() == -1, 9 => x.stars() == 0, n if f.exact => x.stars() == n, n => x.stars() >= n })
            && (f.labels == 0 || f.labels >> x.label() & 1 == 1) && (!f.tagged || self.tags.contains(&x.path)) && f.sharp_ok(self.shorts.get(&x.path))
            && (match f.kind { 1 => decode::RAW.contains(&x.ext.as_str()), 2 => matches!(x.ext.as_str(), "jpg" | "jpeg" | "jpe" | "jfif"), 3 => decode::PLAIN.contains(&x.ext.as_str()) && !matches!(x.ext.as_str(), "jpg" | "jpeg" | "jpe" | "jfif"), _ => true });
        let mut v: Vec<usize> = (0..self.files.len()).filter(|i| ok(&self.files[*i])).collect();
        let (s, d, x) = (self.cfg.sort, self.cfg.desc, &self.files);
        v.sort_by(|a, b| { let (a, b) = (&x[*a], &x[*b]); let n = natural(&a.name, &b.name); let o = match s { Sort::Name => n, Sort::Taken => a.when().cmp(&b.when()).then(n), Sort::Changed => a.date.cmp(&b.date).then(n), Sort::Size => a.size.cmp(&b.size).then(n), Sort::Kind => a.ext.cmp(&b.ext).then(n), Sort::Stars => a.stars().cmp(&b.stars()).then(n), Sort::Pixels => { let q = |f: &File| f.info.as_ref().map(|i| i.w * i.h).unwrap_or(0); q(a).cmp(&q(b)).then(n) } Sort::Own => { let q = |f: &File| self.own.get(&f.name).copied().unwrap_or(usize::MAX); q(a).cmp(&q(b)).then(n) } Sort::Mixed => mixed(&a.name, self.seed).cmp(&mixed(&b.name, self.seed)) }; if d { o.reverse() } else { o } });
        self.shown = v; self.stale = false; self.last_sort = Instant::now();
        self.cur = keep.and_then(|p| self.shown.iter().position(|i| self.files[*i].path == p)).unwrap_or(old).min(self.shown.len().saturating_sub(1));
        if self.shown.is_empty() { self.cur = 0; self.last_seen = seen; } else if self.sel.is_empty() { if let Some(p) = self.current() { self.sel.insert(p); } }
        let vis: HashSet<&PathBuf> = self.shown.iter().map(|i| &self.files[*i].path).collect();
        self.sel.retain(|p| vis.contains(p));
    }
    pub fn select(&mut self, i: usize, m: Modifiers) {
        let Some(p) = self.at(i).map(|f| f.path.clone()) else { return };
        if m.shift { let (a, b) = (self.anchor.min(i), self.anchor.max(i)); if !m.command { self.sel.clear(); } for k in a..=b { if let Some(f) = self.at(k) { let p = f.path.clone(); self.sel.insert(p); } } }
        else if m.command { if self.sel.is_empty() { if let Some(c) = self.current() { self.sel.insert(c); } } if !self.sel.remove(&p) { self.sel.insert(p); } self.anchor = i; }
        else { self.sel.clear(); self.sel.insert(p); self.anchor = i; }
        if i != self.cur && !self.full.keep_zoom && self.mode == Mode::Browse { self.cam = Default::default(); }
        self.cur = i;
    }
    /// Files a command works on: the selected ones, or the one being looked at.
    pub fn targets(&self) -> Vec<PathBuf> {
        match self.mode {
            Mode::Compare => self.compare.get(self.focus).cloned().into_iter().collect(),
            Mode::Browse if !self.sel.is_empty() => self.shown.iter().map(|i| &self.files[*i].path).filter(|p| self.sel.contains(*p)).cloned().collect(),
            _ => self.current().into_iter().collect(),
        }
    }
    pub fn step(&mut self, d: isize) {
        let n = self.shown.len() as isize; if n == 0 { return; }
        let mut i = self.cur as isize + d;
        if self.cfg.around && d.abs() == 1 { i = i.rem_euclid(n); } else { i = i.clamp(0, n - 1); }
        if i as usize == self.cur && n > 1 && d != 0 { self.say(if d > 0 { t("This is the last picture.") } else { t("This is the first picture.") }); }
        self.cur = i as usize; self.anchor = self.cur; self.sel.clear(); if let Some(p) = self.current() { self.sel.insert(p); } self.scroll_to = true; self.full.dir = d.signum();
        if !self.full.keep_zoom { self.cam = Default::default(); }
    }
    pub fn set_mode(&mut self, m: Mode) {
        if m == self.mode { return; }
        if m != Mode::Browse && m != Mode::Compare && self.shown.is_empty() { return; }
        if self.mode == Mode::Slides { self.full.end_slides(); }
        self.came_from = self.mode; self.mode = m; self.cam = Default::default(); self.scroll_to = true; self.full.entered = Instant::now();
    }

    // ---------- commands on files ----------
    pub fn rate(&mut self, stars: Option<i8>, label: Option<u8>) {
        let v = self.targets(); if v.is_empty() { return; }
        let mut list = vec![];
        for p in &v {
            let Some(i) = self.index.get(p).copied() else { continue };
            let f = &mut self.files[i];
            // read first, so that nothing known is lost
            let mut x = f.info.clone().unwrap_or_else(|| meta::read(p));
            if let Some(s) = stars { x.rating = s; } if let Some(l) = label { x.label = if x.label == l && v.len() == 1 { 0 } else { l }; }
            list.push((p.clone(), x.rating, x.label)); f.info = Some(x);
        }
        if self.mode != Mode::Browse { self.full.flash = Some((Instant::now(), stars, label)); }
        let inside = self.cfg.jpeg_inside; self.writing += 1;
        self.work.later(move || { let bad: Vec<String> = list.iter().filter_map(|(p, s, l)| meta::write_rating(p, *s, *l, inside).err().map(|e| format!("{}: {e}", p.file_name().unwrap_or_default().to_string_lossy()))).collect(); let new: Vec<File> = list.iter().filter_map(|x| File::read(&x.0)).collect(); (bad, new, list) }, |a, (bad, new, list)| {
            a.writing -= 1;
            a.renew(new);
            if let Some(b) = bad.first() { let n = bad.len(); let b = b.clone(); a.fail(format!("{} ({n}) {b}", t("The stars could not be saved."))); for (p, ..) in list { if let Some(i) = a.index.get(&p).copied() { a.files[i].info = Some(meta::read(&p)); } } }
        });
        if self.filter != Filter::default() || self.cfg.sort == Sort::Stars { self.stale = true; }
        if self.cfg.go_on && stars.is_some() && v.len() == 1 && matches!(self.mode, Mode::Full | Mode::Browse) { self.step(1); }
    }
    /// Adds and removes keywords of some files.
    pub fn change_words(&mut self, v: &[PathBuf], add: &[String], drop: &[String]) {
        for w in add { self.cfg.words.retain(|x| x != w); self.cfg.words.insert(0, w.clone()); } self.cfg.words.truncate(40);
        let mut list = vec![];
        for p in v { let Some(i) = self.index.get(p).copied() else { continue }; let mut x = self.files[i].info.clone().unwrap_or_else(|| meta::read(p)); let old = x.words.clone(); x.words.retain(|w| !drop.contains(w)); for w in add { if !x.words.iter().any(|k| k.to_lowercase() == w.to_lowercase()) { x.words.push(w.clone()); } } if x.words != old { list.push((p.clone(), x.words.clone())); self.files[i].info = Some(x); } }
        if list.is_empty() { return; } if !self.filter.words.is_empty() || !self.filter.text.is_empty() { self.stale = true; }
        let inside = self.cfg.jpeg_inside; self.writing += 1;
        self.work.later(move || { let bad: Vec<String> = list.iter().filter_map(|(p, w)| meta::write_words(p, w, inside).err().map(|e| format!("{}: {e}", p.file_name().unwrap_or_default().to_string_lossy()))).collect(); let new: Vec<File> = list.iter().filter_map(|x| File::read(&x.0)).collect(); (bad, new, list) }, |a, (bad, new, list)| {
            a.writing -= 1; a.renew(new);
            if let Some(b) = bad.first() { let s = format!("{} ({}) {b}", t("The keywords could not be saved."), bad.len()); a.fail(s); for (p, _) in list { if let Some(i) = a.index.get(&p).copied() { a.files[i].info = Some(meta::read(&p)); } } }
        });
    }
    /// Files whose size or date changed because something was written into them: what is known about them stays.
    fn renew(&mut self, new: Vec<File>) { for f in new { if let Some(i) = self.index.get(&f.path).copied() { let old = self.files[i].key(); self.files[i].size = f.size; self.files[i].date = f.date; let k = self.files[i].key(); if k != old { self.work.store.same_picture(&old, &k); if let Some(j) = self.work.store.thumb(&old) { self.work.store.put_thumb(&k, &j); } } if let Some(x) = &self.files[i].info { self.work.store.put_info(&k, x); } } } }
    /// All keywords of this folder and how many pictures have them, the most frequent first.
    pub fn words_here(&self) -> Vec<(String, usize)> { let mut m: HashMap<&str, usize> = HashMap::new(); for f in &self.files { if let Some(i) = &f.info { for w in &i.words { *m.entry(w).or_default() += 1; } } } let mut v: Vec<(String, usize)> = m.into_iter().map(|(a, b)| (a.to_string(), b)).collect(); v.sort_by(|a, b| b.1.cmp(&a.1).then(natural(&a.0, &b.0))); v }
    pub fn edit_words(&mut self) { let v = self.targets(); if !v.is_empty() { self.dlg = Some(dialogs::Dialog::More(more::More::Words(v, String::new()))); } }
    pub fn toggle_tag(&mut self) { let v = self.targets(); let on = !v.iter().all(|p| self.tags.contains(p)); for p in v { self.work.store.set_tag(&p, on); if on { self.tags.insert(p); } else { self.tags.remove(&p); } } if self.filter.tagged { self.stale = true; } }
    /// Takes files out of the lists after they were moved or deleted.
    pub fn gone(&mut self, v: &[PathBuf]) {
        let s: HashSet<&PathBuf> = v.iter().collect();
        self.files.retain(|f| !s.contains(&f.path)); self.sel.retain(|p| !s.contains(p)); self.compare.retain(|p| !s.contains(p));
        for p in v { self.thumbs.remove(p); self.views.forget(p); self.groups_forget(p); }
        let at = self.cur; let keep = self.current(); self.reindex(); self.shown.clear(); self.focus_on = keep.filter(|p| !s.contains(p)); self.refilter(); self.focus_on = None; if self.current().is_none() { self.cur = at.min(self.shown.len().saturating_sub(1)); }
        if self.mode == Mode::Compare && self.compare.len() < 2 { self.mode = Mode::Browse; }
        if self.shown.is_empty() && self.mode == Mode::Full { self.set_mode(Mode::Browse); }
    }
    pub fn delete(&mut self, v: Vec<PathBuf>) {
        if v.is_empty() { return; }
        self.work.later(move || {
            let (mut ok, mut bad) = (vec![], vec![]);
            for p in v { match trash::delete(&p) { Ok(()) => { for s in meta::sidecars(&p) { let shared = s == meta::sidecars(&p)[0] && std::fs::read_dir(p.parent().unwrap_or(Path::new("."))).is_ok_and(|d| d.flatten().any(|e| { let q = e.path(); q != p && q.file_stem() == p.file_stem() && decode::is_raw(&q) })); if s.exists() && !shared && (decode::is_raw(&p) || s != meta::sidecars(&p)[0]) { let _ = trash::delete(&s); } } ok.push(p) } Err(e) => bad.push(format!("{}: {e}", p.display())) } }
            (ok, bad)
        }, |a, (ok, bad)| { a.gone(&ok); if !ok.is_empty() { a.say(format!("{}: {}", t("Moved to the recycle bin"), ok.len())); } if let Some(b) = bad.first() { let b = b.clone(); a.fail(format!("{} {b}", t("Could not delete."))); } });
    }
    /// Copies or moves files to a folder, together with their star files.
    pub fn send_to(&mut self, v: Vec<PathBuf>, d: PathBuf, mv: bool) {
        if v.is_empty() { return; }
        self.cfg.targets.retain(|x| *x != d); self.cfg.targets.insert(0, d.clone()); self.cfg.targets.truncate(8);
        let pr = Arc::new(batch::Progress::default()); pr.all.store(v.len(), std::sync::atomic::Ordering::SeqCst); self.busy = Some((if mv { t("Moving") } else { t("Copying") }.into(), pr.clone())); let st = self.work.store.clone();
        self.work.later(move || {
            let (mut ok, mut bad) = (vec![], vec![]);
            for p in v {
                if pr.stop.load(std::sync::atomic::Ordering::SeqCst) { break; }
                let one = |p: &Path, to: &Path| -> std::io::Result<()> { if mv && std::fs::rename(p, to).is_ok() { return Ok(()); } let n = std::fs::copy(p, to)?; if n != std::fs::metadata(p)?.len() { let _ = std::fs::remove_file(to); return Err(std::io::Error::other("the copy is not complete")); } if let Ok(m) = std::fs::metadata(p).and_then(|m| m.modified()) { let _ = std::fs::File::options().write(true).open(to).and_then(|f| f.set_modified(m)); } if mv { std::fs::remove_file(p)?; } Ok(()) };
                if p.parent() == Some(&d) && mv { continue; }
                let to = save::free_name(&d.join(p.file_name().unwrap_or_default()));
                match one(&p, &to) { Ok(()) => { for (s, q) in meta::sidecars(&p).into_iter().zip(meta::sidecars(&to)) { if s.exists() && !q.exists() && (decode::is_raw(&p) || s != meta::sidecars(&p)[0]) { let _ = one(&s, &q); } } if mv { st.file_moved(&p, &to); } ok.push(p) } Err(e) => bad.push(format!("{}: {e}", p.display())) }
                pr.done.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            (ok, bad, d)
        }, move |a, (ok, bad, d)| { a.busy = None; a.covers.remove(&d); if mv { a.gone(&ok); } if a.dir.as_ref() == Some(&d) { a.refresh(); } a.say(format!("{}: {}", if mv { t("Moved") } else { t("Copied") }, ok.len())); if let Some(b) = bad.first() { let b = b.clone(); a.fail(b); } });
    }
    pub fn turn(&mut self, o: u8) {
        let v = self.targets(); if v.is_empty() { return; }
        let (j, other): (Vec<_>, Vec<_>) = v.into_iter().partition(|p| decode::is_jpeg(p));
        if !other.is_empty() { self.say(t("Only JPEG files can be turned without loss. Open other files in the editor.")); }
        if j.is_empty() { return; }
        self.work.later(move || { let r: Vec<_> = j.into_iter().map(|p| { let r = save::turn_file(&p, o); (p, r) }).collect(); r }, |a, r| {
            for (p, r) in r { match r { Ok(()) => a.touched(&p), Err(e) => a.fail(format!("{}: {e}", p.display())) } }
        });
    }
    /// A file has new contents: read everything again.
    pub fn touched(&mut self, p: &Path) {
        self.thumbs.remove(p); self.views.forget(p); self.sharp.remove(p); self.shorts.remove(p); self.groups_forget(p); self.wanted.clear();
        if let Some(f) = File::read(p) { match self.index.get(p).copied() { Some(i) => self.files[i] = f, None => if Some(p.parent().unwrap_or(p)) == self.dir.as_deref() { self.files.push(f); self.reindex(); self.stale = true; } } }
        self.want_info();
    }
    fn want_info(&self) { self.work.want_infos(self.shown.iter().map(|i| &self.files[*i]).filter(|f| f.info.is_none()).cloned().collect()); }

    fn receive(&mut self, ctx: &egui::Context) {
        let t0 = Instant::now();
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::List(id, r) => if id == self.list_id {
                    self.loading = false;
                    match r {
                        Ok(v) => {
                            let looking = if self.mode == Mode::Browse { None } else { self.current() };
                            // keep what is already known about files that did not change
                            let mut old: HashMap<PathBuf, File> = std::mem::take(&mut self.files).into_iter().map(|f| (f.path.clone(), f)).collect();
                            self.files = v.into_iter().map(|mut f| { if let Some(o) = old.remove(&f.path) { if o.size == f.size && o.date == f.date { f.info = o.info; } else { self.thumbs.remove(&f.path); self.views.forget(&f.path); self.sharp.remove(&f.path); self.shorts.remove(&f.path); self.groups_forget(&f.path); } } f }).collect();
                            self.reindex(); let had = self.focus_on.is_some(); self.shown.clear(); let c = looking.or_else(|| self.sel.iter().next().cloned()); if !had { self.focus_on = c; } self.refilter(); self.focus_on = None; self.scroll_to = true; self.wanted.clear();
                            if self.sel.is_empty() { if let Some(p) = self.current() { self.sel.insert(p); } } self.anchor = self.cur;
                            self.want_info();
                            if self.shown.is_empty() && self.mode == Mode::Full { self.set_mode(Mode::Browse); }
                        }
                        Err(e) => { self.dir_error = Some(e); self.files.clear(); self.reindex(); self.shown.clear(); }
                    }
                },
                Msg::Tree(p, v) => { self.tree.insert(p, Some(v)); }
                Msg::Thumb(p, r) => { let x = r.ok().map(|p| ctx.load_texture("th", egui::ColorImage::from_rgba_unmultiplied([p.w, p.h], &p.px), view::smooth())); self.thumbs.insert(p, (x, self.frame)); }
                Msg::Info(p, i) => if let Some(k) = self.index.get(&p).copied() { if self.files[k].info.is_none() { self.files[k].info = Some(i); if matches!(self.cfg.sort, Sort::Taken | Sort::Stars | Sort::Pixels) || self.filter.stars != 0 || self.filter.labels != 0 || !self.filter.text.is_empty() || !self.filter.words.is_empty() { self.stale = true; } } },
                Msg::Call(f) => f(self),
                m => view::on_view(self, m),
            }
            // never stop the window for long
            if t0.elapsed().as_millis() > 14 { ctx.request_repaint(); break; }
        }
    }
    /// Asks for thumbnails, if the list has changed.
    pub fn need_thumbs(&mut self, v: Vec<PathBuf>) {
        let v: Vec<PathBuf> = v.into_iter().filter(|p| !self.thumbs.contains_key(p)).collect();
        if v == self.wanted { return; }
        self.work.want_thumbs(v.iter().filter_map(|p| self.file(p).cloned()).collect()); self.wanted = v;
    }
    pub fn thumb(&mut self, p: &Path) -> Option<TextureHandle> { let f = self.frame; self.thumbs.get_mut(p).and_then(|x| { x.1 = f; x.0.clone() }) }

    fn keys(&mut self, ctx: &egui::Context) {
        if self.dlg.is_some() || ctx.wants_keyboard_input() || self.mode == Mode::Edit { return; }
        let k = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let c = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, k));
        let big = matches!(self.mode, Mode::Full | Mode::Slides);
        if self.mode != Mode::Slides && k(Key::U) { self.toggle_groups(); return; }
        if self.cards() { if k(Key::Escape) { self.toggle_groups(); } if k(Key::F1) { self.dlg = Some(dialogs::Dialog::Help); } if k(Key::F5) { self.refresh(); } if k(Key::Tab) {} return; }
        self.clip_keys(ctx);
        self.filter_keys(ctx);
        // stars and labels
        for (i, x) in [Key::Num0, Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5].into_iter().enumerate() { if k(x) { self.rate(Some(i as i8), None); } }
        for (i, x) in [Key::Num6, Key::Num7, Key::Num8, Key::Num9].into_iter().enumerate() { if k(x) { self.rate(None, Some(i as u8 + 1)); } }
        if k(Key::X) { let v = self.targets(); let on = v.iter().all(|p| self.file(p).is_some_and(|f| f.stars() == -1)); self.rate(Some(if on { 0 } else { -1 }), None); }
        if k(Key::Backslash) || k(Key::T) { self.toggle_tag(); }
        if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Delete)) || k(Key::Delete) { let v = self.targets(); if !v.is_empty() { if self.cfg.ask_delete { self.dlg = Some(dialogs::Dialog::Delete(v)); } else { self.delete(v); } } }
        if self.mode != Mode::Slides {
            if k(Key::L) { self.turn(8); } if k(Key::R) { self.turn(6); }
            if k(Key::E) { self.start_edit(); }
            if k(Key::S) { self.start_slides(); }
            if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::I)) || ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::Enter)) { self.file_properties(); }
            if k(Key::I) { self.cfg.facts = !self.cfg.facts; } if c(Key::H) { self.cfg.hist = !self.cfg.hist; }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::I)) { self.start_import(); }
            if k(Key::G) { self.edit_words(); } if k(Key::N) { self.ask_bird(false); }
            if k(Key::W) { self.reveal(); } if k(Key::F7) { self.shuffle(); }
            if c(Key::P) { let v = self.targets(); if !v.is_empty() { self.dlg = Some(dialogs::Dialog::More(more::More::Print(v))); } }
            if k(Key::D) { self.cfg.develop = !self.cfg.develop; self.say(if self.cfg.develop { t("RAW files: developed from the sensor data") } else { t("RAW files: the camera's own picture") }); }
            if c(Key::E) { self.open_outside(); }
            if self.mode == Mode::Browse { let up = c(Key::Plus) || c(Key::Equals) || ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Plus) || i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Equals)); let down = c(Key::Minus); if up || down { let l = style::sizes(); let x = if up { l.iter().find(|x| x.1 > self.cfg.scale + 0.02) } else { l.iter().rev().find(|x| x.1 < self.cfg.scale - 0.02) }; if let Some(x) = x { self.set_size(ctx, x.1); } } }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::K)) { self.copy_deep(); }
            if c(Key::M) { self.dlg = Some(dialogs::Dialog::Send(self.targets(), true)); } if c(Key::K) { self.dlg = Some(dialogs::Dialog::Send(self.targets(), false)); }
            if c(Key::Z) { self.undo_rename(); }
        }
        if k(Key::F1) { self.dlg = Some(dialogs::Dialog::Help); }
        match self.mode {
            Mode::Browse => {
                if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter)) { self.toggle_window_view(); } if k(Key::F6) { self.set_layout((self.cfg.layout + 1) % 6); }
                if self.has_big() { self.zoom_keys(&k); if k(Key::K) { self.full.keep_zoom = !self.full.keep_zoom; } if k(Key::Space) { self.step(1); } } else if k(Key::O) { self.sharp_mode = 1; self.set_mode(Mode::Full); }
                if k(Key::Escape) { if self.drag.is_some() {} else if self.groups.open.is_some() { self.close_group(); } else if self.filter != Filter::default() { self.filter = Filter::default(); self.refilter(); self.scroll_to = true; } else if self.cfg.layout == 5 { self.toggle_window_view(); } }
                if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowLeft)) { self.go_back(); } if ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowRight)) { self.go_forward(); }
                if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::N)) { if let Some(d) = self.dir.clone() { self.dlg = Some(dialogs::Dialog::Name(d, t("New folder").into(), false)); } }
                if c(Key::D) { self.sel.clear(); } if c(Key::I) { self.invert(); }
                if k(Key::Enter) || k(Key::F) { self.set_mode(Mode::Full); } if k(Key::F5) { self.thumbs.clear(); self.covers.clear(); self.refresh(); }
                if k(Key::F2) { self.start_rename(); } if k(Key::C) { self.start_compare(); }
                if k(Key::Backspace) { if let Some(d) = self.dir.as_ref().and_then(|d| d.parent()).map(|d| d.to_path_buf()) { let old = self.dir.clone(); self.go(d); self.focus_on = old; } }
                if c(Key::A) { self.sel = self.shown.iter().map(|i| self.files[*i].path.clone()).collect(); }
                if c(Key::O) { self.pick_folder(); }
                let n = self.cols as isize; let page = n * 4;
                let sh = |x: Key| ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, x));
                let mv: Option<isize> = if sh(Key::ArrowRight) { Some(1) } else if sh(Key::ArrowLeft) { Some(-1) } else if sh(Key::ArrowDown) { Some(self.wall_step(true).map(|i| i as isize - self.cur as isize).unwrap_or(n)) } else if sh(Key::ArrowUp) { Some(self.wall_step(false).map(|i| i as isize - self.cur as isize).unwrap_or(-n)) } else { None };
                if let (Some(d), false) = (mv, self.shown.is_empty()) { let i = (self.cur as isize + d).clamp(0, self.shown.len() as isize - 1) as usize; self.select(i, Modifiers::SHIFT); self.scroll_to = true; }
                let mv: Option<isize> = if k(Key::ArrowRight) { Some(1) } else if k(Key::ArrowLeft) { Some(-1) } else if k(Key::ArrowDown) { Some(self.wall_step(true).map(|i| i as isize - self.cur as isize).unwrap_or(n)) } else if k(Key::ArrowUp) { Some(self.wall_step(false).map(|i| i as isize - self.cur as isize).unwrap_or(-n)) } else if k(Key::PageDown) { Some(page) } else if k(Key::PageUp) { Some(-page) } else if k(Key::Home) { Some(-(self.shown.len() as isize)) } else if k(Key::End) { Some(self.shown.len() as isize) } else { None };
                if let Some(d) = mv { let a = self.cfg.around; self.cfg.around = false; self.step(d); self.cfg.around = a; self.toasts.retain(|x| x.1 || (x.0 != t("This is the last picture.") && x.0 != t("This is the first picture."))); }
            }
            Mode::Full | Mode::Slides => {
                let many = |l: [Key; 4]| -> isize { ctx.input_mut(|i| l.iter().map(|x| i.count_and_consume_key(Modifiers::NONE, *x)).sum::<usize>()) as isize }; let d = many([Key::ArrowRight, Key::PageDown, Key::ArrowDown, Key::Space]) - many([Key::ArrowLeft, Key::PageUp, Key::ArrowUp, Key::Backspace]); if d != 0 { self.step(d); self.full.next_at = None; }
                if c(Key::Enter) { self.cfg.layout = 5; self.set_mode(Mode::Browse); }
                if k(Key::Home) { self.step(-(self.shown.len() as isize)); } if k(Key::End) { self.step(self.shown.len() as isize); }
                if k(Key::Enter) || k(Key::Escape) || (big && k(Key::F)) { let slides = self.mode == Mode::Slides; self.set_mode(if slides && self.came_from == Mode::Full { Mode::Full } else { Mode::Browse }); }
                if k(Key::P) { self.full.pause = !self.full.pause; self.full.next_at = None; }
                if k(Key::C) && self.mode == Mode::Full { self.start_compare(); }
                if k(Key::F11) { self.cfg.windowed = !self.cfg.windowed; }
                if k(Key::K) { self.full.keep_zoom = !self.full.keep_zoom; let on = self.full.keep_zoom; self.say(if on { t("Zoom stays the same for the next pictures") } else { t("Every picture starts fitted to the screen") }); }
                self.zoom_keys(&k);
            }
            Mode::Compare => {
                if k(Key::F) { self.solo = !self.solo; } if k(Key::F11) { self.cfg.windowed = !self.cfg.windowed; }
                if self.solo && k(Key::Escape) { self.solo = false; }
                if self.solo { let n = self.compare.len().max(1); if k(Key::ArrowRight) || k(Key::Space) { self.focus = (self.focus + 1) % n; } if k(Key::ArrowLeft) { self.focus = (self.focus + n - 1) % n; } }
                if let Some(p) = self.compare.get(self.focus).cloned() { for (x, z) in [(Key::Plus, 1.25), (Key::Equals, 1.25), (Key::Minus, 0.8)] { if c(x) { self.alone.entry(p.clone()).or_insert((1.0, egui::Vec2::ZERO)).0 *= z; } } }
                if k(Key::Escape) || k(Key::Enter) { let p = self.compare.get(self.focus).cloned(); self.set_mode(Mode::Browse); if let Some(i) = p.and_then(|p| self.shown.iter().position(|i| self.files[*i].path == p)) { self.select(i, Modifiers::NONE); } }
                if k(Key::Tab) { self.focus = (self.focus + 1) % self.compare.len().max(1); }
                if k(Key::ArrowRight) { self.compare_step(1); } if k(Key::ArrowLeft) { self.compare_step(-1); }
                self.zoom_keys(&k);
            }
            Mode::Edit => {}
        }
    }
    fn zoom_keys(&mut self, k: &impl Fn(Key) -> bool) {
        if k(Key::Plus) || k(Key::Equals) { self.full.zoom_by = 1.25; } if k(Key::Minus) { self.full.zoom_by = 0.8; }
        if self.work.ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::O)) { self.cfg.mark_spot = (self.cfg.mark_spot + 1) % 3; if self.sharp_mode == 0 { self.sharp_mode = 1; } self.say([t("Area (the camera's frame)"), t("Point (a small cross)"), t("Area and point")][self.cfg.mark_spot as usize]); }
        if k(Key::O) { self.next_sharp_mode(); }
        if k(Key::A) || k(Key::Z) { self.full.toggle_zoom = true; } if k(Key::B) { self.cam = Default::default(); self.alone.clear(); }
    }
    pub fn pick_folder(&mut self) { let d = self.dir.clone(); self.work.later(move || { let mut f = rfd::FileDialog::new(); if let Some(d) = d { f = f.set_directory(d); } f.pick_folder() }, |a, r| if let Some(d) = r { a.go(d) }); }
    /// Copies the files; a single picture also as an image. On Windows they can be pasted in Explorer, a chat or an e-mail.
    pub fn copy_files(&mut self, ctx: &egui::Context, cut: bool) {
        let v = self.targets(); if v.is_empty() { return; } self.clip = Some((v.clone(), cut));
        let pic = if v.len() == 1 && !cut { self.views.get(&v[0], self.cfg.develop).and_then(|e| e.small.clone()) } else { None };
        #[cfg(windows)] { let _ = ctx; if !sys::clip::set(&v, cut, pic.as_ref().map(|s| &s.pic)) { self.fail(t("The clipboard is used by another program.")); return; } }
        #[cfg(not(windows))] { if let Some(s) = pic { ctx.copy_image(egui::ColorImage::from_rgba_unmultiplied([s.pic.w, s.pic.h], &s.pic.px)); } else { ctx.copy_text(v.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n")); } }
        self.say(format!("{}: {}", if cut { t("Cut files") } else { t("Copied") }, if v.len() == 1 { v[0].file_name().unwrap_or_default().to_string_lossy().into_owned() } else { format!("{} {}", v.len(), t("pictures")) }));
    }
    pub fn can_paste(&self) -> bool { cfg!(windows) || self.clip.is_some() }
    pub fn paste_into(&mut self, d: PathBuf) {
        #[cfg(windows)] let (v, cut) = sys::clip::get();
        #[cfg(not(windows))] let (v, cut) = self.clip.clone().unwrap_or_default();
        let v: Vec<PathBuf> = v.into_iter().filter(|p| p.is_file() && !(cut && p.parent() == Some(&d))).collect();
        if v.is_empty() { self.say(t("There are no files to paste.")); return; }
        if cut { self.clip = None; #[cfg(windows)] sys::clip::clear(); } self.send_to(v, d, cut);
    }
    /// Ctrl+C, X and V arrive as events, not as keys.
    fn clip_keys(&mut self, ctx: &egui::Context) {
        let (mut copy, mut cut, mut paste, mut no, mut del) = (false, false, false, false, false); ctx.input(|i| for e in &i.events { match e { egui::Event::Copy => copy = true, egui::Event::Cut => match (i.modifiers.shift, i.modifiers.command) { (true, true) => no = true, (true, false) => del = true, _ => cut = true }, egui::Event::Paste(_) => paste = true, _ => {} } });
        #[cfg(windows)] { let ctrl = ctx.input(|i| i.focused && i.modifiers.command); let (down, since) = sys::clip::v_key(); paste = ctrl && !self.v_was && (down || since); self.v_was = down; if ctrl { ctx.request_repaint_after(std::time::Duration::from_millis(20)); } }
        #[cfg(not(windows))] { paste |= ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::V)); self.v_was = paste; }
        if no && matches!(self.mode, Mode::Browse | Mode::Full) { self.show_only(|f| f.stars = if f.stars == -1 { 0 } else { -1 }); }
        if del { let v = self.targets(); if !v.is_empty() { self.dlg = Some(dialogs::Dialog::Delete(v)); } }
        if copy { self.copy_files(ctx, false); } if cut && self.mode == Mode::Browse { self.copy_files(ctx, true); } if paste && self.mode == Mode::Browse { if let Some(d) = self.dir.clone() { self.paste_into(d); } }
    }
    /// Ctrl and a number shows only pictures with these stars; the same keys again show everything.
    fn filter_keys(&mut self, ctx: &egui::Context) {
        if !matches!(self.mode, Mode::Browse | Mode::Full) { return; }
        let (all, one) = (Modifiers::COMMAND | Modifiers::SHIFT, Modifiers::COMMAND); let key = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_key(m, k));
        // first with Shift: at least this many. On some keyboards Shift+1 arrives as "!"
        for (i, x) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5].into_iter().enumerate() { let n = i as i8 + 1; if key(all, x) || (n == 1 && key(all, Key::Exclamationmark)) { self.show_only(|f| { let on = f.stars == n && !f.exact; f.stars = if on { 0 } else { n }; f.exact = false; }); } }
        if key(all, Key::Backslash) { let v: Vec<PathBuf> = self.files.iter().filter(|f| self.tags.contains(&f.path)).map(|f| f.path.clone()).collect(); for p in v { self.work.store.set_tag(&p, false); self.tags.remove(&p); } self.refilter(); }
        for (i, x) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5].into_iter().enumerate() { let n = i as i8 + 1; if key(one, x) { self.show_only(|f| { let on = f.stars == n && f.exact; f.stars = if on { 0 } else { n }; f.exact = !on; }); } }
        if key(one, Key::Num0) { self.show_only(|f| { f.stars = if f.stars == 9 { 0 } else { 9 }; f.exact = false; }); }
        for (i, x) in [Key::Num6, Key::Num7, Key::Num8, Key::Num9].into_iter().enumerate() { let b = 1u8 << (i + 1); if key(one, x) { self.show_only(|f| f.labels = if f.labels == b { 0 } else { b }); } }
        if key(one, Key::T) { self.show_only(|f| f.tagged = !f.tagged); }
        if key(one, Key::J) { self.show_only(|f| f.sharp = if f.sharp == 1 { 0 } else { 1 }); }
        if key(one, Key::Backslash) { self.sel = self.shown.iter().map(|i| &self.files[*i].path).filter(|p| self.tags.contains(*p)).cloned().collect(); }
    }
    /// Changes the filter and tells what is shown now.
    pub fn show_only(&mut self, f: impl FnOnce(&mut Filter)) {
        let old = self.filter.clone(); f(&mut self.filter); self.refilter(); self.scroll_to = true;
        if self.shown.is_empty() && self.mode == Mode::Full && self.filter.sharp == old.sharp { self.filter = old; self.refilter(); self.say(t("No picture fits the filter.")); return; }
        let f = &self.filter; let mut s = vec![]; match f.stars { 0 => {} 9 => s.push(t("No stars").to_string()), -1 => s.push(t("Rejected").to_string()), n => s.push(format!("{}{}", if f.exact { "" } else { "≥ " }, "★".repeat(n as usize))) }
        for l in 1..=5u8 { if f.labels >> l & 1 == 1 { s.push(style::label_name(l).to_string()); } } if f.tagged { s.push(t("Only tagged pictures").into()); } if f.sharp == 1 { s.push(t("In focus").into()); }
        s.extend(f.words.iter().cloned()); if s.is_empty() { s.push(t("All").into()); } self.toasts.retain(|x| x.1); self.say(format!("{}:  {} / {}", s.join("  ·  "), self.shown.len(), self.files.len()));
    }
    pub fn invert(&mut self) { self.sel = self.shown.iter().map(|i| &self.files[*i].path).filter(|p| !self.sel.contains(*p)).cloned().collect(); }
    pub fn reveal(&mut self) { if let Some(p) = self.targets().first().cloned().or_else(|| self.dir.clone()) { if let Err(e) = sys::reveal(&p) { self.fail(e); } } }
    pub fn file_properties(&mut self) { if let Some(p) = self.targets().first() { if let Err(e) = sys::properties(p) { self.fail(e); } } }
    pub fn start_compare(&mut self) {
        let mut v = self.targets(); if v.len() < 2 { v = (self.cur..self.shown.len()).chain(0..self.cur).take(2).filter_map(|i| self.at(i).map(|f| f.path.clone())).collect(); }
        if v.len() < 2 { self.say(t("Select two to four pictures to compare.")); return; }
        v.truncate(4); self.compare = v; self.focus = 0; self.alone.clear(); self.solo = false; self.set_mode(Mode::Compare);
    }
    /// Puts the next picture into the marked field.
    pub fn compare_step(&mut self, d: isize) {
        let n = self.shown.len() as isize; let Some(p) = self.compare.get(self.focus) else { return };
        let Some(mut i) = self.shown.iter().position(|i| self.files[*i].path == *p).map(|i| i as isize) else { return };
        for _ in 0..n { i = (i + d).rem_euclid(n); let q = self.files[self.shown[i as usize]].path.clone(); if !self.compare.contains(&q) { self.compare[self.focus] = q; break; } }
    }
    pub fn next_sharp_mode(&mut self) { self.sharp_mode = (self.sharp_mode + 1) % 3; self.say(match self.sharp_mode { 1 => t("Focus check: where the camera focused"), 2 => t("Focus check: all sharp places are marked"), _ => t("Focus check is off") }); }
    /// The focus check of a picture, or nothing while it is being measured. One picture at a time, the wanted one first.
    pub fn sharpness(&mut self, p: &Path) -> Option<Arc<crate::focus::Report>> {
        if let Some(r) = self.sharp.get(p) { return Some(r.clone().unwrap_or_default()); }
        if self.sharp_busy.is_none() {
            if self.sharp.len() > 400 { self.sharp.clear(); }
            self.sharp_busy = Some(p.into()); let (a, b) = (p.to_path_buf(), p.to_path_buf());
            self.work.later(move || std::panic::catch_unwind(|| crate::focus::check(&a).ok()).ok().flatten(), move |s, r| { s.sharp_busy = None; if let (Some(r), Some(f)) = (&r, s.file(&b)) { let k = store::key(&b, f.size, f.date); let q = r.short(); s.work.store.put_sharp(&k, &q); s.shorts.insert(b.clone(), q); } s.sharp.insert(b, r.map(Arc::new)); });
        }
        None
    }
    /// Files the focus filter still has to look at.
    pub fn unmeasured(&self) -> usize { if self.filter.sharp == 0 { 0 } else { self.files.iter().filter(|f| !self.shorts.contains_key(&f.path)).count() } }
    /// Measures the pictures of this folder for the focus filter, a few at a time.
    pub fn measure_folder(&mut self) {
        if self.filter.sharp == 0 || self.loading || self.files.is_empty() { return; }
        let me = (self.list_id, self.files.len());
        if self.shorts_for != Some(me) {
            // first everything that is known from before
            if !self.measuring.is_empty() { return; } self.shorts_for = Some(me); self.measuring.insert(PathBuf::new());
            let v: Vec<(PathBuf, String)> = self.files.iter().filter(|f| !self.shorts.contains_key(&f.path)).map(|f| (f.path.clone(), store::key(&f.path, f.size, f.date))).collect(); let w = self.work.clone();
            self.work.later(move || v.into_iter().filter_map(|(p, k)| w.store.sharp(&k).map(|s| (p, s))).collect::<Vec<_>>(), |a, v| { a.measuring.clear(); a.shorts.extend(v); a.stale = true; });
            return;
        }
        let many = (std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2) / 4).clamp(1, 3);
        while self.measuring.len() < many {
            let Some(f) = self.files.iter().find(|f| !self.shorts.contains_key(&f.path) && !self.measuring.contains(&f.path)) else { break };
            let (p, q, k) = (f.path.clone(), f.path.clone(), store::key(&f.path, f.size, f.date)); let w = self.work.clone(); self.measuring.insert(p.clone());
            self.work.later(move || { let r = std::panic::catch_unwind(|| crate::focus::check(&p)); let s = match r { Ok(Ok(r)) => r.short(), Ok(Err(e)) => { store::log(&format!("{}: {e}", p.display())); Default::default() } Err(_) => Default::default() }; w.store.put_sharp(&k, &s); s }, move |a, s| { a.measuring.remove(&q); a.shorts.insert(q, s); a.stale = true; });
        }
    }
    /// Programs for "Open with": the user's own first, then those found on the computer.
    pub fn programs(&self) -> Vec<PathBuf> { let mut v = self.cfg.programs.clone(); for e in &self.editors { if !v.contains(e) { v.push(e.clone()); } } v }
    pub fn open_in(&mut self, p: &Path) {
        let f = self.targets(); if f.is_empty() { return; }
        if f.len() > 30 { self.fail(t("Please choose at most 30 pictures.")); return; }
        match sys::open_with(p, &f) { Ok(()) => self.say(format!("{}: {}", t("Opening in"), sys::program_name(p))), Err(e) => self.fail(e) }
    }
    /// Text for the button that hands the picture to Photoshop or another program.
    pub fn outside_hint(&self) -> String { format!("{} (Ctrl+E)", self.programs().first().map(|p| format!("{}: {}", t("Open with"), sys::program_name(p))).unwrap_or_else(|| t("Open with").into())) }
    pub fn open_outside(&mut self) { match self.programs().first().cloned() { Some(p) => self.open_in(&p), None => self.add_program() } }
    pub fn add_program(&mut self) { self.work.later(|| rfd::FileDialog::new().pick_file(), |a, r| if let Some(p) = r { a.cfg.programs.retain(|x| *x != p); a.cfg.programs.insert(0, p); }); }
    pub fn start_rename(&mut self) { let v = self.targets(); if v.len() == 1 { let n = v[0].file_name().unwrap_or_default().to_string_lossy().into_owned(); self.dlg = Some(dialogs::Dialog::Name(v[0].clone(), n, true)); } else if v.len() > 1 { self.dlg = Some(dialogs::Dialog::rename(v)); } }
    pub fn do_rename(&mut self, plan: Vec<(PathBuf, PathBuf)>) {
        match batch::rename(&plan) {
            Ok(n) => { self.say(format!("{}: {n}", t("Renamed"))); for (a, b) in &plan { if self.tags.remove(a) { self.tags.insert(b.clone()); self.work.store.set_tag(a, false); self.work.store.set_tag(b, true); } self.work.store.file_moved(a, b); } self.focus_on = plan.first().map(|x| x.1.clone()); self.undo_name.push(plan.into_iter().map(|(a, b)| (b, a)).collect()); }
            Err(e) => self.fail(e),
        }
        self.refresh();
    }
    pub fn undo_rename(&mut self) { if let Some(p) = self.undo_name.pop() { match batch::rename(&p) { Ok(_) => self.say(t("The old names are back.")), Err(e) => self.fail(e) } self.refresh(); } }
    pub fn start_edit(&mut self) { if let Some(p) = self.targets().first().cloned() { let dev = self.cfg.develop; if let Some(i) = self.shown.iter().position(|i| self.files[*i].path == p) { self.cur = i; } self.edit = Some(edit::Editor::new(p.clone())); self.set_mode(Mode::Edit); self.work.later(move || (decode::open(&p, 0, dev), p), |a, (r, p)| if let Some(e) = a.edit.as_mut().filter(|e| e.path == p) { match r { Ok(s) => e.loaded(s.pic), Err(x) => { a.edit = None; a.mode = Mode::Browse; a.fail(x); } } }); } }
    pub fn start_slides(&mut self) { if self.shown.is_empty() { return; } self.set_mode(Mode::Slides); let m = self.cfg.music.clone(); self.full.start_slides(m); }

    fn toasts(&mut self, ctx: &egui::Context) {
        self.toasts.retain(|x| x.2.elapsed().as_secs_f32() < if x.1 { 9.0 } else { 3.5 });
        if self.toasts.len() > 4 { self.toasts.remove(0); }
        let mut y = -52.0; let mut close = None;
        for (i, (s, bad, _)) in self.toasts.iter().enumerate().rev() {
            egui::Area::new(egui::Id::new(("toast", i))).anchor(egui::Align2::CENTER_BOTTOM, [0.0, y]).order(egui::Order::Tooltip).show(ctx, |ui| {
                let r = egui::Frame::new().fill(if *bad { Color32::from_rgb(120, 34, 34) } else { Color32::from_rgb(36, 40, 46) }).corner_radius(10).inner_margin(egui::Margin::symmetric(16, 10)).show(ui, |ui| { ui.set_max_width(620.0); ui.horizontal_wrapped(|ui| { ui.label(egui::RichText::new(if *bad { ic::WARNING } else { ic::CHECK_CIRCLE }).color(Color32::WHITE).size(18.0)); ui.label(egui::RichText::new(s).color(Color32::WHITE)); }); });
                if r.response.interact(egui::Sense::click()).clicked() { close = Some(i); } y -= r.response.rect.height() + 8.0;
            });
        }
        if let Some(i) = close { self.toasts.remove(i); }
        if !self.toasts.is_empty() { ctx.request_repaint_after(std::time::Duration::from_millis(300)); }
        // progress of long work
        if let Some((s, p)) = &self.busy {
            use std::sync::atomic::Ordering::SeqCst;
            let (d, n) = (p.done.load(SeqCst), p.all.load(SeqCst));
            egui::Area::new(egui::Id::new("busy")).anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, -48.0]).order(egui::Order::Foreground).show(ctx, |ui| egui::Frame::popup(ui.style()).show(ui, |ui| { ui.set_width(280.0); ui.label(style::bold(format!("{s}  {d} / {n}"))); ui.add(egui::ProgressBar::new(d as f32 / n.max(1) as f32)); ui.horizontal(|ui| { let k = p.note.lock().unwrap().clone(); if ui.button(t("Stop")).clicked() { p.stop.store(true, SeqCst); } ui.add(egui::Label::new(egui::RichText::new(k).small()).truncate()); }); }));
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }
    fn save_cfg(&mut self) { let s = serde_json::to_string(&self.cfg).unwrap_or_default(); if s != self.saved { let _ = std::fs::create_dir_all(store::data_dir()); if let Err(e) = meta::replace_file(&cfg_file(), s.as_bytes(), false) { store::log(&e); } self.saved = s; } }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.frame += 1;
        self.receive(ctx);
        self.measure_folder(); self.groups_step();
        if self.stale && self.last_sort.elapsed().as_millis() > 350 { self.refilter(); } else if self.stale { ctx.request_repaint_after(std::time::Duration::from_millis(200)); }
        // screen size decides how large pictures are prepared
        let m = ctx.input(|i| i.viewport().monitor_size).map(|m| m.x.max(m.y) * ctx.pixels_per_point()).unwrap_or(1920.0) as usize;
        self.views.want = m.clamp(1280, 4096);
        // look for new files when the window is used again
        let f = ctx.input(|i| i.focused); if f && !self.had_focus && matches!(self.mode, Mode::Browse | Mode::Full) && self.writing == 0 && self.busy.is_none() && !self.loading { self.refresh(); } self.had_focus = f;
        let drop = ctx.input(|i| i.raw.dropped_files.clone()); if let Some(p) = drop.first().and_then(|f| f.path.clone()) { if p.is_dir() { self.set_mode(Mode::Browse); self.go(p); } else { self.open_file(p); } }
        self.keys(ctx);
        let want = matches!(self.mode, Mode::Slides) || (self.mode == Mode::Full && !self.cfg.windowed) || (self.mode == Mode::Compare && self.solo && !self.cfg.windowed);
        if want != self.asked_fullscreen { self.asked_fullscreen = want; ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(want)); }
        match self.mode { Mode::Browse => { self.browse(ctx); self.arrange(ctx); } Mode::Full | Mode::Slides => self.full_view(ctx), Mode::Compare => self.compare_view(ctx), Mode::Edit => self.edit_view(ctx) }
        self.dialogs(ctx); /* settings are kept every few seconds, not only when the app is closed */ let id = egui::Id::new("kept"); let now = ctx.input(|i| i.time); if self.cfg.asked && now - ctx.data(|d| d.get_temp::<f64>(id)).unwrap_or(-9.0) > 2.0 { ctx.data_mut(|d| d.insert_temp(id, now)); self.save_cfg(); if self.saved.is_empty() { ctx.request_repaint(); } }
        self.ask_card(ctx); self.fetching(ctx); self.toasts(ctx);
        // prepare neighbours, so that the next picture is there at once
        let (keep, full) = self.keep_list();
        self.views.finish(&keep, &full, &self.work);
        if self.thumbs.len() > 1500 { let f = self.frame; self.thumbs.retain(|_, x| f - x.1 < 400); if self.thumbs.len() > 3000 { self.thumbs.clear(); } self.wanted.clear(); }
        if self.frame % 120 == 0 || ctx.input(|i| i.viewport().close_requested()) { self.save_cfg(); }
        if ctx.input(|i| i.viewport().close_requested()) && !self.close_after {
            if self.edit.as_ref().is_some_and(|e| e.dirty()) { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); self.dlg = Some(dialogs::Dialog::Unsaved(true)); }
            else if self.writing > 0 || self.busy.is_some() { ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose); self.say(t("One moment: files are still being written.")); }
        }
        // after the window library has set its own
        #[cfg(windows)] if self.hwnd != 0 && matches!(self.shown_frames, 1 | 5) { sys::window_icon(self.hwnd); }
        self.shown_frames += 1; if self.shown_frames == 5 && std::env::var_os("PPV_TEST").is_some() { store::log("window ready"); }
        if self.shown_frames < 6 { ctx.request_repaint(); }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) { self.save_cfg(); if crate::fetch::busy() { crate::fetch::stop(); std::thread::sleep(std::time::Duration::from_millis(450)); } }
}
impl App {
    fn keep_list(&mut self) -> (Vec<PathBuf>, Vec<PathBuf>) {
        if self.mode == Mode::Compare { return (self.compare.clone(), self.compare.clone()); }
        if self.mode == Mode::Edit { return (vec![], vec![]); }
        let n = self.shown.len(); if n == 0 { return (vec![], vec![]); }
        let c = self.cur as isize; let d = if self.full.dir < 0 { -1 } else { 1 };
        let deep = if self.mode == Mode::Browse && !self.has_big() { 1 } else { 3 };
        let mut k = vec![c]; for i in 1..=deep { k.push(c + d * i); } k.push(c - d);
        let v: Vec<PathBuf> = k.into_iter().filter_map(|i| if self.cfg.around { Some(i.rem_euclid(n as isize) as usize) } else { (0..n as isize).contains(&i).then_some(i as usize) }).filter_map(|i| self.at(i).map(|f| f.path.clone())).collect();
        let mut out: Vec<PathBuf> = vec![]; for p in v { if !out.contains(&p) { out.push(p); } }
        let ready = out.first().and_then(|p| self.views.get(p, self.cfg.develop)).is_some_and(|e| e.small.is_some() || e.error.is_some());
        if ready { let dev = self.cfg.develop; for p in out.iter().skip(1) { self.views.prepare(p, dev, false); } }
        let cur = out.first().cloned().into_iter().collect();
        if let Some(p) = self.full.fading.as_ref().map(|f| f.0.clone()) { if !out.contains(&p) { out.push(p); } }
        (out, cur)
    }
}
