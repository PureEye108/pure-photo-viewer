//! Groups: the same person, the same kind of bird, shots of the same moment. And the window that tells the name of a bird.
use super::{dialogs::Dialog, more::More, style::{self, ic}, App, Mode};
use crate::{decode, fetch, focus, know::{self, Names, Face, Name, Seen}, lang::{self, t}, meta, store, sys};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle};
use std::{collections::{BTreeMap, HashMap, HashSet}, path::{Path, PathBuf}, sync::Arc, time::Instant};

/// One card. `faces` says which faces of the files belong to it.
#[derive(Clone, Default, Debug)]
pub struct Group { pub key: String, pub title: String, pub sub: String, pub files: Vec<PathBuf>, pub faces: Vec<(PathBuf, usize)>, pub cover: Option<(PathBuf, usize)>, pub bird: Option<u32>, pub rest: bool, pub named: bool }
type Mine = HashMap<(PathBuf, usize), (String, Vec<i8>)>;
#[derive(Default)]
pub struct Groups {
    /// the cards are shown instead of the files
    pub on: bool, pub open: Option<Group>, pub list: Vec<Group>, name: String,
    birds: HashMap<PathBuf, Option<Arc<Seen>>>, faces: HashMap<PathBuf, Arc<Vec<Face>>>, looks: HashMap<PathBuf, Arc<Vec<f32>>>,
    known_for: Option<(u64, usize, u8)>, loading: bool, busy: HashSet<PathBuf>, stale: bool, making: bool, made: Option<Instant>,
    pub my_birds: HashMap<PathBuf, u32>, mine: Mine, pub(super) read: bool, pics: HashMap<String, Option<TextureHandle>>, asked: usize,
}
pub struct Ask { files: Vec<PathBuf>, p: PathBuf, seen: Option<Result<Seen, String>>, pic: Option<Vec<u8>>, asked: bool, q: String, old: Option<u32>, /// 0 whatever it is, 1 a bird, 2 another animal
    want: u8 }
impl Ask { pub fn new(files: Vec<PathBuf>, p: PathBuf) -> Ask { Ask { files, p, seen: None, pic: None, asked: false, q: String::new(), old: None, want: 0 } } }
pub(super) const SURE: f32 = 0.55;
/// The tab with the birds or the other animals; both come from the same look at the picture.
fn wild(tab: u8) -> bool { tab == 1 || tab == 3 }
fn have(tab: u8) -> bool { !wild(tab) || (know::have_birds() && (tab == 1 || know::have_animals())) }
/// Was this picture looked at with everything that is there now?
fn done(s: &Seen) -> bool { s.bird || s.full || !know::have_animals() }

pub(super) fn month(t: i64) -> usize { if t == 0 { 0 } else { meta::date_parts(t)[1] as usize } }
/// The name in the language of the app first.
pub(super) fn names(n: &Name) -> (String, String) { let v = lang::is_vi() && !n.vi.is_empty(); let cap = |s: &str| { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }; if v { (cap(&n.vi), format!("{}  ·  {}", n.en, n.sci)) } else { (n.en.clone(), if n.vi.is_empty() { n.sci.clone() } else { format!("{}  ·  {}", cap(&n.vi), n.sci) }) } }
fn count_text(n: usize) -> String { format!("{n} {}", if n == 1 { t("picture") } else { t("pictures") }) }

/// Everything the grouping needs, so that it can run beside the window.
struct Job { tab: u8, files: Vec<(PathBuf, String, i64, i8)>, birds: HashMap<PathBuf, Option<Arc<Seen>>>, faces: HashMap<PathBuf, Arc<Vec<Face>>>, looks: HashMap<PathBuf, Arc<Vec<f32>>>, my_birds: HashMap<PathBuf, u32>, mine: Mine, country: String, how: usize, once: bool }
fn uniq(v: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> { let mut s = HashSet::new(); v.filter(|p| s.insert(p.clone())).collect() }
impl Job {
    fn make(self) -> Vec<Group> { match self.tab { 0 => self.people(), 1 | 3 => self.by_bird(), _ => self.shots() } }
    fn people(&self) -> Vec<Group> {
        let mut known: BTreeMap<&str, Vec<Vec<f32>>> = BTreeMap::new(); for (n, v) in self.mine.values() { if !n.is_empty() && !n.starts_with('!') { known.entry(n).or_default().push(know::wide(v)); } }
        // a few hundred faces of one person are enough to recognize him
        for v in known.values_mut() { if v.len() > 150 { let k = v.len() / 150 + 1; *v = v.iter().step_by(k).cloned().collect(); } }
        let mut by: BTreeMap<String, Vec<(PathBuf, usize)>> = BTreeMap::new(); let mut rest: Vec<((PathBuf, usize), Vec<f32>, f32)> = vec![]; let mut size: HashMap<(PathBuf, usize), f32> = HashMap::new();
        for (p, ..) in &self.files { let Some(l) = self.faces.get(p) else { continue }; for (i, f) in l.iter().enumerate() {
            let k = (p.clone(), i); size.insert(k.clone(), f.sure * (f.at.w * f.at.h).sqrt().min(0.25)); let m = self.mine.get(&k).map(|x| x.0.as_str());
            match m { Some("") => continue, Some(n) if !n.starts_with('!') => { by.entry(n.into()).or_default().push(k); continue; } _ => {} }
            let not = m.map(|n| &n[1..]); let v = know::wide(&f.v); let best = known.iter().filter(|x| Some(*x.0) != not).map(|(n, l)| (know::fits(&v, l), *n)).max_by(|a, b| a.0.total_cmp(&b.0));
            match best { Some((s, n)) if s > know::KNOWN => by.entry(n.into()).or_default().push(k), _ => rest.push((k, v, f.sure)) }
        } }
        let cover = |l: &[(PathBuf, usize)]| l.iter().max_by(|a, b| size.get(*a).unwrap_or(&0.0).total_cmp(size.get(*b).unwrap_or(&0.0))).cloned();
        let mut out: Vec<Group> = by.into_iter().map(|(n, l)| { let files = uniq(l.iter().map(|x| x.0.clone())); Group { key: format!("p{n}"), title: n, sub: count_text(files.len()), cover: cover(&l), files, faces: l, named: true, ..Default::default() } }).collect();
        out.sort_by_key(|g| std::cmp::Reverse(g.files.len()));
        let v: Vec<Vec<f32>> = rest.iter().map(|x| x.1.clone()).collect(); let mut single = vec![];
        for g in know::together(&v) {
            let l: Vec<(PathBuf, usize)> = g.iter().map(|i| rest[*i].0.clone()).collect(); let files = uniq(l.iter().map(|x| x.0.clone()));
            let first = l.iter().min().unwrap(); let g = Group { key: format!("f{}|{}", first.0.display(), first.1), title: t("Who is this?").into(), sub: count_text(files.len()), cover: cover(&l), files, faces: l, ..Default::default() };
            if g.files.len() > 1 { out.push(g); } else { single.push(g); }
        }
        if single.len() <= 12 || self.once { out.extend(single); } else { let faces: Vec<_> = single.into_iter().flat_map(|g| g.faces).collect(); let files = uniq(faces.iter().map(|x| x.0.clone())); out.push(Group { key: "once".into(), title: t("Seen only once").into(), sub: format!("{} {}", faces.len(), t("faces")), cover: cover(&faces), files, faces, rest: true, ..Default::default() }); }
        let none: Vec<PathBuf> = self.files.iter().filter(|f| self.faces.get(&f.0).is_some_and(|l| l.is_empty())).map(|f| f.0.clone()).collect();
        if !none.is_empty() { out.push(Group { key: "none".into(), title: t("No faces").into(), sub: count_text(none.len()), files: none, rest: true, ..Default::default() }); }
        out
    }
    fn by_bird(&self) -> Vec<Group> {
        let zoo = self.tab == 3; let mine = |s: &Seen| if zoo { s.animal } else { s.bird };
        let Some(b) = know::names() else { return vec![] }; let mut by: HashMap<u32, Vec<(PathBuf, f32)>> = HashMap::new(); let (mut maybe, mut none) = (vec![], vec![]);
        // shots of the same few seconds in one folder: one weak picture gets the name of its neighbours
        let mut line: Vec<(&PathBuf, i64, &Arc<Seen>)> = self.files.iter().filter(|f| f.2 != 0).filter_map(|f| Some((&f.0, f.2, self.birds.get(&f.0)?.as_ref().filter(|s| mine(s))?))).collect(); line.sort_by(|a, b| (a.0.parent(), a.1).cmp(&(b.0.parent(), b.1)));
        let mut help: HashMap<&PathBuf, Arc<Seen>> = HashMap::new(); let mut a = 0; while a < line.len() { let mut z = a + 1; while z < line.len() && z - a < 60 && line[z].0.parent() == line[a].0.parent() && line[z].1 - line[z - 1].1 <= 6 { z += 1; } if z - a > 1 { let v: Vec<&Seen> = line[a..z].iter().map(|x| x.2.as_ref()).collect(); let s = Arc::new(b.agree(&v)); for x in &line[a..z] { help.insert(x.0, s.clone()); } } a = z; }
        for (p, _, time, _) in &self.files {
            if let Some(i) = self.my_birds.get(p) { if (*i >= know::ZOO) == zoo { by.entry(*i).or_default().push((p.clone(), 2.0)); } else { none.push(p.clone()); } continue; } let Some(s) = self.birds.get(p) else { continue };
            let Some(s) = s.as_ref().filter(|s| mine(s)) else { none.push(p.clone()); continue }; let l = b.rank(s, &self.country, month(*time)); let l = match help.get(p) { Some(h) if l.first().is_none_or(|x| x.1 < 0.9) => { let q = b.rank(h, &self.country, month(*time)); if q.first().is_some_and(|x| x.1 >= SURE) { q } else { l } } _ => l }; match l.first() { Some((i, k)) if *k >= SURE => by.entry(*i).or_default().push((p.clone(), *k)), _ => maybe.push(p.clone()) }
        }
        let mut out: Vec<Group> = by.into_iter().map(|(i, l)| { let (title, sub) = names(&b.name(i, &self.country)); let big = |p: &PathBuf| self.birds.get(p).and_then(|s| s.as_ref()).map(|s| (s.at.w * s.at.h).sqrt().min(0.4)).unwrap_or(0.0); let cover = l.iter().max_by(|a, b| (a.1.min(1.0) * big(&a.0)).total_cmp(&(b.1.min(1.0) * big(&b.0)))).map(|x| (x.0.clone(), 0)); let named = l.iter().all(|x| x.1 > 1.0); Group { key: format!("b{i}"), title, sub, files: l.into_iter().map(|x| x.0).collect(), cover, bird: Some(i), named, ..Default::default() } }).collect();
        out.sort_by(|a, b| b.files.len().cmp(&a.files.len()).then(a.title.cmp(&b.title)));
        for (k, n, l) in [("maybe", t("Not sure"), maybe), ("none", if zoo { t("No animal found") } else { t("No bird found") }, none)] { if !l.is_empty() { out.push(Group { key: k.into(), title: n.into(), sub: count_text(l.len()), cover: l.first().map(|p| (p.clone(), 0)), files: l, rest: true, ..Default::default() }); } }
        out
    }
    fn shots(&self) -> Vec<Group> {
        let mut f: Vec<_> = self.files.iter().filter(|f| self.looks.contains_key(&f.0)).collect(); f.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| super::natural(&a.1, &b.1)));
        let v: Vec<know::Shot> = f.iter().map(|x| know::Shot { time: x.2, stem: x.0.with_extension("").to_string_lossy().into_owned(), look: self.looks.get(&x.0).filter(|l| !l.is_empty()).map(|l| l.to_vec()) }).collect();
        let (mut out, mut one) = (vec![], vec![]);
        for g in know::bursts(&v, self.how) {
            if g.len() == 1 { one.push(f[g[0]].0.clone()); continue; } let files: Vec<PathBuf> = g.iter().map(|i| f[*i].0.clone()).collect();
            // the picture with most stars, or the one in the middle
            let c = g.iter().max_by_key(|i| (f[**i].3, -((**i as i64) - g[g.len() / 2] as i64).abs())).copied().unwrap(); out.push(Group { key: format!("s{}", files[0].display()), title: count_text(files.len()), sub: [meta::date_text(f[g[0]].2), f[g[0]].1.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ·  "), cover: Some((f[c].0.clone(), 0)), files, ..Default::default() });
        }
        if !one.is_empty() { out.push(Group { key: "single".into(), title: t("Single pictures").into(), sub: count_text(one.len()), cover: one.first().map(|p| (p.clone(), 0)), files: one, rest: true, ..Default::default() }); }
        out
    }
}

impl App {
    pub fn country(&self) -> String { self.cfg.country.clone().unwrap_or_else(lang::region) }
    /// Are the cards on the screen (not the files of one group)?
    pub fn cards(&self) -> bool { self.mode == Mode::Browse && self.groups.on && self.groups.open.is_none() }
    pub fn toggle_groups(&mut self) {
        if self.mode != Mode::Browse { self.set_mode(Mode::Browse); } if self.groups.open.is_some() { self.close_group(); return; }
        self.groups.on = !self.groups.on; if self.groups.on { if self.cfg.layout == 5 { self.set_layout(self.cfg.layout_before); } self.groups.stale = true; self.groups.made = None; }
    }
    fn read_mine(&mut self) { let g = &mut self.groups; g.read = true; g.my_birds = self.work.store.my_birds(); g.mine = self.work.store.my_faces().into_iter().map(|(p, n, s, v)| ((p, n), (s, v))).collect(); }
    pub fn close_group(&mut self) { self.groups.open = None; self.groups.stale = true; self.filter.group = None; self.refilter(); }
    pub fn open_group(&mut self, g: Group) { self.filter = super::Filter { group: Some(Arc::new(g.files.iter().cloned().collect())), ..Default::default() }; self.groups.name = if g.named { g.title.clone() } else { String::new() }; self.groups.open = Some(g); self.sel.clear(); self.cur = 0; self.focus_on = None; self.refilter(); self.scroll_to = true; }
    /// Pictures that changed have to be looked at again.
    pub fn groups_forget(&mut self, p: &Path) { let g = &mut self.groups; g.birds.remove(p); g.faces.remove(p); g.looks.remove(p); g.stale = true; }
    /// How many pictures are still to be looked at.
    fn missing(&self) -> usize { let g = &self.groups; self.files.iter().filter(|f| match self.cfg.group_tab { 0 => !g.faces.contains_key(&f.path), 1 | 3 => !g.birds.contains_key(&f.path) && !g.my_birds.contains_key(&f.path), _ => !g.looks.contains_key(&f.path) }).count() }
    /// Looks at the pictures of the folder a few at a time and puts them in groups.
    pub fn groups_step(&mut self) {
        if self.groups.open.is_some() && self.filter.group.is_none() { self.groups.open = None; self.groups.stale = true; }
        if !self.groups.on || self.loading { return; } if !self.groups.read { self.read_mine(); }
        let tab = self.cfg.group_tab; if !have(tab) { return; } let me = (self.list_id, self.files.len(), tab);
        if self.groups.known_for != Some(me) {
            if self.groups.loading || !self.groups.busy.is_empty() { return; } self.groups.loading = true; self.groups.known_for = Some(me); let g = &self.groups;
            let v: Vec<(PathBuf, String)> = self.files.iter().filter(|f| match tab { 0 => !g.faces.contains_key(&f.path), 1 | 3 => !g.birds.contains_key(&f.path), _ => false }).map(|f| (f.path.clone(), f.key())).collect(); let s = self.work.store.clone();
            self.work.later(move || { let (mut a, mut b) = (vec![], vec![]); for (p, k) in v { if tab == 0 { if let Some(x) = s.faces(&k) { a.push((p, Arc::new(x))); } } else if let Some(x) = s.bird(&k).filter(done) { b.push((p, Some(Arc::new(x)))); } } (a, b) }, |a, (f, b)| { let g = &mut a.groups; g.loading = false; g.faces.extend(f); g.birds.extend(b); g.stale = true; });
            return;
        }
        if self.groups.loading { return; }
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2); let many = if tab == 2 { cores.clamp(2, 8) } else { (cores * 2 / 3).clamp(1, 12) };
        while self.groups.busy.len() < many {
            let g = &self.groups; let Some(f) = self.files.iter().find(|f| !g.busy.contains(&f.path) && match tab { 0 => !g.faces.contains_key(&f.path), 1 | 3 => !g.birds.contains_key(&f.path) && !g.my_birds.contains_key(&f.path), _ => !g.looks.contains_key(&f.path) }) else { break };
            let (p, q, k) = (f.path.clone(), f.path.clone(), f.key()); let s = self.work.store.clone(); self.groups.busy.insert(p.clone());
            let bad = |p: &Path, e: String| store::log(&format!("{}: {e}", p.display()));
            match tab {
                0 => self.work.later(move || { let r = std::panic::catch_unwind(|| know::faces(&p)).unwrap_or_else(|_| Err("error".into())).unwrap_or_else(|e| { bad(&p, e); vec![] }); s.put_faces(&k, &r); r.into_iter().map(|x| x.0).collect::<Vec<_>>() }, move |a, r| { let g = &mut a.groups; g.busy.remove(&q); g.faces.insert(q, Arc::new(r)); g.stale = true; }),
                1 | 3 => self.work.later(move || look_at(&s, &p, &k, 0), move |a, r| { if let Err(e) = &r { bad(&q, e.clone()); } let g = &mut a.groups; g.busy.remove(&q); g.birds.insert(q, r.ok().map(|x| Arc::new(x.0))); g.stale = true; }),
                _ => self.work.later(move || { let x = s.thumb(&k).and_then(|j| decode::open_bytes(&j, "jpg", 0, false).ok()).map(|s| s.pic).or_else(|| { let x = decode::thumbnail(&p, super::work::THUMB).ok()?.0; if let Ok(j) = crate::save::jpeg(&x, 86) { s.put_thumb(&k, &j); } Some(x) }); x.map(|x| know::glance(&x)).unwrap_or_default() }, move |a, r| { let g = &mut a.groups; g.busy.remove(&q); g.looks.insert(q, Arc::new(r)); g.stale = true; }),
            }
        }
        // the times of the pictures arrive a little later
        let left = self.missing(); let infos = self.files.iter().all(|f| f.info.is_some()); let wait = if left == 0 && infos { 60 } else { 1500 };
        if self.groups.stale && !self.groups.making && self.groups.made.is_none_or(|m| m.elapsed().as_millis() > wait) {
            let g = &mut self.groups; g.stale = !infos; g.making = true; let me = g.known_for; let j = Job { tab, files: self.files.iter().map(|f| (f.path.clone(), f.name.clone(), f.info.as_ref().map(|i| i.taken).unwrap_or(0), f.stars())).collect(), birds: g.birds.clone(), faces: g.faces.clone(), looks: g.looks.clone(), my_birds: g.my_birds.clone(), mine: g.mine.clone(), country: self.cfg.country.clone().unwrap_or_else(lang::region), how: self.cfg.shots_how as usize, once: self.cfg.once };
            self.work.later(move || j.make(), move |a, l| { let g = &mut a.groups; g.making = false; g.made = Some(Instant::now()); if g.known_for != me { return; }
                // while pictures are still being looked at the cards stay in their places, so that nobody clicks a wrong one
                let mut l = l; if a.missing() > 0 { let o = &a.groups.list; let old: HashMap<&str, usize> = o.iter().enumerate().map(|(i, x)| (x.key.as_str(), i)).collect(); let face: HashMap<&(PathBuf, usize), usize> = o.iter().enumerate().filter(|x| !x.1.rest).flat_map(|(i, x)| x.faces.iter().map(move |f| (f, i))).collect(); l.sort_by_cached_key(|x| (x.rest, old.get(x.key.as_str()).copied().or_else(|| x.faces.iter().filter_map(|f| face.get(f)).min().copied()).unwrap_or(usize::MAX))); } let g = &mut a.groups; g.list = l; if let Some(o) = &g.open { match g.list.iter().find(|x| x.key == o.key).cloned() { Some(n) => { if n.files != o.files { a.filter.group = Some(Arc::new(n.files.iter().cloned().collect())); a.stale = true; } a.groups.open = Some(n); } None => {} } } });
        } else if self.groups.stale || left > 0 { self.work.ctx.request_repaint_after(std::time::Duration::from_millis(250)); }
    }
    /// The small picture on a card.
    fn cover(&mut self, g: &Group) -> Option<TextureHandle> {
        let (p, n) = g.cover.clone()?; let tab = self.cfg.group_tab; if tab == 2 || self.file(&p).is_none() { return self.thumb(&p); }
        let id = format!("{tab}|{n}|{}", p.display()); if let Some(x) = self.groups.pics.get(&id) { return x.clone().or_else(|| self.thumb(&p)); } if self.groups.asked > 6 { return None; }
        if self.groups.pics.len() > 900 { self.groups.pics.clear(); } self.groups.asked += 1; self.groups.pics.insert(id.clone(), None); let (k, s) = (self.file(&p)?.key(), self.work.store.clone());
        self.work.later(move || (if tab == 0 { s.face_pic(&k, n) } else { s.bird_pic(&k) }).and_then(|j| decode::open_bytes(&j, "jpg", 0, false).ok()).map(|s| s.pic), move |a, r| { a.groups.asked -= 1; let c = a.work.ctx.clone(); let x = r.map(|p| super::view::texture(&c, &p, super::view::smooth())); a.groups.pics.insert(id, x); }); None
    }

    // ---------- the cards ----------
    pub fn group_cards(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| { ui.set_width(ui.available_width()); self.group_head(ui); });
        let tab = self.cfg.group_tab; if !have(tab) { ui.add_space(40.0); ui.vertical_centered(|ui| no_file(ui)); return; }
        if self.groups.list.is_empty() { let r = ui.available_rect_before_wrap(); ui.painter().text(r.center(), Align2::CENTER_CENTER, if self.files.is_empty() && !self.loading { t("No pictures in this folder.") } else { t("Looking at the pictures ...") }, FontId::proportional(17.0), style::soft(ui)); return; }
        let list = std::mem::take(&mut self.groups.list); let side = self.cfg.thumb.clamp(130.0, 300.0); let pad = 12.0; let w = ui.available_width() - 16.0; let cols = (((w - pad) / (side + pad)).floor() as usize).max(1); let cw = (w - pad) / cols as f32 - pad; let ph = if tab == 2 { cw * 0.7 } else { cw }; let rh = ph + 58.0 + pad; let mut open = None; let mut need = vec![]; let v = ui.visuals().clone();
        egui::ScrollArea::vertical().auto_shrink(false).id_salt(("cards", tab, &self.dir)).show_viewport(ui, |ui, vp| {
            ui.set_height(list.len().div_ceil(cols) as f32 * rh + pad); ui.set_width(w); let o = ui.min_rect().min; let (a, b) = ((vp.top() / rh).floor().max(0.0) as usize * cols, ((vp.bottom() / rh).ceil() as usize * cols).min(list.len()));
            for (k, g) in list.iter().enumerate().take(b).skip(a) {
                let r = Rect::from_min_size(o + vec2(pad + (k % cols) as f32 * (cw + pad), pad + (k / cols) as f32 * rh), vec2(cw, rh - pad)); let e = ui.interact(r, ui.id().with(&g.key), Sense::click()); e.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{} {}", g.title, g.sub))); let p = ui.painter();
                // more cards behind it: this is a group
                if g.files.len() > 1 { p.rect_filled(r.translate(vec2(4.0, 4.0)).with_max_y(r.top() + ph + 4.0), 10.0, v.widgets.inactive.bg_fill); }
                p.rect_filled(r, 10.0, if e.hovered() { v.widgets.hovered.bg_fill } else { v.panel_fill }); let q = Rect::from_min_size(r.min, vec2(cw, ph)).shrink(5.0);
                match self.cover(g) { Some(x) => { let s = x.size_vec2(); let (a, b) = (q.width() / q.height(), s.x / s.y); let uv = if b > a { vec2(a / b, 1.0) } else { vec2(1.0, b / a) }; p.add(egui::epaint::RectShape::filled(q, 8.0, Color32::WHITE).with_texture(x.id(), Rect::from_center_size(pos2(0.5, 0.5), uv))); } None => { if let Some((c, _)) = &g.cover { need.push(c.clone()); } p.rect_filled(q, 8.0, v.extreme_bg_color); p.text(q.center(), Align2::CENTER_CENTER, if g.rest { ic::IMAGES } else { [ic::USER, ic::BIRD, ic::IMAGES, ic::PAW_PRINT][tab as usize] }, FontId::proportional(38.0), style::soft(ui)); } }
                let n = p.layout_no_wrap(g.files.len().to_string(), FontId::new(13.0, egui::FontFamily::Name("bold".into())), Color32::WHITE); let bw = Rect::from_min_size(q.right_top() + vec2(-n.size().x - 20.0, 6.0), n.size() + vec2(14.0, 5.0)); p.rect_filled(bw, 9.0, Color32::from_black_alpha(170)); p.galley(bw.min + vec2(7.0, 2.5), n, Color32::WHITE);
                if g.named && !g.rest { p.text(q.left_top() + vec2(14.0, 15.0), Align2::CENTER_CENTER, ic::CHECK_CIRCLE, FontId::proportional(20.0), Color32::WHITE); }
                let line = |s: &str, y: f32, f: FontId, c: Color32| { let mut j = egui::text::LayoutJob::simple_singleline(s.into(), f, c); j.wrap = egui::text::TextWrapping::truncate_at_width(cw - 18.0); let g = p.layout_job(j); p.galley(pos2(r.left() + 9.0, r.top() + ph + y), g, c); };
                line(&g.title, 5.0, FontId::new(15.0, egui::FontFamily::Name("bold".into())), if g.named || tab != 0 || g.rest { v.text_color() } else { v.hyperlink_color }); line(&g.sub, 28.0, FontId::proportional(12.5), style::soft(ui));
                if e.has_focus() { p.rect_stroke(r, 10.0, Stroke::new(2.0_f32, v.hyperlink_color), StrokeKind::Inside); } if e.clicked() { open = Some(g.clone()); } e.on_hover_text(format!("{}\n{}", g.title, g.sub));
            }
        });
        self.groups.list = list; self.need_thumbs(need); if let Some(g) = open { self.open_group(g); }
    }
    fn group_head(&mut self, ui: &mut egui::Ui) {
        let old = (self.cfg.group_tab, self.cfg.shots_how, self.cfg.country.clone(), self.cfg.once); let mut close = false; let mut deep = false; let mut write = false;
        ui.horizontal_wrapped(|ui| {
            for (i, c, n) in [(0u8, ic::USERS, t("People")), (1, ic::BIRD, t("Birds")), (3, ic::PAW_PRINT, t("Other animals")), (2, ic::IMAGES, t("Similar shots"))] { let on = self.cfg.group_tab == i; let b = egui::Button::new(style::bold(format!("{c}  {n}")).size(15.5).color(if on { Color32::WHITE } else { ui.visuals().text_color() })).min_size(vec2(0.0, 34.0)); if ui.add(if on { b.fill(style::accent(ui)) } else { b }).clicked() { self.cfg.group_tab = i; } }
            ui.separator();
            match self.cfg.group_tab { 0 => { ui.checkbox(&mut self.cfg.once, t("Also faces seen only once")); } 1 | 3 => self.country_box(ui), _ => { let l = [t("One burst"), t("Same scene"), t("Loose")]; for (i, n) in l.into_iter().enumerate() { ui.selectable_value(&mut self.cfg.shots_how, i as u8, n); } } }
            deep = ui.checkbox(&mut self.cfg.deep, t("Show pictures from subfolders too")).changed();
            if ui.button(format!("{} {}", ic::X, t("Close the groups"))).on_hover_text("U, Esc").clicked() { close = true; }
            // last, so that the other buttons never change their place
            if wild(self.cfg.group_tab) && self.groups.list.iter().any(|g| g.bird.is_some()) { ui.separator(); if ui.button(format!("{} {}", ic::HASH, t("Write all names as keywords"))).clicked() { write = true; } }
        });
        let (all, left) = (self.files.len(), self.missing()); if left > 0 && all > 0 && have(self.cfg.group_tab) { ui.horizontal(|ui| { ui.add(egui::ProgressBar::new((all - left) as f32 / all as f32).desired_width(260.0).desired_height(8.0)); ui.label(RichText::new(format!("{} {} / {all}", t("Looking at the pictures ..."), all - left)).small()); }); }
        else if self.cfg.group_tab == 0 { ui.label(RichText::new(t("Click a face and write the name once. The app then finds this person in other folders too. Names stay on this computer.")).small().weak()); }
        if old.0 != self.cfg.group_tab { self.groups.list.clear(); self.groups.made = None; } if old != (self.cfg.group_tab, self.cfg.shots_how, self.cfg.country.clone(), self.cfg.once) { self.groups.stale = true; self.groups.made = None; }
        if deep { self.refresh(); } if close { self.toggle_groups(); } if write { self.dlg = Some(Dialog::More(More::AllNames(self.groups.list.iter().filter_map(|g| Some((g.bird?, g.files.clone()))).collect()))); }
    }
    pub fn country_box(&mut self, ui: &mut egui::Ui) {
        let Some(b) = know::names() else { return }; let now = self.country(); let n = b.countries().find(|c| c.0 == now).map(|c| c.1.to_string()).unwrap_or_else(|| t("Whole world").into());
        egui::ComboBox::from_id_salt("country").width(130.0).height(420.0).selected_text(if self.cfg.country.is_none() { RichText::new(format!("{} {n}?", ic::GLOBE)).color(ui.visuals().warn_fg_color) } else { RichText::new(format!("{} {n}", ic::GLOBE)) }).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| { let id = egui::Id::new("country-find"); let mut q: String = ui.data(|d| d.get_temp(id)).unwrap_or_default(); ui.add(egui::TextEdit::singleline(&mut q).hint_text(t("Find a country")).desired_width(170.0)); let f = know::plain(&q); ui.data_mut(|d| d.insert_temp(id, q)); let was = self.cfg.country.clone(); let mut l: Vec<(&str, &str)> = b.countries().collect(); l.sort_by_key(|c| (c.0 != lang::region(), c.1)); if ui.selectable_label(now.is_empty(), t("Whole world")).clicked() { self.cfg.country = Some(String::new()); } for (c, n) in l { if know::plain(n).contains(&f) && ui.selectable_label(now == c, n).clicked() { self.cfg.country = Some(c.into()); } } if self.cfg.country != was { ui.data_mut(|d| d.insert_temp(id, String::new())); ui.close(); } }).response.on_hover_text(t("Birds and animals that live in this country are preferred, birds also by the month of the photo"));
    }

    // ---------- one group ----------
    pub fn group_bar(&mut self, ui: &mut egui::Ui) {
        let Some(g) = self.groups.open.clone() else { return }; let tab = self.cfg.group_tab; let (mut back, mut save, mut act) = (false, None, 0);
        ui.horizontal_wrapped(|ui| {
            if ui.add(egui::Button::new(style::bold(format!("{}  {}", ic::ARROW_LEFT, t("All groups")))).min_size(vec2(0.0, 32.0))).on_hover_text("Esc").clicked() { back = true; } ui.separator();
            if tab == 0 && !g.rest {
                let e = ui.add(egui::TextEdit::singleline(&mut self.groups.name).id(egui::Id::new("who")).hint_text(t("Who is this? Write the name")).desired_width(210.0).margin(egui::Margin::symmetric(10, 7))); let enter = e.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)); let n = self.groups.name.trim().trim_start_matches('!').to_string(); let ok = !n.is_empty() && (n != g.title || !g.named);
                if (ui.add_enabled(ok, egui::Button::new(format!("{} {}", ic::CHECK, t("Save the name")))).clicked() || (enter && ok)) && ok { save = Some(n.clone()); }
                // people who are known already
                if !g.named || e.has_focus() { let mut l: Vec<(&String, usize)> = know::count(self.groups.mine.values().map(|x| &x.0).filter(|x| !x.is_empty() && !x.starts_with('!'))).into_iter().collect(); l.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0))); let q = know::plain(&n); let l: Vec<String> = l.into_iter().map(|x| x.0.clone()).filter(|x| *x != g.title && (q.is_empty() || know::plain(x).contains(&q))).take(6).collect(); for x in l { if ui.button(&x).clicked() { save = Some(x); } } }
                ui.separator(); if ui.button(format!("{} {}", ic::USER_MINUS, t("Not this person"))).on_hover_text(t("Takes the selected pictures out of this group")).clicked() { act = 1; } if !g.named && ui.button(format!("{} {}", ic::EYE_SLASH, t("Do not show this face"))).clicked() { act = 2; } if g.named && ui.button(format!("{} {}", ic::HASH, t("Write the name as a keyword"))).clicked() { act = 3; }
            } else if wild(tab) {
                ui.label(style::bold(&g.title).size(16.0)); ui.label(RichText::new(&g.sub).weak()); ui.separator();
                if ui.button(format!("{} {}", ic::BIRD, if g.bird.is_some() { t("Another name") } else { t("Name of the bird or animal") })).on_hover_text("N").clicked() { act = 4; } if g.bird.is_some() && !g.named && ui.button(format!("{} {}", ic::CHECK, t("The name is right"))).clicked() { act = 5; } if g.bird.is_some() && ui.button(format!("{} {}", ic::HASH, t("Write the name as a keyword"))).clicked() { act = 3; }
            } else { ui.label(style::bold(&g.title).size(16.0)); if tab == 2 && !g.rest { ui.label(RichText::new(&g.sub).weak()); ui.separator(); if ui.button(format!("{} {}", ic::CROSSHAIR, t("Show the sharpest"))).on_hover_text(t("Measures all pictures of this group and goes to the one where the subject is sharpest")).clicked() { act = 6; } if ui.button(format!("{} {}", ic::COLUMNS, t("Compare"))).on_hover_text("C").clicked() { act = 7; } } }
        });
        if back { self.close_group(); } if let Some(n) = save { self.name_person(&g, &n); }
        match act {
            1 => { let v: HashSet<PathBuf> = self.targets().into_iter().collect(); let l = g.faces.iter().filter(|f| v.contains(&f.0)).cloned().collect::<Vec<_>>(); let n = if g.named { format!("!{}", g.title) } else { String::new() }; self.set_faces(&l, &n); let left: Vec<PathBuf> = g.files.iter().filter(|p| !v.contains(*p)).cloned().collect(); if left.is_empty() { self.close_group(); } else { self.filter.group = Some(Arc::new(left.into_iter().collect())); self.refilter(); } }
            2 => { self.set_faces(&g.faces, ""); self.close_group(); }
            3 => if let Some(i) = g.bird { self.write_names(vec![(i, g.files.clone())]); } else { let w = vec![g.title.clone()]; self.change_words(&g.files, &w, &[]); self.say(format!("#{}: {}", g.title, count_text(g.files.len()))); },
            4 => self.ask_bird(true), 5 => if let Some(i) = g.bird { self.name_birds(&g.files, i, true); },
            6 => self.sharpest(g.files.clone()), 7 => { let v: Vec<PathBuf> = self.targets(); if v.len() < 2 { self.sel = g.files.iter().take(4).cloned().collect(); } self.start_compare(); } _ => {}
        }
    }
    fn set_faces(&mut self, l: &[(PathBuf, usize)], name: &str) {
        let v: Vec<(PathBuf, usize, Option<String>, Vec<i8>)> = l.iter().filter_map(|(p, n)| { let f = self.groups.faces.get(p)?.get(*n)?.v.clone(); Some((p.clone(), *n, Some(name.into()), f)) }).collect();
        for (p, n, s, f) in &v { self.groups.mine.insert((p.clone(), *n), (s.clone().unwrap(), f.clone())); } self.work.store.set_faces(&v); self.groups.stale = true; self.groups.made = None;
    }
    fn name_person(&mut self, g: &Group, n: &str) {
        if g.named { for x in self.groups.mine.values_mut() { if x.0 == g.title { x.0 = n.into(); } } self.work.store.rename_person(&g.title, n); }
        self.set_faces(&g.faces, n); let mut o = g.clone(); o.title = n.into(); o.key = format!("p{n}"); o.named = true; self.groups.name = n.into(); self.groups.open = Some(o); self.say(format!("{n}: {}", count_text(g.files.len())));
    }
    /// Measures how sharp the subject is in all these files and goes to the best one.
    fn sharpest(&mut self, v: Vec<PathBuf>) {
        let l: Vec<(PathBuf, String)> = v.iter().filter_map(|p| Some((p.clone(), self.file(p)?.key()))).collect(); let s = self.work.store.clone();
        self.long(t("Checking the focus"), move |pr| { use rayon::prelude::*; use std::sync::atomic::Ordering::SeqCst; pr.all.store(l.len(), SeqCst); let n = (rayon::current_num_threads() / 3).clamp(1, 4); l.chunks(n).flat_map(|c| if pr.stop.load(SeqCst) { vec![] } else { c.par_iter().map(|(p, k)| { let r = s.sharp(k).unwrap_or_else(|| { let r = focus::check(p).map(|r| r.short()).unwrap_or_default(); s.put_sharp(k, &r); r }); pr.done.fetch_add(1, SeqCst); (p.clone(), r) }).collect::<Vec<_>>() }).collect::<Vec<_>>() },
            |a, r| { for (p, s) in &r { a.shorts.insert(p.clone(), *s); } let b = r.iter().filter_map(|(p, s)| Some((p, s.blur?))).min_by(|a, b| a.1.total_cmp(&b.1)); match b.and_then(|b| a.shown.iter().position(|i| a.files[*i].path == *b.0)) { Some(i) => { a.sel.clear(); a.select(i, Default::default()); a.scroll_to = true; let n = a.at(i).map(|f| f.name.clone()).unwrap_or_default(); a.say(format!("{}: {n}", t("The sharpest picture"))); } None => a.say(t("No bird, animal or person was recognized in these pictures.")) } });
    }

    // ---------- names of birds ----------
    pub fn ask_bird(&mut self, all: bool) {
        let mut v = self.targets(); let Some(p) = self.current().filter(|p| v.contains(p)).or_else(|| v.first().cloned()) else { return };
        if all && v.len() < 2 { if let Some(g) = &self.groups.open { if g.bird.is_some() { v = g.files.clone(); } } }
        if !self.groups.read { self.read_mine(); } self.dlg = Some(Dialog::More(More::Bird(Box::new(Ask::new(v, p)))));
    }
    /// Remembers the name of the bird in these files and writes it as keywords.
    pub fn name_birds(&mut self, v: &[PathBuf], id: u32, write: bool) {
        if !self.groups.read { self.read_mine(); } let Some(b) = know::names() else { return }; let c = self.country(); let mut drop: Vec<String> = vec![];
        for p in v { if let Some(o) = self.groups.my_birds.insert(p.clone(), id) { if o != id { let n = b.name(o, &c); drop.extend([n.en, n.vi.clone(), n.sci, names(&b.name(o, &c)).0]); } } self.work.store.set_bird(p, Some(id)); } drop.retain(|x| !x.is_empty()); drop.sort(); drop.dedup();
        self.groups.stale = true; self.groups.made = None; let add = self.bird_words(&b, id); if write { drop.retain(|x| !add.contains(x)); self.change_words(v, &add, &drop); } self.say(format!("{}: {}", names(&b.name(id, &c)).0, count_text(v.len())));
    }
    pub(super) fn bird_words(&self, b: &Names, id: u32) -> Vec<String> { let n = b.name(id, &self.country()); let w = self.cfg.bird_words; let mut v = vec![]; if w & 2 != 0 && !n.vi.is_empty() { let mut c = n.vi.chars(); v.push(c.next().unwrap().to_uppercase().collect::<String>() + c.as_str()); } if w & 1 != 0 || (v.is_empty() && w & 4 == 0) { v.push(n.en); } if w & 4 != 0 { v.push(n.sci); } v }
    /// Writes the names of groups as keywords, without saying that every single one was checked.
    pub fn write_names(&mut self, l: Vec<(u32, Vec<PathBuf>)>) { let Some(b) = know::names() else { return }; let mut n = 0; for (i, v) in &l { let w = self.bird_words(&b, *i); self.change_words(v, &w, &[]); n += v.len(); } self.say(format!("{}: {}", t("Names written as keywords"), count_text(n))); }

    pub fn bird_window(&mut self, ui: &mut egui::Ui, d: &mut Ask, keep: &mut bool) {
        super::dialogs::title(ui, t("Name of the bird or animal")); if !know::have_birds() { no_file(ui); ui.add_space(8.0); if ui.button(t("Close")).clicked() { *keep = false; } return; }
        if !d.asked { d.asked = true; d.old = self.groups.my_birds.get(&d.p).copied(); if let Some(f) = self.file(&d.p) { let (p, k, s) = (d.p.clone(), f.key(), self.work.store.clone()); let (q, want) = (p.clone(), d.want); self.work.later(move || look_at(&s, &p, &k, want), move |a, r| { let r = match r { Ok((s, j)) => { a.groups.birds.insert(q.clone(), Some(Arc::new(s.clone()))); (Ok(s), Some(j)) } Err(e) => (Err(e), None) }; if let Some(Dialog::More(More::Bird(d))) = &mut a.dlg { if d.p == q && d.want == want { d.seen = Some(r.0); d.pic = r.1; } } }); } }
        let country = self.country(); let mo = self.file(&d.p).and_then(|f| f.info.as_ref()).map(|i| month(i.taken)).unwrap_or(0); let mut pick = None; let c = ui.ctx().clone(); let b = know::names();
        ui.horizontal_top(|ui| {
            // the bird that was looked at
            let id = egui::Id::new(("bird", &d.p, d.want)); let tx: Option<TextureHandle> = c.data(|x| x.get_temp(id)); let tx = tx.or_else(|| { let s = decode::open_bytes(d.pic.as_ref()?, "jpg", 0, false).ok()?; let x = super::view::texture(&c, &s.pic, super::view::smooth()); c.data_mut(|m| m.insert_temp(id, x.clone())); Some(x) }).or_else(|| self.thumb(&d.p));
            ui.vertical(|ui| { ui.set_width(250.0); let (r, _) = ui.allocate_exact_size(vec2(250.0, 250.0), Sense::hover()); ui.painter().rect_filled(r, 10.0, ui.visuals().extreme_bg_color); if let Some(x) = tx { let s = x.size_vec2(); let k = (250.0 / s.x).min(250.0 / s.y); ui.painter().add(egui::epaint::RectShape::filled(Rect::from_center_size(r.center(), s * k), 10.0, Color32::WHITE).with_texture(x.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))); }
                ui.add(egui::Label::new(RichText::new(d.p.file_name().unwrap_or_default().to_string_lossy()).small().weak()).truncate()); if self.cfg.country.is_none() { ui.label(RichText::new(t("In which country was this photo taken?")).color(ui.visuals().warn_fg_color)); } self.country_box(ui);
                if fetch::state() == fetch::State::Ready && matches!(&d.seen, Some(Ok(s)) if !s.bird && !s.full) { d.asked = false; d.seen = None; d.pic = None; }
                if !know::have_animals() { ui.add_space(6.0); ui.label(RichText::new(format!("{} {}", ic::PAW_PRINT, t("Names of other animals"))).small()); get_names(ui, &fetch::ANIMALS, 236.0); }
                if know::have_animals() { let was = d.want; let now = if d.want > 0 { d.want } else { match &d.seen { Some(Ok(s)) if s.bird => 1, Some(Ok(s)) if s.animal => 2, _ => 0 } }; ui.horizontal(|ui| { for (k, c, n) in [(1u8, ic::BIRD, t("Bird")), (2, ic::PAW_PRINT, t("Other animal"))] { if ui.add_enabled(d.seen.is_some(), egui::Button::new(format!("{c} {n}")).selected(now == k)).on_hover_text(t("Wrong? Say what it is and the picture is looked at again")).clicked() && now != k { d.want = k; } } }); if d.want != was { d.asked = false; d.seen = None; d.pic = None; } } });
            ui.vertical(|ui| { ui.set_width(ui.available_width());
                match (&d.seen, &b) {
                    (None, _) => { ui.add_space(90.0); ui.horizontal(|ui| { ui.spinner(); ui.label(t("Looking at the picture ...")); }); } (Some(Err(e)), _) => { ui.label(RichText::new(e).color(Color32::from_rgb(235, 100, 100))); }
                    (Some(Ok(s)), Some(b)) => {
                        let l = b.rank(s, &country, mo); if !s.bird && !s.animal { ui.label(RichText::new(format!("{}  {}", ic::WARNING, t("No bird or animal was recognized in this picture. These names are only a guess."))).color(ui.visuals().warn_fg_color)); }
                        else if l.first().is_some_and(|x| x.1 < SURE) { ui.label(RichText::new(format!("{}  {}", ic::QUESTION, t("Not sure. Please compare with other photos."))).color(ui.visuals().warn_fg_color)); }
                        for (i, (id, k)) in l.iter().take(4).enumerate() {
                            let n = b.name(*id, &country); let (a, z) = names(&n); let on = d.old == Some(*id); let (r, e) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click()); let v = ui.visuals(); let p = ui.painter(); p.rect_filled(r, 9.0, if e.hovered() { v.widgets.hovered.bg_fill } else { v.widgets.inactive.weak_bg_fill }); p.rect_filled(Rect::from_min_size(r.min, vec2(r.width() * k.clamp(0.0, 1.0), r.height())), 9.0, style::accent(ui).gamma_multiply(0.45)); if on || i == 0 { p.rect_stroke(r, 9.0, Stroke::new(1.5_f32, v.hyperlink_color), StrokeKind::Inside); }
                            p.text(r.left_top() + vec2(12.0, 17.0), Align2::LEFT_CENTER, format!("{}   {a}{}", i + 1, if on { format!("  {}", ic::CHECK) } else { String::new() }), FontId::new(16.0, egui::FontFamily::Name("bold".into())), v.text_color()); p.text(r.left_top() + vec2(35.0, 38.0), Align2::LEFT_CENTER, z, FontId::proportional(12.5), style::soft(ui)); p.text(r.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, format!("{:.0} %", k * 100.0), FontId::proportional(15.0), v.text_color());
                            e.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &a)); if e.on_hover_text(t("Click: this is the right name")).clicked() || (d.q.is_empty() && !c.wants_keyboard_input() && ui.input(|x| x.key_pressed([Key::Num1, Key::Num2, Key::Num3, Key::Num4][i]))) { pick = Some(*id); }
                        }
                        ui.horizontal_wrapped(|ui| { let best = d.old.or(l.first().map(|x| x.0)); if let Some(n) = best.map(|i| b.name(i, &country)).filter(|n| n.id >= know::ZOO || !n.code.is_empty()) { if ui.button(format!("{} {}", ic::IMAGES, t("Photos of this animal"))).on_hover_text(if n.id < know::ZOO { "ebird.org" } else { "inaturalist.org" }).clicked() { let _ = sys::open((if n.id < know::ZOO { format!("https://ebird.org/species/{}", n.code) } else { format!("https://www.inaturalist.org/taxa/{}", n.sci.replace(' ', "-")) }).as_ref()); } }
                            if ui.button(format!("{} Google Lens", ic::MAGNIFYING_GLASS)).on_hover_text(t("Copies the animal and opens Google. Click the camera sign there and press Ctrl+V.")).clicked() { if let Some(s) = d.pic.as_ref().and_then(|j| decode::open_bytes(j, "jpg", 0, false).ok()) { #[cfg(windows)] { sys::clip::set(&[], false, Some(&s.pic)); } #[cfg(not(windows))] c.copy_image(egui::ColorImage::from_rgba_unmultiplied([s.pic.w, s.pic.h], &s.pic.px)); let _ = sys::open("https://www.google.com/imghp".as_ref()); self.say(t("The picture of the animal is copied. Click the camera sign on the page and press Ctrl+V.")); } } });
                    } _ => { ui.label(t("The names could not be loaded.")); }
                }
            });
        });
        ui.add_space(4.0); ui.separator(); let e = ui.add(egui::TextEdit::singleline(&mut d.q).hint_text(t("Another name: write a part of it")).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 7))); let _ = e;
        if let (Some(b), true) = (&b, d.q.trim().len() > 1) { let l = b.find(&d.q, &country, mo); if l.is_empty() { ui.label(RichText::new(t("No bird or animal has this name.")).weak()); } ui.horizontal_wrapped(|ui| for n in l { let (a, z) = names(&n); if ui.button(a).on_hover_text(z).clicked() { pick = Some(n.id); } }); }
        let w = &mut self.cfg.bird_words; ui.horizontal_wrapped(|ui| { ui.label(RichText::new(t("Written as keywords:")).weak()); for (k, n) in [(2u8, "Tiếng Việt"), (1, "English"), (4, "Latin")] { let mut on = *w & k != 0; if ui.checkbox(&mut on, n).changed() { *w ^= k; } } });
        if d.files.len() > 1 { let mut all = d.files.len() > 1; if ui.checkbox(&mut all, format!("{} ({})", t("The same name for all selected pictures"), d.files.len())).changed() { d.files = vec![d.p.clone()]; } }
        ui.add_space(6.0); ui.horizontal(|ui| { if ui.add(egui::Button::new(t("Close")).min_size(vec2(90.0, 34.0))).clicked() { *keep = false; } if let Some(o) = d.old { let n = b.as_ref().map(|b| names(&b.name(o, &country)).0).unwrap_or_default(); if ui.button(format!("{} {}: {n}", ic::X, t("Take the name away"))).clicked() { let drop = b.as_ref().map(|b| { let n = b.name(o, &country); let u = names(&n).0; vec![n.en, n.vi, n.sci, u] }).unwrap_or_default(); for p in &d.files { self.groups.my_birds.remove(p); self.work.store.set_bird(p, None); } let v = d.files.clone(); self.change_words(&v, &[], &drop); self.groups.stale = true; *keep = false; } } });
        if let Some(i) = pick { let v = d.files.clone(); self.name_birds(&v, i, true); *keep = false; }
    }
    /// A download that ended is told; while it runs and no window shows it, a small box in the corner does.
    pub(super) fn fetching(&mut self, ctx: &egui::Context) {
        match fetch::news() { Some(fetch::State::Ready) => { self.groups.stale = true; self.groups.birds.clear(); self.say(t("The names of other animals are ready.")); } Some(fetch::State::Failed(e)) if self.dlg.is_none() && !(self.groups.on && self.cfg.group_tab == 3) => self.fail(e), _ => {} }
        if !fetch::busy() { return; } ctx.request_repaint_after(std::time::Duration::from_millis(300)); if self.dlg.is_some() || self.mode != Mode::Browse || (self.groups.on && self.cfg.group_tab == 3) { return; }
        egui::Area::new(egui::Id::new("fetch")).anchor(egui::Align2::RIGHT_BOTTOM, [-16.0, if self.busy.is_some() { -150.0 } else { -48.0 }]).order(egui::Order::Foreground).show(ctx, |ui| egui::Frame::popup(ui.style()).show(ui, |ui| { ui.set_width(280.0); ui.label(style::bold(t("Names of other animals"))); get_names(ui, &fetch::ANIMALS, 280.0); }));
    }
}
/// What is known about the bird in a file, or a first look at it.
pub(super) fn look_at(s: &store::Store, p: &Path, k: &str, want: u8) -> Result<(Seen, Vec<u8>), String> { if want == 0 { if let (Some(x), Some(j)) = (s.bird(k).filter(done), s.bird_pic(k)) { return Ok((x, j)); } } let b = know::names().ok_or_else(|| t("The names could not be loaded.").to_string())?; let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| b.look(p, want))).unwrap_or_else(|_| Err("error".into()))?; s.put_bird(k, &r.0, &r.1); Ok(r) }
/// The button that gets the names inside the app, with its progress. `item` is what is missing.
pub(super) fn get_names(ui: &mut egui::Ui, item: &'static fetch::Item, wide: f32) {
    let mb = (item.size as f32 / 1e6).round(); let left = |ui: &mut egui::Ui, s: f32, text: String| { ui.add(egui::ProgressBar::new(s).desired_width(wide).desired_height(20.0).text(text)); };
    match fetch::state() {
        fetch::State::Loading(s) => { left(ui, s, format!("{:.0} / {:.0} MB", s * mb, mb)); if ui.button(format!("{}  {}", ic::PAUSE, t("Stop"))).on_hover_text(t("What is here already stays. The next time it goes on from there.")).clicked() { fetch::stop(); } ui.ctx().request_repaint_after(std::time::Duration::from_millis(250)); }
        fetch::State::Checking => { left(ui, 1.0, t("Checking the file ...").into()); ui.ctx().request_repaint_after(std::time::Duration::from_millis(250)); }
        s => {
            if let fetch::State::Failed(e) = &s { ui.add(egui::Label::new(RichText::new(e).color(Color32::from_rgb(235, 100, 100))).wrap()); }
            if ui.add(egui::Button::new(format!("{}  {}  ({mb:.0} MB)", ic::DOWNLOAD_SIMPLE, t(if matches!(s, fetch::State::Failed(_)) { "Try again" } else { "Download" }))).min_size(vec2(wide.min(230.0), 36.0))).clicked() { fetch::start(item); }
        }
    }
}
/// Shown where names are wanted and their file is not here yet.
pub(super) fn no_file(ui: &mut egui::Ui) {
    let (item, head) = if know::have_birds() { (&fetch::ANIMALS, t("Names of other animals")) } else { (&fetch::BIRDS, t("Names of birds")) };
    ui.label(style::bold(head).size(18.0)); if know::have_birds() { ui.add(egui::Label::new(t("About 58,000 mammals, reptiles, frogs, fish and insects.")).wrap()); } ui.add(egui::Label::new(RichText::new(t("One download, then it works without the internet. You can go on working meanwhile.")).weak()).wrap()); ui.add_space(8.0); get_names(ui, item, 300.0);
}
