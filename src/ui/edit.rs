//! The editor: every tool shows its result at once on a smaller copy, and changes all pixels when applied.
use super::{style::{self, ic}, view::{self, Cam, Tiles}, App, Mode};
use crate::{decode::{self, Pic}, edit::{self as e, Adjust, Effect, Shape}, lang::t, meta, save::{self, SaveOpt}};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle};
use std::{path::PathBuf, sync::Arc};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool { None, Crop, Size, Turn, Light, Curves, Sharp, Effects, Heal, Stamp, Eye, Draw, Text, Hide, Frame, Mark }

/// One change. The same code makes the quick preview and the final picture.
#[derive(Clone, PartialEq)]
pub enum Op { Orient(u8), Turn(f32, bool), Crop(Rect), Size(usize, usize), Adjust(Adjust), Curves([Vec<(f32, f32)>; 4]), Sharp(f32, f32), Blur(f32), Effect(Effect, f32), Auto(bool), Frame(f32, [u8; 3], bool, bool), Mark(String, Option<PathBuf>, usize, f32, f32, [u8; 3]) }

/// `k` is the size of the copy compared with the original.
fn run(o: &Op, p: &Pic, k: f32) -> Pic {
    match o {
        Op::Orient(x) => p.clone().oriented(*x), Op::Turn(d, cut) => e::rotate(p, *d, *cut, [255; 4]),
        Op::Crop(r) => e::crop(p, (r.left() * k).max(0.0) as usize, (r.top() * k).max(0.0) as usize, (r.width() * k).round() as usize, (r.height() * k).round() as usize),
        Op::Size(w, h) => p.resized(*w, *h), Op::Adjust(a) => e::adjust(p, a), Op::Curves(c) => e::curves(p, c),
        Op::Sharp(a, r) => e::sharpen(p, *a, r * k), Op::Blur(r) => e::blur(p, r * k), Op::Effect(x, s) => e::effect(p, *x, *s), Op::Auto(c) => e::auto(p, *c),
        Op::Frame(w, c, l, s) => e::frame(p, (p.w.max(p.h) as f32 * w / 100.0) as usize, [c[0], c[1], c[2], 255], *l, *s),
        Op::Mark(s, f, pos, size, al, c) => {
            let mut q = p.clone(); let long = p.w.max(p.h) as f32; let m = (long * 0.02) as usize;
            if !s.trim().is_empty() { let x = e::text(s, long * size / 100.0, [c[0], c[1], c[2], 255], true, true); let (a, b) = e::place(&q, &x, *pos, m); e::paste(&mut q, &x, a, b, *al); }
            if let Some(f) = f { if let Ok(x) = decode::open(f, 0, false) { let x = x.pic; let w = (long * size / 100.0 * 4.0) as usize; let x = x.resized(w, w * x.h / x.w.max(1)); let (a, b) = e::place(&q, &x, *pos, m); e::paste(&mut q, &x, a, b, *al); } }
            q
        }
    }
}

pub struct Editor {
    pub path: PathBuf, pub tool: Tool, tiles: Option<Tiles>, small: Arc<Pic>, small_tex: Option<TextureHandle>, stale: bool, preview: Option<(Op, TextureHandle, [usize; 2])>, hist: Box<e::Hist>,
    undo: Vec<Arc<Pic>>, redo: Vec<Arc<Pic>>, version: i64, saved: i64, busy: bool, cam: Cam, before: bool,
    crop: Rect, ratio: (f32, f32), grab: Option<(u8, Pos2, Rect)>, size: (usize, usize), lock: bool, percent: f32, turn: f32, cut: bool, light: Adjust, curves: [Vec<(f32, f32)>; 4], channel: usize, point: Option<usize>,
    sharp: f32, radius: f32, blur: f32, effect: Effect, strength: f32, brush: f32, source: Option<Pos2>, offset: Option<egui::Vec2>, last: Option<Pos2>, shape: Shape, line: f32, color: [u8; 3], fill: bool, pts: Vec<(f32, f32)>,
    text: String, text_size: f32, bold: bool, shadow: bool, at: Option<Pos2>, text_tex: Option<(String, TextureHandle)>, frame: f32, frame_color: [u8; 3], frame_line: bool, frame_shadow: bool, mark: String, mark_file: Option<PathBuf>, mark_pos: usize, mark_size: f32, mark_al: f32, mark_color: [u8; 3],
}
const FLAT: fn() -> [Vec<(f32, f32)>; 4] = || std::array::from_fn(|_| vec![(0.0, 0.0), (1.0, 1.0)]);
impl Editor {
    pub fn new(path: PathBuf) -> Editor { Editor { path, tool: Tool::None, tiles: None, small: Default::default(), small_tex: None, stale: true, preview: None, hist: Box::new([[0; 256]; 4]), undo: vec![], redo: vec![], version: 0, saved: 0, busy: true, cam: Cam::default(), before: false, crop: Rect::NOTHING, ratio: (0.0, 0.0), grab: None, size: (0, 0), lock: true, percent: 100.0, turn: 0.0, cut: true, light: Adjust::default(), curves: FLAT(), channel: 0, point: None, sharp: 60.0, radius: 1.0, blur: 0.0, effect: Effect::Gray, strength: 1.0, brush: 40.0, source: None, offset: None, last: None, shape: Shape::Arrow, line: 8.0, color: [230, 60, 50], fill: false, pts: vec![], text: String::new(), text_size: 5.0, bold: true, shadow: true, at: None, text_tex: None, frame: 4.0, frame_color: [255; 3], frame_line: false, frame_shadow: false, mark: String::new(), mark_file: None, mark_pos: 8, mark_size: 4.0, mark_al: 0.7, mark_color: [255; 3] } }
    pub fn loaded(&mut self, p: Pic) { self.busy = false; self.brush = (p.w.max(p.h) as f32 / 90.0).max(6.0); self.line = (p.w.max(p.h) as f32 / 350.0).max(2.0); self.tiles = Some(Tiles::new(Arc::new(p))); self.fresh(); }
    pub fn dirty(&self) -> bool { self.version != self.saved }
    fn pic(&self) -> Option<Arc<Pic>> { self.tiles.as_ref().map(|t| t.pic.clone()) }
    fn fresh(&mut self) { self.stale = true; self.preview = None; let Some(p) = self.pic() else { return }; self.crop = Rect::from_min_size(Pos2::ZERO, vec2(p.w as f32, p.h as f32)).shrink2(vec2(p.w as f32 * 0.08, p.h as f32 * 0.08)); self.size = (p.w, p.h); self.percent = 100.0; self.source = None; self.at = None; self.pts.clear(); if self.ratio.0 > 0.0 { self.fit_ratio(); } }
    fn remember(&mut self) { let Some(p) = self.pic() else { return }; self.undo.push(p); self.redo.clear(); self.version += 1; let mut n = 0; let keep = self.undo.iter().rev().take_while(|p| { n += p.px.len(); n < 1_600_000_000 }).count().max(1); let d = self.undo.len() - keep; self.undo.drain(..d); }
    fn set(&mut self, p: Pic) { self.remember(); let same = self.pic().is_some_and(|q| (q.w, q.h) == (p.w, p.h)); self.tiles = Some(Tiles::new(Arc::new(p))); self.light = Adjust::default(); self.curves = FLAT(); self.turn = 0.0; self.blur = 0.0; self.busy = false; self.fresh(); if !same { self.cam = Cam::default(); } }
    fn back(&mut self, redo: bool) { let Some(now) = self.pic() else { return }; let (a, b) = if redo { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) }; if let Some(p) = a.pop() { b.push(now); self.version += if redo { 1 } else { -1 }; self.tiles = Some(Tiles::new(p)); self.fresh(); } }
    fn fit_ratio(&mut self) { let Some(p) = self.pic() else { return }; let (w, h) = (p.w as f32, p.h as f32); let (a, b) = self.ratio; if a <= 0.0 { return; } let k = (w / a).min(h / b) * 0.92; self.crop = Rect::from_center_size(pos2(w / 2.0, h / 2.0), vec2(a * k, b * k)); }
    /// The change that the open tool would make now.
    fn op(&self) -> Option<Op> {
        match self.tool {
            Tool::Turn if self.turn != 0.0 => Some(Op::Turn(self.turn, self.cut)), Tool::Light if self.light != Adjust::default() => Some(Op::Adjust(self.light)), Tool::Curves if self.curves != FLAT() => Some(Op::Curves(self.curves.clone())),
            Tool::Sharp if self.blur > 0.0 => Some(Op::Blur(self.blur)), Tool::Sharp if self.sharp > 0.0 => Some(Op::Sharp(self.sharp, self.radius)), Tool::Effects => Some(Op::Effect(self.effect, self.strength)),
            Tool::Frame => Some(Op::Frame(self.frame, self.frame_color, self.frame_line, self.frame_shadow)), Tool::Mark if !self.mark.trim().is_empty() || self.mark_file.is_some() => Some(Op::Mark(self.mark.clone(), self.mark_file.clone(), self.mark_pos, self.mark_size, self.mark_al, self.mark_color)), _ => None,
        }
    }
}
fn slide(ui: &mut egui::Ui, name: &str, v: &mut f32, r: std::ops::RangeInclusive<f32>, zero: f32) {
    ui.horizontal(|ui| { let a = ui.add(egui::Label::new(name).truncate().sense(Sense::click())); if a.on_hover_text(t("Double-click sets it back")).double_clicked() { *v = zero; } ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add(egui::DragValue::new(v).range(r.clone()).max_decimals(1).speed(0.5)); }); });
    ui.spacing_mut().slider_width = ui.available_width() - 4.0; ui.add(egui::Slider::new(v, r).show_value(false));
}
pub fn colour(ui: &mut egui::Ui, c: &mut [u8; 3]) { ui.color_edit_button_srgb(c); for k in [[255u8, 255, 255], [0, 0, 0], [230, 60, 50], [255, 200, 40], [40, 150, 90], [40, 110, 230]] { let (r, a) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click()); ui.painter().rect_filled(r, 5.0, Color32::from_rgb(k[0], k[1], k[2])); ui.painter().rect_stroke(r, 5.0, Stroke::new(1.0_f32, Color32::GRAY), StrokeKind::Inside); if a.clicked() { *c = k; } } }
/// Nine fields to choose a corner, an edge or the middle.
pub fn nine(ui: &mut egui::Ui, v: &mut usize) { let (r, a) = ui.allocate_exact_size(vec2(96.0, 72.0), Sense::click()); for i in 0..9 { let q = Rect::from_min_size(r.min + vec2((i % 3) as f32 * 32.0, (i / 3) as f32 * 24.0), vec2(30.0, 22.0)); ui.painter().rect_filled(q, 4.0, if i == *v { style::accent(ui) } else { ui.visuals().widgets.inactive.bg_fill }); if a.clicked() && a.interact_pointer_pos().is_some_and(|p| q.contains(p)) { *v = i; } } }
pub fn effect_name(x: Effect) -> &'static str { match x { Effect::Gray => t("Black and white"), Effect::Sepia => t("Sepia"), Effect::Negative => t("Negative"), Effect::Oil => t("Oil painting"), Effect::Sketch => t("Pencil drawing"), Effect::Emboss => t("Relief"), Effect::Poster => t("Few colors"), Effect::Mosaic => t("Mosaic"), Effect::Vignette => t("Dark corners"), Effect::Soft => t("Soft glow"), Effect::Old => t("Old photo"), Effect::Lens => t("Lens") } }

impl App {
    fn apply(&mut self, o: Op) { let Some(ed) = &mut self.edit else { return }; let Some(p) = ed.pic() else { return }; if ed.busy { return; } ed.busy = true; self.work.later(move || run(&o, &p, 1.0), |a, p| if let Some(e) = &mut a.edit { e.set(p); }); }
    pub fn close_edit(&mut self, force: bool) { if !force && self.edit.as_ref().is_some_and(|e| e.dirty()) { self.dlg = Some(super::dialogs::Dialog::Unsaved(false)); return; } self.edit = None; self.mode = if self.came_from == Mode::Full { Mode::Full } else { Mode::Browse }; self.scroll_to = true; }
    pub fn save_edit(&mut self, to: PathBuf, o: SaveOpt, close: bool) {
        let Some(ed) = &mut self.edit else { return }; let Some(p) = ed.pic() else { return }; if ed.busy { return; } ed.busy = true; let from = ed.path.clone(); let v = ed.version; self.writing += 1;
        self.work.later(move || { let r = save::write(&p, &to, &o, Some(&from)); (r, to) }, move |a, (r, to)| { a.writing -= 1; if let Some(e) = &mut a.edit { e.busy = false; if r.is_ok() { e.saved = v; } } match r { Ok(()) => { a.say(format!("{}: {}", t("Saved"), to.file_name().unwrap_or_default().to_string_lossy())); a.touched(&to); a.refilter(); if close { a.close_edit(true); } } Err(e) => a.fail(format!("{} {e}", t("Could not save."))) } });
    }
    pub fn edit_view(&mut self, ctx: &egui::Context) {
        if self.edit.is_none() { self.mode = Mode::Browse; return; }
        let mut do_: Option<Op> = None; let mut close = false; let mut save_as = false; let mut save_now = false; let mut crop_file = false;
        { // keys
            let ed = self.edit.as_mut().unwrap(); let free = self.dlg.is_none();
            if free && !ed.busy { let z = |m, k| ctx.input_mut(|i| i.consume_key(m, k)); use egui::Modifiers as M; if z(M::COMMAND | M::SHIFT, Key::Z) || z(M::COMMAND, Key::Y) { ed.back(true); } else if z(M::COMMAND, Key::Z) { ed.back(false); } if z(M::COMMAND | M::SHIFT, Key::S) { save_as = true; } else if z(M::COMMAND, Key::S) { save_now = true; }
                if !ctx.wants_keyboard_input() { if z(M::NONE, Key::Escape) { if ed.tool != Tool::None { ed.tool = Tool::None; ed.preview = None; } else { close = true; } } if z(M::NONE, Key::Enter) { if ed.tool == Tool::Crop { do_ = Some(Op::Crop(ed.crop)); } else { do_ = ed.op(); } } if z(M::NONE, Key::A) { if ed.cam.zoom.is_some() { ed.cam = Cam::default(); } else { ed.cam.zoom = Some(1.0); } } if z(M::NONE, Key::OpenBracket) { ed.brush = (ed.brush * 0.85).max(2.0); } if z(M::NONE, Key::CloseBracket) { ed.brush = (ed.brush * 1.18).min(2000.0); } ed.before = ctx.input(|i| i.key_down(Key::Space)); } }
        }
        let ed = self.edit.as_mut().unwrap(); let raw = !save::FORMATS.contains(&decode::ext(&ed.path).as_str()) && !decode::is_jpeg(&ed.path);
        egui::TopBottomPanel::top("ed-top").frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(12, 7))).show(ctx, |ui| ui.horizontal(|ui| {
            if ui.button(format!("{}  {}", ic::ARROW_LEFT, t("Back"))).clicked() { close = true; } ui.separator();
            ui.add_enabled_ui(!ed.undo.is_empty() && !ed.busy, |ui| if style::icon(ui, ic::ARROW_U_UP_LEFT, t("Undo (Ctrl+Z)"), false).clicked() { ed.back(false); }); ui.add_enabled_ui(!ed.redo.is_empty() && !ed.busy, |ui| if style::icon(ui, ic::ARROW_U_UP_RIGHT, t("Redo (Ctrl+Y)"), false).clicked() { ed.back(true); });
            let b = style::icon(ui, ic::EYE, t("Hold to see it without the open tool (Space)"), false); if b.is_pointer_button_down_on() { ed.before = true; }
            ui.separator(); if style::icon(ui, ic::MAGNIFYING_GLASS_MINUS, t("Smaller"), false).clicked() { let z = ed.cam.zoom.unwrap_or(0.5); ed.cam.zoom = Some(z * 0.8); } if style::icon(ui, ic::MAGNIFYING_GLASS_PLUS, t("Larger"), false).clicked() { let z = ed.cam.zoom.unwrap_or(0.4); ed.cam.zoom = Some((z * 1.25).min(16.0)); } if style::icon(ui, ic::FRAME_CORNERS, t("All pixels or whole picture (A)"), ed.cam.zoom.is_some()).clicked() { ed.cam = if ed.cam.zoom.is_some() { Cam::default() } else { Cam { zoom: Some(1.0), ..Default::default() } }; }
            if let Some(p) = ed.pic() { ui.label(RichText::new(format!("{} × {}", p.w, p.h)).weak()); } if ed.busy { ui.spinner(); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.add_enabled_ui(!ed.busy, |ui| { if ui.button(t("Save as ...")).clicked() { save_as = true; } if style::primary(ui, t("Save")).clicked() { save_now = true; } }); let n = ed.path.file_name().unwrap_or_default().to_string_lossy().into_owned(); ui.add(egui::Label::new(style::bold(if ed.dirty() { format!("{n} *") } else { n })).truncate()); });
        }));
        egui::SidePanel::left("ed-tools").exact_width(318.0).resizable(false).show(ctx, |ui| { ui.add_space(6.0); egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let list = [(Tool::Crop, ic::CROP, t("Crop")), (Tool::Size, ic::ARROWS_OUT_SIMPLE, t("Size")), (Tool::Turn, ic::ARROW_CLOCKWISE, t("Turn")), (Tool::Light, ic::SUN, t("Light")), (Tool::Curves, ic::CHART_LINE, t("Curves")), (Tool::Sharp, ic::DIAMOND, t("Sharpen")), (Tool::Effects, ic::SPARKLE, t("Effects")), (Tool::Heal, ic::BANDAIDS, t("Heal")), (Tool::Stamp, ic::STAMP, t("Clone")), (Tool::Eye, ic::EYE, t("Red eyes")), (Tool::Draw, ic::PENCIL_SIMPLE, t("Draw")), (Tool::Text, ic::TEXT_AA, t("Text")), (Tool::Hide, ic::EYE_SLASH, t("Hide")), (Tool::Frame, ic::FRAME_CORNERS, t("Frame")), (Tool::Mark, ic::COPYRIGHT, t("Watermark"))];
            ui.add_enabled_ui(!ed.busy, |ui| {
            egui::Grid::new("tools").spacing([6.0, 6.0]).show(ui, |ui| for (i, (k, icn, n)) in list.into_iter().enumerate() {
                let (r, a) = ui.allocate_exact_size(vec2(94.0, 56.0), Sense::click()); let on = ed.tool == k; let v = ui.visuals(); let c = if on { Color32::WHITE } else { v.text_color() };
                ui.painter().rect_filled(r, 9.0, if on { v.selection.bg_fill } else if a.hovered() { v.widgets.hovered.bg_fill } else { v.widgets.inactive.bg_fill }); ui.painter().text(r.center() - vec2(0.0, 9.0), Align2::CENTER_CENTER, icn, FontId::proportional(22.0), c); ui.painter().text(r.center() + vec2(0.0, 16.0), Align2::CENTER_CENTER, n, FontId::proportional(12.5), c);
                a.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, n)); if a.clicked() { ed.tool = if on { Tool::None } else { k }; ed.preview = None; ed.at = None; ed.pts.clear(); } if i % 3 == 2 { ui.end_row(); }
            });
            ui.separator();
            let mut apply = false; let mut reset = false; let whole = ed.pic().map(|p| (p.w as f32, p.h as f32)).unwrap_or((1.0, 1.0)); let long = whole.0.max(whole.1);
            match ed.tool {
                Tool::None => { ui.label(style::bold(t("Quick help"))); if ui.button(format!("{}  {}", ic::MAGIC_WAND, t("Better contrast"))).clicked() { do_ = Some(Op::Auto(false)); } if ui.button(format!("{}  {}", ic::PALETTE, t("Better colors"))).clicked() { do_ = Some(Op::Auto(true)); } ui.horizontal(|ui| { if style::icon(ui, ic::ARROW_COUNTER_CLOCKWISE, t("Turn left"), false).clicked() { do_ = Some(Op::Orient(8)); } if style::icon(ui, ic::ARROW_CLOCKWISE, t("Turn right"), false).clicked() { do_ = Some(Op::Orient(6)); } if style::icon(ui, ic::FLIP_HORIZONTAL, t("Mirror"), false).clicked() { do_ = Some(Op::Orient(2)); } if style::icon(ui, ic::FLIP_VERTICAL, t("Upside down"), false).clicked() { do_ = Some(Op::Orient(4)); } }); ui.add_space(6.0); let w = ui.available_width(); style::histogram(ui, &ed.hist, vec2(w, 110.0)); }
                Tool::Crop => { ui.label(style::bold(t("Shape"))); ui.horizontal_wrapped(|ui| for (n, a, b) in [(t("Free"), 0.0, 0.0), (t("Original"), whole.0, whole.1), ("1:1", 1.0, 1.0), ("3:2", 3.0, 2.0), ("4:3", 4.0, 3.0), ("5:4", 5.0, 4.0), ("16:9", 16.0, 9.0), ("2:3", 2.0, 3.0), ("4:5", 4.0, 5.0), ("9:16", 9.0, 16.0)] { if ui.selectable_label(ed.ratio == (a, b), n).clicked() { ed.ratio = (a, b); ed.fit_ratio(); } }); ui.label(format!("{:.0} × {:.0}", ed.crop.width(), ed.crop.height())); ui.label(RichText::new(t("Drag the corners or the picture. Enter cuts.")).weak()); if style::primary(ui, t("Cut")).clicked() { do_ = Some(Op::Crop(ed.crop)); } if decode::is_jpeg(&ed.path) && !ed.dirty() && ui.button(t("Save cut-out without loss")).on_hover_text(t("Makes a new JPEG file beside the original. The edges move to the next block of 8 or 16 pixels.")).clicked() { crop_file = true; } }
                Tool::Size => { let (w0, h0) = whole; let old = ed.size; ui.horizontal(|ui| { ui.label(t("Width")); ui.add(egui::DragValue::new(&mut ed.size.0).range(1..=30000)); ui.label(t("Height")); ui.add(egui::DragValue::new(&mut ed.size.1).range(1..=30000)); }); if ed.lock { if ed.size.0 != old.0 { ed.size.1 = (ed.size.0 as f32 * h0 / w0).round().max(1.0) as usize; } else if ed.size.1 != old.1 { ed.size.0 = (ed.size.1 as f32 * w0 / h0).round().max(1.0) as usize; } } ui.checkbox(&mut ed.lock, t("Keep the shape")); let p0 = ed.percent; slide(ui, t("Percent"), &mut ed.percent, 1.0..=400.0, 100.0); if ed.percent != p0 { ed.size = ((w0 * ed.percent / 100.0).round().max(1.0) as usize, (h0 * ed.percent / 100.0).round().max(1.0) as usize); } ui.horizontal_wrapped(|ui| for n in [1080usize, 1920, 2048, 2560, 3840] { if ui.button(n.to_string()).clicked() { let k = n as f32 / long; ed.size = ((w0 * k).round() as usize, (h0 * k).round() as usize); } }); if style::primary(ui, t("Change size")).clicked() { do_ = Some(Op::Size(ed.size.0, ed.size.1)); } }
                Tool::Turn => { slide(ui, t("Angle"), &mut ed.turn, -45.0..=45.0, 0.0); ui.checkbox(&mut ed.cut, t("Cut off the empty corners")); ui.horizontal(|ui| { for (i, o, n) in [(ic::ARROW_COUNTER_CLOCKWISE, 8, t("Turn left")), (ic::ARROW_CLOCKWISE, 6, t("Turn right")), (ic::FLIP_HORIZONTAL, 2, t("Mirror")), (ic::FLIP_VERTICAL, 4, t("Upside down"))] { if style::icon(ui, i, n, false).clicked() { do_ = Some(Op::Orient(o)); } } }); apply = true; }
                Tool::Light => { let w = ui.available_width(); style::histogram(ui, &ed.hist, vec2(w, 84.0)); let l = &mut ed.light; let r = || -100.0..=100.0; slide(ui, t("Exposure"), &mut l.exposure, r(), 0.0); slide(ui, t("Brightness"), &mut l.brightness, r(), 0.0); slide(ui, t("Contrast"), &mut l.contrast, r(), 0.0); slide(ui, t("Shadows"), &mut l.shadows, r(), 0.0); slide(ui, t("Highlights"), &mut l.highlights, r(), 0.0); slide(ui, t("Black point"), &mut l.black, r(), 0.0); slide(ui, t("White point"), &mut l.white, r(), 0.0); slide(ui, t("Gamma"), &mut l.gamma, r(), 0.0); ui.separator(); slide(ui, t("Saturation"), &mut l.saturation, r(), 0.0); slide(ui, t("Vibrance"), &mut l.vibrance, r(), 0.0); slide(ui, t("Warmth"), &mut l.warmth, r(), 0.0); slide(ui, t("Tint"), &mut l.tint, r(), 0.0); slide(ui, t("Hue"), &mut l.hue, r(), 0.0); ui.collapsing(t("Red, green, blue"), |ui| { slide(ui, t("Red"), &mut l.red, r(), 0.0); slide(ui, t("Green"), &mut l.green, r(), 0.0); slide(ui, t("Blue"), &mut l.blue, r(), 0.0); }); apply = true; }
                Tool::Curves => { ui.horizontal(|ui| for (i, n) in [t("All"), t("Red"), t("Green"), t("Blue")].into_iter().enumerate() { ui.selectable_value(&mut ed.channel, i, n); }); curve(ui, ed); ui.label(RichText::new(t("Click to add a point, drag it, double-click to remove it.")).weak()); apply = true; }
                Tool::Sharp => { slide(ui, t("Sharpen"), &mut ed.sharp, 0.0..=300.0, 60.0); slide(ui, t("Radius"), &mut ed.radius, 0.5..=8.0, 1.0); ui.separator(); slide(ui, t("Blur"), &mut ed.blur, 0.0..=60.0, 0.0); ui.label(RichText::new(t("Judge sharpness at 100 % (key A).")).weak()); apply = true; }
                Tool::Effects => { ui.horizontal_wrapped(|ui| for x in e::EFFECTS { if ui.selectable_label(ed.effect == x, effect_name(x)).clicked() { ed.effect = x; } }); let mut k = ed.strength * 100.0; slide(ui, t("Strength"), &mut k, 0.0..=100.0, 100.0); ed.strength = k / 100.0; apply = true; }
                Tool::Heal | Tool::Stamp => { slide(ui, t("Brush size"), &mut ed.brush, 3.0..=(long / 6.0).max(10.0), long / 90.0); ui.label(RichText::new(if ed.tool == Tool::Heal { t("Paint over dust, spots or wires. The place beside it is used; Alt+click chooses another place.") } else { t("Alt+click the place to copy from, then paint.") }).weak()); }
                Tool::Eye => { slide(ui, t("Brush size"), &mut ed.brush, 3.0..=(long / 6.0).max(10.0), long / 90.0); ui.label(RichText::new(t("Click on every red eye.")).weak()); }
                Tool::Draw => { ui.horizontal_wrapped(|ui| for (s, i, n) in [(Shape::Arrow, ic::ARROW_UP_RIGHT, t("Arrow")), (Shape::Line, ic::LINE_SEGMENT, t("Line")), (Shape::Rect, ic::RECTANGLE, t("Rectangle")), (Shape::Oval, ic::CIRCLE, t("Oval")), (Shape::Marker, ic::HIGHLIGHTER, t("Marker")), (Shape::Pen, ic::PAINT_BRUSH, t("Free line"))] { if style::icon(ui, i, n, ed.shape == s).clicked() { ed.shape = s; } }); slide(ui, t("Line width"), &mut ed.line, 1.0..=(long / 30.0).max(5.0), long / 350.0); ui.horizontal(|ui| colour(ui, &mut ed.color)); ui.checkbox(&mut ed.fill, t("Filled")); ui.label(RichText::new(t("Drag on the picture.")).weak()); }
                Tool::Text => { style::field(ui, egui::TextEdit::multiline(&mut ed.text).hint_text(t("Write here")).desired_rows(3).desired_width(f32::INFINITY)); slide(ui, t("Size"), &mut ed.text_size, 1.0..=30.0, 5.0); ui.horizontal(|ui| colour(ui, &mut ed.color)); ui.horizontal(|ui| { ui.checkbox(&mut ed.bold, t("Bold")); ui.checkbox(&mut ed.shadow, t("Shadow")); }); ui.label(RichText::new(t("Click or drag on the picture to place the text.")).weak()); if style::primary(ui, t("Apply")).clicked() && !ed.text.trim().is_empty() { let p = ed.pic().unwrap(); let x = e::text(&ed.text, long * ed.text_size / 100.0, [ed.color[0], ed.color[1], ed.color[2], 255], ed.bold, ed.shadow); let c = ed.at.unwrap_or(pos2(p.w as f32 / 2.0, p.h as f32 / 2.0)); let mut q = (*p).clone(); e::paste(&mut q, &x, c.x as isize - x.w as isize / 2, c.y as isize - x.h as isize / 2, 1.0); ed.set(q); ed.text.clear(); } }
                Tool::Hide => { ui.label(RichText::new(t("Drag over a face or a number plate. It becomes large squares.")).weak()); }
                Tool::Frame => { slide(ui, t("Width"), &mut ed.frame, 0.5..=25.0, 4.0); ui.horizontal(|ui| colour(ui, &mut ed.frame_color)); ui.checkbox(&mut ed.frame_line, t("Thin line")); ui.checkbox(&mut ed.frame_shadow, t("Shadow")); apply = true; }
                Tool::Mark => { style::field(ui, egui::TextEdit::singleline(&mut ed.mark).hint_text("© ...").desired_width(f32::INFINITY)); ui.horizontal(|ui| { if ui.button(t("Choose a picture (PNG)")).clicked() { ed.mark_file = rfd::FileDialog::new().add_filter("PNG", &["png", "webp", "jpg"]).pick_file(); } if ed.mark_file.is_some() && ui.button(ic::X).clicked() { ed.mark_file = None; } }); nine(ui, &mut ed.mark_pos); slide(ui, t("Size"), &mut ed.mark_size, 1.0..=25.0, 4.0); let mut k = ed.mark_al * 100.0; slide(ui, t("Opacity"), &mut k, 5.0..=100.0, 70.0); ed.mark_al = k / 100.0; ui.horizontal(|ui| colour(ui, &mut ed.mark_color)); apply = true; }
            }
            if apply { ui.add_space(8.0); ui.horizontal(|ui| { let o = ed.op(); ui.add_enabled_ui(o.is_some(), |ui| { if style::primary(ui, t("Apply")).clicked() { do_ = o.clone(); } }); if ui.button(t("Reset")).clicked() { reset = true; } }); }
            if reset { ed.light = Adjust::default(); ed.curves = FLAT(); ed.turn = 0.0; ed.blur = 0.0; ed.sharp = 0.0; }
            });
        }); });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(ctx.style().visuals.extreme_bg_color)).show(ctx, |ui| canvas(ui, ed));
        // work after drawing
        if let Some(o) = do_ { self.apply(o); }
        if crop_file { let ed = self.edit.as_ref().unwrap(); let (p, r) = (ed.path.clone(), ed.crop); let to = save::free_name(&p.with_file_name(format!("{}-crop.jpg", p.file_stem().unwrap_or_default().to_string_lossy()))); match save::crop_jpeg(&p, r.left().max(0.0) as usize, r.top().max(0.0) as usize, r.width() as usize, r.height() as usize).and_then(|d| meta::replace_file(&to, &d, false)) { Ok(()) => { self.say(format!("{}: {}", t("Saved"), to.file_name().unwrap_or_default().to_string_lossy())); self.touched(&to); self.refilter(); } Err(e) => self.fail(e) } }
        if close { self.close_edit(false); }
        if save_as || (save_now && raw) { let p = self.edit.as_ref().unwrap().path.clone(); self.dlg = Some(super::dialogs::Dialog::save(&p, &self.cfg.save)); }
        else if save_now { let p = self.edit.as_ref().unwrap().path.clone(); self.dlg = Some(super::dialogs::Dialog::Overwrite(p)); }
    }
}
fn curve(ui: &mut egui::Ui, ed: &mut Editor) {
    let w = ui.available_width(); let (r, a) = ui.allocate_exact_size(vec2(w, w), Sense::click_and_drag()); let g = r.shrink(8.0); let p = ui.painter();
    p.rect_filled(r, 8.0, ui.visuals().extreme_bg_color); let m = ed.hist[if ed.channel == 0 { 3 } else { ed.channel - 1 }]; let mx = m[2..253].iter().max().copied().unwrap_or(1).max(1) as f32;
    for i in 0..256 { let x = g.left() + g.width() * i as f32 / 255.0; let h = (m[i] as f32 / mx).min(1.0).sqrt() * g.height(); p.line_segment([pos2(x, g.bottom()), pos2(x, g.bottom() - h)], Stroke::new(g.width() / 255.0 + 0.3, Color32::from_gray(128).gamma_multiply(0.35))); }
    for i in 0..=4 { let k = i as f32 / 4.0; let s = Stroke::new(1.0_f32, Color32::from_gray(128).gamma_multiply(0.4)); p.line_segment([pos2(g.left() + g.width() * k, g.top()), pos2(g.left() + g.width() * k, g.bottom())], s); p.line_segment([pos2(g.left(), g.top() + g.height() * k), pos2(g.right(), g.top() + g.height() * k)], s); }
    let to = |q: (f32, f32)| pos2(g.left() + q.0 * g.width(), g.bottom() - q.1 * g.height()); let c = &mut ed.curves[ed.channel];
    if let Some(q) = a.interact_pointer_pos() {
        let v = (((q.x - g.left()) / g.width()).clamp(0.0, 1.0), ((g.bottom() - q.y) / g.height()).clamp(0.0, 1.0)); let near = c.iter().position(|z| to(*z).distance(q) < 14.0);
        if a.double_clicked() { if let Some(i) = near.filter(|i| *i > 0 && *i + 1 < c.len()) { c.remove(i); } ed.point = None; }
        else { if ui.input(|i| i.pointer.primary_pressed()) { ed.point = near.or_else(|| { let i = c.iter().position(|z| z.0 > v.0).unwrap_or(c.len() - 1).max(1); c.insert(i, v); Some(i) }); }
            if let Some(i) = ed.point.filter(|i| *i < c.len()) { let lo = if i == 0 { 0.0 } else { c[i - 1].0 + 0.01 }; let hi = if i + 1 == c.len() { 1.0 } else { c[i + 1].0 - 0.01 }; c[i] = (v.0.clamp(lo, hi.max(lo)), v.1); } }
    } else { ed.point = None; }
    let tb = e::curve_table(c); let col = [ui.visuals().text_color(), Color32::from_rgb(240, 80, 80), Color32::from_rgb(80, 200, 100), Color32::from_rgb(90, 140, 255)][ed.channel];
    p.add(egui::Shape::line((0..256).map(|i| to((i as f32 / 255.0, tb[i] as f32 / 255.0))).collect(), Stroke::new(2.2_f32, col))); for q in c.iter() { p.circle(to(*q), 5.5, col, Stroke::new(1.5_f32, Color32::BLACK)); }
}
fn canvas(ui: &mut egui::Ui, ed: &mut Editor) {
    let v = ui.max_rect().shrink(14.0); let ctx = ui.ctx().clone(); let ppp = ctx.pixels_per_point();
    let a = ui.interact(ui.max_rect(), ui.id().with("canvas"), Sense::click_and_drag());
    let Some(pic) = ed.pic() else { ui.painter().text(v.center(), Align2::CENTER_CENTER, t("Opening ..."), FontId::proportional(18.0), Color32::GRAY); return };
    if ed.stale { ed.stale = false; let (w, h) = pic.fit(1800, 1800); ed.small = Arc::new(pic.resized_with(w, h, fast_image_resize::FilterType::CatmullRom)); ed.small_tex = Some(view::texture(&ctx, &ed.small, view::smooth())); ed.hist = Box::new(e::histogram(&ed.small)); }
    let k = ed.small.w as f32 / pic.w as f32;
    // the result of the open tool on the small copy
    let op = if ed.before { None } else { ed.op() }; match &op { None => ed.preview = None, Some(o) if ed.preview.as_ref().is_none_or(|p| p.0 != *o) => { let q = run(o, &ed.small, k); if matches!(o, Op::Adjust(_) | Op::Curves(_)) { ed.hist = Box::new(e::histogram(&q)); } ed.preview = Some((o.clone(), view::texture(&ctx, &q, view::smooth()), [q.w, q.h])); } _ => {} }
    let size = ed.preview.as_ref().map(|p| vec2(p.2[0] as f32 / k, p.2[1] as f32 / k)).unwrap_or(vec2(pic.w as f32, pic.h as f32));
    // zoom and move
    let (scroll, pinch, space) = ui.input(|i| (i.raw_scroll_delta.y, i.zoom_delta(), i.pointer.middle_down())); let at = a.hover_pos().unwrap_or(v.center());
    if a.hovered() && (scroll != 0.0 || pinch != 1.0) { let now = ed.cam.scale(v, size, ppp, true); let mut f = Cam::default(); let fit = f.scale(v, size, ppp, true); let z = (now * pinch * (scroll / 200.0).exp()).min(16.0); if z <= fit { ed.cam = Cam::default(); } else { ed.cam.zoom_at(v, size, ppp, true, at, z); } }
    let r = ed.cam.rect(v, size, ppp, true); let s = r.width() / size.x;
    let paints = matches!(ed.tool, Tool::Heal | Tool::Stamp | Tool::Eye | Tool::Draw | Tool::Hide | Tool::Crop | Tool::Text);
    if (a.dragged_by(egui::PointerButton::Middle) || space || (!paints && a.dragged())) && ed.cam.zoom.is_some() { let d = a.drag_delta(); ed.cam.mid -= vec2(d.x / r.width(), d.y / r.height()); }
    let p = ui.painter().with_clip_rect(ui.max_rect()); let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if let Some((_, x, _)) = &ed.preview { p.image(x.id(), r, uv, Color32::WHITE); } else { if ed.small.px.iter().skip(3).step_by(4 * 53).any(|a| *a < 255) { view::checks(&p, r.intersect(ui.max_rect())); } if let Some(x) = &ed.small_tex { p.image(x.id(), r, uv, Color32::WHITE); } if s * ppp > k * 1.02 || matches!(ed.tool, Tool::Heal | Tool::Stamp | Tool::Eye) { ed.tiles.as_mut().unwrap().draw(&ctx, &p, r, s * ppp >= 4.0, None); } }
    if ed.busy { p.rect_filled(ui.max_rect(), 0.0, Color32::from_black_alpha(70)); return; }
    let to = |q: Pos2| pos2(r.left() + q.x * s, r.top() + q.y * s); let from = |q: Pos2| pos2((q.x - r.left()) / s, (q.y - r.top()) / s);
    let ptr = a.hover_pos().or(a.interact_pointer_pos()); let down = ui.input(|i| i.pointer.primary_down()) && a.is_pointer_button_down_on(); let pressed = down && ui.input(|i| i.pointer.primary_pressed()); let alt = ui.input(|i| i.modifiers.alt);
    let col = Color32::from_rgb(ed.color[0], ed.color[1], ed.color[2]);
    match ed.tool {
        Tool::Crop => {
            let c = Rect::from_min_max(to(ed.crop.min), to(ed.crop.max)); let dark = Color32::from_black_alpha(150); let f = r.intersect(ui.max_rect());
            for q in [Rect::from_min_max(f.min, pos2(f.right(), c.top())), Rect::from_min_max(pos2(f.left(), c.bottom()), f.max), Rect::from_min_max(pos2(f.left(), c.top()), pos2(c.left(), c.bottom())), Rect::from_min_max(pos2(c.right(), c.top()), pos2(f.right(), c.bottom()))] { if q.is_positive() { p.rect_filled(q, 0.0, dark); } }
            p.rect_stroke(c, 0.0, Stroke::new(2.0_f32, Color32::WHITE), StrokeKind::Middle); for i in 1..3 { let g = i as f32 / 3.0; let st = Stroke::new(1.0_f32, Color32::from_white_alpha(110)); p.line_segment([pos2(c.left() + c.width() * g, c.top()), pos2(c.left() + c.width() * g, c.bottom())], st); p.line_segment([pos2(c.left(), c.top() + c.height() * g), pos2(c.right(), c.top() + c.height() * g)], st); }
            // 1 left, 2 right, 4 top, 8 bottom; 0 = move
            let spots = [(5u8, c.left_top()), (6, c.right_top()), (9, c.left_bottom()), (10, c.right_bottom()), (4, c.center_top()), (8, c.center_bottom()), (1, c.left_center()), (2, c.right_center())]; for (_, q) in &spots { p.rect_filled(Rect::from_center_size(*q, vec2(12.0, 12.0)), 3.0, Color32::WHITE); }
            if let Some(q) = ptr { let hit = spots.iter().find(|x| x.1.distance(q) < 18.0).map(|x| x.0).or(c.contains(q).then_some(0)); if let Some(h) = hit { ctx.set_cursor_icon(match h { 0 => egui::CursorIcon::Move, 5 | 10 => egui::CursorIcon::ResizeNwSe, 6 | 9 => egui::CursorIcon::ResizeNeSw, 1 | 2 => egui::CursorIcon::ResizeHorizontal, _ => egui::CursorIcon::ResizeVertical }); }
                if pressed { ed.grab = match hit { Some(h) => Some((h, from(q), ed.crop)), None if ed.ratio.0 == 0.0 => { let b = from(q); let z = Rect::from_min_max(b, b); Some((10, b, z)) } None => None }; } if !down { ed.grab = None; }
                if let Some((h, o, start)) = ed.grab { let d = from(q) - o; let (w, ht) = (pic.w as f32, pic.h as f32); let mut n = start;
                    if h == 0 { let d = vec2(d.x.clamp(-start.left(), w - start.right()), d.y.clamp(-start.top(), ht - start.bottom())); n = start.translate(d); }
                    else { if h & 1 > 0 { n.min.x += d.x; } if h & 2 > 0 { n.max.x += d.x; } if h & 4 > 0 { n.min.y += d.y; } if h & 8 > 0 { n.max.y += d.y; }
                        n = Rect::from_two_pos(n.min, n.max).intersect(Rect::from_min_max(Pos2::ZERO, pos2(w, ht)));
                        if ed.ratio.0 > 0.0 { let q = ed.ratio.0 / ed.ratio.1; let (mut nw, mut nh) = if h & 3 > 0 { (n.width(), n.width() / q) } else { (n.height() * q, n.height()) }; let ax = if h & 1 > 0 { start.max.x } else { start.min.x }; let ay = if h & 4 > 0 { start.max.y } else { start.min.y }; let mw = if h & 1 > 0 { ax } else { w - ax }; let mh = if h & 4 > 0 { ay } else { ht - ay }; let f = (mw / nw).min(mh / nh).min(1.0); nw *= f; nh *= f; n = Rect::from_min_size(pos2(if h & 1 > 0 { ax - nw } else { ax }, if h & 4 > 0 { ay - nh } else { ay }), vec2(nw, nh)); } }
                    if n.width() >= 8.0 && n.height() >= 8.0 { ed.crop = n; } } }
        }
        Tool::Heal | Tool::Stamp | Tool::Eye => if let Some(q) = ptr {
            let b = ed.brush; let heal = ed.tool == Tool::Heal; let i = from(q); p.circle_stroke(q, b * s, Stroke::new(2.0_f32, Color32::WHITE)); p.circle_stroke(q, b * s + 1.5, Stroke::new(1.0_f32, Color32::BLACK)); ctx.set_cursor_icon(egui::CursorIcon::None);
            if alt && ed.tool != Tool::Eye { if pressed { ed.source = Some(i); ed.offset = None; } }
            else if ed.tool == Tool::Eye { if pressed { ed.remember(); let tl = ed.tiles.as_mut().unwrap(); e::red_eye(Arc::make_mut(&mut tl.pic), i.x, i.y, b); tl.changed(i.x - b, i.y - b, i.x + b, i.y + b); ed.stale = true; } }
            else if down && (heal || ed.source.is_some()) && ed.last.is_none_or(|l| l.distance(i) > b * 0.25) {
                if pressed || ed.last.is_none() { ed.remember(); if ed.offset.is_none() || heal { ed.offset = Some(match ed.source { Some(x) => x - i, None => { let d = b * 2.3; vec2(if i.x + d + b < pic.w as f32 { d } else { -d }, 0.0) } }); } }
                let o = ed.offset.unwrap_or_default(); let src = ed.undo.last().unwrap().clone(); let tl = ed.tiles.as_mut().unwrap(); e::stamp(Arc::make_mut(&mut tl.pic), &src, (i.x + o.x, i.y + o.y), (i.x, i.y), b, heal); tl.changed(i.x - b, i.y - b, i.x + b, i.y + b); ed.last = Some(i);
            }
            if !down && ed.last.take().is_some() { ed.stale = true; if heal { ed.source = None; } }
            if let (Some(o), true) = (ed.offset, down) { p.circle_stroke(to(i + o), b * s, Stroke::new(1.5_f32, Color32::YELLOW)); } else if let Some(x) = ed.source { let c = to(x); p.line_segment([c - vec2(9.0, 0.0), c + vec2(9.0, 0.0)], Stroke::new(2.0_f32, Color32::YELLOW)); p.line_segment([c - vec2(0.0, 9.0), c + vec2(0.0, 9.0)], Stroke::new(2.0_f32, Color32::YELLOW)); }
        },
        Tool::Draw | Tool::Hide => {
            ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            if let (Some(q), true) = (ptr, down) { let i = from(q); if pressed || ed.pts.is_empty() { ed.pts = vec![(i.x, i.y)]; } if ed.tool == Tool::Draw && ed.shape == Shape::Pen { if ed.pts.last().is_none_or(|l| pos2(l.0, l.1).distance(i) > 2.0 / s) { ed.pts.push((i.x, i.y)); } } else { ed.pts.truncate(1); ed.pts.push((i.x, i.y)); } }
            if let (Some(f), Some(l)) = (ed.pts.first(), ed.pts.last()) {
                let (f, l) = (pos2(f.0, f.1), pos2(l.0, l.1)); let w = (ed.line * s).max(1.0); let st = Stroke::new(w, col); let b = Rect::from_two_pos(to(f), to(l));
                if ed.tool == Tool::Hide { p.rect_filled(b, 0.0, Color32::from_black_alpha(120)); p.rect_stroke(b, 0.0, Stroke::new(2.0_f32, Color32::WHITE), StrokeKind::Middle); }
                else { match ed.shape { Shape::Line => { p.line_segment([to(f), to(l)], st); } Shape::Marker => { p.line_segment([to(f), to(l)], Stroke::new(w * 4.0, col.gamma_multiply(0.4))); } Shape::Arrow => { p.arrow(to(f), to(l) - to(f), st); } Shape::Rect => { if ed.fill { p.rect_filled(b, 0.0, col); } else { p.rect_stroke(b, 0.0, st, StrokeKind::Middle); } } Shape::Oval => { let el = egui::epaint::EllipseShape { center: b.center(), radius: b.size() / 2.0, fill: if ed.fill { col } else { Color32::TRANSPARENT }, stroke: st }; p.add(el); } Shape::Pen => { p.add(egui::Shape::line(ed.pts.iter().map(|q| to(pos2(q.0, q.1))).collect(), st)); } } }
                if !down { let v = std::mem::take(&mut ed.pts); if v.len() > 1 { ed.remember(); let tl = ed.tiles.as_mut().unwrap(); let q = Arc::make_mut(&mut tl.pic); if ed.tool == Tool::Hide { let z = Rect::from_two_pos(f, l).intersect(Rect::from_min_size(Pos2::ZERO, vec2(q.w as f32, q.h as f32))); if z.is_positive() { *q = e::mosaic(q, z.left() as usize, z.top() as usize, z.width() as usize, z.height() as usize, ((z.width().max(z.height()) / 9.0) as usize).max(6)); } } else { e::draw(q, ed.shape, &v, ed.line, [ed.color[0], ed.color[1], ed.color[2], 255], ed.fill); } tl.changed(f32::MIN, f32::MIN, f32::MAX, f32::MAX); ed.stale = true; } }
            }
        }
        Tool::Text => {
            if let (Some(q), true) = (ptr, down) { ed.at = Some(from(q)); } if ed.text.trim().is_empty() { return; }
            let h = pic.w.max(pic.h) as f32 * ed.text_size / 100.0; let key = format!("{}|{}|{:?}|{}|{}|{}", ed.text, (h * s * ppp) as i32, ed.color, ed.bold, ed.shadow, 0);
            if ed.text_tex.as_ref().is_none_or(|x| x.0 != key) { let x = e::text(&ed.text, (h * s * ppp).max(4.0), [ed.color[0], ed.color[1], ed.color[2], 255], ed.bold, ed.shadow); ed.text_tex = Some((key, view::texture(&ctx, &x, view::smooth()))); }
            let x = &ed.text_tex.as_ref().unwrap().1; let c = to(ed.at.unwrap_or(pos2(pic.w as f32 / 2.0, pic.h as f32 / 2.0))); let q = Rect::from_center_size(c, x.size_vec2() / ppp); p.image(x.id(), q, uv, Color32::WHITE); p.rect_stroke(q.expand(4.0), 4.0, Stroke::new(1.0_f32, Color32::from_white_alpha(140)), StrokeKind::Middle);
        }
        _ => {}
    }
}
