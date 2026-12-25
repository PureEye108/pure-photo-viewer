//! The browser: folders and preview on the left, thumbnails in the middle, tools on top.
use super::{dialogs::Dialog, style::{self, ic}, App, Filter, Mode, Sort};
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
fn item(ui: &mut egui::Ui, i: &str, name: &str, key: &str) -> bool { ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE; let c = ui.add(egui::Button::new(format!("{i}   {name}")).shortcut_text(key).fill(Color32::TRANSPARENT)).clicked(); if c { ui.close(); } c }

impl App {
    pub fn browse(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("menu").frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(8, 4))).show_separator_line(false).show(ctx, |ui| self.menus(ui));
        egui::TopBottomPanel::top("tools").frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(8, 4))).show(ctx, |ui| self.tools(ui));
        egui::TopBottomPanel::bottom("status").frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(12, 5))).show(ctx, |ui| self.status(ui));
        egui::SidePanel::left("left").default_width(290.0).width_range(180.0..=700.0).show(ctx, |ui| {
            egui::TopBottomPanel::bottom("preview").resizable(true).default_height(270.0).height_range(90.0..=900.0).frame(egui::Frame::new()).show_inside(ui, |ui| self.preview(ui));
            egui::CentralPanel::default().frame(egui::Frame::new()).show_inside(ui, |ui| self.folders(ui));
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(ctx.style().visuals.extreme_bg_color)).show(ctx, |ui| {
            egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| { ui.set_width(ui.available_width()); self.filters(ui); });
            self.grid(ui);
        });
    }
    fn menus(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT; ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
            ui.menu_button(t("File"), |ui| self.file_menu(ui));
            ui.menu_button(t("View"), |ui| {
                if item(ui, ic::ARROWS_OUT, t("Full screen"), "Enter") { self.set_mode(Mode::Full); }
                if item(ui, ic::COLUMNS, t("Compare"), "C") { self.start_compare(); }
                if item(ui, ic::PLAY, t("Slide show"), "S") { self.start_slides(); }
                if item(ui, ic::MUSIC_NOTES, t("Slide show settings"), "") { self.dlg = Some(Dialog::Slides); }
                if item(ui, ic::CROSSHAIR, t("Focus check: is it sharp, and where? (O)"), "O") { self.sharp_mode = 1; self.set_mode(Mode::Full); }
                ui.separator();
                if ui.checkbox(&mut self.cfg.deep, t("Show pictures from subfolders too")).changed() { self.refresh(); }
                ui.checkbox(&mut self.cfg.names, t("Names under thumbnails"));
                if ui.checkbox(&mut self.cfg.develop, t("Develop RAW from the sensor data (D)")).changed() { ui.close(); }
                ui.checkbox(&mut self.cfg.grow, t("Enlarge small pictures to the screen"));
                ui.separator();
                if item(ui, ic::ARROW_CLOCKWISE, t("Refresh"), "F5") { self.thumbs.clear(); self.refresh(); }
            });
            ui.menu_button(t("Rating"), |ui| self.rating_menu(ui));
            ui.menu_button(t("Favorites"), |ui| {
                if let Some(d) = self.dir.clone() { let has = self.cfg.favs.contains(&d); if item(ui, ic::BOOKMARK_SIMPLE, if has { t("Remove this folder from the favorites") } else { t("Add this folder to the favorites") }, "") { if has { self.cfg.favs.retain(|x| *x != d); } else { self.cfg.favs.push(d); } } ui.separator(); }
                for f in self.cfg.favs.clone() { if item(ui, ic::FOLDER, &f.display().to_string(), "") { self.go(f); } }
            });
            ui.menu_button(t("Create"), |ui| self.create_menu(ui));
            ui.menu_button(t("Tools"), |ui| self.tools_menu(ui));
            ui.menu_button(t("Help"), |ui| {
                if item(ui, ic::KEYBOARD, t("Keys and help"), "F1") { self.dlg = Some(Dialog::Help); }
                if item(ui, ic::BOOK_OPEN, t("Manual on the web"), "") { let _ = sys::open(if self.cfg.lang == 1 { "https://github.com/PureEye108/pure-photo-viewer/blob/main/docs/manual.vi.md" } else { "https://github.com/PureEye108/pure-photo-viewer/blob/main/docs/manual.md" }.as_ref()); }
                if item(ui, ic::INFO, t("About"), "") { self.dlg = Some(Dialog::About); }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if style::icon(ui, ic::GEAR, t("Settings"), false).clicked() { self.dlg = Some(Dialog::Settings); } });
        });
    }
    pub fn file_menu(&mut self, ui: &mut egui::Ui) {
        let one = !self.targets().is_empty();
        if item(ui, ic::FOLDER_OPEN, t("Open a folder"), "Ctrl+O") { self.pick_folder(); }
        ui.separator();
        ui.add_enabled_ui(one, |ui| {
            if item(ui, ic::SLIDERS, t("Edit"), "E") { self.start_edit(); }
            if item(ui, ic::FLOPPY_DISK, t("Save as another format"), "") { self.dlg = Some(Dialog::convert(self.targets())); }
            ui.menu_button(format!("{}   {}", ic::ARROW_SQUARE_OUT, t("Open with")), |ui| { for (i, p) in self.programs().into_iter().enumerate() { if item(ui, ic::ARROW_SQUARE_OUT, &sys::program_name(&p), if i == 0 { "Ctrl+E" } else { "" }) { self.open_in(&p); } } if item(ui, ic::PLUS, t("Add a program"), "") { self.add_program(); } });
            if item(ui, ic::FOLDER_SIMPLE, t("Show in the file manager"), "") { if let Some(p) = self.targets().first() { if let Err(e) = sys::reveal(p) { self.fail(e); } } }
            ui.separator();
            if item(ui, ic::CLIPBOARD_TEXT, t("Copy the picture"), "Ctrl+C") { let c = ui.ctx().clone(); self.copy_files(&c); }
            if item(ui, ic::COPY, t("Copy to a folder"), "Ctrl+K") { self.dlg = Some(Dialog::Send(self.targets(), false)); }
            if item(ui, ic::FOLDER_SIMPLE_PLUS, t("Move to a folder"), "Ctrl+M") { self.dlg = Some(Dialog::Send(self.targets(), true)); }
            if item(ui, ic::PENCIL_SIMPLE, t("Rename"), "F2") { self.start_rename(); }
            if item(ui, ic::TRASH, t("Delete"), "Del") { self.dlg = Some(Dialog::Delete(self.targets())); }
            ui.separator();
            if item(ui, ic::PRINTER, t("Print"), "") { self.dlg = Some(Dialog::Print(self.targets())); }
            if item(ui, ic::DESKTOP, t("Use as desktop background"), "") { if let Some(p) = self.targets().first().cloned() { self.set_wallpaper(p); } }
            if item(ui, ic::INFO, t("All information"), "") { if let Some(p) = self.targets().first().cloned() { self.dlg = Some(Dialog::info(p)); } }
        });
    }
    pub fn rating_menu(&mut self, ui: &mut egui::Ui) {
        for n in (0..=5i8).rev() { let s = if n == 0 { t("No stars").to_string() } else { "★".repeat(n as usize) }; if ui.add(egui::Button::new(RichText::new(s).color(if n > 0 { style::STAR } else { ui.visuals().text_color() })).shortcut_text(n.to_string()).fill(Color32::TRANSPARENT)).clicked() { self.rate(Some(n), None); ui.close(); } }
        if item(ui, ic::PROHIBIT, t("Rejected"), "X") { self.rate(Some(-1), None); }
        ui.separator();
        for l in 0..=5u8 { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover()); if l > 0 { style::label_dot(ui.painter(), r, l); } let k = if (1..=4).contains(&l) { (l + 5).to_string() } else { String::new() }; if ui.add(egui::Button::new(style::label_name(l)).shortcut_text(k).fill(Color32::TRANSPARENT).min_size(vec2(130.0, 0.0))).clicked() { self.rate(None, Some(l)); ui.close(); } }); }
        ui.separator();
        if item(ui, ic::TAG, t("Tag or untag"), "T") { self.toggle_tag(); }
    }
    pub fn create_menu(&mut self, ui: &mut egui::Ui) {
        if item(ui, ic::GRID_FOUR, t("Contact sheet"), "") { self.dlg = Some(Dialog::Sheet(self.targets())); }
        if item(ui, ic::ROWS, t("Picture strip"), "") { self.dlg = Some(Dialog::Strip(self.targets(), false, 1200, 20)); }
        if item(ui, ic::FILE_PDF, t("PDF from pictures"), "") { self.dlg = Some(Dialog::Pdf(self.targets(), true, 2400)); }
    }
    pub fn tools_menu(&mut self, ui: &mut egui::Ui) {
        if item(ui, ic::STACK, t("Convert many pictures"), "") { self.dlg = Some(Dialog::convert(self.targets())); }
        if item(ui, ic::TEXTBOX, t("Rename many files"), "") { self.dlg = Some(Dialog::rename(self.targets())); }
        if item(ui, ic::IMAGES, t("Find similar pictures"), "") { self.find_similar(); }
        ui.separator();
        if item(ui, ic::ARROW_COUNTER_CLOCKWISE, t("Turn left without loss"), "L") { self.turn(8); }
        if item(ui, ic::ARROW_CLOCKWISE, t("Turn right without loss"), "R") { self.turn(6); }
        if item(ui, ic::FLIP_HORIZONTAL, t("Mirror without loss"), "") { self.turn(2); }
        if item(ui, ic::FLIP_VERTICAL, t("Turn upside down without loss"), "") { self.turn(3); }
        ui.separator();
        if item(ui, ic::CHAT_TEXT, t("Comment in the JPEG file"), "") { if let Some(p) = self.targets().first().cloned() { self.dlg = Some(Dialog::comment(p)); } }
        if item(ui, ic::CLOCK, t("Change the file date"), "") { self.dlg = Some(Dialog::Dates(self.targets(), 0, 0)); }
        if item(ui, ic::ERASER, t("Remove all information"), "") { self.dlg = Some(Dialog::Strip_(self.targets())); }
    }
    fn tools(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let some = !self.shown.is_empty();
            if tool(ui, ic::FOLDER_OPEN, t("Open"), "Ctrl+O", false) { self.pick_folder(); }
            ui.add_enabled_ui(some, |ui| {
                if tool(ui, ic::ARROWS_OUT, t("Full screen"), "Enter", false) { self.set_mode(Mode::Full); }
                if tool(ui, ic::COLUMNS, t("Compare"), "C", false) { self.start_compare(); }
                if tool(ui, ic::PLAY, t("Slide show"), "S", false) { self.start_slides(); }
                ui.separator();
                if tool(ui, ic::SLIDERS, t("Edit"), "E", false) { self.start_edit(); }
                let (n, h) = match self.programs().first() { Some(p) => (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), format!("{} (Ctrl+E)", sys::program_name(p))), None => (t("Open with").to_string(), "Ctrl+E".to_string()) };
                if tool(ui, ic::ARROW_SQUARE_OUT, &n, &h, false) { self.open_outside(); }
                if tool(ui, ic::ARROW_COUNTER_CLOCKWISE, t("Left"), "L", false) { self.turn(8); }
                if tool(ui, ic::ARROW_CLOCKWISE, t("Right"), "R", false) { self.turn(6); }
                ui.separator();
                if tool(ui, ic::COPY, t("Copy"), "Ctrl+K", false) { self.dlg = Some(Dialog::Send(self.targets(), false)); }
                if tool(ui, ic::FOLDER_SIMPLE_PLUS, t("Move"), "Ctrl+M", false) { self.dlg = Some(Dialog::Send(self.targets(), true)); }
                if tool(ui, ic::TRASH, t("Delete"), "Del", false) { let v = self.targets(); if self.cfg.ask_delete { self.dlg = Some(Dialog::Delete(v)); } else { self.delete(v); } }
                ui.separator();
                if tool(ui, ic::STACK, t("Convert"), t("Convert many pictures"), false) { self.dlg = Some(Dialog::convert(self.targets())); }
                if tool(ui, ic::TEXTBOX, t("Rename"), "F2", false) { self.start_rename(); }
                if tool(ui, ic::GRID_FOUR, t("Sheet"), t("Contact sheet"), false) { self.dlg = Some(Dialog::Sheet(self.targets())); }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let e = ui.add(egui::TextEdit::singleline(&mut self.filter.text).hint_text(format!("{}  {}", ic::MAGNIFYING_GLASS, t("Search"))).desired_width(ui.available_width().clamp(60.0, 220.0)).margin(egui::Margin::symmetric(10, 8)));
                if e.changed() { self.refilter(); }
                if ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::F)) { e.request_focus(); }
            });
        });
    }
    fn filters(&mut self, ui: &mut egui::Ui) {
        let before = (self.filter.clone(), self.cfg.sort, self.cfg.desc);
        ui.horizontal_wrapped(|ui| {
            if style::icon(ui, ic::ARROW_LEFT, t("Back"), false).clicked() { self.go_back(); }
            if style::icon(ui, ic::ARROW_UP, t("Folder above (Backspace)"), false).clicked() { if let Some(d) = self.dir.as_ref().and_then(|d| d.parent()).map(|d| d.to_path_buf()) { self.go(d); } }
            // the path, every part can be clicked
            if let Some(d) = self.dir.clone() {
                let parts: Vec<PathBuf> = d.ancestors().map(|p| p.to_path_buf()).collect::<Vec<_>>().into_iter().rev().collect();
                let skip = parts.len().saturating_sub(3);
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
            egui::ComboBox::from_id_salt("sharp").width(70.0).height(460.0).selected_text(show).show_ui(ui, |ui| {
                ui.label(style::bold(t("Only pictures where the subject is")).small()); for n in [0u8, 1, 2, 3, 4] { ui.selectable_value(&mut f.sharp, n, how[n as usize]); }
                ui.separator(); ui.label(style::bold(t("Subject")).small()); for (i, n) in who.iter().enumerate() { if ui.selectable_label(f.who == i as u8, *n).clicked() { f.who = i as u8; if f.sharp == 0 || f.sharp == 4 { f.sharp = 1; } } }
            }).response.on_hover_text(t("Recognizes birds, animals and people on this computer and shows those that are sharp"));
            if self.filter != Filter::default() && ui.button(format!("{} {}", ic::X, t("Show all"))).clicked() { self.filter = Filter::default(); }
            ui.separator();
            let name = |s: Sort| match s { Sort::Name => t("Name"), Sort::Taken => t("Date taken"), Sort::Changed => t("File date"), Sort::Size => t("File size"), Sort::Kind => t("Kind"), Sort::Stars => t("Stars") };
            egui::ComboBox::from_id_salt("sort").width(100.0).selected_text(name(self.cfg.sort)).show_ui(ui, |ui| for s in [Sort::Name, Sort::Taken, Sort::Changed, Sort::Size, Sort::Kind, Sort::Stars] { ui.selectable_value(&mut self.cfg.sort, s, name(s)); });
            if style::icon_sized(ui, if self.cfg.desc { ic::SORT_DESCENDING } else { ic::SORT_ASCENDING }, t("Turn the order around"), false, 28.0).clicked() { self.cfg.desc = !self.cfg.desc; }
            ui.spacing_mut().slider_width = 100.0;
            ui.label(RichText::new(ic::IMAGE).small()); ui.add(egui::Slider::new(&mut self.cfg.thumb, 90.0..=360.0).show_value(false)).on_hover_text(t("Size of the thumbnails"));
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
                let mut v = vec![f.name.clone()]; if i.w > 0 { v.push(format!("{} × {}", i.w, i.h)); } v.push(style::bytes(f.size)); v.push(meta::date_text(f.when())); let l = style::shot_line(&i); if !l.is_empty() { v.push(l); }
                ui.add(egui::Label::new(v.join("   |   ")).truncate());
            }
            let n = self.unmeasured(); if n > 0 { ui.separator(); ui.spinner(); ui.label(format!("{} {} / {}", t("Checking the focus"), self.files.len() - n, self.files.len())); }
            if self.loading { ui.spinner(); }
        });
    }
    fn folders(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.style_mut().spacing.item_spacing.y = 1.0; ui.add_space(6.0);
            if !self.cfg.favs.is_empty() { ui.label(style::bold(t("Favorites")).small()); for f in self.cfg.favs.clone() { self.folder_row(ui, &f, None, 0, ic::STAR); } ui.add_space(8.0); }
            ui.label(style::bold(t("Folders")).small());
            for (n, p) in self.places.clone() { let drive = p.parent().is_none(); let i = if drive { ic::HARD_DRIVE } else { match n.as_str() { "Pictures" => ic::IMAGES, "Desktop" => ic::DESKTOP, "Downloads" => ic::DOWNLOAD_SIMPLE, _ => ic::HOUSE } }; let n = match n.as_str() { "Pictures" => t("Pictures").to_string(), "Desktop" => t("Desktop").to_string(), "Downloads" => t("Downloads").to_string(), _ => n }; let show_children = drive || !self.dir.as_ref().is_some_and(|d| self.places.iter().any(|q| q.1.parent().is_none() && d.starts_with(&q.1))) || !self.open.contains(&p); self.folder_row(ui, &p, Some(n), 0, i); if !show_children { continue; } }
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
        let q = p.to_path_buf();
        a.context_menu(|ui| {
            let has = self.cfg.favs.contains(&q);
            if item(ui, ic::BOOKMARK_SIMPLE, if has { t("Remove this folder from the favorites") } else { t("Add this folder to the favorites") }, "") { if has { self.cfg.favs.retain(|x| *x != q); } else { self.cfg.favs.push(q.clone()); } }
            if item(ui, ic::FOLDER_PLUS, t("New folder"), "") { self.dlg = Some(Dialog::Name(q.clone(), t("New folder").into(), false)); }
            if item(ui, ic::FOLDER_SIMPLE, t("Show in the file manager"), "") { let _ = sys::open(q.as_os_str()); }
        });
        if self.open.contains(p) { self.need_tree(p); if let Some(k) = kids { if depth < 30 { for c in k { self.folder_row(ui, &c, None, depth + 1, ic::FOLDER); } } } }
    }
    fn preview(&mut self, ui: &mut egui::Ui) {
        let r = ui.available_rect_before_wrap(); ui.allocate_rect(r, Sense::hover());
        let Some(p) = self.current() else { return };
        let v = r.shrink2(vec2(0.0, 6.0)); ui.painter().rect_filled(v, 8.0, ui.visuals().extreme_bg_color);
        let th = self.thumb(&p).map(|t| t.id()); let mut c = super::view::Cam::default();
        let l = self.views.draw(ui, ui.painter(), v.shrink(4.0), &p, self.cfg.develop, &mut c, true, false, th, Color32::WHITE);
        if self.cfg.facts { if let Some(h) = self.views.get(&p, self.cfg.develop).and_then(|e| e.hist.as_deref()) { style::draw_histogram(ui.painter(), Rect::from_min_size(v.left_bottom() + vec2(6.0, -66.0), vec2(110.0, 60.0)), h); } }
        let a = ui.interact(v, ui.id().with("pv"), Sense::click());
        if a.double_clicked() || (a.clicked() && l.is_some()) { self.set_mode(Mode::Full); }
        a.on_hover_text(t("Click to see it on the full screen"));
    }
    fn grid(&mut self, ui: &mut egui::Ui) {
        if self.shown.is_empty() {
            let r = ui.available_rect_before_wrap();
            ui.painter().text(r.center() - vec2(0.0, 34.0), Align2::CENTER_CENTER, if self.dir_error.is_some() { ic::WARNING } else { ic::IMAGES }, FontId::proportional(56.0), style::soft(ui));
            let s = if self.loading { t("Reading the folder ...").into() } else if let Some(e) = &self.dir_error { format!("{}\n{e}", t("This folder cannot be opened.")) } else if self.files.is_empty() { t("No pictures in this folder.").to_string() } else { if self.unmeasured() > 0 { t("Checking the focus") } else { t("No picture fits the filter.") }.to_string() };
            ui.painter().text(r.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, s, FontId::proportional(16.0), style::soft(ui)); return;
        }
        let pad = 10.0; let foot = if self.cfg.names { 46.0 } else { 26.0 };
        let w = ui.available_width() - 14.0; let side = self.cfg.thumb;
        let cols = ((w - pad) / (side + pad)).floor().max(1.0) as usize; if self.cols != cols { self.cols = cols; self.scroll_to = true; }
        let cw = (w - pad) / cols as f32 - pad; let ch = side * 0.78 + foot;
        let rows = self.shown.len().div_ceil(cols); let rh = ch + pad;
        let mut need = vec![]; let mut act: Option<(usize, bool)> = None; let mut rate = None;
        let ctx = ui.ctx().clone();
        egui::ScrollArea::vertical().auto_shrink(false).id_salt(("grid", &self.dir)).show_viewport(ui, |ui, vp| {
            ui.set_height(rows as f32 * rh + pad); ui.set_width(w);
            let o = ui.min_rect().min;
            let (a, b) = ((vp.top() / rh).floor().max(0.0) as usize, ((vp.bottom() / rh).ceil() as usize).min(rows));
            if self.scroll_to && !self.loading { self.scroll_to = false; let r = self.cur / cols; ui.scroll_to_rect(Rect::from_min_size(o + vec2(0.0, r as f32 * rh), vec2(w, rh + pad)), None); }
            for row in a..b { for col in 0..cols {
                let i = row * cols + col; let Some(f) = self.at(i).cloned() else { break };
                let r = Rect::from_min_size(o + vec2(pad + col as f32 * (cw + pad), pad + row as f32 * rh), vec2(cw, ch));
                let e = ui.interact(r, ui.id().with(&f.path), Sense::click());
                let on = self.sel.contains(&f.path); let v = ui.visuals().clone();
                ui.painter().rect_filled(r, 10.0, if on { v.selection.bg_fill.gamma_multiply(0.55) } else if e.hovered() { v.widgets.hovered.bg_fill } else { v.panel_fill });
                if on || i == self.cur { ui.painter().rect_stroke(r, 10.0, Stroke::new(if i == self.cur { 2.5 } else { 1.5_f32 }, v.hyperlink_color), StrokeKind::Inside); }
                let box_ = Rect::from_min_max(r.min + vec2(7.0, 7.0), pos2(r.right() - 7.0, r.bottom() - foot));
                match self.thumbs.get(&f.path).map(|x| x.0.is_some()) {
                    Some(true) => { let t = self.thumb(&f.path).unwrap(); let s = t.size_vec2(); let k = (box_.width() / s.x).min(box_.height() / s.y).min(1.0f32.max(0.5)); let q = Rect::from_center_size(box_.center(), s * k); let dim = f.stars() == -1; ui.painter().add(egui::Shape::image(t.id(), q, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), if dim { Color32::from_white_alpha(80) } else { Color32::WHITE })); }
                    Some(false) => { ui.painter().text(box_.center(), Align2::CENTER_CENTER, ic::IMAGE_BROKEN, FontId::proportional(30.0), style::soft(ui)); }
                    None => { need.push(f.path.clone()); ui.painter().text(box_.center(), Align2::CENTER_CENTER, ic::IMAGE, FontId::proportional(26.0), style::soft(ui).gamma_multiply(0.5)); }
                }
                // stars, label, tag, kind
                let y = if self.cfg.names { r.bottom() - 13.0 } else { r.bottom() - 13.0 };
                let sz = 14.0; let p0 = r.left() + 10.0;
                let sr = Rect::from_min_size(pos2(p0 - 2.0, y - 10.0), vec2(5.0 * sz + 4.0, 20.0));
                let hover = e.hover_pos().filter(|q| sr.contains(*q)).map(|q| (((q.x - p0) / sz) as i8 + 1).clamp(1, 5));
                let n = hover.unwrap_or(f.stars());
                if n == -1 { ui.painter().text(pos2(p0 + 6.0, y), Align2::CENTER_CENTER, ic::PROHIBIT, FontId::proportional(15.0), Color32::from_rgb(235, 90, 90)); }
                else if n > 0 || e.hovered() { for k in 0..5 { let on = (k as i8) < n; if on || e.hovered() { style::star(ui.painter(), pos2(p0 + sz * (k as f32 + 0.5), y), sz - 1.0, on, if on { style::STAR } else { style::soft(ui) }); } } }
                let kind = f.ext.to_uppercase(); ui.painter().text(pos2(r.right() - 9.0, y), Align2::RIGHT_CENTER, &kind, FontId::proportional(11.0), style::soft(ui));
                let mut x = r.right() - 14.0 - kind.len() as f32 * 7.5;
                if f.label() > 0 { x -= 15.0; style::label_dot(ui.painter(), Rect::from_center_size(pos2(x + 5.0, y), vec2(14.0, 14.0)), f.label()); }
                if self.tags.contains(&f.path) { ui.painter().text(pos2(x - 8.0, y), Align2::CENTER_CENTER, ic::TAG, FontId::proportional(14.0), v.hyperlink_color); }
                if self.cfg.names { let mut job = egui::text::LayoutJob::simple_singleline(f.name.clone(), FontId::proportional(13.0), v.text_color()); job.wrap = egui::text::TextWrapping::truncate_at_width(cw - 18.0); let g = ui.painter().layout_job(job); ui.painter().galley(pos2(r.left() + 10.0, r.bottom() - 43.0), g, v.text_color()); }
                if e.clicked() || e.secondary_clicked() { if let (Some(n), true) = (hover, e.clicked()) { rate = Some((i, if f.stars() == n { 0 } else { n })); } else if e.clicked() || !on { act = Some((i, false)); } }
                if e.double_clicked() && hover.is_none() { act = Some((i, true)); }
                e.context_menu(|ui| { ui.set_min_width(250.0); ui.menu_button(format!("{}   {}", ic::STAR, t("Rating")), |ui| self.rating_menu(ui)); if item(ui, ic::ARROWS_OUT, t("Full screen"), "Enter") { self.set_mode(Mode::Full); } if item(ui, ic::COLUMNS, t("Compare"), "C") { self.start_compare(); } ui.separator(); self.file_menu(ui); ui.menu_button(format!("{}   {}", ic::SPARKLE, t("Create")), |ui| self.create_menu(ui)); ui.menu_button(format!("{}   {}", ic::WRENCH, t("Tools")), |ui| self.tools_menu(ui)); });
            } }
            // a little further than what is seen
            for i in b * cols..((b + 3) * cols).min(self.shown.len()) { if let Some(f) = self.at(i) { if !self.thumbs.contains_key(&f.path) { need.push(f.path.clone()); } } }
        });
        self.need_thumbs(need);
        if let Some((i, n)) = rate { if !self.at(i).is_some_and(|f| self.sel.contains(&f.path)) { self.select(i, Default::default()); } self.rate(Some(n), None); }
        if let Some((i, big)) = act { if big { self.cur = i; self.set_mode(Mode::Full); } else { self.select(i, ctx.input(|i| i.modifiers)); } }
    }
}
