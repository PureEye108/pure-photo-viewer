//! More windows: first start, about, photos from a card, slide show as a web page, printing and others.
use super::{dialogs::{count, folder_pick, title, Dialog}, style::{self, ic}, App};
use crate::{batch, decode, extra, lang::{self, t}, save, sys};
use eframe::egui::{self, vec2, RichText, ScrollArea};
use std::{path::{Path, PathBuf}, sync::atomic::Ordering::SeqCst};

pub enum More {
    Welcome, About, Import(Box<Card>), Mail(Vec<PathBuf>, usize), Show(Vec<PathBuf>), Pages(Vec<PathBuf>, bool, usize, u32), Wall(PathBuf), Drop(Vec<PathBuf>, PathBuf), FolderName(PathBuf, String), FolderDelete(PathBuf), Print(Vec<PathBuf>), Reset,
    /// keywords of these files, and what is being typed
    Words(Vec<PathBuf>, String), Bird(Box<super::groups::Ask>), ForgetPeople, AllNames(Vec<(u16, Vec<PathBuf>)>),
}
#[derive(Default)]
pub struct Card { from: Option<PathBuf>, cards: Vec<PathBuf>, asked: bool, files: Vec<PathBuf>, counted: Option<(PathBuf, bool)>, counting: bool, first: crate::meta::Info }
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Paper { pub size: usize, pub each: usize, pub names: bool, pub margin: f32 }
impl Default for Paper { fn default() -> Self { Paper { size: 0, each: 1, names: false, margin: 8.0 } } }
/// Name, width and height in millimetres.
const PAPER: [(&str, f32, f32); 7] = [("A4", 210.0, 297.0), ("A3", 297.0, 420.0), ("A5", 148.0, 210.0), ("Letter", 215.9, 279.4), ("10 × 15", 102.0, 152.0), ("13 × 18", 127.0, 178.0), ("20 × 30", 203.0, 305.0)];

/// Cancel and the main button. True when the main button (or Enter) was pressed.
pub fn buttons(ui: &mut egui::Ui, ok: &str, on: bool, keep: &mut bool) -> bool {
    ui.add_space(12.0); let enter = ui.input(|i| i.key_pressed(egui::Key::Enter)); let mut r = false;
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 38.0), egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add_enabled_ui(on, |ui| if style::primary(ui, ok).clicked() || (enter && on) { r = true; }); if ui.add(egui::Button::new(t("Cancel")).min_size(vec2(90.0, 36.0))).clicked() { *keep = false; } });
    if r { *keep = false; } r
}
fn logo(ui: &mut egui::Ui, size: f32) {
    let c = ui.ctx().clone(); let id = egui::Id::new("logo"); let tx: egui::TextureHandle = c.data(|d| d.get_temp(id)).unwrap_or_else(|| { let s = decode::open_bytes(include_bytes!("../../assets/icon.png"), "png", 0, false).unwrap(); let tx = super::view::texture(&c, &s.pic, super::view::smooth()); c.data_mut(|d| d.insert_temp(id, tx.clone())); tx }); ui.image((tx.id(), vec2(size, size)));
}
/// A web address that opens in the browser.
fn link(ui: &mut egui::Ui, i: &str, text: &str, url: &str) { if ui.add(egui::Button::new(RichText::new(format!("{i}   {text}")).color(ui.visuals().hyperlink_color)).frame(false)).on_hover_text(url).clicked() { let _ = sys::open(url.as_ref()); } }
pub const SITE: &str = "https://pureeye.art"; const CODE: &str = "https://github.com/PureEye108/pure-photo-viewer";

impl App {
    pub fn start_import(&mut self) { self.dlg = Some(Dialog::More(More::Import(Default::default()))); }
    pub fn more_wide(m: &More) -> f32 { match m { More::Welcome => 520.0, More::About => 620.0, More::Import(_) => 620.0, More::Drop(..) => 560.0, More::Bird(_) => 700.0, _ => 500.0 } }
    pub fn more(&mut self, ui: &mut egui::Ui, d: &mut More, high: f32) -> bool {
        let mut keep = true;
        match d {
            More::Welcome => {
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0); logo(ui, 88.0); ui.label(style::bold("Pure Photo Viewer").size(24.0)); ui.add_space(8.0);
                    ui.label(RichText::new("Choose your language   ·   Chọn ngôn ngữ").size(16.0)); ui.add_space(10.0);
                    let mut pick = |ui: &mut egui::Ui, i: usize, big: bool| { let on = self.cfg.lang == i; let s = if big { vec2(200.0, 58.0) } else { vec2(126.0, 34.0) }; let x = style::bold(lang::NAMES[i]).size(if big { 19.0 } else { 14.0 }); let b = if on { egui::Button::new(x.color(egui::Color32::WHITE)).fill(style::accent(ui)) } else { egui::Button::new(x) }; if ui.add_sized(s, b).clicked() { self.cfg.lang = i; lang::set(i); } };
                    ui.horizontal(|ui| { ui.add_space((ui.available_width() - 408.0) / 2.0); pick(ui, 1, true); pick(ui, 0, true); });
                    ui.horizontal(|ui| { ui.add_space((ui.available_width() - 394.0) / 2.0); for i in 2..lang::NAMES.len() { pick(ui, i, false); } });
                    ui.add_space(8.0); ui.label(RichText::new(t("You can change it later in the settings.")).weak()); ui.add_space(8.0);
                    if ui.add_sized(vec2(200.0, 42.0), egui::Button::new(style::bold(t("Start")).color(egui::Color32::WHITE)).fill(style::accent(ui))).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) { keep = false; }
                    ui.add_space(4.0);
                });
                self.cfg.asked = true;
            }
            More::About => {
                ScrollArea::vertical().max_height((high - 60.0).max(200.0)).auto_shrink([false, true]).show(ui, |ui| {
                    ui.horizontal(|ui| { logo(ui, 84.0); ui.add_space(8.0); ui.vertical(|ui| { ui.label(style::bold("Pure Photo Viewer").size(24.0)); ui.label(format!("{} {}", t("Version"), env!("CARGO_PKG_VERSION"))); ui.label(t("Free and open source (MIT). It works without the internet and sends nothing.")); }); });
                    ui.add_space(8.0); ui.add(egui::Label::new(t("A photo viewer made by a photographer: it opens RAW files quickly, gives stars, compares pictures and shows whether the bird, animal or person is in focus.")).wrap());
                    ui.separator(); ui.label(style::bold(t("Who made it")).size(16.0));
                    ui.label(style::bold("Phùng Quang Hưng")); ui.label(t("Wildlife and documentary photographer in Da Nang, Vietnam")); ui.add_space(4.0);
                    link(ui, ic::GLOBE, "pureeye.art", SITE); link(ui, ic::WHATSAPP_LOGO, "+84 948 546 920 (WhatsApp)", "https://wa.me/84948546920"); link(ui, ic::MUSIC_NOTES, "pureeye.bandcamp.com", "https://pureeye.bandcamp.com/");
                    ui.separator(); ui.label(style::bold(t("The program")).size(16.0));
                    link(ui, ic::GITHUB_LOGO, t("Source code and new versions"), CODE); link(ui, ic::BUG, t("Report a problem or a wish"), "https://github.com/PureEye108/pure-photo-viewer/issues"); ui.add_space(4.0);
                    ui.add(egui::Label::new(RichText::new(format!("{} LibRaw, libjpeg-turbo, egui, resvg, jxl-oxide, heifer, moxcms, SQLite, tract, YOLOX, Be Vietnam Pro, Phosphor Icons", t("Made with:"))).small().weak()).wrap());
                    ui.horizontal_wrapped(|ui| { ui.label(RichText::new(format!("{}: {}", t("Settings and saved thumbnails"), crate::store::data_dir().display())).small().weak()); if ui.small_button(t("Open")).clicked() { let _ = sys::open(crate::store::data_dir().as_os_str()); } });
                });
                ui.add_space(8.0); if ui.button(t("Close")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) { keep = false; }
            }
            More::Import(c) => {
                title(ui, t("Photos from a card or camera"));
                if !c.asked { c.asked = true; if let Some(d) = self.dir.as_ref().and_then(|d| d.ancestors().find(|q| q.file_name().is_some_and(|n| n.eq_ignore_ascii_case("DCIM")))) { c.from = d.parent().map(|p| p.to_path_buf()); } self.work.later(sys::cards, |a, v| if let Some(Dialog::More(More::Import(c))) = &mut a.dlg { if c.from.is_none() { c.from = v.first().cloned(); } c.cards = v; }); }
                ui.horizontal(|ui| { ui.label(t("From")); if let Some(f) = &c.from { ui.label(style::bold(f.display().to_string())); } for d in &c.cards { if c.from.as_ref() != Some(d) && ui.button(d.display().to_string()).clicked() { c.from = Some(d.clone()); } } if ui.button(format!("{}  {}", ic::FOLDER_OPEN, t("Choose folder"))).clicked() { if let Some(d) = rfd::FileDialog::new().pick_folder() { c.from = Some(d); } } });
                if c.from.is_none() { ui.label(RichText::new(t("No memory card was found. Put it in, or choose the folder with the photos.")).weak()); if ui.button(t("Look again")).clicked() { c.asked = false; } }
                let o = &mut self.cfg.import; let want = c.from.clone().map(|f| (f, o.videos));
                if want.is_some() && c.counted != want && !c.counting { c.counting = true; let (f, v) = want.clone().unwrap(); let k = want.clone(); self.work.later(move || { let l = extra::on_card(&f, v); let i = l.iter().find(|p| decode::is_picture(p)).map(|p| extra::dated(p)).unwrap_or_default(); (l, i) }, move |a, (l, i)| if let Some(Dialog::More(More::Import(c))) = &mut a.dlg { c.first = i; c.files = l; c.counted = k; c.counting = false; }); }
                if c.counting { ui.horizontal(|ui| { ui.spinner(); ui.label(t("Reading the folder ...")); }); } else if c.from.is_some() { ui.label(format!("{} {}", c.files.len(), t("files found"))); }
                ui.separator(); ui.horizontal(|ui| { ui.label(t("To")); }); folder_pick(ui, &mut o.to); if o.to.is_none() { ui.label(RichText::new(t("Choose where the photos are kept.")).weak()); }
                ui.horizontal(|ui| { ui.label(t("New folders")); egui::ComboBox::from_id_salt("sub").width(250.0).selected_text(o.sub.clone()).show_ui(ui, |ui| for s in ["", "{date}", "{year}/{date}", "{year}/{month}", "{year}/{month}/{day}", "{camera}/{date}"] { ui.selectable_value(&mut o.sub, s.to_string(), if s.is_empty() { t("No new folders") } else { s }); }); ui.add(egui::TextEdit::singleline(&mut o.sub).desired_width(170.0)); });
                ui.horizontal(|ui| { ui.label(t("New name")); ui.add(egui::TextEdit::singleline(&mut o.name).desired_width(250.0)).on_hover_text("{name} {nnn} {date} {time} {year} {month} {day} {camera}"); ui.label(t("Number from")); ui.add(egui::DragValue::new(&mut o.start)); });
                if let (Some(f), Some(to)) = (c.files.first(), &o.to) { let f = c.files.iter().find(|p| decode::is_picture(p)).unwrap_or(f); let mut ex = to.clone(); for q in o.sub.split(['/', '\\']).filter(|q| !q.trim().is_empty()) { ex.push(batch::new_name(q, f, o.start, &c.first)); } ex.push(format!("{}.{}", batch::new_name(&o.name, f, o.start, &c.first), f.extension().unwrap_or_default().to_string_lossy())); ui.label(RichText::new(format!("{}: {}", t("For example"), ex.display())).small().weak()); }
                ui.checkbox(&mut o.videos, t("Copy films too")); ui.checkbox(&mut o.open, t("Show the new photos afterwards")); ui.label(RichText::new(t("Photos that were copied before are skipped. Nothing on the card is changed or deleted.")).weak());
                let ready = !c.counting && !c.files.is_empty() && o.to.is_some();
                if buttons(ui, t("Copy"), ready, &mut keep) { let (v, o) = (std::mem::take(&mut c.files), self.cfg.import.clone()); let (show, root) = (o.open, o.to.clone()); self.long(t("Copying"), move |p| extra::import(&v, &o, p), move |a, r| match r { Ok((n, same)) => { a.say(format!("{}: {}   {}: {same}", t("Copied"), n.len(), t("Skipped"))); if let (true, Some(d)) = (show, n.last().and_then(|p| p.parent())) { let one = n.iter().all(|p| p.parent() == Some(d)); a.cfg.sort = super::Sort::Name; a.go(if one { d.to_path_buf() } else { root.unwrap_or_else(|| d.to_path_buf()) }); } } Err(e) => a.fail(e) }); }
            }
            More::Mail(v, side) => {
                title(ui, t("Small copies for e-mail")); ui.label(count(v)); ui.horizontal(|ui| { ui.label(t("Long side")); for s in [1024, 1600, 2048, 3000] { ui.selectable_value(side, s, format!("{s} px")); } });
                ui.add(egui::Label::new(RichText::new(t("The app makes small JPEG copies, opens their folder and a new e-mail. Drag the pictures from the folder into the e-mail or a chat.")).weak()).wrap());
                if buttons(ui, t("Create"), !v.is_empty(), &mut keep) { let (v, s) = (std::mem::take(v), *side); let d = std::env::temp_dir().join(format!("pure-photo-viewer-mail-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))); let q = d.clone(); self.long(t("Small copies for e-mail"), move |p| extra::small_copies(&v, s, &d, p), move |a, r| match r { Ok(n) => { a.say(format!("{}: {}", t("Saved"), style::bytes(n))); let _ = sys::open("mailto:".as_ref()); if let Err(e) = sys::open(q.as_os_str()) { a.fail(e); } } Err(e) => a.fail(e) }); }
            }
            More::Show(v) => {
                title(ui, t("Slide show as a file")); ui.label(count(v)); let o = &mut self.cfg.show;
                egui::Grid::new("shw").num_columns(2).spacing([16.0, 9.0]).show(ui, |ui| { ui.label(t("Title")); ui.add(egui::TextEdit::singleline(&mut o.title)); ui.end_row(); ui.label(t("Seconds for each picture")); ui.add(egui::Slider::new(&mut o.secs, 1.0..=60.0).logarithmic(true)); ui.end_row(); ui.label(t("Size")); ui.horizontal(|ui| for (s, n) in [(1280, "HD"), (1920, "Full HD"), (2560, "2K"), (3840, "4K")] { ui.selectable_value(&mut o.side, s, n); }); ui.end_row(); });
                ui.checkbox(&mut o.names, t("Show names")); ui.checkbox(&mut o.again, t("Start again after the last picture")); ui.checkbox(&mut o.walk, t("Slow walk through the picture"));
                let m = self.cfg.music.len(); ui.label(if m > 0 { format!("{}: {m}", t("Music")) } else { format!("{}: –   ({})", t("Music"), t("Slide show settings")) });
                ui.add(egui::Label::new(RichText::new(t("The result is one file that plays in every web browser, on a computer or phone, also without the internet.")).weak()).wrap());
                if buttons(ui, t("Create"), !v.is_empty(), &mut keep) { let (v, o, m) = (std::mem::take(v), self.cfg.show.clone(), self.cfg.music.clone()); let n = if o.title.trim().is_empty() { t("Slide show").to_string() } else { batch::new_name(&o.title, Path::new("a"), 1, &Default::default()) }; let to = save::free_name(&v[0].with_file_name(format!("{n}.html"))); self.long(t("Slide show as a file"), move |p| extra::web_show(&v, &m, &o, &to, p).map(|_| to), |a, r| match r { Ok(p) => { a.say(format!("{}: {}", t("Saved"), p.display())); let _ = sys::open(p.as_os_str()); } Err(e) => a.fail(e) }); }
            }
            More::Pages(v, gif, side, ms) => {
                title(ui, t("One file from many pictures")); ui.label(count(v)); ui.horizontal(|ui| { ui.selectable_value(gif, true, t("Moving GIF")); ui.selectable_value(gif, false, t("TIFF with pages")); });
                if *gif { *side = (*side).min(1920); } ui.horizontal(|ui| { ui.label(t("Long side")); ui.add(egui::DragValue::new(side).range(64..=if *gif { 1920 } else { 12000 }).suffix(" px")); if *gif { ui.label(t("Time for each picture")); let mut s = *ms as f32 / 1000.0; ui.add(egui::DragValue::new(&mut s).range(0.02..=10.0).speed(0.02).max_decimals(2).suffix(" s")); *ms = (s * 1000.0).round() as u32; } });
                if v.len() < 2 { ui.label(RichText::new(t("Select more than one picture first.")).weak()); }
                if buttons(ui, t("Create"), v.len() > 1, &mut keep) { let (v, g, s, m) = (std::mem::take(v), *gif, *side, *ms); let to = save::free_name(&v[0].with_file_name(format!("{}.{}", t("Pictures"), if g { "gif" } else { "tif" }))); self.long(t("One file from many pictures"), move |p| -> Result<PathBuf, String> { let d = if g { extra::make_gif(&v, s, m, p) } else { extra::make_tiff(&v, s, p) }?; std::fs::write(&to, d).map_err(|e| e.to_string())?; Ok(to) }, |a, r| a.made(r)); }
            }
            More::Wall(p) => {
                title(ui, t("Desktop background")); ui.label(count(std::slice::from_ref(p))); ui.horizontal(|ui| for (i, n) in [t("Fill"), t("Whole picture"), t("Stretch"), t("Middle"), t("Tiles")].into_iter().enumerate() { ui.selectable_value(&mut self.cfg.wall_how, i as u8, n); });
                if ui.button(t("Remove the present background picture")).clicked() { keep = false; if let Err(e) = sys::wallpaper(None, 0) { self.fail(e); } }
                if buttons(ui, t("Use as desktop background"), true, &mut keep) { self.set_wallpaper(p.clone()); }
            }
            More::Drop(v, d) => {
                title(ui, &count(v)); ui.horizontal(|ui| { ui.label(ic::ARROW_RIGHT); ui.add(egui::Label::new(style::bold(d.display().to_string())).truncate()); }); ui.add_space(12.0); let mut go = None;
                ui.horizontal(|ui| { if style::primary(ui, t("Move")).clicked() { go = Some(true); } if ui.add(egui::Button::new(t("Copy")).min_size(vec2(110.0, 36.0))).clicked() { go = Some(false); } if ui.add(egui::Button::new(t("Cancel")).min_size(vec2(90.0, 36.0))).clicked() { keep = false; } });
                if let Some(mv) = go { self.send_to(std::mem::take(v), d.clone(), mv); keep = false; }
            }
            More::FolderName(p, n) => {
                title(ui, t("Rename the folder")); let e = ui.add(egui::TextEdit::singleline(n).desired_width(f32::INFINITY)); if !e.has_focus() && !ui.input(|i| i.key_pressed(egui::Key::Enter)) { e.request_focus(); }
                let ok = !n.trim().is_empty() && !n.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']);
                if buttons(ui, t("Rename"), ok, &mut keep) { let to = p.with_file_name(n.trim()); if to != *p { if to.exists() && to.to_string_lossy().to_lowercase() != p.to_string_lossy().to_lowercase() { self.fail(t("Marked names are used twice or exist already.")); } else { match std::fs::rename(&*p, &to) { Ok(()) => { let q = p.clone(); let r = |x: &PathBuf| x.strip_prefix(&q).map(|s| if s.as_os_str().is_empty() { to.clone() } else { to.join(s) }).unwrap_or_else(|_| x.clone()); for l in [&mut self.cfg.favs, &mut self.cfg.targets, &mut self.cfg.history] { for x in l.iter_mut() { *x = r(x); } } self.cfg.start = self.cfg.start.as_ref().map(r); if let Some(u) = p.parent() { self.tree.remove(u); self.need_tree(&u.to_path_buf()); } if let Some(d) = self.dir.clone() { let n = r(&d); if n != d { self.go(n); } } } Err(e) => self.fail(e.to_string()) } } } }
            }
            More::FolderDelete(p) => {
                title(ui, t("Delete the folder?")); ui.add(egui::Label::new(style::bold(p.display().to_string())).wrap()); ui.label(RichText::new(t("The folder goes to the recycle bin with everything in it.")).weak());
                if buttons(ui, t("Delete"), true, &mut keep) { let (p, q) = (p.clone(), p.clone()); self.work.later(move || trash::delete(&p).map_err(|e| e.to_string()), move |a, r| match r { Ok(()) => { a.say(format!("{}: {}", t("Moved to the recycle bin"), q.file_name().unwrap_or_default().to_string_lossy())); a.cfg.favs.retain(|x| !x.starts_with(&q)); a.cfg.history.retain(|x| !x.starts_with(&q)); a.covers.remove(&q); if let Some(u) = q.parent().map(|u| u.to_path_buf()) { a.tree.remove(&u); a.need_tree(&u); if a.dir.as_ref().is_some_and(|d| d.starts_with(&q)) { a.go(u); } } } Err(e) => a.fail(format!("{} {e}", t("Could not delete."))) }); }
            }
            More::Print(v) => {
                if v.is_empty() { return false; } title(ui, t("Print")); ui.label(count(v)); let o = &mut self.cfg.paper;
                egui::Grid::new("prn").num_columns(2).spacing([16.0, 9.0]).show(ui, |ui| { ui.label(t("Paper")); egui::ComboBox::from_id_salt("pap").width(200.0).selected_text(PAPER[o.size.min(PAPER.len() - 1)].0).show_ui(ui, |ui| for (i, p) in PAPER.iter().enumerate() { ui.selectable_value(&mut o.size, i, format!("{}   ({:.0} × {:.0} mm)", p.0, p.1, p.2)); }); ui.end_row(); ui.label(t("Pictures on a page")); ui.horizontal(|ui| for n in [1, 2, 4, 6, 9, 12] { ui.selectable_value(&mut o.each, n, n.to_string()); }); ui.end_row(); ui.label(t("Margin")); ui.add(egui::Slider::new(&mut o.margin, 0.0..=30.0).suffix(" mm").fixed_decimals(0)); ui.end_row(); });
                if o.each > 1 { ui.checkbox(&mut o.names, t("File names")); } let n = v.len().div_ceil(o.each.max(1)); ui.label(format!("{}: {n}", t("Pages")));
                ui.add(egui::Label::new(RichText::new(t("The app makes a PDF and opens it. Print it from there.")).weak()).wrap());
                if buttons(ui, t("Print"), true, &mut keep) { let (v, o) = (std::mem::take(v), self.cfg.paper.clone()); self.long(t("Print"), move |p| -> Result<PathBuf, String> { let d = pages(&v, &o, p)?; let f = std::env::temp_dir().join("pure-photo-viewer-print.pdf"); std::fs::write(&f, d).map_err(|e| e.to_string())?; Ok(f) }, |a, r| if let Err(e) = r.and_then(|f| sys::open(f.as_os_str())) { a.fail(e) }); }
            }
            More::Words(v, new) => {
                title(ui, t("Keywords")); let one = v.len() == 1;
                ui.horizontal(|ui| { if one { if let Some(x) = self.thumb(&v[0]) { let s = x.size_vec2(); let k = (150.0 / s.x).min(104.0 / s.y); ui.image((x.id(), s * k)); } } ui.vertical(|ui| { ui.add(egui::Label::new(style::bold(count(v))).truncate()); if one { ui.label(RichText::new(format!("{} / {}", self.shown.iter().position(|i| self.files[*i].path == v[0]).map(|i| i + 1).unwrap_or(0), self.shown.len())).weak()); } }); });
                ui.add_space(4.0); let id = egui::Id::new("word-field"); let (enter, tab) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.modifiers.command));
                let e = ui.add(egui::TextEdit::singleline(new).id(id).hint_text(t("Write a word, then Enter. Several: with commas.")).desired_width(f32::INFINITY).margin(egui::Margin::symmetric(10, 8)));
                let (mut add, mut drop, mut step): (Vec<String>, Vec<String>, isize) = (vec![], vec![], 0);
                if enter && !tab { if new.trim().is_empty() { if one { step = 1; } else { keep = false; } } else { add = new.split(',').map(|w| w.trim().trim_start_matches('#').trim().to_string()).filter(|w| !w.is_empty()).collect(); new.clear(); } }
                if !e.has_focus() || enter { e.request_focus(); }
                // what the files have now
                let mut have: Vec<(String, usize)> = vec![]; for p in v.iter() { if let Some(i) = self.file(p).and_then(|f| f.info.as_ref()) { for w in &i.words { match have.iter_mut().find(|x| x.0 == *w) { Some(x) => x.1 += 1, None => have.push((w.clone(), 1)) } } } }
                ui.add_space(4.0); ui.horizontal_wrapped(|ui| { if have.is_empty() { ui.label(RichText::new(t("No keywords yet")).weak()); } for (w, n) in &have { let s = if one { format!("#{w}  {}", ic::X) } else { format!("#{w} ({n})  {}", ic::X) }; if ui.add(egui::Button::new(style::bold(s).color(egui::Color32::WHITE)).fill(style::accent(ui))).on_hover_text(t("Click to take it away")).clicked() { drop.push(w.clone()); } } });
                // words that were used before, one click adds them
                let q = new.trim().to_lowercase(); let mut more: Vec<String> = self.cfg.words.clone(); for (w, _) in self.words_here() { if !more.contains(&w) { more.push(w); } } more.retain(|w| !have.iter().any(|h| h.0 == *w && h.1 == v.len()) && (q.is_empty() || w.to_lowercase().contains(&q)));
                if !more.is_empty() { ui.separator(); ui.label(RichText::new(t("Used before")).small().weak()); ScrollArea::vertical().max_height(150.0).auto_shrink([false, true]).show(ui, |ui| ui.horizontal_wrapped(|ui| for w in more.iter().take(60) { if ui.button(format!("#{w}")).clicked() { add.push(w.clone()); new.clear(); } })); }
                if !add.is_empty() || !drop.is_empty() { self.change_words(v, &add, &drop); }
                ui.add_space(8.0); ui.horizontal(|ui| { if one { if style::icon(ui, ic::ARROW_LEFT, t("Previous picture"), false).clicked() { step = -1; } if style::icon(ui, ic::ARROW_RIGHT, t("Next picture"), false).clicked() { step = 1; } ui.label(RichText::new(t("Enter without a word: next picture")).small().weak()); } if style::primary(ui, t("Done")).clicked() { keep = false; } });
                if step != 0 { let a = self.cfg.around; self.cfg.around = false; self.step(step); self.cfg.around = a; if let Some(p) = self.current() { *v = vec![p]; } }
            }
            More::Bird(d) => self.bird_window(ui, d, &mut keep),
            More::AllNames(l) => { title(ui, t("Write all names as keywords")); let n: usize = l.iter().map(|x| x.1.len()).sum(); ui.label(style::bold(format!("{n} {}", t("pictures")))); ui.add(egui::Label::new(t("The names go into the files (JPEG) or into a small .xmp file beside them (RAW). Some names can be wrong. Pictures under Not sure get no name.")).wrap()); if buttons(ui, t("Write"), true, &mut keep) { self.write_names(std::mem::take(l)); } }
            More::ForgetPeople => { title(ui, t("Forget all faces and names?")); ui.add(egui::Label::new(RichText::new(t("No photo is changed. Keywords that were written stay.")).weak()).wrap()); if buttons(ui, t("Forget"), true, &mut keep) { self.work.store.forget_people(); self.groups = Default::default(); self.say(t("Done")); } }
            More::Reset => {
                title(ui, t("All settings as at the first start?")); ui.add(egui::Label::new(RichText::new(t("Favorites, programs and your own presets stay. No photo is changed.")).weak()).wrap());
                if buttons(ui, t("Reset"), true, &mut keep) { let o = self.cfg.clone(); self.cfg = super::Cfg { lang: o.lang, asked: true, favs: o.favs, programs: o.programs, presets: o.presets, targets: o.targets, last: o.last, history: o.history, start: o.start, music: o.music, words: o.words, import: o.import, country: o.country, bird_words: o.bird_words, ..Default::default() }; style::apply(ui.ctx(), self.cfg.theme, self.cfg.scale); self.refilter(); self.scroll_to = true; }
            }
        }
        keep
    }
    /// Saves the pages of the marked file as single pictures.
    pub fn split_pages(&mut self) { let Some(p) = self.targets().first().cloned() else { return }; self.long(t("Take a file with pages apart"), move |pr| extra::split(&p, pr), |a, r| match r { Ok((d, n)) => { a.say(format!("{}: {n}", t("Saved"))); a.go(d); } Err(e) => a.fail(e) }); }
}
/// The pages for printing, as a PDF in the size of the paper.
fn pages(v: &[PathBuf], o: &Paper, pr: &batch::Progress) -> Result<Vec<u8>, String> {
    let (_, w, h) = PAPER[o.size.min(PAPER.len() - 1)]; let pt = |mm: f32| mm / 25.4 * 72.0;
    if o.each <= 1 { return batch::book_on(v, (pt(w), pt(h), pt(o.margin)), 4200, 93, pr); }
    let (c, r) = match o.each { 2 => (1, 2), 4 => (2, 2), 6 => (2, 3), 9 => (3, 3), _ => (3, 4) }; let px = |mm: f32| (mm / 25.4 * 300.0) as usize; let s = batch::Sheet { cols: c, rows: r, w: px(w), h: px(h), gap: px(o.margin.max(2.0)), names: o.names, ..Default::default() };
    let l = batch::sheets(v, &s, pr); if pr.stop.load(SeqCst) { return Err(t("Stopped").into()); } let j = l.iter().map(|q| Ok((save::jpeg(q, 92)?, q.w, q.h))).collect::<Result<Vec<_>, String>>()?; save::pdf(&j, Some((pt(w), pt(h), 0.0)))
}
