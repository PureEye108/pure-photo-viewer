//! How the folder view is arranged: where the large picture is, and how the list of files looks.
use super::{browse::item, dialogs::Dialog, more::More, style::{self, ic}, App, Mode, Sort};
use crate::{decode, lang::t, meta};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, RichText, Sense, Stroke, StrokeKind};
use std::{collections::HashSet, path::{Path, PathBuf}};

pub enum Drop { Folder(PathBuf), Before(usize) }
/// Pictures of a folder for its tile, and how many files it has.
pub type Cover = Option<(Vec<egui::TextureHandle>, usize)>;

pub fn layouts() -> [(&'static str, &'static str); 6] { [(ic::SIDEBAR_SIMPLE, t("Folders and small preview")), (ic::SQUARE_SPLIT_HORIZONTAL, t("Large picture on the right")), (ic::SIDEBAR, t("Large picture in the middle")), (ic::FILM_STRIP, t("Large picture above, film strip below")), (ic::GRID_NINE, t("Only thumbnails")), (ic::IMAGE_SQUARE, t("One picture in the window"))] }
pub fn styles() -> [(&'static str, &'static str); 4] { [(ic::GRID_FOUR, t("Thumbnails")), (ic::WALL, t("Picture wall")), (ic::LIST_BULLETS, t("List")), (ic::TABLE, t("Table with details"))] }

struct Out { need: Vec<PathBuf>, act: Option<(usize, bool)>, rate: Option<(usize, i8)> }
impl App {
    /// Is there a large picture in the folder view?
    pub fn has_big(&self) -> bool { matches!(self.cfg.layout, 1 | 2 | 3 | 5) }
    pub fn set_layout(&mut self, n: u8) { if n != 5 { self.cfg.layout_before = n; } if self.cfg.layout != n { self.cfg.layout = n; self.scroll_to = true; self.cam = Default::default(); } if self.mode == Mode::Full { self.set_mode(Mode::Browse); } }
    pub fn toggle_window_view(&mut self) { let n = if self.cfg.layout == 5 { self.cfg.layout_before } else { 5 }; self.set_layout(n); }

    pub fn arrange(&mut self, ctx: &egui::Context) {
        let field = ctx.style().visuals.extreme_bg_color; let (none, dark) = (egui::Frame::new(), egui::Frame::new().fill(field)); let total = ctx.screen_rect().width();
        let bar = |ui: &mut egui::Ui, a: &mut App| { egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| { ui.set_width(ui.available_width()); a.filters(ui); }); };
        let l = self.cfg.layout;
        if matches!(l, 0..=3) {
            /* large letters or a small window: the pictures keep most of the room */ let room = ctx.screen_rect().width(); let most = if room < 950.0 { (room * 0.27).max(165.0) } else { 700.0 };
            let r = egui::SidePanel::left(if room < 950.0 { "left2" } else { "left" }).default_width(self.cfg.left.clamp(165.0, most)).width_range(165.0..=most).show(ctx, |ui| { ui.set_min_width(ui.available_width());
                if l == 0 { egui::TopBottomPanel::bottom("preview").resizable(true).default_height(270.0).height_range(90.0..=900.0).frame(none).show_inside(ui, |ui| self.preview(ui)); }
                egui::CentralPanel::default().frame(none).show_inside(ui, |ui| self.folders(ui));
            }); if room >= 950.0 { self.cfg.left = r.response.rect.width().round(); }
        }
        if self.cards() { egui::CentralPanel::default().frame(dark).show(ctx, |ui| self.group_cards(ui)); return; }
        if self.groups.open.is_some() { egui::TopBottomPanel::top("group").frame(egui::Frame::new().fill(ctx.style().visuals.widgets.inactive.weak_bg_fill).inner_margin(egui::Margin::symmetric(10, 7))).show(ctx, |ui| self.group_bar(ui)); }
        if matches!(l, 1 | 2 | 3 | 5) { egui::TopBottomPanel::top("line").frame(none).show(ctx, |ui| bar(ui, self)); }
        let range = 240.0..=(total * 0.8).max(300.0);
        match l {
            1 => { let r = egui::SidePanel::right("big").frame(dark).default_width(total * self.cfg.split.clamp(0.2, 0.75)).width_range(range).show(ctx, |ui| self.big(ui)); self.cfg.split = (r.response.rect.width() / total * 1000.0).round() / 1000.0; egui::CentralPanel::default().frame(dark).show(ctx, |ui| self.grid(ui)); }
            2 => { let r = egui::SidePanel::right("list").frame(dark).default_width(total * self.cfg.split2.clamp(0.12, 0.7)).width_range(range).show(ctx, |ui| self.grid(ui)); self.cfg.split2 = (r.response.rect.width() / total * 1000.0).round() / 1000.0; egui::CentralPanel::default().frame(dark).show(ctx, |ui| self.big(ui)); }
            3 => { if !self.shown.is_empty() || self.subfolders().is_empty() { egui::TopBottomPanel::bottom(format!("film{:.0}", self.cfg.scale * 100.0)).resizable(true).default_height(164.0).height_range(90.0..=(ctx.available_rect().height() * 0.32).clamp(90.0, 330.0)).frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill).inner_margin(8)).show(ctx, |ui| { let h = ui.available_height(); self.cols = 1; self.film(ui, h, false); }); } egui::CentralPanel::default().frame(dark).show(ctx, |ui| self.big(ui)); }
            5 => { self.cols = 1; egui::CentralPanel::default().frame(dark).show(ctx, |ui| self.big(ui)); }
            _ => { egui::CentralPanel::default().frame(dark).show(ctx, |ui| { let w = ui.max_rect().x_range(); bar(ui, self); let r = Rect::from_x_y_ranges(w, ui.available_rect_before_wrap().y_range()); ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| self.grid(ui)); }); }
        }
        self.finish_drag(ctx);
    }
    /// The large picture inside the window.
    fn big(&mut self, ui: &mut egui::Ui) {
        if self.shown.is_empty() && matches!(self.cfg.layout, 3 | 5) && !self.subfolders().is_empty() { self.grid(ui); return; }
        let v = ui.available_rect_before_wrap(); ui.allocate_rect(v, Sense::hover());
        let Some(p) = self.current() else { self.nothing(ui, v); self.full.toggle_zoom = false; self.full.zoom_by = 1.0; return };
        let a = self.one_picture(ui, v.shrink(4.0), &p, true); if a.double_clicked() { self.set_mode(Mode::Full); }
    }
    fn nothing(&self, ui: &egui::Ui, r: Rect) {
        ui.painter().text(r.center() - vec2(0.0, 34.0), Align2::CENTER_CENTER, if self.dir_error.is_some() { ic::WARNING } else { ic::IMAGES }, FontId::proportional(56.0), style::soft(ui));
        let s = if self.loading { t("Reading the folder ...").into() } else if let Some(e) = &self.dir_error { format!("{}\n{e}", t("This folder cannot be opened.")) } else if self.files.is_empty() { t("No pictures in this folder.").to_string() } else { if self.unmeasured() > 0 { t("Checking the focus") } else { t("No picture fits the filter.") }.to_string() };
        ui.painter().text(r.center() + vec2(0.0, 22.0), Align2::CENTER_CENTER, s, FontId::proportional(16.0), style::soft(ui));
    }
    /// Folders that are shown as tiles before the pictures.
    fn subfolders(&self) -> Vec<PathBuf> {
        if !self.cfg.folders || self.cfg.deep || self.loading || self.dir_error.is_some() { return vec![]; } let f = super::Filter { text: String::new(), ..self.filter.clone() }; if f != Default::default() && !self.files.is_empty() { return vec![]; }
        let q = self.filter.text.to_lowercase(); self.dir.as_ref().and_then(|d| self.tree.get(d)).cloned().flatten().unwrap_or_default().into_iter().filter(|p| q.is_empty() || q.split_whitespace().all(|w| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains(w)))).collect()
    }
    fn shape(&self, i: usize) -> f32 { self.at(i).and_then(|f| f.info.as_ref()).filter(|i| i.w > 0 && i.h > 0).map(|i| (i.w as f32 / i.h as f32).clamp(0.4, 3.5)).unwrap_or(1.5) }

    pub fn grid(&mut self, ui: &mut egui::Ui) {
        let dirs = self.subfolders(); let nf = dirs.len(); let all = nf + self.shown.len();
        if all == 0 { let r = ui.available_rect_before_wrap(); self.nothing(ui, r); return; }
        let st = self.cfg.style.min(3); let pad = if st == 3 { 0.0 } else if st == 1 { 5.0 } else { 10.0 }; let foot = if self.cfg.names { 46.0 } else { 26.0 } + if self.cfg.pixels { 17.0 } else { 0.0 }; let side = self.cfg.thumb;
        if st == 3 { self.table_head(ui); }
        let w = ui.available_width() - 14.0;
        // where every item is; the wall has rows with pictures of different width
        let (cols, cw, ch) = match st { 3 => (1, w, 30.0), 2 => { let h = (side * 0.45).clamp(48.0, 150.0); let c = ((w / (h * 1.5 + 250.0)).floor() as usize).max(1); (c, (w - pad) / c as f32 - pad, h) } _ => { let c = ((w - pad) / (side + pad)).floor().max(1.0) as usize; (c, (w - pad) / c as f32 - pad, side * 0.78 + foot) } };
        let (rh, rows) = (ch + pad, all.div_ceil(cols));
        self.wall.clear();
        if st == 1 {
            let want = side * 0.85; let (mut i, mut y) = (0, pad);
            while i < all { let (a, mut s) = (i, 0.0); while i < all { s += if i < nf { 1.25 } else { self.shape(i - nf) }; i += 1; if s * want + pad * (i - a) as f32 >= w - pad { break; } } let h = ((w - pad * (i - a + 1) as f32) / s).min(want * 1.25); let mut x = pad; for k in a..i { let q = h * if k < nf { 1.25 } else { self.shape(k - nf) }; self.wall.push(Rect::from_min_size(pos2(x, y), vec2(q, h))); x += q + pad; } y += h + pad; }
        }
        let wall = std::mem::take(&mut self.wall); let high = wall.last().map(|r| r.bottom() + pad).unwrap_or(rows as f32 * rh + pad);
        let place = |k: usize| if st == 1 { wall[k] } else { Rect::from_min_size(pos2(pad + (k % cols) as f32 * (cw + pad), pad + (k / cols) as f32 * rh), vec2(cw, ch)) };
        if self.cols != cols && st != 1 { self.cols = cols; self.scroll_to = true; }
        let mut o_ = Out { need: vec![], act: None, rate: None }; let mut go = None; let ctx = ui.ctx().clone(); let me = ui.id();
        egui::ScrollArea::vertical().auto_shrink(false).id_salt(("grid", &self.dir, st)).show_viewport(ui, |ui, vp| {
            ui.set_height(high); ui.set_width(w); let o = ui.min_rect().min.to_vec2();
            let (a, b) = if st == 1 { (wall.partition_point(|r| r.bottom() < vp.top()), wall.partition_point(|r| r.top() < vp.bottom())) } else { ((vp.top() / rh).floor().max(0.0) as usize * cols, ((vp.bottom() / rh).ceil() as usize * cols).min(all)) };
            if self.scroll_to && !self.loading && !self.shown.is_empty() { self.scroll_to = false; let r = if self.cur == 0 { place(0).union(place(nf)) } else { place(nf + self.cur) }; let r = if r.height() > vp.height() { place(nf + self.cur) } else { r }; ui.scroll_to_rect(r.expand(pad).translate(o), None); }
            for k in a.min(all)..b { let r = place(k).translate(o); if k < nf { if self.folder_tile(ui, r, &dirs[k], st) { go = Some(dirs[k].clone()); } } else { self.tile(ui, me, k - nf, r, st, foot, &mut o_); } }
            // a little further than what is seen
            for k in b.max(nf)..(b + cols * 3).min(all) { if let Some(f) = self.at(k - nf) { if !self.thumbs.contains_key(&f.path) { o_.need.push(f.path.clone()); } } }
        });
        if st == 1 { self.cols = (all / rows.max(1)).max(1); self.wall = wall; }
        self.need_thumbs(o_.need);
        if let Some((i, n)) = o_.rate { if !self.at(i).is_some_and(|f| self.sel.contains(&f.path)) { self.select(i, Default::default()); } self.rate(Some(n), None); }
        if let Some((i, big)) = o_.act { if big { self.cur = i; self.set_mode(Mode::Full); } else { self.select(i, ctx.input(|i| i.modifiers)); } }
        if let Some(d) = go { self.filter.text.clear(); self.go(d); }
    }
    /// The picture above or below in the wall, where rows have different numbers of pictures.
    pub fn wall_step(&self, down: bool) -> Option<usize> {
        let nf = self.wall.len().checked_sub(self.shown.len())?; if self.cfg.style != 1 || self.wall.is_empty() { return None; } let now = *self.wall.get(nf + self.cur)?;
        let y = if down { self.wall.iter().find(|r| r.top() > now.top() + 1.0)?.top() } else { self.wall.iter().rev().find(|r| r.top() < now.top() - 1.0)?.top() };
        (nf..self.wall.len()).filter(|k| (self.wall[*k].top() - y).abs() < 1.0).min_by(|a, b| (self.wall[*a].center().x - now.center().x).abs().total_cmp(&(self.wall[*b].center().x - now.center().x).abs())).map(|k| k - nf)
    }
    #[allow(clippy::too_many_arguments)]
    fn tile(&mut self, ui: &mut egui::Ui, me: egui::Id, i: usize, r: Rect, st: u8, foot: f32, out: &mut Out) {
        let Some(f) = self.at(i).cloned() else { return };
        let e = ui.interact(r, me.with(&f.path), Sense::click_and_drag()); let on = self.sel.contains(&f.path); let v = ui.visuals().clone(); let p = ui.painter().clone(); let round = if st == 3 { 0.0 } else if st == 1 { 3.0 } else { 10.0 };
        if st != 1 { p.rect_filled(r, round, if on { v.selection.bg_fill.gamma_multiply(0.55) } else if e.hovered() { v.widgets.hovered.bg_fill } else if st == 3 && i % 2 == 0 { v.extreme_bg_color } else { v.panel_fill }); }
        let box_ = match st { 0 => Rect::from_min_max(r.min + vec2(7.0, 7.0), pos2(r.right() - 7.0, r.bottom() - foot)), 1 => r, 2 => Rect::from_min_size(r.min + vec2(6.0, 5.0), vec2((r.height() - 10.0) * 1.5, r.height() - 10.0)), _ => Rect::from_min_size(r.min + vec2(6.0, 2.0), vec2(38.0, r.height() - 4.0)) };
        let tint = if f.stars() == -1 { Color32::from_white_alpha(80) } else { Color32::WHITE };
        match self.thumbs.get(&f.path).map(|x| x.0.is_some()) {
            Some(true) => { let t = self.thumb(&f.path).unwrap(); let s = t.size_vec2(); let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                if st == 1 { // fills its place, cut a little if the shape is not known yet
                    let (a, b) = (r.width() / r.height(), s.x / s.y); let uv = if b > a { Rect::from_center_size(pos2(0.5, 0.5), vec2(a / b, 1.0)) } else { Rect::from_center_size(pos2(0.5, 0.5), vec2(1.0, b / a)) }; p.image(t.id(), r, uv, tint);
                } else { let k = (box_.width() / s.x).min(box_.height() / s.y).min(1.0); p.image(t.id(), Rect::from_center_size(box_.center(), s * k), full, tint); } }
            Some(false) => { p.text(box_.center(), Align2::CENTER_CENTER, ic::IMAGE_BROKEN, FontId::proportional(box_.height().min(30.0) * 0.8), style::soft(ui)); }
            None => { out.need.push(f.path.clone()); if st == 1 { p.rect_filled(r, 0.0, v.panel_fill); } p.text(box_.center(), Align2::CENTER_CENTER, ic::IMAGE, FontId::proportional(box_.height().min(32.0) * 0.8), style::soft(ui).gamma_multiply(0.5)); }
        }
        if (on || i == self.cur) && st != 3 { let w = if i == self.cur { 2.5 } else { 1.5_f32 }; if st == 1 { p.rect_stroke(r, round, Stroke::new(w + 2.0, Color32::from_black_alpha(140)), StrokeKind::Inside); } p.rect_stroke(r, round, Stroke::new(if st == 1 && on { 3.0 } else { w }, v.hyperlink_color), StrokeKind::Inside); }
        if i == self.cur && st == 3 { p.rect_stroke(r.shrink(0.5), 2.0, Stroke::new(1.5_f32, v.hyperlink_color), StrokeKind::Inside); }
        // one line of text that is cut if it is too long
        let line = |s: String, at: egui::Pos2, w: f32, z: f32, c: Color32| { if w < 8.0 { return; } let mut j = egui::text::LayoutJob::simple_singleline(s, FontId::proportional(z), c); j.wrap = egui::text::TextWrapping::truncate_at_width(w); let g = p.layout_job(j); p.galley(pos2(at.x, at.y - g.size().y / 2.0), g, c); };
        let info = f.info.clone().unwrap_or_default(); let px = if info.w > 0 { format!("{} × {}", info.w, info.h) } else { String::new() }; let kind = f.ext.to_uppercase(); let (text, weak) = (v.text_color(), style::soft(ui));
        let sz = 14.0; let mut col = vec![]; // left edge of the stars, their middle
        let (sx, sy) = match st { 0 => (r.left() + 10.0, r.bottom() - 13.0), 1 => (r.left() + 8.0, r.bottom() - 14.0), 2 => (box_.right() + 12.0, r.bottom() - 15.0), _ => { col = self.table_cols(r.width()); (r.left() + col[1], r.center().y) } };
        let sr = Rect::from_min_size(pos2(sx - 2.0, sy - 10.0), vec2(5.0 * sz + 4.0, 20.0)); let hover = e.hover_pos().filter(|q| sr.contains(*q) && r.width() > 110.0).map(|q| (((q.x - sx) / sz) as i8 + 1).clamp(1, 5)); let n = hover.unwrap_or(f.stars());
        let (label, tag) = (f.label(), self.tags.contains(&f.path));
        if st == 1 && (n != 0 || label > 0 || tag || e.hovered()) { let mut m = egui::Mesh::default(); let q = Rect::from_min_max(pos2(r.left(), r.bottom() - 34.0), r.max); for (a, c) in [(q.left_top(), 0), (q.right_top(), 0), (q.left_bottom(), 190), (q.right_bottom(), 190)] { m.colored_vertex(a, Color32::from_black_alpha(c)); } m.add_triangle(0, 1, 2); m.add_triangle(1, 2, 3); p.add(m); }
        if n == -1 { p.text(pos2(sx + 6.0, sy), Align2::CENTER_CENTER, ic::PROHIBIT, FontId::proportional(15.0), Color32::from_rgb(235, 90, 90)); }
        else if n > 0 || e.hovered() { for k in 0..5 { let on = (k as i8) < n; if on || e.hovered() { style::star(&p, pos2(sx + sz * (k as f32 + 0.5), sy), sz - 1.0, on, if on { style::STAR } else if st == 1 { Color32::from_white_alpha(150) } else { weak }); } } }
        let marks = |mut x: f32, y: f32| { if label > 0 { x -= 15.0; style::label_dot(&p, Rect::from_center_size(pos2(x + 5.0, y), vec2(14.0, 14.0)), label); } if tag { p.text(pos2(x - 8.0, y), Align2::CENTER_CENTER, ic::TAG, FontId::proportional(14.0), v.hyperlink_color); } };
        match st {
            0 => {
                p.text(pos2(r.right() - 9.0, sy), Align2::RIGHT_CENTER, &kind, FontId::proportional(11.0), weak); marks(r.right() - 14.0 - kind.len() as f32 * 7.5, sy); let mut y = r.bottom() - 34.0;
                if self.cfg.pixels { line(px, pos2(r.left() + 10.0, y), r.width() - 18.0, 12.0, weak); y -= 17.0; }
                if self.cfg.names { line(f.name.clone(), pos2(r.left() + 10.0, y), r.width() - 18.0, 13.0, text); }
            }
            1 => { marks(r.right() - 10.0, sy); if e.hovered() { e.clone().on_hover_text(format!("{}\n{px}  {kind}", f.name)); } }
            2 => {
                let (x, w) = (box_.right() + 12.0, r.right() - box_.right() - 20.0); line(f.name.clone(), pos2(x, r.top() + 16.0), w, 14.0, text);
                if r.height() > 62.0 { line([meta::date_text(f.when()), px.clone(), kind.clone(), style::bytes(f.size)].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("  ·  "), pos2(x, r.top() + 35.0), w, 12.0, weak); }
                if r.height() > 88.0 { let k = info.words.iter().map(|w| format!("#{w}")).collect::<Vec<_>>().join(" "); line(if k.is_empty() { style::shot_line(&info) } else { k }, pos2(x, r.top() + 53.0), w, 12.0, weak); } marks(r.right() - 10.0, sy);
            }
            _ => {
                let c = |k: usize| (r.left() + col[k], col.get(k + 1).copied().unwrap_or(r.width()) - col[k] - 10.0);
                let y = r.center().y; line(f.name.clone(), pos2(r.left() + 52.0, y), col[1] - 62.0, 13.5, text); let (x, _) = c(2); marks(x + 34.0, y);
                for (k, s) in [(3, meta::date_text(f.when())), (4, px), (5, style::bytes(f.size)), (6, kind), (7, { let mut s = style::shot_line(&info); for w in &info.words { s += &format!("  #{w}"); } s.trim().to_string() })] { if k < col.len() { let (x, w) = c(k); line(s, pos2(x, y), w, 13.0, weak); } }
            }
        }
        if e.clicked() || e.secondary_clicked() { if let (Some(n), true) = (hover, e.clicked()) { out.rate = Some((i, if f.stars() == n { 0 } else { n })); } else if e.clicked() || !on { out.act = Some((i, false)); } }
        if e.double_clicked() && hover.is_none() { out.act = Some((i, true)); }
        if e.drag_started_by(egui::PointerButton::Primary) { self.drag = Some(if on { self.targets() } else { vec![f.path.clone()] }); }
        if self.drag.is_some() && !self.cfg.deep { if let Some(q) = ui.input(|i| i.pointer.hover_pos()).filter(|q| r.expand(5.0).contains(*q) && ui.clip_rect().contains(*q)) { let line = st >= 2 && self.cols == 1; let after = if line { q.y > r.center().y } else { q.x > r.center().x }; self.drop_to = Some(Drop::Before(i + after as usize)); let s = Stroke::new(4.0_f32, v.hyperlink_color); let p = ui.painter(); if line { let y = if after { r.bottom() } else { r.top() }; p.hline(r.x_range(), y, s); } else { let x = if after { r.right() + 4.0 } else { r.left() - 4.0 }; p.vline(x, r.y_range(), s); } } }
        e.context_menu(|ui| self.picture_menu(ui));
    }
    pub fn picture_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(250.0); ui.menu_button(format!("{}   {}", ic::STAR, t("Rating")), |ui| self.rating_menu(ui));
        if self.mode == Mode::Browse && item(ui, ic::ARROWS_OUT, t("Full screen"), "Enter") { self.set_mode(Mode::Full); } if item(ui, ic::COLUMNS, t("Compare"), "C") { self.start_compare(); }
        ui.separator(); self.file_items(ui, true); ui.menu_button(format!("{}   {}", ic::SPARKLE, t("Create")), |ui| self.create_menu(ui)); ui.menu_button(format!("{}   {}", ic::WRENCH, t("Tools")), |ui| self.tools_menu(ui));
    }

    // ---------- table ----------
    /// Left edge of every column: name, stars, label, date, pixels, size, kind, camera. Few of them if there is little room.
    fn table_cols(&self, w: f32) -> Vec<f32> {
        let wide = [84.0, 52.0, 138.0, 108.0, 82.0, 58.0, 300.0]; let mut n = wide.len(); while n > 1 && wide[..n].iter().sum::<f32>() + 230.0 > w { n -= 1; }
        let mut x = w - wide[..n].iter().sum::<f32>(); let mut v = vec![0.0]; for k in wide.iter().take(n) { v.push(x); x += k; } v
    }
    fn table_head(&mut self, ui: &mut egui::Ui) {
        let w = ui.available_width() - 14.0; let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover()); ui.painter().rect_filled(r, 0.0, ui.visuals().panel_fill); let c = self.table_cols(w); let mut new = None;
        for (k, (n, s)) in [(t("Name"), Some(Sort::Name)), (t("Stars"), Some(Sort::Stars)), ("", None), (t("Date taken"), Some(Sort::Taken)), (t("Pixels"), Some(Sort::Pixels)), (t("File size"), Some(Sort::Size)), (t("Kind"), Some(Sort::Kind)), (t("Camera"), None)].into_iter().enumerate() {
            let Some(x) = c.get(k) else { break }; let q = Rect::from_min_max(pos2(r.left() + x, r.top()), pos2(r.left() + c.get(k + 1).copied().unwrap_or(w), r.bottom())); let a = ui.interact(q, ui.id().with(("head", k)), Sense::click()); let on = s == Some(self.cfg.sort);
            if a.hovered() && s.is_some() { ui.painter().rect_filled(q, 4.0, ui.visuals().widgets.hovered.bg_fill); }
            let g = if on { format!("{n} {}", if self.cfg.desc { ic::CARET_DOWN } else { ic::CARET_UP }) } else { n.to_string() }; ui.painter().with_clip_rect(q).text(q.left_center() + vec2(if k == 0 { 52.0 } else { 0.0 }, 0.0), Align2::LEFT_CENTER, g, FontId::proportional(12.5), if on { ui.visuals().hyperlink_color } else { style::soft(ui) });
            if a.clicked() { if let Some(s) = s { new = Some((s, on && !self.cfg.desc)); } }
        }
        if let Some((s, d)) = new { self.cfg.sort = s; self.cfg.desc = d; self.refilter(); self.scroll_to = true; }
    }

    // ---------- folders as tiles ----------
    fn folder_tile(&mut self, ui: &mut egui::Ui, r: Rect, d: &Path, st: u8) -> bool {
        let a = ui.interact(r, ui.id().with(("dir", d)), Sense::click()); let v = ui.visuals().clone(); let p = ui.painter().clone(); let n = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let over = self.drag.is_some() && ui.input(|i| i.pointer.hover_pos()).is_some_and(|q| r.contains(q)); if over { self.drop_to = Some(Drop::Folder(d.into())); }
        p.rect_filled(r, if st == 3 { 0.0 } else { 10.0 }, if over { v.selection.bg_fill } else if a.hovered() { v.widgets.hovered.bg_fill } else { v.panel_fill });
        let cover = match self.covers.get(d) { Some(Some(c)) => Some(c.clone()), Some(None) => None, None => { if self.cover_busy < 3 && st < 3 { self.cover_busy += 1; self.covers.insert(d.into(), None); let (q, k, s, ctx) = (d.to_path_buf(), d.to_path_buf(), self.work.store.clone(), ui.ctx().clone()); self.work.later(move || cover(&q, &s), move |a, (v, n)| { a.cover_busy -= 1; let v = v.into_iter().map(|p| ctx.load_texture("cover", egui::ColorImage::from_rgba_unmultiplied([p.w, p.h], &p.px), super::view::smooth())).collect(); a.covers.insert(k, Some((v, n))); }); } None } };
        let line = |s: String, at: egui::Pos2, w: f32, z: f32, c: Color32| { let mut j = egui::text::LayoutJob::simple_singleline(s, FontId::proportional(z), c); j.wrap = egui::text::TextWrapping::truncate_at_width(w.max(10.0)); let g = p.layout_job(j); p.galley(pos2(at.x, at.y - g.size().y / 2.0), g, c); };
        let count = cover.as_ref().filter(|c| c.1 > 0).map(|c| format!("{} {}", ic::IMAGE, c.1)).unwrap_or_default();
        if st == 3 { p.text(pos2(r.left() + 25.0, r.center().y), Align2::CENTER_CENTER, ic::FOLDER, FontId::proportional(20.0), v.hyperlink_color); line(n, pos2(r.left() + 52.0, r.center().y), r.width() - 70.0, 13.5, v.text_color()); }
        else {
            let area = if st == 2 { Rect::from_min_size(r.min + vec2(6.0, 5.0), vec2((r.height() - 10.0) * 1.5, r.height() - 10.0)) } else { Rect::from_min_max(r.min + vec2(10.0, 8.0), pos2(r.right() - 10.0, r.bottom() - 46.0)) };
            // a folder: a tab, the back, and pictures that look out
            let (w, h) = (area.width().min(area.height() * 1.45), area.height()); let b = Rect::from_center_size(area.center(), vec2(w, h)); let tone = Color32::from_rgb(196, 152, 68); let back = tone.gamma_multiply(0.8);
            p.rect_filled(Rect::from_min_size(b.min, vec2(w * 0.4, h * 0.3)), h * 0.06, back); let body = Rect::from_min_max(b.min + vec2(0.0, h * 0.11), b.max); p.rect_filled(body, h * 0.06, tone);
            if let Some((l, _)) = &cover { let q = body.shrink(h * 0.055); let g = h * 0.025; let spots = match l.len() { 0 => vec![], 1 => vec![q], 2 => vec![Rect::from_min_max(q.min, pos2(q.center().x - g / 2.0, q.bottom())), Rect::from_min_max(pos2(q.center().x + g / 2.0, q.top()), q.max)], _ => { let x = q.left() + q.width() * 0.62; vec![Rect::from_min_max(q.min, pos2(x - g, q.bottom())), Rect::from_min_max(pos2(x, q.top()), pos2(q.right(), q.center().y - g / 2.0)), Rect::from_min_max(pos2(x, q.center().y + g / 2.0), q.max)] } };
                for (t, q) in l.iter().zip(spots) { let s = t.size_vec2(); let (a, b) = (q.width() / q.height(), s.x / s.y); let uv = if b > a { Rect::from_center_size(pos2(0.5, 0.5), vec2(a / b, 1.0)) } else { Rect::from_center_size(pos2(0.5, 0.5), vec2(1.0, b / a)) }; p.image(t.id(), q, uv, Color32::WHITE); } }
            let (x, w) = if st == 2 { (area.right() + 12.0, r.right() - area.right() - 20.0) } else { (r.left() + 10.0, r.width() - 18.0) }; let y = if st == 2 { r.top() + 16.0 } else { r.bottom() - 32.0 };
            line(n, pos2(x, y), w, if st == 2 { 14.0 } else { 13.0 }, v.text_color()); line(count, pos2(x, y + 18.0), w, 11.5, style::soft(ui));
        }
        let q = d.to_path_buf(); a.context_menu(|ui| self.folder_menu(ui, &q)); a.double_clicked()
    }
    pub fn folder_menu(&mut self, ui: &mut egui::Ui, q: &Path) {
        ui.set_min_width(240.0); let q = q.to_path_buf(); let has = self.cfg.favs.contains(&q); let drive = q.parent().is_none();
        if item(ui, ic::FOLDER_OPEN, t("Open"), "") { self.go(q.clone()); }
        if item(ui, ic::BOOKMARK_SIMPLE, if has { t("Remove this folder from the favorites") } else { t("Add this folder to the favorites") }, "") { if has { self.cfg.favs.retain(|x| *x != q); } else { self.cfg.favs.push(q.clone()); } }
        if item(ui, ic::HOUSE, t("Start with this folder"), "") { self.cfg.start = Some(q.clone()); self.say(format!("{}: {}", t("Start with this folder"), q.display())); }
        ui.separator();
        if item(ui, ic::FOLDER_PLUS, t("New folder"), "") { self.dlg = Some(Dialog::Name(q.clone(), t("New folder").into(), false)); }
        if self.can_paste() && item(ui, ic::CLIPBOARD, t("Paste"), "Ctrl+V") { self.paste_into(q.clone()); }
        if !drive { if item(ui, ic::PENCIL_SIMPLE, t("Rename"), "") { let n = q.file_name().unwrap_or_default().to_string_lossy().into_owned(); self.dlg = Some(Dialog::More(More::FolderName(q.clone(), n))); } if item(ui, ic::TRASH, t("Delete"), "") { self.dlg = Some(Dialog::More(More::FolderDelete(q.clone()))); } }
        if item(ui, ic::FOLDER_SIMPLE, t("Show in the file manager"), "") { let _ = crate::sys::open(q.as_os_str()); }
    }

    // ---------- moving with the mouse ----------
    fn finish_drag(&mut self, ctx: &egui::Context) {
        let Some(v) = &self.drag else { self.drop_to = None; return };
        let (up, at, esc) = ctx.input(|i| (!i.pointer.any_down(), i.pointer.hover_pos(), i.key_pressed(egui::Key::Escape)));
        if let Some(q) = at { let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::new("drag"))); let n = if v.len() == 1 { v[0].file_name().unwrap_or_default().to_string_lossy().into_owned() } else { format!("{} {}", v.len(), t("pictures")) }; let s = match &self.drop_to { Some(Drop::Folder(d)) => format!("{n}  {}  {}", ic::ARROW_RIGHT, d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| d.display().to_string())), _ => n }; let g = p.layout_no_wrap(s, FontId::proportional(14.0), Color32::WHITE); let b = Rect::from_min_size(q + vec2(14.0, 10.0), g.size() + vec2(20.0, 12.0)); p.rect_filled(b, 8.0, Color32::from_black_alpha(215)); p.galley(b.min + vec2(10.0, 6.0), g, Color32::WHITE); }
        ctx.request_repaint(); if !up && !esc { self.drop_to = None; return; }
        let v = self.drag.take().unwrap_or_default(); let to = self.drop_to.take(); if esc { return; }
        match to { Some(Drop::Folder(d)) => if self.dir.as_ref() != Some(&d) || v.iter().any(|p| p.parent() != Some(&d)) { self.dlg = Some(Dialog::More(More::Drop(v, d))); }, Some(Drop::Before(k)) => self.own_order(v, k), None => {} }
    }
    /// Puts files before number k and remembers the user's own order of this folder.
    pub fn own_order(&mut self, v: Vec<PathBuf>, k: usize) {
        let Some(d) = self.dir.clone() else { return }; let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let now: Vec<PathBuf> = self.shown.iter().map(|i| self.files[*i].path.clone()).collect(); let new = moved(&now, &v, k); if new == now { return; }
        let seen: HashSet<&PathBuf> = new.iter().collect(); let mut l: Vec<String> = new.iter().map(|p| name(p)).collect(); l.extend(self.files.iter().filter(|f| !seen.contains(&f.path)).map(|f| f.name.clone()));
        self.work.store.put_own(&d, Some(&l)); self.own = l.into_iter().enumerate().map(|(i, n)| (n, i)).collect(); self.cfg.sort = Sort::Own; self.cfg.desc = false; self.refilter(); self.say(t("Your own order is remembered for this folder."));
    }
    pub fn forget_order(&mut self) { if let Some(d) = &self.dir { self.work.store.put_own(d, None); } self.own.clear(); self.cfg.sort = Sort::Name; self.refilter(); }
    /// Another mixed order each time.
    pub fn shuffle(&mut self) { self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64 | 1).unwrap_or(1)); self.cfg.sort = Sort::Mixed; self.refilter(); self.scroll_to = true; }

    // ---------- menus ----------
    pub fn layout_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(270.0); for (n, (i, s)) in layouts().into_iter().enumerate() { let on = self.cfg.layout == n as u8; if item(ui, if on { ic::CHECK } else { i }, s, if n == 5 { "Ctrl+Enter" } else { "" }) { self.set_layout(n as u8); } }
        ui.label(RichText::new(format!("F6: {}", t("Next layout"))).small().weak()); ui.separator(); for (n, (i, s)) in styles().into_iter().enumerate() { let on = self.cfg.style == n as u8; if item(ui, if on { ic::CHECK } else { i }, s, "") { self.cfg.style = n as u8; self.scroll_to = true; } }
        ui.separator(); ui.checkbox(&mut self.cfg.folders, t("Folders between the pictures")); ui.checkbox(&mut self.cfg.names, t("Names under thumbnails")); ui.checkbox(&mut self.cfg.pixels, t("Size in pixels under thumbnails"));
    }
    pub fn focus_menu(&mut self, ui: &mut egui::Ui) {
        ui.set_min_width(260.0); for (n, s) in [(0, t("Off")), (1, t("Where the camera focused")), (2, t("Also mark all sharp places"))] { if ui.radio(self.sharp_mode == n, s).clicked() { self.sharp_mode = n; if n > 0 && self.mode == Mode::Browse && !self.has_big() { self.set_mode(Mode::Full); } } }
        ui.separator(); ui.label(style::bold(t("Show the focus as")).small()); let c = &mut self.cfg; for (n, s) in [(0, t("Area (the camera's frame)")), (1, t("Point (a small cross)")), (2, t("Area and point"))] { ui.radio_value(&mut c.mark_spot, n, s); }
        ui.separator(); ui.checkbox(&mut c.mark_subject, t("Frame around the bird, animal or person")); ui.checkbox(&mut c.mark_text, t("Text with the result"));
    }
}
/// The list with some files moved before number k.
fn moved(now: &[PathBuf], v: &[PathBuf], k: usize) -> Vec<PathBuf> { let s: HashSet<&PathBuf> = v.iter().collect(); let mut o: Vec<PathBuf> = now[..k.min(now.len())].iter().filter(|p| !s.contains(p)).cloned().collect(); o.extend(now.iter().filter(|p| s.contains(p)).cloned()); o.extend(now[k.min(now.len())..].iter().filter(|p| !s.contains(p)).cloned()); o }
/// Up to three pictures of a folder, or of the first folder in it that has some.
fn cover(d: &Path, st: &crate::store::Store) -> (Vec<decode::Pic>, usize) {
    let list = |d: &Path| { let (mut p, mut k) = (vec![], vec![]); if let Ok(r) = std::fs::read_dir(d) { for e in r.flatten().take(20_000) { let q = e.path(); if decode::is_picture(&q) { p.push(q); } else if e.file_type().is_ok_and(|t| t.is_dir()) { k.push(q); } } } p.sort(); k.sort(); (p, k) };
    let (mut v, k) = list(d); let n = v.len(); if v.is_empty() { for q in k.iter().take(12) { v = list(q).0; if !v.is_empty() { break; } } }
    let all = v.len(); let pick: Vec<PathBuf> = if all <= 3 { v } else { [0, all / 2, all - 1].iter().map(|i| v[*i].clone()).collect() };
    let l = pick.iter().filter_map(|p| { let f = super::work::File::read(p)?; let k = f.key(); if let Some(s) = st.thumb(&k).and_then(|j| decode::open_bytes(&j, "jpg", 0, false).ok()) { return Some(s.pic); } let p = decode::thumbnail(p, super::work::THUMB).ok()?.0; if let Ok(j) = crate::save::jpeg(&p, 86) { st.put_thumb(&k, &j); } Some(p) }).collect(); (l, n)
}
#[cfg(test)]
#[test]
fn files_move_in_the_list() { let l = |s: &str| s.chars().map(|c| PathBuf::from(c.to_string())).collect::<Vec<_>>(); assert_eq!(moved(&l("abcde"), &l("d"), 1), l("adbce")); assert_eq!(moved(&l("abcde"), &l("ab"), 4), l("cdabe")); assert_eq!(moved(&l("abc"), &l("a"), 3), l("bca")); assert_eq!(moved(&l("abc"), &l("b"), 2), l("abc")); }
