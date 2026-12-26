//! Photos from a card or camera: which card, what, where to; and, if wanted, a look at the names of the birds before copying.
use super::{dialogs::{title, Dialog}, groups::{look_at, month, names, SURE}, more::{buttons, More}, style::{self, ic}, App};
use crate::{batch::{new_name, Progress}, decode, extra::{self, kind, Label}, know::{self, Name, Seen}, lang::t, store::Store, sys};
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle};
use std::{collections::{BTreeMap, HashMap}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst}, Arc}, time::Instant};

/// Pictures on the card that show the same kind of bird.
#[derive(Default)]
pub struct Found { files: Vec<PathBuf>, id: Option<u32>, /// accepted by the user or certain
    sure: bool, picks: Vec<(u32, f32)>, pic: Vec<u8>, on: bool, shots: usize, tx: Option<TextureHandle>, q: String }
/// What was found on the card so far.
#[derive(Default)]
pub struct Live { n: [AtomicUsize; 3], b: [AtomicU64; 3], stop: AtomicBool }
impl Drop for Card { fn drop(&mut self) { self.live.stop.store(true, SeqCst); } }
#[derive(Default)]
pub struct Card { from: Option<PathBuf>, cards: Vec<(PathBuf, String, bool)>, asked: Option<Instant>, all: Vec<PathBuf>, counted: Option<PathBuf>, reading: Option<PathBuf>, counting: bool, first: crate::meta::Info, live: Arc<Live>, /// the button was pressed while the card was still being read
    go: bool, found: Option<Vec<Found>> }

const ORDERS: [&str; 9] = ["{year}/{month}/{bird} - {trip}", "{year}/{month}/{date} - {trip}", "{year}/{month} - {trip}/{bird}", "{year}/{trip}/{bird}", "{trip}/{bird}", "{bird}/{date} - {trip}", "{bird}", "{date}", ""];
fn order_text(s: &str) -> String { if s.is_empty() { return t("No new folders").into(); } let mut s = s.replace('/', &format!("  {}  ", ic::CARET_RIGHT)); for (k, n) in [("{year}", "Year"), ("{month}", "Month"), ("{bird}", "Bird name"), ("{trip}", "Trip name"), ("{date}", "Date"), ("{day}", "Day"), ("{camera}", "Camera")] { s = s.replace(k, t(n)); } s }

/// Looks at the birds on the card. Of a burst only a few pictures are looked at, and of RAW + JPEG only one.
fn look(files: &[PathBuf], s: &Store, country: &str, pr: &Progress) -> Vec<Found> {
    use rayon::prelude::*; let Some(b) = know::names() else { return vec![] };
    struct Shot { files: Vec<PathBuf>, rep: PathBuf, time: i64, seen: Option<(Seen, Vec<u8>)> }
    let mut by: BTreeMap<(PathBuf, String), Vec<PathBuf>> = BTreeMap::new(); let mut films = vec![];
    for f in files { if kind(f) == 2 { films.push(f.clone()); } else { by.entry((f.parent().unwrap_or(Path::new("")).into(), f.file_stem().unwrap_or_default().to_string_lossy().to_lowercase())).or_default().push(f.clone()); } }
    let mut v: Vec<Shot> = by.into_values().collect::<Vec<_>>().into_par_iter().map(|files| { let rep = files.iter().find(|f| !decode::is_raw(f)).unwrap_or(&files[0]).clone(); Shot { time: extra::dated(&rep).taken, rep, files, seen: None } }).collect();
    v.sort_by(|a, b| (a.time, &a.rep).cmp(&(b.time, &b.rep)));
    let mut runs: Vec<(usize, usize)> = vec![]; for i in 0..v.len() { match runs.last_mut() { Some(r) if v[i].time - v[i - 1].time <= 3 && v[i].rep.parent() == v[i - 1].rep.parent() => r.1 = i + 1, _ => runs.push((i, i + 1)) } }
    let few = |r: &(usize, usize)| -> Vec<usize> { let n = r.1 - r.0; if n <= 3 { (r.0..r.1).collect() } else { let k = (n / 8 + 3).min(12); (0..k).map(|i| r.0 + i * (n - 1) / (k - 1)).collect() } };
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2); let pool = rayon::ThreadPoolBuilder::new().num_threads((cores * 2 / 3).clamp(1, 12)).build();
    let todo: Vec<usize> = runs.iter().flat_map(few).collect(); pr.all.store(todo.len(), SeqCst);
    let see = |l: &[usize], v: &[Shot]| -> Vec<(usize, Option<(Seen, Vec<u8>)>)> {
        let one = |i: &usize| { if pr.stop.load(SeqCst) { return (*i, None); } let p = &v[*i].rep; let k = super::work::File::read(p).map(|f| f.key()).unwrap_or_default(); let r = look_at(s, p, &k, 0).map_err(|e| crate::store::log(&format!("{}: {e}", p.display()))).ok(); pr.done.fetch_add(1, SeqCst); (*i, r) };
        match &pool { Ok(p) => p.install(|| l.par_iter().map(one).collect()), _ => l.iter().map(one).collect() }
    };
    for (i, r) in see(&todo, &v) { v[i].seen = r; }
    if pr.stop.load(SeqCst) { return vec![]; }
    let best = |s: &Seen, time: i64| b.rank(s, country, month(time)).first().copied().filter(|x| x.1 >= SURE);
    // different birds in one burst: look at every picture
    let mut more = vec![]; let mut parts = vec![];
    for r in &runs { let mut ids: Vec<u32> = (r.0..r.1).filter_map(|i| best(&v[i].seen.as_ref().filter(|s| s.0.bird || s.0.animal)?.0, v[i].time)).filter(|x| x.1 > 0.8).map(|x| x.0).collect(); ids.sort(); ids.dedup(); if ids.len() > 1 { more.extend((r.0..r.1).filter(|i| v[*i].seen.is_none())); parts.extend((r.0..r.1).map(|i| (i, i + 1))); } else { parts.push(*r); } }
    pr.all.fetch_add(more.len(), SeqCst); for (i, r) in see(&more, &v) { v[i].seen = r; }
    if pr.stop.load(SeqCst) { return vec![]; }
    #[derive(PartialEq, Eq, Hash, Clone, Copy)] enum K { Is(u32), Maybe(u32), None }
    let mut out: HashMap<K, (Found, f32)> = HashMap::new(); let mut keys: Vec<(i64, K)> = vec![];
    for r in parts {
        let l: Vec<&(Seen, Vec<u8>)> = v[r.0..r.1].iter().filter_map(|s| s.seen.as_ref()).filter(|s| s.0.bird || s.0.animal).collect(); let all: Vec<&Seen> = l.iter().map(|x| &x.0).collect();
        let picks = match all.len() { 0 => vec![], 1 => b.rank(all[0], country, month(v[r.0].time)), _ => { let q = all.iter().filter(|s| s.bird == all[0].bird).copied().collect::<Vec<_>>(); b.rank(&b.agree(&q), country, month(v[r.0].time)) } };
        let k = match picks.first() { Some((i, p)) if *p >= SURE => K::Is(*i), Some((i, _)) => K::Maybe(*i), None => K::None }; keys.extend((r.0..r.1).map(|i| (v[i].time, k)));
        let good = l.iter().map(|s| ((s.0.at.w * s.0.at.h).sqrt().min(0.4) * picks.first().map(|x| x.1).unwrap_or(0.1), &s.1)).max_by(|a, b| a.0.total_cmp(&b.0)).or_else(|| v[r.0..r.1].iter().find_map(|s| s.seen.as_ref()).map(|s| (0.0, &s.1)));
        let e = out.entry(k).or_insert_with(|| (Found { on: true, ..Default::default() }, -1.0)); e.0.shots += r.1 - r.0; for s in &v[r.0..r.1] { e.0.files.extend(s.files.iter().cloned()); }
        if let Some((g, j)) = good { if g > e.1 { e.1 = g; e.0.pic = j.clone(); e.0.picks = picks.into_iter().take(4).collect(); } } if let K::Is(i) = k { e.0.id = Some(i); e.0.sure = true; }
    }
    // a film goes with the photos of the same two minutes
    for f in films { let time = extra::dated(&f).taken; let k = keys.iter().min_by_key(|x| (x.0 - time).abs()).filter(|x| (x.0 - time).abs() < 120).map(|x| x.1).unwrap_or(K::None); out.entry(k).or_insert_with(|| (Found { on: true, ..Default::default() }, 0.0)).0.files.push(f); }
    let mut l: Vec<(K, Found)> = out.into_iter().map(|(k, f)| (k, f.0)).collect(); l.sort_by_key(|(k, f)| (match k { K::Maybe(_) => 0, K::Is(_) => 1, K::None => 2 }, std::cmp::Reverse(f.files.len()))); l.into_iter().map(|x| x.1).collect()
}

impl App {
    pub fn start_import(&mut self) { let mut c = Card::default(); c.from = self.newest.clone(); self.card = None; self.dlg = Some(Dialog::More(More::Import(Box::new(c)))); }
    /// The names that the file manager shows for the drives.
    pub fn name_places(&mut self) { for p in self.places.iter().map(|p| p.1.clone()).filter(|p| p.parent().is_none()).collect::<Vec<_>>() { let q = p.clone(); self.work.later(move || sys::drive_name(&p), move |a, n| if let Some(n) = n { if let Some(x) = a.places.iter_mut().find(|x| x.1 == q) { x.0 = n; } }); } }
    /// A card or a drive was put in or taken out while the app is running.
    pub fn plugged(&mut self, e: sys::Plug) {
        match e {
            sys::Plug::Drives => { let old = std::mem::replace(&mut self.places, sys::places()); for p in &mut self.places { if let Some(o) = old.iter().find(|o| o.1 == p.1) { p.0 = o.0.clone(); } } self.name_places(); }
            sys::Plug::Card(p, n) => {
                self.newest = Some(p.clone()); self.tree.retain(|k, _| !k.starts_with(&p));
                // the import window goes to the new card by itself
                if let Some(Dialog::More(More::Import(c))) = &mut self.dlg { if c.found.is_none() && !c.go { c.from = Some(p); c.counted = None; c.reading = None; c.asked = None; self.say(format!("{}: {n}", t("Memory card"))); return; } }
                if self.cfg.card_ask { self.card = Some((p, n)); self.work.ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational)); }
            }
            sys::Plug::Gone(p) => {
                self.tree.retain(|k, _| !k.starts_with(&p)); if self.newest.as_ref() == Some(&p) { self.newest = None; } if self.card.as_ref().is_some_and(|c| c.0 == p) { self.card = None; }
                if let Some(Dialog::More(More::Import(c))) = &mut self.dlg { if c.found.is_none() { c.cards.retain(|x| x.0 != p); if c.from.as_ref() == Some(&p) { c.live.stop.store(true, SeqCst); c.from = None; c.counted = None; c.reading = None; c.counting = false; c.go = false; c.all.clear(); c.asked = None; } } }
            }
        }
    }
    /// "A memory card was put in. Import?"
    pub fn ask_card(&mut self, ctx: &egui::Context) {
        let Some((p, n)) = self.card.clone().filter(|_| self.dlg.is_none()) else { return }; let mut go = 0;
        egui::Area::new(egui::Id::new("card-ask")).anchor(egui::Align2::CENTER_TOP, [0.0, 110.0]).order(egui::Order::Foreground).show(ctx, |ui| egui::Frame::popup(ui.style()).inner_margin(20).stroke(Stroke::new(2.0_f32, ui.visuals().hyperlink_color)).show(ui, |ui| {
            ui.horizontal(|ui| { ui.label(RichText::new(ic::SIM_CARD).size(46.0).color(ui.visuals().hyperlink_color)); ui.add_space(6.0); ui.vertical(|ui| { ui.label(style::bold(format!("{}: {n}", t("Memory card"))).size(18.0)); ui.label(RichText::new(t("Do you want to import the photos?")).size(15.0)); }); }); ui.add_space(8.0);
            ui.horizontal(|ui| { if style::primary(ui, &format!("{}  {}", ic::DOWNLOAD_SIMPLE, t("Import"))).clicked() { go = 1; } if ui.add(egui::Button::new(format!("{}  {}", ic::FOLDER_OPEN, t("Only look at the card"))).min_size(vec2(0.0, 36.0))).clicked() { go = 2; } if ui.add(egui::Button::new(t("Not now")).min_size(vec2(90.0, 36.0))).clicked() { go = 3; } });
        }));
        if go > 0 { self.card = None; } match go { 1 => { if self.mode != super::Mode::Browse && self.edit.is_none() { self.set_mode(super::Mode::Browse); } self.newest = Some(p); self.start_import(); } 2 => { if self.mode != super::Mode::Browse && self.edit.is_none() { self.set_mode(super::Mode::Browse); } let d = p.join("DCIM"); let d = if d.is_dir() { d } else { p }; self.cfg.deep = false; self.go(d); } _ => {} }
    }
    /// The name of the folder and the keywords for a bird.
    fn label(&self, n: &Name) -> Label { let app = names(n).0; let or = |s: &str| if s.is_empty() { app.clone() } else { let mut c = s.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }; let o = &self.cfg.import; Label { name: match o.tongue { 1 => or(&n.en), 2 => or(&n.vi), 3 => or(&n.sci), _ => app.clone() }, also: vec![n.en.clone(), n.vi.clone(), n.sci.clone()], words: match (o.words, know::names()) { (true, Some(b)) => self.bird_words(&b, n.id), _ => vec![] } } }
    pub fn import_window(&mut self, ui: &mut egui::Ui, c: &mut Card, high: f32, keep: &mut bool) {
        if c.found.is_some() { return self.import_names(ui, c, high, keep); }
        title(ui, t("Import from camera"));
        // looks for cards again and again until there is one
        if c.asked.is_none_or(|a| a.elapsed().as_secs() >= 3 && c.cards.is_empty()) {
            if c.asked.is_none() && c.from.is_none() { if let Some(d) = self.dir.as_ref().and_then(|d| d.ancestors().find(|q| q.file_name().is_some_and(|n| n.eq_ignore_ascii_case("DCIM")))) { c.from = d.parent().map(|p| p.to_path_buf()); } } c.asked = Some(Instant::now());
            for quick in [true, false] { self.work.later(move || sys::cards(quick).into_iter().map(|p| { let n = sys::drive_name(&p).unwrap_or_default(); (p, n) }).collect::<Vec<_>>(), move |a, v| if let Some(Dialog::More(More::Import(c))) = &mut a.dlg { if c.from.is_none() { c.from = v.first().map(|x| x.0.clone()); } c.cards.retain(|x| x.2 != quick); let v: Vec<_> = v.into_iter().map(|x| (x.0, x.1, quick)).collect(); if quick { c.cards.splice(0..0, v); } else { c.cards.extend(v); } }); }
        }
        if c.cards.is_empty() { ui.ctx().request_repaint_after(std::time::Duration::from_secs(1)); }
        if c.from.is_some() && c.counted != c.from && c.reading != c.from {
            c.live.stop.store(true, SeqCst); c.live = Default::default(); c.reading = c.from.clone(); c.counting = true; let (f, k, w) = (c.from.clone().unwrap(), c.from.clone(), c.live.clone());
            self.work.later(move || { let mut one = None; let l = extra::read_card(&f, true, |k, b| { w.n[k].fetch_add(1, SeqCst); w.b[k].fetch_add(b, SeqCst); !w.stop.load(SeqCst) }); if !w.stop.load(SeqCst) { one = l.iter().find(|p| kind(p) < 2).map(|p| extra::dated(p)); } (l, one.unwrap_or_default()) }, move |a, (l, i)| if let Some(Dialog::More(More::Import(c))) = &mut a.dlg { if c.from != k { return; } c.first = i; c.all = l; c.counted = k; c.counting = false; c.reading = None; });
        }
        if c.counting { ui.ctx().request_repaint_after(std::time::Duration::from_millis(150)); }
        let step = |ui: &mut egui::Ui, n: usize, s: &str| { ui.add_space(8.0); ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover()); ui.painter().circle_filled(r.center(), 12.0, style::accent(ui)); ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, n.to_string(), egui::FontId::proportional(14.0), Color32::WHITE); ui.label(style::bold(s).size(16.0)); }); ui.add_space(2.0); };
        egui::ScrollArea::vertical().max_height((high - 100.0).max(200.0)).auto_shrink([false, true]).show(ui, |ui| {
            step(ui, 1, t("Which card?"));
            ui.horizontal_wrapped(|ui| {
                let mut l = c.cards.clone(); if let Some(f) = &c.from { if !l.iter().any(|x| x.0 == *f) { l.push((f.clone(), String::new(), false)); } }
                for (p, n, _) in l { let on = c.from.as_ref() == Some(&p); let card = n.is_empty(); let s = format!("{}  {}", if card { ic::FOLDER } else { ic::SIM_CARD }, if n.is_empty() || n == p.display().to_string() { p.display().to_string() } else { if n.contains(p.to_string_lossy().trim_end_matches('\\')) { n.clone() } else { format!("{n}  ({})", p.display()) } }); let b = egui::Button::new(if on { style::bold(s).size(15.0).color(Color32::WHITE) } else { RichText::new(s).size(15.0) }).min_size(vec2(150.0, 44.0)); if ui.add(if on { b.fill(style::accent(ui)) } else { b }).clicked() { c.from = Some(p); } }
                if ui.add(egui::Button::new(format!("{}  {}", ic::FOLDER_OPEN, t("Another folder"))).min_size(vec2(0.0, 44.0))).clicked() { if let Some(d) = rfd::FileDialog::new().pick_folder() { c.from = Some(d); } }
                if ui.add(egui::Button::new(ic::ARROWS_CLOCKWISE).min_size(vec2(44.0, 44.0))).on_hover_text(t("Look again")).clicked() { c.asked = None; c.counted = None; c.reading = None; c.cards.clear(); }
            });
            if c.from.is_none() { ui.label(RichText::new(t("No memory card was found. Put it in, or choose the folder with the photos.")).color(ui.visuals().warn_fg_color)); }
            step(ui, 2, t("What is copied?"));
            let o = &mut self.cfg.import; ui.horizontal(|ui| { for (i, (b, n)) in [(&mut o.raw, "RAW"), (&mut o.jpeg, "JPEG"), (&mut o.videos, t("Videos"))].into_iter().enumerate() { let s = if c.from.is_some() { format!("{n}   {}  ·  {}", c.live.n[i].load(SeqCst), style::bytes(c.live.b[i].load(SeqCst))) } else { n.to_string() }; ui.add(egui::Checkbox::new(b, RichText::new(s).size(15.0))); ui.add_space(14.0); } if c.counting { ui.spinner(); ui.label(RichText::new(t("still reading the card")).weak()); } });
            step(ui, 3, t("Where to?"));
            ui.horizontal(|ui| { if ui.button(format!("{}  {}", ic::FOLDER_OPEN, t("Choose folder"))).clicked() { let mut w = rfd::FileDialog::new(); if let Some(x) = o.to.as_ref().filter(|x| x.is_dir()) { w = w.set_directory(x); } if let Some(d) = w.pick_folder() { o.to = Some(d); } } if let Some(d) = &o.to { ui.add(egui::Label::new(style::bold(d.display().to_string())).truncate()); } }); if o.to.is_none() { ui.label(RichText::new(t("Choose where the photos are kept.")).color(ui.visuals().warn_fg_color)); }
            egui::Grid::new("imp").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                ui.label(t("Trip name")); ui.add(egui::TextEdit::singleline(&mut o.trip).hint_text(t("Place or trip, may stay empty")).desired_width(330.0).margin(egui::Margin::symmetric(8, 6))); ui.end_row();
                ui.label(t("Folders")); egui::ComboBox::from_id_salt("order").width(330.0).height(380.0).selected_text(order_text(&o.order)).show_ui(ui, |ui| for s in ORDERS { ui.selectable_value(&mut o.order, s.to_string(), order_text(s)); }); ui.end_row();
            });
            let can = know::have_birds(); step(ui, 4, t("Names of birds and animals")); let mut check = o.check && can;
            ui.horizontal(|ui| for (k, i, n, s) in [(true, ic::BIRD, t("Check the names first"), t("The app looks at the photos, you check the names, then they are copied")), (false, ic::DOWNLOAD_SIMPLE, t("Just import"), t("Copies at once, without names of birds"))] {
                let on = check == k; let (r, e) = ui.allocate_exact_size(vec2((ui.available_width() - if k { 10.0 } else { 0.0 }) / if k { 2.0 } else { 1.0 }, 66.0), Sense::click()); let v = ui.visuals(); let p = ui.painter(); let live = can || !k;
                p.rect_filled(r, 10.0, if e.hovered() && live { v.widgets.hovered.bg_fill } else { v.widgets.inactive.weak_bg_fill }); if on { p.rect_stroke(r, 10.0, Stroke::new(2.5_f32, v.hyperlink_color), StrokeKind::Inside); } let col = if live { v.text_color() } else { style::soft(ui) };
                p.text(pos2(r.left() + 26.0, r.center().y), egui::Align2::CENTER_CENTER, i, egui::FontId::proportional(24.0), col); p.text(pos2(r.left() + 48.0, r.top() + 18.0), egui::Align2::LEFT_CENTER, n, egui::FontId::new(15.0, egui::FontFamily::Name("bold".into())), col); let g = p.layout(s.into(), egui::FontId::proportional(12.0), style::soft(ui), r.width() - 58.0); p.galley(pos2(r.left() + 48.0, r.top() + 29.0), g, col);
                e.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, live, on, n)); if e.clicked() && live { check = k; }
            });
            if can { o.check = check; } else { ui.label(RichText::new(t("A file with names is missing.")).weak()); }
            if check { ui.horizontal(|ui| { if self.cfg.country.is_none() { ui.label(RichText::new(t("In which country was this photo taken?")).color(ui.visuals().warn_fg_color)); } self.country_box(ui); });
                if !know::have_animals() { ui.horizontal(|ui| { ui.label(RichText::new(t("Birds are named now. For other animals:")).weak()); super::groups::get_names(ui, &crate::fetch::ANIMALS, 200.0); }); } }
            let o = &mut self.cfg.import;
            egui::CollapsingHeader::new(t("More options")).show(ui, |ui| {
                ui.horizontal(|ui| { ui.label(t("New name")); ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(220.0)).on_hover_text("{name} {nnn} {date} {time} {year} {month} {day} {camera} {bird} {trip}"); ui.label(t("Number from")); ui.add(egui::DragValue::new(&mut o.start)); });
                ui.horizontal(|ui| { ui.label(t("Folders")); ui.add(egui::TextEdit::singleline(&mut o.order).desired_width(330.0)).on_hover_text("{year} {month} {day} {date} {camera} {bird} {trip}   /"); });
                ui.horizontal(|ui| { ui.label(t("Folder names in")); for (i, n) in [t("Language of the app"), "English", "Tiếng Việt", "Latin"].into_iter().enumerate() { ui.selectable_value(&mut o.tongue, i as u8, n); } });
                ui.checkbox(&mut o.words, t("Write the names as keywords into the copies")); ui.checkbox(&mut o.open, t("Show the new photos afterwards"));
            });
            if let Some(f) = c.all.iter().find(|p| o.wants(p)) { let l = check.then(|| Label { name: format!("[{}]", t("Bird name")), ..Default::default() }); let d = extra::folder(o, f, o.start, &c.first, l.as_ref(), &mut HashMap::new()); let ex = d.join(format!("{}.{}", new_name(&o.name.replace("{bird}", l.as_ref().map(|l| l.name.as_str()).unwrap_or("")).replace("{trip}", &o.trip), f, o.start, &c.first), f.extension().unwrap_or_default().to_string_lossy())); if o.to.is_some() { ui.add(egui::Label::new(RichText::new(format!("{}: {}", t("For example"), ex.display())).small()).wrap()); } }
            ui.label(RichText::new(t("Photos that were copied before are skipped. Nothing on the card is changed or deleted.")).small().weak());
        });
        let o = &self.cfg.import; let check = o.check && know::have_birds(); let v: Vec<PathBuf> = c.all.iter().filter(|p| o.wants(p)).cloned().collect(); let able = o.to.is_some() && self.busy.is_none() && c.from.is_some() && (o.raw || o.jpeg || o.videos); let ready = able && (c.counting || !v.is_empty());
        if c.go && !c.counting && !ready { c.go = false; }
        if c.go { ui.horizontal(|ui| { ui.spinner(); ui.label(t("It starts by itself as soon as the card is read.")); }); }
        if buttons(ui, &if check { format!("{}  {}", t("Check the names"), ic::ARROW_RIGHT) } else { format!("{}  ({})", t("Import"), v.len()) }, ready && !c.go, keep) || (c.go && !c.counting && ready) {
            if c.counting { c.go = true; *keep = true; return; } c.go = false; *keep = false;
            if !check { return self.run_import(v, HashMap::new(), vec![]); }
            let (s, country) = (self.work.store.clone(), self.country()); let mut card = std::mem::take(c);
            self.long(t("Looking at the birds on the card"), move |p| look(&v, &s, &country, p), move |a, l| { let stopped = l.is_empty(); card.found = (!stopped).then_some(l); card.asked = Some(Instant::now()); a.dlg = Some(Dialog::More(More::Import(Box::new(card)))); });
        }
    }
    /// The second page: every kind of bird that was found, with its picture.
    fn import_names(&mut self, ui: &mut egui::Ui, c: &mut Card, high: f32, keep: &mut bool) {
        let mut l = c.found.take().unwrap_or_default(); let country = self.country(); let Some(b) = know::names() else { *keep = false; return };
        title(ui, t("Are these names right?")); let maybe = l.iter().filter(|f| !f.sure && !f.picks.is_empty()).count();
        ui.label(if maybe > 0 { RichText::new(format!("{}  {} {maybe}", ic::QUESTION, t("Not sure, please choose the name:"))).color(ui.visuals().warn_fg_color) } else { RichText::new(format!("{}  {}", ic::CHECK_CIRCLE, t("All birds have a name. Use the button Another name to change one."))) }); ui.add_space(4.0); let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().max_height((high - 170.0).max(180.0)).auto_shrink([false, true]).show(ui, |ui| for (n, f) in l.iter_mut().enumerate() {
            egui::Frame::new().fill(ui.visuals().widgets.inactive.weak_bg_fill).corner_radius(10).inner_margin(8).show(ui, |ui| { ui.set_width(ui.available_width()); ui.horizontal(|ui| {
                ui.checkbox(&mut f.on, "").on_hover_text(t("Copy these pictures")); let (r, e) = ui.allocate_exact_size(vec2(92.0, 92.0), Sense::hover());
                if f.tx.is_none() && !f.pic.is_empty() { f.tx = decode::open_bytes(&f.pic, "jpg", 0, false).ok().map(|s| super::view::texture(&ctx, &s.pic, super::view::smooth())); if f.tx.is_none() { f.pic.clear(); } }
                ui.painter().rect_filled(r, 8.0, ui.visuals().extreme_bg_color); if let Some(x) = &f.tx { let s = x.size_vec2(); let k = (92.0 / s.x).min(92.0 / s.y); ui.painter().add(egui::epaint::RectShape::filled(Rect::from_center_size(r.center(), s * k), 8.0, Color32::WHITE).with_texture(x.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)))); let id = x.id(); e.on_hover_ui(|ui| { ui.image((id, s * (420.0 / s.x.max(s.y)))); }); } else { ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, ic::IMAGES, egui::FontId::proportional(30.0), style::soft(ui)); }
                ui.vertical(|ui| { ui.set_width(ui.available_width());
                    let now = f.id.map(|i| names(&b.name(i, &country))); let films = f.files.iter().filter(|p| kind(p) == 2).count();
                    ui.horizontal(|ui| { ui.label(match &now { Some(x) => style::bold(format!("{}  {}", ic::CHECK_CIRCLE, x.0)).size(16.0), None if f.sure || f.picks.is_empty() => style::bold(t("No bird or animal")).size(16.0), _ => style::bold(format!("{}  {}", ic::QUESTION, t("Not sure"))).size(16.0).color(ui.visuals().warn_fg_color) }); ui.label(RichText::new(format!("{} {}{}", f.files.len(), if f.files.len() == 1 { t("file") } else { t("files") }, if films > 0 { format!("  ({films} {})", t("Videos")) } else { String::new() })).weak()); });
                    if let Some(x) = &now { ui.label(RichText::new(&x.1).small().weak()); }
                    ui.horizontal_wrapped(|ui| {
                        for (i, k) in f.picks.clone().into_iter().take(if f.sure { 0 } else { 3 }) { if ui.button(format!("{}  {:.0} %", names(&b.name(i, &country)).0, k * 100.0)).on_hover_text(t("Click: this is the right name")).clicked() { f.id = Some(i); f.sure = true; } }
                        let m = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside); egui::containers::menu::MenuButton::new(format!("{}  {}", ic::PENCIL_SIMPLE, t("Another name"))).config(m).ui(ui, |ui| { ui.set_width(330.0);
                            let e = ui.add(egui::TextEdit::singleline(&mut f.q).id(egui::Id::new(("imp-find", n))).hint_text(t("Another name: write a part of it")).desired_width(310.0)); if !e.has_focus() && f.q.is_empty() { e.request_focus(); }
                            let mut pick = None; if f.q.trim().len() > 1 { let v = b.find(&f.q, &country, month(c.first.taken)); if v.is_empty() { ui.label(RichText::new(t("No bird or animal has this name.")).weak()); } for x in v { let (a, z) = names(&x); if ui.button(a).on_hover_text(z).clicked() { pick = Some(Some(x.id)); } } } else { for (i, k) in &f.picks { if ui.button(format!("{}  {:.0} %", names(&b.name(*i, &country)).0, k * 100.0)).clicked() { pick = Some(Some(*i)); } } }
                            ui.separator(); if ui.button(t("No bird or animal")).clicked() { pick = Some(None); } if let Some(p) = pick { f.id = p; f.sure = true; f.q.clear(); ui.close(); }
                        });
                    });
                });
            }); }); ui.add_space(6.0);
        });
        ui.label(RichText::new(t("Birds without a chosen name go to the folder Not sure, pictures without birds to Other photos.")).small().weak());
        let n: usize = l.iter().filter(|f| f.on).map(|f| f.files.len()).sum(); let mut back = false; ui.add_space(10.0); let mut go = false;
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add_enabled_ui(n > 0 && self.busy.is_none(), |ui| go = style::primary(ui, &format!("{}  ({n})", t("Import"))).clicked()); if ui.add(egui::Button::new(t("Cancel")).min_size(vec2(90.0, 36.0))).clicked() { *keep = false; } if ui.add(egui::Button::new(format!("{}  {}", ic::ARROW_LEFT, t("Back"))).min_size(vec2(90.0, 36.0))).clicked() { back = true; } });
        if go {
            let (mut v, mut birds, mut ids) = (vec![], HashMap::new(), vec![]);
            for f in l.iter().filter(|f| f.on) { let x = match f.id { Some(i) => self.label(&b.name(i, &country)), None => Label { name: if f.sure || f.picks.is_empty() { t("Other photos") } else { t("Not sure") }.into(), ..Default::default() } }; for p in &f.files { v.push(p.clone()); birds.insert(p.clone(), x.clone()); if let (Some(i), true) = (f.id, kind(p) < 2) { ids.push((p.clone(), i)); } } }
            v.sort(); *keep = false; self.run_import(v, birds, ids);
        } else if !back { c.found = Some(l); }
    }
    fn run_import(&mut self, v: Vec<PathBuf>, birds: HashMap<PathBuf, Label>, ids: Vec<(PathBuf, u32)>) {
        let (o, inside, s) = (self.cfg.import.clone(), self.cfg.jpeg_inside, self.work.store.clone()); let (show, root) = (o.open, o.to.clone());
        self.long(t("Copying"), move |p| { let r = extra::import(&v, &o, &birds, inside, p); if let Ok((n, _)) = &r { let id: HashMap<&PathBuf, u32> = ids.iter().map(|x| (&x.0, x.1)).collect(); for (a, b) in n { if let Some(i) = id.get(a) { s.set_bird(b, Some(*i)); } } } r }, move |a, r| match r {
            Ok((n, same)) => {
                a.groups.read = false; a.say(format!("{}: {}   {}: {same}", t("Copied"), n.len(), t("Skipped"))); let Some(first) = n.first().and_then(|p| p.1.parent()) else { return }; if !show { return; }
                // the folder that holds all new photos
                let mut d = first.to_path_buf(); while !n.iter().all(|p| p.1.starts_with(&d)) { if !d.pop() { break; } } let deep = n.iter().any(|p| p.1.parent() != Some(&d)); if deep && root.as_ref() == Some(&d) && n.len() > 1 { a.cfg.deep = false; } else { a.cfg.deep = deep; } a.go(d);
            }
            Err(e) => a.fail(e),
        });
    }
}
