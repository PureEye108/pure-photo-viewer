//! Colours, fonts and small shared widgets.
use crate::{lang::t, meta};
use eframe::egui::{self, vec2, Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, RichText, Sense, Stroke, Ui};
pub use egui_phosphor::{fill, regular as ic};

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize, Debug)]
pub enum Theme { Dark, Gray, Light }

pub const STAR: Color32 = Color32::from_rgb(255, 193, 60);
pub const LABEL: [Color32; 6] = [Color32::TRANSPARENT, Color32::from_rgb(229, 72, 77), Color32::from_rgb(240, 190, 50), Color32::from_rgb(70, 180, 100), Color32::from_rgb(70, 135, 240), Color32::from_rgb(160, 95, 225)];

pub fn accent(ui: &Ui) -> Color32 { ui.visuals().selection.bg_fill }
pub fn soft(ui: &Ui) -> Color32 { ui.visuals().weak_text_color() }

pub fn fonts(ctx: &egui::Context) {
    use std::sync::Arc;
    let mut f = egui::FontDefinitions::default();
    let mut add = |n: &str, d: egui::FontData| { f.font_data.insert(n.into(), Arc::new(d)); };
    add("text", egui::FontData::from_static(crate::edit::FONT));
    add("bold", egui::FontData::from_static(crate::edit::FONT_BOLD));
    let mut icon = egui_phosphor::Variant::Regular.font_data(); icon.tweak.y_offset_factor = 0.08;
    let mut full = egui_phosphor::Variant::Fill.font_data(); full.tweak.y_offset_factor = 0.08;
    add("icon", icon); add("full", full);
    let more = crate::sys::more_fonts();
    for (i, d) in more.iter().enumerate() { add(&format!("more{i}"), egui::FontData::from_owned(d.clone())); }
    let p = f.families.get_mut(&egui::FontFamily::Proportional).unwrap();
    p.insert(0, "text".into()); p.insert(1, "icon".into());
    for i in 0..more.len() { p.push(format!("more{i}")); }
    let mut b = p.clone(); b[0] = "bold".into(); f.families.insert(egui::FontFamily::Name("bold".into()), b);
    f.families.insert(egui::FontFamily::Name("full".into()), vec!["full".into()]);
    ctx.set_fonts(f);
}
pub fn apply(ctx: &egui::Context, th: Theme, scale: f32) {
    use egui::{FontFamily::Proportional, TextStyle::*};
    let mut v = if th == Theme::Light { egui::Visuals::light() } else { egui::Visuals::dark() };
    // bg: background, panel, field, button, hover, line, text
    let (bg, field, btn, hov, line, text) = match th {
        Theme::Dark => (0x17181b, 0x0f1012, 0x26282d, 0x33363d, 0x2e3036, 0xe9eaec),
        Theme::Gray => (0x34363a, 0x26282b, 0x44474c, 0x54585e, 0x4a4d52, 0xf2f2f2),
        Theme::Light => (0xf6f7f8, 0xffffff, 0xe7e9ec, 0xd9dce1, 0xd5d8dd, 0x1d1f23),
    };
    let c = |x: u32| Color32::from_rgb((x >> 16) as u8, (x >> 8) as u8, x as u8);
    let acc = if th == Theme::Light { c(0x0b6e6e) } else { c(0x17918f) };
    v.panel_fill = c(bg); v.window_fill = c(bg); v.extreme_bg_color = c(field); v.faint_bg_color = c(btn);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, c(text));
    v.selection.bg_fill = acc; v.selection.stroke = Stroke::new(1.5_f32, Color32::WHITE);
    v.hyperlink_color = if th == Theme::Light { acc } else { c(0x4fd0c8) };
    v.window_stroke = Stroke::new(1.0_f32, c(line)); v.window_corner_radius = CornerRadius::same(12); v.menu_corner_radius = CornerRadius::same(10);
    v.popup_shadow = egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(90) }; v.window_shadow = v.popup_shadow;
    for (w, f) in [(&mut v.widgets.inactive, btn), (&mut v.widgets.hovered, hov), (&mut v.widgets.active, hov), (&mut v.widgets.open, hov)] { w.bg_fill = c(f); w.weak_bg_fill = c(f); w.bg_stroke = Stroke::NONE; w.corner_radius = CornerRadius::same(7); w.expansion = 0.0; w.fg_stroke = Stroke::new(1.5_f32, c(text)); }
    v.widgets.inactive.bg_fill = c(line.max(hov)); // check boxes and sliders stay visible
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, c(match th { Theme::Dark => 0x474b53, Theme::Gray => 0x6b6f76, Theme::Light => 0xb9bec6 }));
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, acc); v.widgets.active.bg_fill = acc;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, c(line)); v.widgets.noninteractive.corner_radius = CornerRadius::same(7);
    v.slider_trailing_fill = true; v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    let mut s = (*ctx.style()).clone();
    s.visuals = v;
    s.text_styles = [(Small, FontId::new(12.0, Proportional)), (Body, FontId::new(14.5, Proportional)), (Button, FontId::new(14.5, Proportional)), (Heading, FontId::new(20.0, egui::FontFamily::Name("bold".into()))), (Monospace, FontId::monospace(13.0))].into();
    s.spacing.item_spacing = vec2(8.0, 7.0); s.spacing.button_padding = vec2(11.0, 6.0); s.spacing.interact_size = vec2(40.0, 30.0); s.spacing.slider_width = 170.0; s.spacing.menu_margin = egui::Margin::same(8); s.spacing.window_margin = egui::Margin::same(18); s.spacing.scroll = egui::style::ScrollStyle::floating(); s.spacing.scroll.bar_width = 10.0;
    s.interaction.tooltip_delay = 0.35;
    ctx.set_theme(if th == Theme::Light { egui::Theme::Light } else { egui::Theme::Dark });
    ctx.set_style(s);
    ctx.set_zoom_factor(scale.clamp(0.7, 2.0));
}
pub fn bold(s: impl Into<String>) -> RichText { RichText::new(s).family(egui::FontFamily::Name("bold".into())) }
/// Square button with an icon and a hint.
pub fn icon(ui: &mut Ui, i: &str, hint: &str, on: bool) -> Response { icon_sized(ui, i, hint, on, 34.0) }
pub fn icon_sized(ui: &mut Ui, i: &str, hint: &str, on: bool, size: f32) -> Response {
    let (r, a) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let v = ui.visuals();
    let (bg, fg) = if on { (v.selection.bg_fill, Color32::WHITE) } else if a.hovered() { (v.widgets.hovered.bg_fill, v.text_color()) } else { (Color32::TRANSPARENT, v.text_color()) };
    let fg = if ui.is_enabled() { fg } else { fg.gamma_multiply(0.35) };
    ui.painter().rect_filled(r, 7.0, bg);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, i, FontId::proportional(size * 0.56), fg);
    a.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, hint));
    if hint.is_empty() { a } else { a.on_hover_text(hint) }
}
/// A text field. On some Windows computers a mouse click alone did not start writing, so the focus is asked for again until it stays.
pub fn field(ui: &mut Ui, f: egui::TextEdit) -> Response {
    let r = ui.add(f); let k = egui::Id::new("field-wanted"); let now = ui.input(|i| i.time);
    if r.clicked() || r.is_pointer_button_down_on() { ui.data_mut(|d| d.insert_temp(k, (r.id, now))); }
    if let Some((id, t)) = ui.data(|d| d.get_temp::<(egui::Id, f64)>(k)) { if id == r.id { if now - t < 0.4 { if !r.has_focus() { r.request_focus(); } ui.ctx().request_repaint(); } else { ui.data_mut(|d| d.remove::<(egui::Id, f64)>(k)); } } }
    r
}
/// A label in a column of fixed width.
pub fn cell(ui: &mut Ui, w: f32, l: egui::Label) { ui.allocate_ui_with_layout(vec2(w, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| { ui.set_width(w); ui.add(l); }); }
/// Main button of a window.
pub fn primary(ui: &mut Ui, s: &str) -> Response { ui.horizontal(|ui| ui.add(egui::Button::new(bold(s).color(Color32::WHITE)).fill(accent(ui)).min_size(vec2(110.0, 36.0)))).inner }
/// One star that is drawn, so that it is sharp at any size.
pub fn star(p: &egui::Painter, c: Pos2, size: f32, on: bool, col: Color32) {
    p.text(c, Align2::CENTER_CENTER, if on { fill::STAR } else { ic::STAR }, FontId::new(size, if on { egui::FontFamily::Name("full".into()) } else { egui::FontFamily::Proportional }), col);
}
/// Five stars to click. Returns the new number of stars; a click on the present number removes it.
pub fn stars(ui: &mut Ui, now: i8, size: f32) -> Option<i8> {
    let (r, a) = ui.allocate_exact_size(vec2(size * 1.18 * 5.0, size * 1.3), Sense::click());
    let at = a.hover_pos().map(|p| (((p.x - r.left()) / (size * 1.18)) as i8 + 1).clamp(1, 5));
    let n = at.unwrap_or(now);
    for i in 0..5 { let on = (i as i8) < n; star(ui.painter(), Pos2::new(r.left() + size * 1.18 * (i as f32 + 0.5), r.center().y), size, on, if on { STAR } else { soft(ui) }); }
    let c = a.clicked();
    a.on_hover_text(t("Stars: keys 1 to 5, 0 removes them"));
    if c { at.map(|k| if k == now { 0 } else { k }) } else { None }
}
pub fn label_name(i: u8) -> &'static str { match i { 1 => t("Red"), 2 => t("Yellow"), 3 => t("Green"), 4 => t("Blue"), 5 => t("Purple"), _ => t("No label") } }
/// Colour label with its first letter, so it can also be read without seeing the colour.
pub fn label_dot(p: &egui::Painter, r: Rect, l: u8) {
    p.rect_filled(r, r.height() * 0.3, LABEL[l.min(5) as usize]);
    p.text(r.center(), Align2::CENTER_CENTER, label_name(l).chars().next().unwrap_or(' '), FontId::new(r.height() * 0.72, egui::FontFamily::Name("bold".into())), if l == 2 { Color32::BLACK } else { Color32::WHITE });
}
pub fn bytes(n: u64) -> String { if n >= 1 << 30 { format!("{:.2} GB", n as f64 / (1u64 << 30) as f64) } else if n >= 1 << 20 { format!("{:.1} MB", n as f64 / (1 << 20) as f64) } else { format!("{} KB", n.div_ceil(1024)) } }
pub fn histogram(ui: &mut Ui, h: &crate::edit::Hist, size: egui::Vec2) {
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    draw_histogram(ui.painter(), r, h);
}
pub fn draw_histogram(p: &egui::Painter, r: Rect, h: &crate::edit::Hist) {
    p.rect_filled(r, 6.0, Color32::from_black_alpha(150));
    let m = h.iter().flat_map(|c| c[2..253].iter()).copied().max().unwrap_or(1).max(1) as f32;
    let g = r.shrink(4.0);
    for (i, col) in [(3, Color32::from_white_alpha(70)), (0, Color32::from_rgba_unmultiplied(255, 80, 80, 110)), (1, Color32::from_rgba_unmultiplied(80, 230, 100, 110)), (2, Color32::from_rgba_unmultiplied(90, 140, 255, 120))] {
        let mut mesh = egui::Mesh::default();
        for x in 0..256 { let y = g.bottom() - (h[i][x] as f32 / m).min(1.0).sqrt() * g.height(); let px = g.left() + g.width() * x as f32 / 255.0; mesh.colored_vertex(Pos2::new(px, y), col); mesh.colored_vertex(Pos2::new(px, g.bottom()), col); if x > 0 { let k = x as u32 * 2; mesh.add_triangle(k - 2, k - 1, k); mesh.add_triangle(k - 1, k, k + 1); } }
        p.add(mesh);
    }
}
/// The short text about how a picture was taken.
pub fn shot_line(i: &meta::Info) -> String { meta::line(i) }
