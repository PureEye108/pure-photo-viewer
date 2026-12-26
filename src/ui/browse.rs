//! The browser: folders and preview on the left, thumbnails in the middle, tools on top.
use super::{dialogs::Dialog, layout::{layouts, Drop}, more::More, style::{self, ic}, App, Filter, Mode, Sort};
use crate::{lang::t, meta, sys};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind};
use std::path::{Path, PathBuf};

/// Tool with an icon and its name below it.
fn tool(ui: &mut egui::Ui, i: &str, name: &str, key: &str, on: bool) -> bool {
    let g = ui.painter().layout_no_wrap(name.into(), FontId::proportional(12.0), ui.visuals().text_color());
    let (r, a) = ui.allocate_exact_size(vec2(g.size().x.max(38.0) + 14.0, 50.0), Sense::click());
    let v = ui.visuals(); let col = if ui.is_enabled() { v.text_color() } else { v.text_color().gamma_multiply(0.35) };
    if on { ui.painter().rect_filled(r, 8.0, v.selection.bg_fill); } else if a.hovered() { ui.painter().rect_filled(r, 8.0, v.widgets.hovered.bg_fill); }
    let col = if on { Color32::WHITE } else { col };
    ui.painter().text(r.center_top() + vec2(0.0, 18.0), Align2::CENTER_CENTER, i, FontId::proportional(23.0), col);
    ui.painter().text(r.center_bottom() - vec2(0.0, 10.0), Align2::CENTER_CENTER, name, FontId::proportional(12.0), col);
    a.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    let c = a.clicked(); if !key.is_empty() { a.on_hover_text(format!("{name}  ({key})")); } c
}
pub fn item(ui: &mut egui::Ui, i: &str, name: &str, key: &str) -> bool { let c = ui.add(egui::Button::new(format!("{i}   {name}")).shortcut_text(key).fill(Color32::TRANSPARENT).stroke(Stroke::NONE)).clicked(); if c { ui.close(); } c }

impl App {
    pub fn browse(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("menu").frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(8, 4))).show_separator_line(false).show(ctx, |ui| self.menus(ui));
        egui::TopBottomPanel::top("tools").frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(8, 4))).show(ctx, |ui| self.tools(ui));
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(12, 5))).show(ctx, |ui| self.status(ui));
    }
    fn menus(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT; ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
            ui.menu_button(t("File"), |ui| self.file_menu(ui));
            let narrow = ui.available_width() < 1000.0; if narrow { ui.spacing_mut().item_spacing.x = 2.0; ui.spacing_mut().button_padding.x = 7.0; }
            if ui.button(if narrow { style::bold(ic::DOWNLOAD_SIMPLE) } else { style::bold(format!("{}  {}", ic::DOWNLOAD_SIMPLE, t("Import from camera"))) }).on_hover_text(format!("{} (Ctrl+Shift+I)", t("Import from camera"))).clicked() { self.start_import(); }
            ui.menu_button(t("View"), |ui| {
                ui.menu_button(format!("{}   {}", ic::LAYOUT, t("Layout")), |ui| self.layout_menu(ui));
                ui.menu_button(format!("{}   {}", ic::FUNNEL, t("Show only")), |ui| self.filter_menu(ui));
                ui.menu_button(format!("{}   {}", ic::MAGNIFYING_GLASS, t("Zoom")), |ui| self.zoom_menu(ui));
                ui.menu_button(format!("{}   {}", ic::TEXT_AA, t("Size of text and icons")), |ui| self.size_menu(ui));
                ui.menu_button(format!("{}   {}", ic::CROSSHAIR, t("Focus marks")), |ui| self.focus_menu(ui));
                ui.separator();
                if item(ui, ic::ARROWS_OUT, t("Full screen"), "Enter") { self.set_mode(Mode::Full); }
                if item(ui, ic::COLUMNS, t("Compare"), "C") { self.start_compare(); }
                if item(ui, ic::PLAY, t("Slide show"), "S") { self.start_slides(); }
                if item(ui, ic::MUSIC_NOTES, t("Slide show settings"), "") { self.dlg = Some(Dialog::Slides); }
                if item(ui, ic::CHART_BAR, t("Histogram"), "Ctrl+H") { self.cfg.hist = !self.cfg.hist; }
                if item(ui, ic::SHUFFLE, t("Mixed order"), "F7") { self.shuffle(); }
                ui.separator();
                if ui.checkbox(&mut self.cfg.deep, t("Show pictures from subfolders too")).changed() { self.refresh(); }
                if ui.checkbox(&mut self.cfg.develop, t("Develop RAW from the sensor data (D)")).changed() { ui.close(); }
                ui.checkbox(&mut self.cfg.grow, t("Enlarge small pictures to the screen"));
                ui.separator();
                if item(ui, ic::ARROW_CLOCKWISE, t("Refresh"), "F5") { self.thumbs.clear(); self.refresh(); }
            });
            ui.menu_button(t("Rating"), |ui| self.rating_menu(ui));
            ui.menu_button(t("Select"), |ui| {
                ui.set_min_width(240.0);
                if item(ui, ic::SELECTION_ALL, t("Select all"), "Ctrl+A") { self.sel = self.shown.iter().map(|i| self.files[*i].path.clone()).collect(); }
                if item(ui, ic::SELECTION, t("Select nothing"), "Ctrl+D") { self.sel.clear(); } if item(ui, ic::SELECTION_INVERSE, t("Turn the selection around"), "Ctrl+I") { self.invert(); }
                if item(ui, ic::TAG, t("Select tagged pictures"), "Ctrl+\\") { self.sel = self.shown.iter().map(|i| &self.files[*i].path).filter(|p| self.tags.contains(*p)).cloned().collect(); }
                if item(ui, ic::X, t("Untag all"), "Ctrl+Shift+\\") { let v: Vec<PathBuf> = self.files.iter().filter(|f| self.tags.contains(&f.path)).map(|f| f.path.clone()).collect(); for p in v { self.work.store.set_tag(&p, false); self.tags.remove(&p); } self.refilter(); }
            });
            ui.menu_button(t("Favorites"), |ui| {
                if let Some(d) = self.dir.clone() { let has = self.cfg.favs.contains(&d); if item(ui, ic::BOOKMARK_SIMPLE, if has { t("Remove this folder from the favorites") } else { t("Add this folder to the favorites") }, "") { if has { self.cfg.favs.retain(|x| *x != d); } else { self.cfg.favs.push(d); } } ui.separator(); }
                for f in self.cfg.favs.clone() { if item(ui, ic::FOLDER, &f.display().to_string(), "") { self.go(f); } }
            });
            ui.menu_button(t("Create"), |ui| self.create_menu(ui));
            ui.menu_button(t("Tools"), |ui| self.tools_menu(ui));
            ui.menu_button(t("Help"), |ui| {
                if item(ui, ic::KEYBOARD, t("Keys and help"), "F1") { self.dlg = Some(Dialog::Help); }
                if item(ui, ic::BOOK_OPEN, t("Manual on the web"), "") { let _ = sys::open(if self.cfg.lang == 1 { "https://github.com/PureEye108/pure-photo-viewer/blob/main/docs/manual.vi.md" } else { "https://github.com/PureEye108/pure-photo-viewer/blob/main/docs/manual.md" }.as_ref()); }
                ui.menu_button(format!("{}   {}", ic::TRANSLATE, t("Language")), |ui| for (i, n) in crate::lang::NAMES.iter().enumerate() { if ui.radio(self.cfg.lang == i, *n).clicked() { self.cfg.lang = i; crate::lang::set(i); ui.close(); } });
                ui.separator(); if item(ui, ic::GLOBE, "pureeye.art", "") { let _ = sys::open(super::more::SITE.as_ref()); }
                if item(ui, ic::INFO, t("About and contact"), "") { self.dlg = Some(Dialog::More(More::About)); }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if style::icon(ui, ic::GEAR, t("Settings"), false).clicked() { self.dlg = Some(Dialog::Settings); } ui.menu_button(RichText::new(ic::TEXT_AA).size(20.0), |ui| self.size_menu(ui)).response.on_hover_text(t("Size of text and icons")); if ui.available_width() > 60.0 && style::icon(ui, ic::INFO, t("About and contact"), false).clicked() { self.dlg = Some(Dialog::More(More::About)); }
                if ui.available_width() < 230.0 { return; } ui.separator(); ui.spacing_mut().item_spacing.x = 2.0; for (n, (i, s)) in layouts().into_iter().enumerate().rev() { let k = if n == 5 { format!("{s}  (Ctrl+Enter)") } else { format!("{s}  (F6)") }; if style::icon_sized(ui, i, &k, self.cfg.layout == n as u8, 32.0).clicked() { self.set_layout(n as u8); } } });
        });
    }
    /// Everything on the screen becomes larger or smaller: letters, icons and buttons.
    pub fn size_menu(&mut self, ui: &mut egui::Ui) { let mut new = None; for (n, x) in style::sizes() { let on = (self.cfg.scale - x).abs() < 0.03; if ui.add(egui::Button::new(RichText::new(format!("A   {n}")).size(14.0 * x / self.cfg.scale.max(0.7))).selected(on).min_size(vec2(200.0, 0.0))).clicked() { new = Some(x); ui.close(); } } ui.label(RichText::new("Ctrl +    Ctrl −").weak()); if let Some(x) = new { self.set_size(ui.ctx(), x); } }
    pub fn set_size(&mut self, c: &egui::Context, x: f32) { self.cfg.scale = x; style::apply(c, self.cfg.theme, x); self.say(format!("{}: {:.0} %", t("Size of text and icons"), x * 100.0)); }
    pub fn file_menu(&mut self, ui: &mut egui::Ui) { self.file_items(ui, false); }
    /// `short`: for the right mouse button, so that the list fits on small screens.
    pub fn file_items(&mut self, ui: &mut egui::Ui, short: bool) {
        let one = !self.targets().is_empty();
        if !short {
        if item(ui, ic::FOLDER_OPEN, t("Open a folder"), "Ctrl+O") { self.pick_folder(); }
        if self.mode == Mode::Browse { if let Some(d) = self.dir.clone() { if item(ui, ic::FOLDER_PLUS, t("New folder"), "Ctrl+Shift+N") { self.dlg = Some(Dialog::Name(d, t("New folder").into(), false)); } } }
        ui.separator();
        }
        ui.add_enabled_ui(one, |ui| {
            if item(ui, ic::SLIDERS, t("Edit"), "E") { self.start_edit(); }
            if item(ui, ic::HASH, t("Keywords"), "G") { self.edit_words(); } if item(ui, ic::BIRD, t("Name of the bird or animal"), "N") { self.ask_bird(false); }
            if item(ui, ic::FLOPPY_DISK, t("Save as another format"), "") { self.dlg = Some(Dialog::convert(self.targets())); }
            ui.menu_button(format!("{}   {}", ic::ARROW_SQUARE_OUT, t("Open with")), |ui| { for (i, p) in self.programs().into_iter().enumerate() { if item(ui, ic::ARROW_SQUARE_OUT, &sys::program_name(&p), if i == 0 { "Ctrl+E" } else { "" }) { self.open_in(&p); } } if item(ui, ic::PLUS, t("Add a program"), "") { self.add_program(); } });
            if item(ui, ic::FOLDER_SIMPLE, t("Show in the file manager"), "W") { self.reveal(); }
            ui.separator();
            if item(ui, ic::CLIPBOARD_TEXT, t("Copy"), "Ctrl+C") { let c = ui.ctx().clone(); self.copy_files(&c, false); }
            if self.mode == Mode::Browse && item(ui, ic::SCISSORS, t("Cut files"), "Ctrl+X") { let c = ui.ctx().clone(); self.copy_files(&c, true); }
            if item(ui, ic::COPY, t("Copy to a folder"), "Ctrl+K") { self.dlg = Some(Dialog::Send(self.targets(), false)); }
            if item(ui, ic::COPY_SIMPLE, t("Group copy: with RAW, JPEG, edits, stars"), "Ctrl+Shift+K") { self.copy_deep(); }
            if item(ui, ic::FOLDER_SIMPLE_PLUS, t("Move to a folder"), "Ctrl+M") { self.dlg = Some(Dialog::Send(self.targets(), true)); }
            if item(ui, ic::PENCIL_SIMPLE, t("Rename"), "F2") { self.start_rename(); }
            if item(ui, ic::TRASH, t("Delete"), "Del") { self.dlg = Some(Dialog::Delete(self.targets())); }
            ui.separator();
            if short { ui.menu_button(format!("{}   {}", ic::PRINTER, t("Print, e-mail, background")), |ui| self.out_items(ui)); } else { self.out_items(ui); }
            if item(ui, ic::INFO, t("All information"), "") { if let Some(p) = self.targets().first().cloned() { self.dlg = Some(Dialog::info(p)); } }
            if item(ui, ic::FILE_TEXT, t("File properties"), "Alt+I") { self.file_properties(); }
        });
        if self.mode == Mode::Browse && self.can_paste() { if let Some(d) = self.dir.clone() { if item(ui, ic::CLIPBOARD, t("Paste"), "Ctrl+V") { self.paste_into(d); } } }
    }
    fn out_items(&mut self, ui: &mut egui::Ui) {
            if item(ui, ic::PRINTER, t("Print"), "Ctrl+P") { self.dlg = Some(Dialog::More(More::Print(self.targets()))); }
            if item(ui, ic::ENVELOPE, t("Small copies for e-mail"), "") { self.dlg = Some(Dialog::More(More::Mail(self.targets(), 1600))); }
            if item(ui, ic::DESKTOP, t("Use as desktop background"), "") { if let Some(p) = self.targets().first().cloned() { self.dlg = Some(Dialog::More(More::Wall(p))); } }
    }
    pub fn rating_menu(&mut self, ui: &mut egui::Ui) {
        for n in (0..=5i8).rev() { let s = if n == 0 { t("No stars").to_string() } else { "★".repeat(n as usize) }; if ui.add(egui::Button::new(RichText::new(s).color(if n > 0 { style::STAR } else { ui.visuals().text_color() })).shortcut_text(n.to_string()).fill(Color32::TRANSPARENT)).clicked() { self.rate(Some(n), None); ui.close(); } }
        if item(ui, ic::PROHIBIT, t("Rejected"), "X") { self.rate(Some(-1), None); }
        ui.separator();
        for l in 0..=5u8 { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover()); if l > 0 { style::label_dot(ui.painter(), r, l); } let k = if (1..=4).contains(&l) { (l + 5).to_string() } else { String::new() }; if ui.add(egui::Button::new(style::label_name(l)).shortcut_text(k).fill(Color32::TRANSPARENT).min_size(vec2(130.0, 0.0))).clicked() { self.rate(None, Some(l)); ui.close(); } }); }
        ui.separator();
        if item(ui, ic::TAG, t("Tag or untag"), "T") { self.toggle_tag(); }
        if item(ui, ic::HASH, t("Keywords"), "G") { self.edit_words(); }
    }
    pub fn filter_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(250.0); let f = self.filter.clone(); let tick = |on: bool, i: &'static str| if on { ic::CHECK } else { i };
        for n in (1..=5i8).rev() { if item(ui, tick(f.stars == n && f.exact, ic::STAR), &"★".repeat(n as usize), &format!("Ctrl+{n}")) { self.show_only(|f| { f.stars = n; f.exact = true; }); } }
        if item(ui, tick(f.stars == 9, ic::STAR), t("No stars"), "Ctrl+0") { self.show_only(|f| f.stars = 9); } if item(ui, tick(f.stars == -1, ic::PROHIBIT), t("Rejected"), "Ctrl+Shift+X") { self.show_only(|f| f.stars = -1); }
        ui.label(RichText::new(format!("Ctrl+Shift+1 … 5: {}", t("this many stars or more"))).small().weak()); ui.separator();
        for l in 1..=4u8 { if item(ui, tick(f.labels == 1 << l, ic::SQUARE), style::label_name(l), &format!("Ctrl+{}", l + 5)) { self.show_only(|f| f.labels = 1 << l); } }
        if item(ui, tick(f.tagged, ic::TAG), t("Only tagged pictures"), "Ctrl+T") { self.show_only(|f| f.tagged = !f.tagged); } if item(ui, tick(f.sharp == 1, ic::CROSSHAIR), t("In focus"), "Ctrl+J") { self.show_only(|f| f.sharp = if f.sharp == 1 { 0 } else { 1 }); }
        ui.separator(); if item(ui, ic::X, t("Show all"), "Esc") { self.show_only(|f| *f = Filter::default()); }
    }
    pub fn zoom_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(220.0); let big = self.mode != Mode::Browse || self.has_big(); let mut z = None;
        if item(ui, ic::FRAME_CORNERS, t("Whole picture"), "B") { self.cam = Default::default(); self.alone.clear(); if !big { self.set_mode(Mode::Full); } }
        for (n, k) in [(0.25, ""), (0.5, ""), (1.0, "A"), (2.0, ""), (4.0, "")] { if item(ui, ic::MAGNIFYING_GLASS, &format!("{:.0} %", n * 100.0), k) { z = Some(n); } }
        if let Some(n) = z { if !big { self.set_mode(Mode::Full); } self.cam.zoom = Some(n); }
        ui.separator(); if ui.checkbox(&mut self.full.keep_zoom, t("Keep the zoom for the next pictures")).clicked() { ui.close(); }
        ui.label(style::bold(t("Hold the mouse button")).small()); for (n, s) in [(0, t("Whole screen moves to this place")), (1, t("Round magnifier")), (2, t("Square magnifier"))] { ui.radio_value(&mut self.cfg.lens, n, s); }
    }
    pub fn create_menu(&mut self, ui: &mut egui::Ui) {
        if item(ui, ic::GRID_FOUR, t("Contact sheet"), "") { self.dlg = Some(Dialog::Sheet(self.targets())); }
        if item(ui, ic::ROWS, t("Picture strip"), "") { self.dlg = Some(Dialog::Strip(self.targets(), false, 1200, 20)); }
        if item(ui, ic::FILE_PDF, t("PDF from pictures"), "") { self.dlg = Some(Dialog::Pdf(self.targets(), true, 2400)); }
        if item(ui, ic::GIF, t("Moving GIF or TIFF with pages"), "") { self.dlg = Some(Dialog::More(More::Pages(self.targets(), true, 800, 500))); }
        if item(ui, ic::FILE_HTML, t("Slide show as a file"), "") { let mut v = self.targets(); if v.len() < 2 { v = self.shown.iter().map(|i| self.files[*i].path.clone()).collect(); } self.dlg = Some(Dialog::More(More::Show(v))); }
        ui.separator(); if item(ui, ic::FILES, t("Take a file with pages apart"), "") { self.split_pages(); }
    }
    pub fn tools_menu(&mut self, ui: &mut egui::Ui) {
        if item(ui, ic::STACK, t("Convert many pictures"), "") { self.dlg = Some(Dialog::convert(self.targets())); }
        if item(ui, ic::TEXTBOX, t("Rename many files"), "") { self.dlg = Some(Dialog::rename(self.targets())); }
        if item(ui, ic::USERS_THREE, t("Groups: people, birds, animals, similar shots"), "U") { self.toggle_groups(); }
        if item(ui, ic::IMAGES, t("Find similar pictures"), "") { self.find_similar(); }
        if item(ui, ic::SCAN, t("Scan a picture"), "") { if let Err(e) = sys::scan() { self.fail(e); } }
        ui.separator();
        if item(ui, ic::ARROW_COUNTER_CLOCKWISE, t("Turn left without loss"), "L") { self.turn(8); }
        if item(ui, ic::ARROW_CLOCKWISE, t("Turn right without loss"), "R") { self.turn(6); }
        if item(ui, ic::FLIP_HORIZONTAL, t("Mirror without loss"), "") { self.turn(2); }
        if item(ui, ic::FLIP_VERTICAL, t("Turn upside down without loss"), "") { self.turn(3); }
        ui.separator();
        if item(ui, ic::CHAT_TEXT, t("Comment in the JPEG file"), "") { if let Some(p) = self.targets().first().cloned() { self.dlg = Some(Dialog::comment(p)); } }
        if item(ui, ic::CLOCK, t("Change the file date"), "") { self.dlg = Some(Dialog::Dates(self.targets(), 0, 0, 0, false)); }
        if item(ui, ic::ERASER, t("Remove all information"), "") { self.dlg = Some(Dialog::Strip_(self.targets())); }
    }
    fn tools(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0; let some = !self.shown.is_empty();
            let (n, h) = match self.programs().first() { Some(p) => (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), format!("{} (Ctrl+E)", sys::program_name(p))), None => (t("Open with").to_string(), "Ctrl+E".to_string()) };
            // number, icon, name, key, how important it is when the window is narrow (1 stays longest). Number 0 is a line
            let line = (0u8, "", "", "", 0u8);
            let l: Vec<(u8, &str, &str, &str, u8)> = vec![(1, ic::FOLDER_OPEN, t("Open"), "Ctrl+O", 1), (2, ic::DOWNLOAD_SIMPLE, t("Import"), t("Photos from a card or camera"), 1), (3, ic::USERS_THREE, t("Groups"), "U", 2), (4, ic::ARROWS_OUT, t("Full screen"), "Enter", 1), (5, ic::COLUMNS, t("Compare"), "C", 2), (6, ic::PLAY, t("Slide show"), "S", 3), line,
                (7, ic::BIRD, t("Animal name"), "N", 3), (8, ic::SLIDERS, t("Edit"), "E", 2), (9, ic::ARROW_SQUARE_OUT, &n, &h, 2), (10, ic::ARROW_COUNTER_CLOCKWISE, t("Left"), "L", 4), (11, ic::ARROW_CLOCKWISE, t("Right"), "R", 4), line,
                (12, ic::COPY, t("Copy"), "Ctrl+K", 1), (13, ic::COPY_SIMPLE, t("Group copy"), t("With RAW, JPEG, edited versions, stars and keywords (Ctrl+Shift+K)"), 1), (14, ic::FOLDER_SIMPLE_PLUS, t("Move"), "Ctrl+M", 3), (15, ic::TRASH, t("Delete"), "Del", 1), line, (16, ic::STACK, t("Convert"), t("Convert many pictures"), 5), (17, ic::TEXTBOX, t("Rename"), "F2", 5), (18, ic::GRID_FOUR, t("Sheet"), t("Contact sheet"), 6)];
            let wide = |ui: &egui::Ui, n: &str| ui.painter().layout_no_wrap(n.into(), FontId::proportional(12.0), Color32::WHITE).size().x.max(38.0) + 16.0;
            // what does not fit goes into the menu at the end, the least important first
            let room = ui.available_width() - 190.0; let mut top = 6u8;
            let size = |ui: &egui::Ui, top: u8| l.iter().filter(|x| x.0 == 0 || x.4 <= top).map(|x| if x.0 == 0 { 10.0 } else { wide(ui, x.2) }).sum::<f32>() + if top < 6 { wide(ui, t("More")) + 24.0 } else { 0.0 };
            while top > 1 && size(ui, top) > room { top -= 1; }
            let mut go = 0; let mut last_line = true;
            for x in &l { if x.0 == 0 { if !last_line { ui.separator(); last_line = true; } continue; } if x.4 > top { continue; } last_line = false; ui.add_enabled_ui(some || x.0 < 4, |ui| if tool(ui, x.1, x.2, x.3, x.0 == 3 && self.groups.on) { go = x.0; }); }
            if top < 6 { let r = ui.menu_button(RichText::new(format!("{}  {}", ic::DOTS_THREE, t("More"))).size(15.0), |ui| for x in l.iter().filter(|x| x.0 > 0 && x.4 > top) { ui.add_enabled_ui(some || x.0 < 4, |ui| if item(ui, x.1, x.2, if x.3.chars().count() < 10 { x.3 } else { "" }) { go = x.0; }); }); r.response.on_hover_text(t("More tools")); }
            match go {
                1 => self.pick_folder(), 2 => self.start_import(), 3 => self.toggle_groups(), 4 => self.set_mode(Mode::Full), 5 => self.start_compare(), 6 => self.start_slides(), 7 => self.ask_bird(false), 8 => self.start_edit(), 9 => self.open_outside(), 10 => self.turn(8), 11 => self.turn(6),
                12 => self.dlg = Some(Dialog::Send(self.targets(), false)), 13 => self.copy_deep(), 14 => self.dlg = Some(Dialog::Send(self.targets(), true)), 15 => { let v = self.targets(); if self.cfg.ask_delete { self.dlg = Some(Dialog::Delete(v)); } else { self.delete(v); } }
                16 => self.dlg = Some(Dialog::convert(self.targets())), 17 => self.start_rename(), 18 => self.dlg = Some(Dialog::Sheet(self.targets())), _ => {}
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let e = ui.add(egui::TextEdit::singleline(&mut self.filter.text).hint_text(format!("{}  {}", ic::MAGNIFYING_GLASS, t("Search name or keyword"))).desired_width(ui.available_width().clamp(60.0, 220.0)).margin(egui::Margin::symmetric(10, 8)));
                if e.changed() { self.refilter(); }
                if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) { e.request_focus(); }
            });
        });
    }
    pub fn filters(&mut self, ui: &mut egui::Ui) {
        let before = (self.filter.clone(), self.cfg.sort, self.cfg.desc);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!self.back.is_empty(), |ui| if style::icon(ui, ic::ARROW_LEFT, t("Back"), false).clicked() { self.go_back(); }); ui.add_enabled_ui(!self.fwd.is_empty(), |ui| if style::icon(ui, ic::ARROW_RIGHT, t("Forward"), false).clicked() { self.go_forward(); });
            ui.menu_button(ic::CLOCK_COUNTER_CLOCKWISE, |ui| { ui.set_min_width(320.0); ui.label(style::bold(t("Folders you opened last")).small()); for d in self.cfg.history.clone() { if item(ui, ic::FOLDER, &d.display().to_string(), "") { self.go(d); } } }).response.on_hover_text(t("Folders you opened last"));
            if style::icon(ui, ic::ARROW_UP, t("Folder above (Backspace)"), false).clicked() { if let Some(d) = self.dir.as_ref().and_then(|d| d.parent()).map(|d| d.to_path_buf()) { self.go(d); } }
            // the path, every part can be clicked
            if let Some(d) = self.dir.clone() {
                let parts: Vec<PathBuf> = d.ancestors().map(|p| p.to_path_buf()).collect::<Vec<_>>().into_iter().rev().collect();
                let skip = parts.len().saturating_sub(if ui.ctx().screen_rect().width() < 950.0 { 1 } else { 3 });
                ui.spacing_mut().item_spacing.x = 3.0;
                if skip > 0 { ui.label("…"); }
                for (i, p) in parts.iter().enumerate().skip(skip) { let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string()); let last = i + 1 == parts.len(); if ui.add(egui::Button::new(if last { style::bold(&n) } else { RichText::new(&n) }).frame(false).truncate()).clicked() { self.go(p.clone()); } if !last { ui.label(RichText::new(ic::CARET_RIGHT).small().weak()); } }
                ui.spacing_mut().item_spacing.x = 8.0;
            }
            ui.separator();
            // stars: at least this many
            let f = &mut self.filter;
            let (r, a) = ui.allocate_exact_size(vec2(5.0 * 21.0, 28.0), Sense::click());
            let at = a.hover_pos().map(|p| ((p.x - r.left()) / 21.0) as i8 + 1);
            let n = at.unwrap_or(if (1..=5).contains(&f.stars) { f.stars } else { 0 });
            for i in 0..5 { let on = (i as i8) < n; style::star(ui.painter(), pos2(r.left() + 21.0 * (i as f32 + 0.5), r.center().y), 18.0, on, if on { style::STAR } else { style::soft(ui) }); }
            if a.clicked() { let k = at.unwrap_or(0).clamp(1, 5); f.stars = if f.stars == k { 0 } else { k }; }
            a.on_hover_text(t("Show only pictures with at least this many stars"));
            egui::ComboBox::from_id_salt("more").width(24.0).selected_text(match f.stars { -1 => t("Rejected"), 9 => t("No stars"), 1..=5 if f.exact => "=", 1..=5 => "≥", _ => t("All") }).show_ui(ui, |ui| { if ui.selectable_label(f.stars == 0, t("All")).clicked() { f.stars = 0; } if ui.selectable_label(f.stars == 9, t("No stars")).clicked() { f.stars = 9; } if ui.selectable_label(f.stars == -1, t("Rejected")).clicked() { f.stars = -1; } ui.separator(); ui.checkbox(&mut f.exact, t("Exactly this many stars")); });
            for l in 1..=5u8 { let (r, a) = ui.allocate_exact_size(vec2(20.0, 28.0), Sense::click()); let on = f.labels >> l & 1 == 1; let q = Rect::from_center_size(r.center(), vec2(16.0, 16.0)); if on { ui.painter().rect_stroke(q.expand(3.0), 6.0, Stroke::new(2.0_f32, ui.visuals().text_color()), StrokeKind::Middle); } style::label_dot(ui.painter(), q, l); if a.clicked() { f.labels ^= 1 << l; } a.on_hover_text(style::label_name(l)); ui.add_space(-4.0); }
            ui.add_space(4.0);
            if style::icon_sized(ui, ic::TAG, t("Only tagged pictures"), f.tagged, 28.0).clicked() { f.tagged = !f.tagged; }
            egui::ComboBox::from_id_salt("kind").width(70.0).selected_text([t("All files"), "RAW", "JPEG", t("Others")][f.kind as usize]).show_ui(ui, |ui| for (i, n) in [t("All files"), "RAW", "JPEG", t("Others")].into_iter().enumerate() { ui.selectable_value(&mut f.kind, i as u8, n); });
            let f = &mut self.filter; let who = [t("Bird, animal or person"), t("Birds"), t("Animals"), t("People")]; let how = [t("Off"), t("In focus"), t("In focus or a little soft"), t("Not in focus"), t("Nothing recognized")];
            let show = match f.sharp { 0 => format!("{} {}", ic::CROSSHAIR, t("Focus")), 4 => format!("{} {}", ic::CROSSHAIR, how[4]), n if f.who == 0 => format!("{} {}", ic::CROSSHAIR, how[n as usize]), n => format!("{} {}: {}", ic::CROSSHAIR, who[f.who as usize], how[n as usize]) };
            if ui.available_size_before_wrap().x < 130.0 { ui.end_row(); }
            egui::ComboBox::from_id_salt("sharp").width(70.0).height(460.0).selected_text(show).show_ui(ui, |ui| {
                ui.label(style::bold(t("Only pictures where the subject is")).small()); for n in [0u8, 1, 2, 3, 4] { ui.selectable_value(&mut f.sharp, n, how[n as usize]); }
                ui.separator(); ui.label(style::bold(t("Subject")).small()); for (i, n) in who.iter().enumerate() { if ui.selectable_label(f.who == i as u8, *n).clicked() { f.who = i as u8; if f.sharp == 0 || f.sharp == 4 { f.sharp = 1; } } }
            }).response.on_hover_text(t("Recognizes birds, animals and people on this computer and shows those that are sharp"));
            if ui.available_size_before_wrap().x < 130.0 { ui.end_row(); }
            let show = if self.filter.words.is_empty() { format!("{} {}", ic::HASH, t("Keywords")) } else { format!("{} {}", ic::HASH, self.filter.words.join(" + ")) }; let mut deep = false; let mut change = None;
            egui::ComboBox::from_id_salt("words").width(70.0).height(420.0).selected_text(show).show_ui(ui, |ui| {
                ui.set_min_width(230.0); let l = self.words_here(); if l.is_empty() { ui.label(RichText::new(t("No keywords here yet. Press G to write some.")).weak()); }
                for (w, n) in l { let on = self.filter.words.contains(&w); if ui.selectable_label(on, format!("{}  {w}   ({n})", if on { ic::CHECK } else { ic::HASH })).clicked() { change = Some((w, on)); } }
                ui.separator(); deep = ui.checkbox(&mut self.cfg.deep, t("Show pictures from subfolders too")).changed();
            }).response.on_hover_text(t("Shows only pictures with this keyword"));
            if let Some((w, on)) = change { if on { self.filter.words.retain(|x| *x != w); } else { self.filter.words.push(w); } } if deep { self.refresh(); }
            if self.filter != Filter::default() && ui.button(format!("{} {}", ic::X, t("Show all"))).clicked() { self.filter = Filter::default(); }
            ui.separator();
            let name = |s: Sort| match s { Sort::Name => t("Name"), Sort::Taken => t("Date taken"), Sort::Changed => t("File date"), Sort::Size => t("File size"), Sort::Kind => t("Kind"), Sort::Stars => t("Stars"), Sort::Pixels => t("Pixels"), Sort::Own => t("My own order"), Sort::Mixed => t("Mixed order") };
            if ui.available_size_before_wrap().x < 170.0 { ui.end_row(); }
            egui::ComboBox::from_id_salt("sort").width(100.0).height(420.0).selected_text(name(self.cfg.sort)).show_ui(ui, |ui| { for s in [Sort::Name, Sort::Taken, Sort::Changed, Sort::Size, Sort::Pixels, Sort::Kind, Sort::Stars] { ui.selectable_value(&mut self.cfg.sort, s, name(s)); } if ui.selectable_label(self.cfg.sort == Sort::Mixed, name(Sort::Mixed)).clicked() { self.shuffle(); } ui.separator(); if ui.selectable_label(self.cfg.sort == Sort::Own, name(Sort::Own)).on_hover_text(t("Drag the thumbnails to the place where you want them")).clicked() { self.cfg.sort = Sort::Own; } if !self.own.is_empty() && ui.button(t("Forget my own order")).clicked() { self.forget_order(); } });
            if style::icon_sized(ui, if self.cfg.desc { ic::SORT_DESCENDING } else { ic::SORT_ASCENDING }, t("Turn the order around"), false, 28.0).clicked() { self.cfg.desc = !self.cfg.desc; }
            if !matches!(self.cfg.layout, 3 | 5) { ui.spacing_mut().slider_width = 100.0; if ui.available_size_before_wrap().x < 130.0 { ui.end_row(); }
                ui.label(RichText::new(ic::IMAGE).small()); ui.add(egui::Slider::new(&mut self.cfg.thumb, 90.0..=360.0).show_value(false)).on_hover_text(t("Size of the thumbnails")); }
        });
        if before != (self.filter.clone(), self.cfg.sort, self.cfg.desc) { self.refilter(); self.scroll_to = true; }
    }
    fn status(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let n = self.sel.len();
            let mut s = format!("{} / {}", if self.shown.is_empty() { 0 } else { self.cur + 1 }, self.shown.len());
            if self.shown.len() != self.files.len() { s += &format!("  ({} {})", self.files.len(), t("in the folder")); }
            ui.label(style::bold(s));
            if n > 1 { let b: u64 = self.sel.iter().filter_map(|p| self.file(p)).map(|f| f.size).sum(); ui.separator(); ui.label(format!("{n} {}, {}", t("selected"), style::bytes(b))); }
            if let Some(f) = self.at(self.cur).cloned() {
                ui.separator();
                let i = f.info.clone().unwrap_or_default();
                if let Some(s) = style::stars(ui, i.rating, 16.0) { self.rate(Some(s), None); }
                ui.separator();
                let mut v = vec![f.name.clone()]; if i.w > 0 { v.push(format!("{} × {}", i.w, i.h)); } v.push(style::bytes(f.size)); v.push(meta::date_text(f.when())); let l = style::shot_line(&i); if !l.is_empty() { v.push(l); } if !i.words.is_empty() { v.push(i.words.iter().map(|w| format!("#{w}")).collect::<Vec<_>>().join(" ")); }
                ui.add(egui::Label::new(v.join("   |   ")).truncate());
            }
            let n = self.unmeasured(); if n > 0 { ui.separator(); ui.spinner(); ui.label(format!("{} {} / {}", t("Checking the focus"), self.files.len() - n, self.files.len())); }
            if self.loading { ui.spinner(); }
        });
    }
    pub fn folders(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.style_mut().spacing.item_spacing.y = 1.0; ui.add_space(6.0);
            if !self.cfg.favs.is_empty() { ui.label(style::bold(t("Favorites")).small()); for f in self.cfg.favs.clone() { self.folder_row(ui, &f, None, 0, ic::STAR); } ui.add_space(8.0); }
            ui.label(style::bold(t("Folders")).small());
            for (n, p) in self.places.clone() { let drive = sys::is_drive(&p); let i = if drive { ic::HARD_DRIVE } else { match n.as_str() { "Pictures" => ic::IMAGES, "Desktop" => ic::DESKTOP, "Downloads" => ic::DOWNLOAD_SIMPLE, _ => ic::HOUSE } }; let n = match n.as_str() { "Pictures" => t("Pictures").to_string(), "Desktop" => t("Desktop").to_string(), "Downloads" => t("Downloads").to_string(), _ => n }; let show_children = drive || !self.dir.as_ref().is_some_and(|d| self.places.iter().any(|q| sys::is_drive(&q.1) && d.starts_with(&q.1))) || !self.open.contains(&p); self.folder_row(ui, &p, Some(n), 0, i); if !show_children { continue; } }
        });
    }
    fn folder_row(&mut self, ui: &mut egui::Ui, p: &Path, name: Option<String>, depth: usize, icon: &str) {
        let open = self.open.contains(p); let here = self.dir.as_deref() == Some(p);
        let kids = self.tree.get(p).cloned().flatten();
        let n = name.unwrap_or_else(|| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string()));
        let x = depth as f32 * 14.0;
        let g = ui.painter().layout_no_wrap(n.clone(), FontId::proportional(14.0), if here { Color32::WHITE } else { ui.visuals().text_color() });
        let (r, a) = ui.allocate_exact_size(vec2((x + 48.0 + g.size().x + 10.0).max(ui.available_width()), 27.0), Sense::click());
        if ui.is_rect_visible(r) {
            let v = ui.visuals(); let col = if here { Color32::WHITE } else { v.text_color() };
            if here { ui.painter().rect_filled(r, 6.0, v.selection.bg_fill); } else if a.hovered() { ui.painter().rect_filled(r, 6.0, v.widgets.hovered.bg_fill); }
            let c = pos2(r.left() + x + 10.0, r.center().y);
            if kids.as_ref().is_none_or(|k| !k.is_empty()) { ui.painter().text(c, Align2::CENTER_CENTER, if open { ic::CARET_DOWN } else { ic::CARET_RIGHT }, FontId::proportional(12.0), col.gamma_multiply(0.8)); }
            ui.painter().text(c + vec2(19.0, 0.0), Align2::CENTER_CENTER, if icon == ic::FOLDER && here { ic::FOLDER_OPEN } else { icon }, FontId::proportional(17.0), if here { col } else { v.hyperlink_color });
            ui.painter().galley(pos2(c.x + 33.0, r.center().y - g.size().y / 2.0), g, col);
        }
        if here && self.tree_to { self.tree_to = false; if !ui.clip_rect().contains_rect(r) { ui.scroll_to_rect(Rect::from_min_size(r.min, vec2(30.0, r.height())), Some(egui::Align::Center)); } }
        let on_arrow = a.interact_pointer_pos().is_some_and(|q| q.x < r.left() + x + 20.0);
        if a.clicked() && on_arrow { if open { self.open.remove(p); } else { self.open.insert(p.into()); } }
        else if a.clicked() { self.go(p.into()); self.open.insert(p.into()); self.tree_to = false; }
        if self.drag.is_some() && ui.input(|i| i.pointer.hover_pos()).is_some_and(|q| r.contains(q) && ui.clip_rect().contains(q)) { self.drop_to = Some(Drop::Folder(p.into())); ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0_f32, ui.visuals().hyperlink_color), StrokeKind::Inside); }
        let q = p.to_path_buf(); a.context_menu(|ui| self.folder_menu(ui, &q));
        if self.open.contains(p) { self.need_tree(p); if let Some(k) = kids { if depth < 30 { for c in k { self.folder_row(ui, &c, None, depth + 1, ic::FOLDER); } } } }
    }
    pub fn preview(&mut self, ui: &mut egui::Ui) {
        let r = ui.available_rect_before_wrap(); ui.allocate_rect(r, Sense::hover());
        let Some(p) = self.current() else { return };
        let v = r.shrink2(vec2(0.0, 6.0)); ui.painter().rect_filled(v, 8.0, ui.visuals().extreme_bg_color);
        let th = self.thumb(&p).map(|t| t.id()); let mut c = super::view::Cam::default();
        let l = self.views.draw(ui, ui.painter(), v.shrink(4.0), &p, self.cfg.develop, &mut c, true, false, th, Color32::WHITE);
        if self.cfg.facts || self.cfg.hist { if let Some(h) = self.views.get(&p, self.cfg.develop).and_then(|e| e.hist.as_deref()) { style::draw_histogram(ui.painter(), Rect::from_min_size(v.left_bottom() + vec2(6.0, -66.0), vec2(110.0, 60.0)), h); } }
        let a = ui.interact(v, ui.id().with("pv"), Sense::click());
        if a.double_clicked() || (a.clicked() && l.is_some()) { self.set_mode(Mode::Full); }
        a.on_hover_text(t("Click to see it on the full screen"));
    }
}
