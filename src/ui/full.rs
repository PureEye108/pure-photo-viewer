//! Full screen view with panels that slide in from the edges, comparing side by side, and the slide show.
use super::{dialogs::Dialog, style::{self, ic}, view::{Cam, Look}, App, Mode};
use crate::{decode, lang::t, meta};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, PointerButton, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc}, time::{Duration, Instant}};

pub struct State {
    pub entered: Instant, pub dir: isize, pub keep_zoom: bool, pub zoom_by: f32, pub toggle_zoom: bool, pub flash: Option<(Instant, Option<i8>, Option<u8>)>,
    pub next_at: Option<Instant>, pub pause: bool, pub fading: Option<(PathBuf, Instant, usize)>, last: Option<PathBuf>, fx: usize, seed: u64,
    fly: [f32; 4], hold: Option<Cam>, lens: Option<Pos2>, wheel: f32, moved: Instant, music: Option<Arc<AtomicBool>>,
}
impl Default for State { fn default() -> Self { let n = Instant::now(); State { entered: n, dir: 1, keep_zoom: false, zoom_by: 1.0, toggle_zoom: false, flash: None, next_at: None, pause: false, fading: None, last: None, fx: 0, seed: 1, fly: [0.0; 4], hold: None, lens: None, wheel: 0.0, moved: n, music: None } } }
impl State {
    fn rnd(&mut self) -> usize { self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.seed >> 33) as usize }
    pub fn start_slides(&mut self, files: Vec<PathBuf>) {
        self.pause = false; self.next_at = None; self.last = None; self.fading = None;
        self.seed ^= std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
        if files.is_empty() { return; }
        let stop = Arc::new(AtomicBool::new(false)); self.music = Some(stop.clone());
        std::thread::spawn(move || {
            let Ok((_s, h)) = rodio::OutputStream::try_default() else { return };
            let Ok(sink) = rodio::Sink::try_new(&h) else { return };
            let mut bad = 0;
            'all: loop { for f in &files {
                match std::fs::File::open(f).map_err(|e| e.to_string()).and_then(|f| rodio::Decoder::new(std::io::BufReader::new(f)).map_err(|e| e.to_string())) { Ok(d) => { sink.append(d); bad = 0; } Err(e) => { crate::store::log(&format!("music {}: {e}", f.display())); bad += 1; if bad > files.len() { break 'all; } continue; } }
                while !sink.empty() { if stop.load(Relaxed) { for v in (0..20).rev() { sink.set_volume(v as f32 / 20.0); std::thread::sleep(Duration::from_millis(40)); } break 'all; } std::thread::sleep(Duration::from_millis(100)); }
            } }
        });
    }
    pub fn end_slides(&mut self) { if let Some(m) = self.music.take() { m.store(true, Relaxed); } self.fading = None; self.next_at = None; }
}

/// Changes between slides. The first entry means: another one each time.
pub fn changes() -> [&'static str; 24] { [t("Another change each time"), t("Fade"), t("No change"), t("Slide from the right"), t("Slide from the left"), t("Slide from below"), t("Slide from above"), t("Push to the left"), t("Push to the right"), t("Push up"), t("Push down"), t("Wipe to the right"), t("Wipe to the left"), t("Wipe down"), t("Wipe up"), t("Box from the middle"), t("Box to the middle"), t("Blinds across"), t("Blinds down"), t("Squares"), t("Zoom in"), t("Zoom out"), t("Through black"), t("Slow walk through the picture")] }

/// The pieces of the screen where the new picture is already seen, at time k (0..1).
fn pieces(fx: usize, v: Rect, k: f32) -> Vec<Rect> {
    let part = |a: f32, b: f32, c: f32, d: f32| Rect::from_min_max(pos2(v.left() + v.width() * a, v.top() + v.height() * b), pos2(v.left() + v.width() * c, v.top() + v.height() * d));
    match fx {
        11 => vec![part(0.0, 0.0, k, 1.0)], 12 => vec![part(1.0 - k, 0.0, 1.0, 1.0)], 13 => vec![part(0.0, 0.0, 1.0, k)], 14 => vec![part(0.0, 1.0 - k, 1.0, 1.0)],
        15 => vec![part(0.5 - k / 2.0, 0.5 - k / 2.0, 0.5 + k / 2.0, 0.5 + k / 2.0)],
        16 => { let a = k / 2.0; vec![part(0.0, 0.0, 1.0, a), part(0.0, 1.0 - a, 1.0, 1.0), part(0.0, a, a, 1.0 - a), part(1.0 - a, a, 1.0, 1.0 - a)] }
        17 => (0..12).map(|i| part(0.0, i as f32 / 12.0, 1.0, (i as f32 + k) / 12.0)).collect(),
        18 => (0..16).map(|i| part(i as f32 / 16.0, 0.0, (i as f32 + k) / 16.0, 1.0)).collect(),
        19 => (0..96usize).filter(|i| ((i * 37 + 11) % 96) as f32 / 96.0 < k).map(|i| { let (x, y) = ((i % 12) as f32, (i / 12) as f32); part(x / 12.0, y / 8.0, (x + 1.0) / 12.0 + 0.001, (y + 1.0) / 8.0 + 0.001) }).collect(),
        _ => vec![v],
    }
}

impl App {
    /// Zoom with the wheel, moving with the mouse and the magnifier. The same in full view and when comparing.
    fn pan_zoom(&mut self, ui: &egui::Ui, a: &egui::Response, v: Rect, size: Vec2, wheel_steps: bool) {
        let ppp = ui.ctx().pixels_per_point(); let grow = self.cfg.grow;
        let (scroll, pinch, ctrl) = ui.input(|i| (i.raw_scroll_delta.y + i.raw_scroll_delta.x, i.zoom_delta(), i.modifiers.command));
        let at = a.hover_pos().unwrap_or(v.center());
        let now = self.cam.scale(v, size, ppp, grow);
        let mut c0 = Cam::default(); let fit = c0.scale(v, size, ppp, grow);
        let mut to = None;
        if a.hovered() && pinch != 1.0 { to = Some((now * pinch, at)); }
        else if a.hovered() && scroll != 0.0 && !wheel_steps && !ctrl { to = Some((now * (scroll / 200.0).exp(), at)); }
        if self.full.zoom_by != 1.0 { to = Some((now * self.full.zoom_by, v.center())); self.full.zoom_by = 1.0; }
        if self.full.toggle_zoom || a.middle_clicked() { self.full.toggle_zoom = false; if self.cam.zoom.is_some() { self.cam = Cam::default(); } else if let Some(s) = self.spot_now().filter(|_| fit < 1.0) { self.cam = Cam { zoom: Some(1.0), mid: pos2(s.x, s.y) }; } else { to = Some((if fit > 0.97 && fit < 1.03 { 2.0 } else { 1.0 }, a.hover_pos().unwrap_or(v.center()))); } }
        if let Some((z, p)) = to { let z = z.clamp(fit.min(1.0) * 0.5, 32.0); if z <= fit * 1.005 && z < now { self.cam = Cam::default(); } else { self.cam.zoom_at(v, size, ppp, grow, p, z); } }
        // press and hold: all pixels at this place; let go: back
        if let Some(c) = self.full.hold { if !ui.input(|i| i.pointer.primary_down()) { self.cam = c; self.full.hold = None; } else if let Some(p) = ui.input(|i| i.pointer.interact_pos()) { let mut c = Cam::default(); let r = c.rect(v, size, ppp, grow); self.cam.mid = pos2(((p.x - r.left()) / r.width()).clamp(0.0, 1.0), ((p.y - r.top()) / r.height()).clamp(0.0, 1.0)); let z = self.cam.zoom.unwrap_or(1.0); let q = size * z / ppp; self.cam.mid = pos2(self.cam.mid.x - (p.x - v.center().x) / q.x, self.cam.mid.y - (p.y - v.center().y) / q.y); } }
        else if self.cam.zoom.is_none() && fit < 0.98 && ui.input(|i| i.pointer.primary_down() && i.pointer.press_start_time().is_some_and(|t| i.time - t > 0.16)) && a.is_pointer_button_down_on() { if self.cfg.lens > 0 { self.full.lens = ui.input(|i| i.pointer.interact_pos()); } else { self.full.hold = Some(self.cam); self.cam.zoom = Some(1.0); } ui.ctx().request_repaint(); }
        else if self.cam.zoom.is_some() && a.dragged_by(PointerButton::Primary) { let r = self.cam.rect(v, size, ppp, grow); let d = a.drag_delta(); self.cam.mid -= vec2(d.x / r.width(), d.y / r.height()); }
        if a.is_pointer_button_down_on() && self.cam.zoom.is_none() { ui.ctx().request_repaint_after(Duration::from_millis(40)); }
        if self.cam.zoom.is_some() && a.hovered() { ui.ctx().set_cursor_icon(if a.is_pointer_button_down_on() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab }); }
    }

    pub fn full_view(&mut self, ctx: &egui::Context) {
        let slides = self.mode == Mode::Slides;
        let back = if slides || !self.cfg.windowed { Color32::BLACK } else { ctx.style().visuals.extreme_bg_color };
        egui::CentralPanel::default().frame(egui::Frame::new().fill(back)).show(ctx, |ui| {
            let v = ui.max_rect();
            let Some(p) = self.current() else { ui.painter().text(v.center(), Align2::CENTER_CENTER, t("No pictures in this folder."), FontId::proportional(18.0), Color32::GRAY); return };
            let a = ui.interact(v, ui.id().with("full"), Sense::hover().union(if slides { Sense::click() } else { Sense::hover() }));
            if slides { self.slide(ui, v, p.clone()); }
            else { let a = self.one_picture(ui, v, &p, false); if a.double_clicked() || a.clicked_by(PointerButton::Extra1) { self.set_mode(Mode::Browse); } }
            if slides { let s = ui.input(|i| i.raw_scroll_delta.y); if a.hovered() && s != 0.0 { self.wheel_step(s); } if a.double_clicked() || a.clicked_by(PointerButton::Extra1) { self.set_mode(Mode::Browse); } }
            if ui.input(|i| i.pointer.delta() != Vec2::ZERO) { self.full.moved = Instant::now(); }
            if (a.hovered() || a.contains_pointer()) && self.full.moved.elapsed().as_millis() > 1500 && !ui.input(|i| i.pointer.any_down()) { ui.ctx().set_cursor_icon(egui::CursorIcon::None); } else { ui.ctx().request_repaint_after(Duration::from_millis(1550)); }
        });
        self.flys(ctx, slides);
        self.flash(ctx);
    }
    fn wheel_step(&mut self, s: f32) { self.full.wheel += s; if self.full.wheel.abs() >= 30.0 { let d = if self.full.wheel < 0.0 { 1 } else { -1 }; self.full.wheel = 0.0; self.step(d); self.full.next_at = None; } }
    /// The current picture with zoom, focus marks and information. Used for the whole screen and inside the window.
    pub fn one_picture(&mut self, ui: &mut egui::Ui, v: Rect, p: &std::path::Path, inside: bool) -> egui::Response {
        let a = ui.interact(v, ui.id().with("one"), Sense::click_and_drag()); let dev = self.cfg.develop;
        if let Some(s) = self.views.get(p, dev).and_then(|e| e.size()) { let w = !self.cfg.wheel_zoom; self.pan_zoom(ui, &a, v, s, w); } else { self.full.toggle_zoom = false; self.full.zoom_by = 1.0; }
        let th = self.thumb(p).map(|t| t.id()); let mut cam = self.cam; let grow = self.cfg.grow;
        let l = self.views.draw(ui, ui.painter(), v, p, dev, &mut cam, grow, true, th, Color32::WHITE); self.cam = cam;
        if let Some(l) = &l { if self.cam.zoom.is_some() { self.overview(ui, v, l); } self.draw_sharpness(ui, v, p, l, !inside); self.magnifier(ui, v, p, l); }
        self.hud(ui, v, p, l.as_ref());
        // wheel: next and previous picture
        let (s, ctrl) = ui.input(|i| (i.raw_scroll_delta.y, i.modifiers.command));
        if a.hovered() && s != 0.0 && !self.cfg.wheel_zoom { if ctrl { self.full.zoom_by = (s / 200.0).exp(); ui.ctx().request_repaint(); } else { self.wheel_step(s); } }
        a.context_menu(|ui| self.picture_menu(ui)); a
    }
    /// The round or square glass under the mouse, while the button is held.
    fn magnifier(&mut self, ui: &egui::Ui, v: Rect, p: &std::path::Path, l: &Look) {
        let Some(q) = self.full.lens.take() else { return }; let r = self.cfg.lens_size.clamp(120.0, 900.0) / 2.0; let z = self.cfg.lens_power.clamp(0.5, 8.0); let round = self.cfg.lens == 1;
        let shape: Vec<Pos2> = if round { (0..72).map(|i| { let a = i as f32 / 72.0 * std::f32::consts::TAU; q + vec2(a.cos(), a.sin()) * r }).collect() } else { vec![q + vec2(-r, -r), q + vec2(r, -r), q + vec2(r, r), q + vec2(-r, r)] };
        let pt = ui.painter().with_clip_rect(v); pt.add(egui::Shape::convex_polygon(shape.clone(), Color32::BLACK, Stroke::NONE)); self.views.lens(ui.ctx(), &pt, p, self.cfg.develop, l.rect, q, z, &shape);
        for (w, c) in [(5.0_f32, Color32::from_black_alpha(170)), (2.5, Color32::WHITE)] { pt.add(egui::Shape::closed_line(shape.clone(), Stroke::new(w, c))); }
        pt.text(q + vec2(0.0, r + 14.0), Align2::CENTER_CENTER, format!("{:.0} %", z * 100.0), FontId::proportional(14.0), Color32::WHITE); ui.ctx().set_cursor_icon(egui::CursorIcon::None); ui.ctx().request_repaint();
    }
    /// Focus point of the picture that is looked at, while the focus check is on.
    fn spot_now(&self) -> Option<crate::focus::Spot> { if self.sharp_mode == 0 { return None; } let p = if self.mode == Mode::Compare { self.compare.get(self.focus).cloned() } else { self.current() }?; self.sharp.get(&p)?.as_ref()?.af.spots.first().copied() }
    pub fn sharp_text(r: &crate::focus::Report) -> String {
        use crate::focus::{verdict, Verdict::*};
        // the living subject counts more than the camera's frame
        if let Some(q) = r.subject { let n = match q.kind { crate::subject::Kind::Bird => t("Bird"), crate::subject::Kind::Animal => t("Animal"), crate::subject::Kind::Person => t("Person") }; let mut s = format!("{n}: {}", match verdict(r.on_subject) { Sharp => t("in focus"), Soft => t("a little soft"), Blurred => t("not in focus"), Unknown => t("cannot tell") }); if let Some(b) = r.on_subject { s += &format!("  ·  {} {b:.1} px", t("edge width")); } return s; }
        let b = if r.af.spots.is_empty() { r.best.map(|b| b.blur) } else { r.at_spot };
        let mut s = match (verdict(b), r.af.spots.is_empty()) { (Unknown, _) => t("Cannot tell: no clear edges here"), (Sharp, false) => t("Sharp at the focus point"), (Soft, false) => t("A little soft at the focus point"), (Blurred, false) => t("Not sharp at the focus point"), (Sharp, true) => t("Has sharp places"), (Soft, true) => t("A little soft everywhere"), (Blurred, true) => t("Nothing is sharp") }.to_string();
        if let Some(b) = b { s += &format!("  ·  {} {b:.1} px", t("edge width")); } s
    }
    /// Draws the camera's focus area and what was measured there. Marks have a dark and a light line, so they are seen on every picture.
    fn draw_sharpness(&mut self, ui: &egui::Ui, v: Rect, p: &std::path::Path, l: &Look, big: bool) {
        if self.sharp_mode == 0 { return; }
        let r = self.sharpness(p); let pt = ui.painter().with_clip_rect(v); let at = |x: f32, y: f32| pos2(l.rect.left() + x * l.rect.width(), l.rect.top() + y * l.rect.height());
        let label = |q: Pos2, s: &str| { let g = pt.layout_no_wrap(s.into(), FontId::proportional(if big { 16.0 } else { 13.0 }), Color32::WHITE); let b = Rect::from_center_size(q, g.size() + vec2(20.0, 10.0)); let b = b.translate(vec2((v.left() + 6.0 - b.left()).max(0.0) + (v.right() - 6.0 - b.right()).min(0.0), (v.top() + 6.0 - b.top()).max(0.0) + (v.bottom() - 6.0 - b.bottom()).min(0.0))); pt.rect_filled(b, 7.0, Color32::from_black_alpha(190)); pt.galley(b.min + vec2(10.0, 5.0), g, Color32::WHITE); };
        let bottom = pos2(v.center().x, v.bottom() - if big { 40.0 } else { 18.0 });
        let Some(r) = r else { label(bottom, t("Measuring the sharpness")); return };
        let (area, point) = (self.cfg.mark_spot != 1, self.cfg.mark_spot != 0);
        if self.sharp_mode == 2 {
            let mut m = egui::Mesh::default(); let s = vec2(r.cw * l.rect.width(), r.ch * l.rect.height());
            for c in r.cells.iter().filter(|c| c.blur <= crate::focus::SHARP) { let q = Rect::from_min_size(at(c.x, c.y), s); if q.intersects(v) { m.add_colored_rect(q, Color32::from_rgba_unmultiplied(255, 225, 0, 70)); } } pt.add(m);
        }
        let mut low: Option<Rect> = None;
        if let Some(q) = r.subject.filter(|_| self.cfg.mark_subject) { let q = Rect::from_center_size(at(q.x, q.y), vec2(q.w * l.rect.width(), q.h * l.rect.height())); for (w, c) in [(3.5_f32, Color32::from_black_alpha(150)), (1.5, Color32::from_rgb(90, 220, 210))] { pt.rect_stroke(q, 6.0, Stroke::new(w, c), StrokeKind::Middle); } low = Some(q); }
        for s in &r.af.spots {
            let q = Rect::from_center_size(at(s.x, s.y), vec2((s.w * l.rect.width()).max(26.0), (s.h * l.rect.height()).max(26.0))); if low.is_none_or(|o| q.bottom() > o.bottom()) { low = Some(q); }
            if point { let m = at(s.x, s.y); for (w, c) in [(4.5_f32, Color32::from_black_alpha(200)), (2.0, Color32::WHITE)] { let st = Stroke::new(w, c); if !area { pt.circle_stroke(m, 9.0, st); } for d in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] { pt.line_segment([m + d * 3.0, m + d * if area { 10.0 } else { 15.0 }], st); } } }
            if area { for (w, c) in [(4.5_f32, Color32::from_black_alpha(200)), (2.0, Color32::WHITE)] {
                let k = (q.width().min(q.height()) * 0.3).max(7.0); let st = Stroke::new(w, c);
                for (x, y, dx, dy) in [(q.left(), q.top(), 1.0, 1.0), (q.right(), q.top(), -1.0, 1.0), (q.left(), q.bottom(), 1.0, -1.0), (q.right(), q.bottom(), -1.0, -1.0)] { pt.line_segment([pos2(x, y), pos2(x + k * dx, y)], st); pt.line_segment([pos2(x, y), pos2(x, y + k * dy)], st); }
            } }
        }
        if !self.cfg.mark_text { return; }
        let mut s = Self::sharp_text(&r); if r.af.spots.is_empty() && r.subject.is_none() { s = format!("{}  ·  {s}", t("The camera saved no focus point")); }
        match low { Some(q) if v.intersects(q) => label(q.center_bottom() + vec2(0.0, 24.0), &s), _ => label(bottom, &s) }
    }
    /// Small map in the corner while zoomed in.
    fn overview(&mut self, ui: &egui::Ui, v: Rect, l: &Look) {
        let Some(p) = self.current() else { return }; let Some(th) = self.thumb(&p) else { return };
        let s = th.size_vec2(); let s = s * (170.0 / s.x.max(s.y)); let r = Rect::from_min_size(v.right_bottom() - s - vec2(18.0, 18.0), s);
        ui.painter().rect_filled(r.expand(3.0), 5.0, Color32::from_black_alpha(170)); ui.painter().image(th.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(210));
        let f = |q: Pos2| pos2(r.left() + (q.x - l.rect.left()) / l.rect.width() * r.width(), r.top() + (q.y - l.rect.top()) / l.rect.height() * r.height());
        ui.painter().rect_stroke(Rect::from_min_max(f(v.min), f(v.max)).intersect(r), 2.0, Stroke::new(2.0_f32, Color32::WHITE), StrokeKind::Middle);
        ui.painter().text(r.left_top() - vec2(0.0, 8.0), Align2::LEFT_BOTTOM, format!("{:.0} %", l.scale * 100.0), FontId::proportional(14.0), Color32::WHITE);
    }
    fn hud(&mut self, ui: &egui::Ui, v: Rect, p: &std::path::Path, l: Option<&Look>) {
        let Some(f) = self.file(p).cloned() else { return };
        let pt = ui.painter(); let sh = |q: Pos2, a: Align2, s: &str, z: f32, c: Color32| { pt.text(q + vec2(1.0, 1.0), a, s, FontId::proportional(z), Color32::from_black_alpha(200)); pt.text(q, a, s, FontId::proportional(z), c); };
        let n = f.stars(); let mut x = v.left() + 18.0; let y = v.bottom() - 24.0;
        if n > 0 { for i in 0..n { style::star(pt, pos2(x + 1.0 + 10.0 + i as f32 * 21.0, y + 1.0), 20.0, true, Color32::from_black_alpha(200)); style::star(pt, pos2(x + 10.0 + i as f32 * 21.0, y), 20.0, true, style::STAR); } x += n as f32 * 21.0 + 12.0; } else if n == -1 { sh(pos2(x, y), Align2::LEFT_CENTER, &format!("{} {}", ic::PROHIBIT, t("Rejected")), 16.0, Color32::from_rgb(255, 130, 130)); x += 120.0; }
        if f.label() > 0 { style::label_dot(pt, Rect::from_center_size(pos2(x + 8.0, y), vec2(18.0, 18.0)), f.label()); x += 28.0; }
        if self.tags.contains(p) { sh(pos2(x, y), Align2::LEFT_CENTER, ic::TAG, 18.0, Color32::WHITE); }
        if self.cfg.hist && !self.cfg.facts { if let Some(h) = self.views.get(p, self.cfg.develop).and_then(|e| e.hist.as_deref()) { style::draw_histogram(pt, Rect::from_min_size(pos2(v.right() - 218.0, v.top() + 14.0), vec2(204.0, 100.0)), h); } }
        if self.cfg.facts {
            let i = f.info.clone().unwrap_or_default(); let dev = self.views.get(p, self.cfg.develop).and_then(|e| e.small.as_ref()).is_some_and(|s| s.developed);
            let mut s = format!("{}   {} / {}", f.name, self.cur + 1, self.shown.len()); if decode::is_raw(p) { s += if dev { "   RAW" } else { "   RAW (JPEG)" }; }
            sh(v.left_top() + vec2(18.0, 24.0), Align2::LEFT_CENTER, &s, 17.0, Color32::WHITE);
            sh(v.left_top() + vec2(18.0, 48.0), Align2::LEFT_CENTER, &[style::shot_line(&i), meta::date_text(f.when()), l.map(|l| format!("{:.0} × {:.0}   {:.0} %", l.size.x, l.size.y, l.scale * 100.0)).unwrap_or_default()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join("   ·   "), 14.0, Color32::from_gray(225));
            if !i.words.is_empty() { sh(v.left_top() + vec2(18.0, 70.0), Align2::LEFT_CENTER, &i.words.iter().map(|w| format!("#{w}")).collect::<Vec<_>>().join("  "), 14.0, Color32::from_gray(225)); }
            if let Some(h) = self.views.get(p, self.cfg.develop).and_then(|e| e.hist.as_deref()) { style::draw_histogram(pt, Rect::from_min_size(pos2(v.right() - 218.0, v.top() + 14.0), vec2(204.0, 100.0)), h); }
        }
    }
    /// Shows for a moment what was just set.
    fn flash(&mut self, ctx: &egui::Context) {
        let Some((t0, s, l)) = self.full.flash else { return };
        let k = t0.elapsed().as_secs_f32(); if k > 0.9 { self.full.flash = None; return; }
        let al = ((0.9 - k) / 0.35).min(1.0); let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("flash"))); let c = pos2(ctx.screen_rect().center().x, ctx.screen_rect().bottom() - 110.0);
        p.rect_filled(Rect::from_center_size(c, vec2(260.0, 62.0)), 16.0, Color32::from_black_alpha((170.0 * al) as u8));
        match (s, l) { (Some(-1), _) => { p.text(c, Align2::CENTER_CENTER, format!("{} {}", ic::PROHIBIT, t("Rejected")), FontId::proportional(24.0), Color32::from_rgb(255, 130, 130).gamma_multiply(al)); } (Some(n), _) => for i in 0..5 { let on = i < n; style::star(&p, c + vec2((i as f32 - 2.0) * 44.0, 0.0), 36.0, on, if on { style::STAR.gamma_multiply(al) } else { Color32::from_white_alpha((90.0 * al) as u8) }); }, (_, Some(l)) => { style::label_dot(&p, Rect::from_center_size(c - vec2(60.0, 0.0), vec2(30.0, 30.0)), l); p.text(c - vec2(30.0, 0.0), Align2::LEFT_CENTER, style::label_name(l), FontId::proportional(22.0), Color32::WHITE.gamma_multiply(al)); } _ => {} }
        ctx.request_repaint();
    }
    /// Panels at the four edges: pictures above, tools left, information right, control bar below.
    fn flys(&mut self, ctx: &egui::Context, slides: bool) {
        let s = ctx.screen_rect(); let m = ctx.input(|i| i.pointer.hover_pos()); let down = ctx.input(|i| i.pointer.any_down()) && self.full.hold.is_some() || self.cam.zoom.is_some() && ctx.input(|i| i.pointer.any_down());
        let open = self.full.fly; let old = self.full.entered.elapsed().as_millis() < 700;
        let menu = egui::Popup::is_any_open(ctx);
        let hot = |i: usize, near: bool, inside: bool| if old || down { 0.0 } else if near || (open[i] > 0.0 && (inside || menu)) { 1.0 } else { 0.0 };
        let (w_l, w_r, h_t, h_b) = (320.0, 340.0, 150.0, 76.0);
        let want = match m { Some(p) => [hot(0, p.y < s.top() + 5.0, p.y < s.top() + h_t + 10.0), hot(1, p.x < s.left() + 5.0, p.x < s.left() + w_l + 10.0), hot(2, p.x > s.right() - 5.0, p.x > s.right() - w_r - 10.0), hot(3, p.y > s.bottom() - 8.0, p.y > s.bottom() - h_b - 10.0)], None => [0.0; 4] };
        for i in 0..4 { if slides && i != 3 { self.full.fly[i] = 0.0; continue; } let other = (0..4).any(|j| j != i && open[j] > 0.5); self.full.fly[i] = ctx.animate_value_with_time(egui::Id::new(("fly", i)), if want[i] > 0.0 && (!other || open[i] > 0.0) { 1.0 } else { 0.0 }, 0.13); }
        let fr = egui::Frame::new().fill(ctx.style().visuals.panel_fill.gamma_multiply(0.97)).inner_margin(10);
        let f = self.full.fly;
        if f[0] > 0.0 { egui::Area::new("top".into()).fixed_pos(s.min - vec2(0.0, h_t * (1.0 - f[0]))).order(egui::Order::Foreground).show(ctx, |ui| fr.show(ui, |ui| { ui.set_width(s.width() - 20.0); ui.set_height(h_t - 20.0); self.film(ui, 122.0, true); })); }
        if f[1] > 0.0 { egui::Area::new("lft".into()).fixed_pos(s.min - vec2(w_l * (1.0 - f[1]), 0.0)).order(egui::Order::Foreground).show(ctx, |ui| fr.show(ui, |ui| { ui.set_width(w_l - 20.0); ui.set_height(s.height() - 20.0); egui::ScrollArea::vertical().show(ui, |ui| { ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT; ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE; ui.style_mut().spacing.item_spacing.y = 2.0; ui.label(style::bold(t("File"))); self.file_menu(ui); ui.add_space(10.0); ui.label(style::bold(t("Tools"))); self.tools_menu(ui); self.create_menu(ui); }); })); }
        if f[2] > 0.0 { egui::Area::new("rgt".into()).fixed_pos(pos2(s.right() - w_r * f[2], s.top())).order(egui::Order::Foreground).show(ctx, |ui| fr.show(ui, |ui| { ui.set_width(w_r - 20.0); ui.set_height(s.height() - 20.0); self.facts(ui); })); }
        if f[3] > 0.0 { egui::Area::new("btm".into()).fixed_pos(pos2(s.left(), s.bottom() - h_b * f[3])).order(egui::Order::Foreground).show(ctx, |ui| fr.show(ui, |ui| { ui.set_width(s.width() - 20.0); ui.set_height(h_b - 20.0); self.bar(ui, slides); })); }
    }
    pub fn film(&mut self, ui: &mut egui::Ui, h: f32, flying: bool) {
        let cw = (h * 1.23).max(110.0); let mut need = vec![]; let mut go = None; let mut big = false;
        egui::ScrollArea::horizontal().auto_shrink(false).show_viewport(ui, |ui, vp| {
            ui.set_width(self.shown.len() as f32 * cw); ui.set_height(h);
            let o = ui.min_rect().min; let (a, b) = ((vp.left() / cw) as usize, ((vp.right() / cw) as usize + 1).min(self.shown.len()));
            if self.scroll_to || (flying && self.full.fly[0] < 0.5) { self.scroll_to = false; ui.scroll_to_rect(Rect::from_min_size(o + vec2(self.cur as f32 * cw, 0.0), vec2(cw, h)), Some(egui::Align::Center)); }
            for i in a..b { let Some(f) = self.at(i).cloned() else { break }; let r = Rect::from_min_size(o + vec2(i as f32 * cw + 3.0, 0.0), vec2(cw - 6.0, h)); let e = ui.interact(r, ui.id().with(("f", i)), Sense::click());
                ui.painter().rect_filled(r, 8.0, if e.hovered() { ui.visuals().widgets.hovered.bg_fill } else { ui.visuals().extreme_bg_color }); if !flying && self.sel.contains(&f.path) { ui.painter().rect_filled(r, 8.0, ui.visuals().selection.bg_fill.gamma_multiply(0.55)); } if i == self.cur { ui.painter().rect_stroke(r, 8.0, Stroke::new(2.5_f32, ui.visuals().hyperlink_color), StrokeKind::Inside); }
                if let Some(t) = self.thumb(&f.path) { let s = t.size_vec2(); let b = r.shrink(6.0); let k = (b.width() / s.x).min((b.height() - 14.0) / s.y); ui.painter().image(t.id(), Rect::from_center_size(b.center() - vec2(0.0, 7.0), s * k), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); } else if !self.thumbs.contains_key(&f.path) { need.push(f.path.clone()); }
                for k in 0..f.stars().max(0) { style::star(ui.painter(), pos2(r.left() + 14.0 + k as f32 * 13.0, r.bottom() - 11.0), 12.0, true, style::STAR); }
                if f.stars() == -1 { ui.painter().text(pos2(r.left() + 14.0, r.bottom() - 11.0), Align2::CENTER_CENTER, ic::PROHIBIT, FontId::proportional(14.0), Color32::from_rgb(235, 90, 90)); }
                let mut x = r.right() - 14.0; if f.label() > 0 { style::label_dot(ui.painter(), Rect::from_center_size(pos2(x, r.bottom() - 11.0), vec2(13.0, 13.0)), f.label()); x -= 18.0; } if self.tags.contains(&f.path) { ui.painter().text(pos2(x, r.bottom() - 11.0), Align2::CENTER_CENTER, ic::TAG, FontId::proportional(13.0), ui.visuals().hyperlink_color); }
                if e.clicked() || (e.secondary_clicked() && !self.sel.contains(&f.path)) { go = Some(i); } if e.double_clicked() && !flying { big = true; }
                if !flying { let e = e.on_hover_text(&f.name); e.context_menu(|ui| self.picture_menu(ui)); } }
        });
        self.need_thumbs(need);
        if let Some(i) = go { let m = if flying { Default::default() } else { ui.input(|i| i.modifiers) }; self.select(i, m); self.cam = Default::default(); }
        if big { self.set_mode(Mode::Full); }
    }
    /// Information about the current picture.
    fn facts(&mut self, ui: &mut egui::Ui) {
        let Some(f) = self.at(self.cur).cloned() else { return }; let i = f.info.clone().unwrap_or_default();
        ui.label(style::bold(&f.name).size(16.0)); ui.label(RichText::new(f.path.parent().map(|p| p.display().to_string()).unwrap_or_default()).small().weak()); ui.add_space(6.0);
        if let Some(s) = style::stars(ui, i.rating, 24.0) { self.rate(Some(s), None); }
        ui.horizontal(|ui| for l in 0..=5u8 { let (r, a) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click()); let q = r.shrink(3.0); if l == 0 { ui.painter().text(q.center(), Align2::CENTER_CENTER, ic::X, FontId::proportional(14.0), style::soft(ui)); } else { style::label_dot(ui.painter(), q, l); } if i.label == l && l > 0 { ui.painter().rect_stroke(r, 7.0, Stroke::new(2.0_f32, ui.visuals().text_color()), StrokeKind::Inside); } if a.clicked() { self.rate(None, Some(l)); } a.on_hover_text(style::label_name(l)); });
        ui.add_space(8.0);
        if let Some(h) = self.views.get(&f.path, self.cfg.develop).and_then(|e| e.hist.as_deref()) { let w = ui.available_width(); style::histogram(ui, h, vec2(w, 130.0)); }
        ui.add_space(8.0);
        egui::Grid::new("facts").num_columns(2).spacing([16.0, 7.0]).show(ui, |ui| {
            let mut row = |a: &str, b: String| if !b.is_empty() { ui.label(RichText::new(a).weak()); ui.add(egui::Label::new(b).wrap()); ui.end_row(); };
            row(if i.taken != 0 { t("Date taken") } else { t("File date") }, meta::date_text(f.when())); row(t("Size"), if i.w > 0 { format!("{} × {}  ({:.1} MP)", i.w, i.h, (i.w * i.h) as f32 / 1e6) } else { String::new() }); row(t("File size"), style::bytes(f.size)); row(t("Camera"), [i.make.clone(), i.model.clone()].join(" ").trim().into()); row(t("Lens"), i.lens.clone()); row(t("Shutter"), meta::shutter_text(i.shutter)); row(t("Aperture"), if i.aperture > 0.0 { format!("f/{}", (i.aperture * 10.0).round() / 10.0) } else { String::new() }); row("ISO", if i.iso > 0 { i.iso.to_string() } else { String::new() }); row(t("Focal length"), if i.focal > 0.0 { format!("{:.0} mm", i.focal) } else { String::new() });
        });
        ui.add_space(4.0);
        let r = if self.sharp_mode > 0 { self.sharpness(&f.path) } else { self.sharp.get(&f.path).map(|r| r.clone().unwrap_or_default()) };
        if let Some(r) = r { ui.add(egui::Label::new(Self::sharp_text(&r)).wrap()); }
        if style::icon_sized(ui, ic::CROSSHAIR, t("Focus check: is it sharp, and where? (O)"), self.sharp_mode > 0, 34.0).clicked() { self.next_sharp_mode(); }
        if let Some((a, b)) = i.gps { if ui.button(format!("{} {a:.5}, {b:.5}", ic::MAP_PIN)).on_hover_text(t("Show on a map in the web browser")).clicked() { let _ = crate::sys::open(format!("https://www.openstreetmap.org/?mlat={a:.6}&mlon={b:.6}#map=15/{a:.6}/{b:.6}").as_ref()); } }
        ui.add_space(4.0); ui.horizontal_wrapped(|ui| { for w in &i.words { ui.label(RichText::new(format!("#{w}")).color(ui.visuals().hyperlink_color)); } if ui.button(format!("{} {}", ic::HASH, t("Keywords"))).on_hover_text("G").clicked() { self.edit_words(); } });
        if ui.button(format!("{} {}", ic::INFO, t("All information"))).clicked() { self.dlg = Some(Dialog::info(f.path)); }
    }
    fn bar(&mut self, ui: &mut egui::Ui, slides: bool) {
        ui.horizontal_centered(|ui| {
            let n = 44.0; let b = |ui: &mut egui::Ui, i, h: String, on| style::icon_sized(ui, i, &h, on, n).clicked();
            if b(ui, ic::ARROW_LEFT, t("Previous picture").into(), false) { self.step(-1); self.full.next_at = None; }
            if slides { if b(ui, if self.full.pause { ic::PLAY } else { ic::PAUSE }, t("Pause (P)").into(), false) { self.full.pause = !self.full.pause; self.full.next_at = None; } }
            if b(ui, ic::ARROW_RIGHT, t("Next picture").into(), false) { self.step(1); self.full.next_at = None; }
            ui.label(style::bold(format!("{} / {}", self.cur + 1, self.shown.len()))); ui.separator();
            let s = self.at(self.cur).map(|f| f.stars()).unwrap_or(0); if let Some(k) = style::stars(ui, s, 26.0) { self.rate(Some(k), None); }
            if b(ui, ic::PROHIBIT, format!("{} (X)", t("Rejected")), s == -1) { self.rate(Some(if s == -1 { 0 } else { -1 }), None); }
            let tg = self.current().is_some_and(|p| self.tags.contains(&p)); if b(ui, ic::TAG, format!("{} (T)", t("Tag or untag")), tg) { self.toggle_tag(); }
            ui.separator();
            if !slides {
                if b(ui, ic::MAGNIFYING_GLASS_MINUS, t("Smaller").into(), false) { self.full.zoom_by = 0.8; } if b(ui, ic::MAGNIFYING_GLASS_PLUS, t("Larger").into(), false) { self.full.zoom_by = 1.25; } if b(ui, ic::FRAME_CORNERS, t("All pixels or whole picture (A)").into(), self.cam.zoom.is_some()) { self.full.toggle_zoom = true; }
                ui.separator();
                if b(ui, ic::ARROW_COUNTER_CLOCKWISE, format!("{} (L)", t("Turn left without loss")), false) { self.turn(8); } if b(ui, ic::ARROW_CLOCKWISE, format!("{} (R)", t("Turn right without loss")), false) { self.turn(6); }
                if b(ui, ic::SLIDERS, format!("{} (E)", t("Edit")), false) { self.start_edit(); } if b(ui, ic::ARROW_SQUARE_OUT, self.outside_hint(), false) { self.open_outside(); } if b(ui, ic::COLUMNS, format!("{} (C)", t("Compare")), false) { self.start_compare(); } if b(ui, ic::PLAY, format!("{} (S)", t("Slide show")), false) { self.start_slides(); }
                if b(ui, ic::APERTURE, t("Develop RAW from the sensor data (D)").into(), self.cfg.develop) { self.cfg.develop = !self.cfg.develop; } let c = style::icon_sized(ui, ic::CROSSHAIR, &format!("{}\n{}", t("Focus check: is it sharp, and where? (O)"), t("Right click: point or area")), self.sharp_mode > 0, n); if c.clicked() { self.next_sharp_mode(); } c.context_menu(|ui| self.focus_menu(ui)); if b(ui, ic::HASH, format!("{} (G)", t("Keywords")), false) { self.edit_words(); } if b(ui, ic::INFO, t("Information on the picture (I)").into(), self.cfg.facts) { self.cfg.facts = !self.cfg.facts; }
                if b(ui, ic::TRASH, t("Delete").into(), false) { self.dlg = Some(Dialog::Delete(self.targets())); }
            } else { if b(ui, ic::MUSIC_NOTES, t("Slide show settings").into(), false) { self.dlg = Some(Dialog::Slides); } ui.add(egui::Slider::new(&mut self.cfg.slide_secs, 1.0..=60.0).logarithmic(true).suffix(" s")); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| if b(ui, ic::X, t("Back to the folder (Esc)").into(), false) { self.set_mode(Mode::Browse); });
        });
    }

    // ---------- slide show ----------
    fn slide(&mut self, ui: &egui::Ui, v: Rect, p: PathBuf) {
        let dev = self.cfg.develop; let pt = ui.painter().clone();
        let ready = self.views.get(&p, dev).is_some_and(|e| e.small.is_some() || e.error.is_some());
        if !ready { self.views.prepare(&p, dev, true); }
        if ready && self.full.last.as_ref() != Some(&p) {
            let n = self.full.rnd(); self.full.fx = match self.cfg.slide_fx { 0 => 1 + n % 22, k => k }; if self.cfg.slide_fx == 0 && self.full.fx == 2 { self.full.fx = 1; }
            self.full.fading = self.full.last.clone().filter(|_| self.full.fx != 2).map(|l| (l, Instant::now(), self.full.fx)); self.full.last = Some(p.clone()); self.full.next_at = None;
        }
        let secs = self.cfg.slide_secs.max(0.5); let len = if self.full.fx == 1 || self.full.fx >= 22 { 1.2f32 } else { 0.8 }.min(secs * 0.5);
        if ready && !self.full.pause && self.dlg.is_none() { let at = *self.full.next_at.get_or_insert_with(|| Instant::now() + Duration::from_secs_f32(secs + len)); if Instant::now() >= at { self.full.next_at = None; if self.cfg.slide_mixed && self.shown.len() > 2 { let c = self.cur; let k = 1 + self.full.rnd() % (self.shown.len() - 1); self.cur = (c + k) % self.shown.len(); } else { let a = self.cfg.around; self.cfg.around = true; self.step(1); self.cfg.around = a; } } ui.ctx().request_repaint_after(at.saturating_duration_since(Instant::now())); }
        let shown = self.full.last.clone().unwrap_or(p); let walk = self.cfg.slide_fx == 23;
        let el = self.full.next_at.map(|t| 1.0 - t.saturating_duration_since(Instant::now()).as_secs_f32() / (secs + len)).unwrap_or(if self.full.pause { 0.5 } else { 0.0 });
        let one = |app: &mut App, p: &std::path::Path, clip: Rect, at: Rect, tint: Color32, move_: f32| {
            let mut r = at; if walk { let k = 1.0 + 0.09 * move_; let h = p.to_string_lossy().bytes().map(|b| b as u32).sum::<u32>(); let d = vec2([-1.0, 1.0, 0.5][h as usize % 3], [0.6, -0.8, 1.0, -0.4][h as usize % 4]) * at.size() * 0.018 * (move_ - 0.5) * 2.0; r = Rect::from_center_size(at.center() + d, at.size() * k); }
            app.views.draw(ui, &pt.with_clip_rect(clip.intersect(v)), r, p, dev, &mut Cam::default(), true, !walk && at == v, None, tint);
        };
        let ease = |k: f32| k * k * (3.0 - 2.0 * k); let al = |k: f32| Color32::from_white_alpha((k.clamp(0.0, 1.0) * 255.0) as u8);
        if let Some((old, t0, fx)) = self.full.fading.clone() {
            let k = t0.elapsed().as_secs_f32() / len; if k >= 1.0 { self.full.fading = None; }
            let k = ease(k.min(1.0)); let (w, h) = (v.width(), v.height()); let mv = |x: f32, y: f32| v.translate(vec2(w * x, h * y)); let q = 1.0 - k;
            let black = |r: Rect| { pt.with_clip_rect(r.intersect(v)).rect_filled(v, 0.0, Color32::BLACK); };
            match fx {
                3..=6 => { one(self, &old, v, v, Color32::WHITE, 1.0); let r = [mv(q, 0.0), mv(-q, 0.0), mv(0.0, q), mv(0.0, -q)][fx - 3]; black(r); one(self, &shown, r, r, Color32::WHITE, el); }
                7..=10 => { let (a, b) = [(mv(-k, 0.0), mv(q, 0.0)), (mv(k, 0.0), mv(-q, 0.0)), (mv(0.0, -k), mv(0.0, q)), (mv(0.0, k), mv(0.0, -q))][fx - 7]; one(self, &old, a, a, Color32::WHITE, 1.0); one(self, &shown, b, b, Color32::WHITE, el); }
                11..=19 => { one(self, &old, v, v, Color32::WHITE, 1.0); for r in pieces(fx, v, k) { black(r); one(self, &shown, r, v, Color32::WHITE, el); } }
                20 => { one(self, &old, v, v, al(q), 1.0); one(self, &shown, v, Rect::from_center_size(v.center(), v.size() * (0.6 + 0.4 * k)), al(k), el); }
                21 => { one(self, &old, v, Rect::from_center_size(v.center(), v.size() * (1.0 + 0.5 * k)), al(q), 1.0); one(self, &shown, v, v, al(k), el); }
                22 => if k < 0.5 { one(self, &old, v, v, al(1.0 - k * 2.0), 1.0); } else { one(self, &shown, v, v, al(k * 2.0 - 1.0), el); },
                // the old picture stays and fades below the new one, so the light does not dip
                _ => { one(self, &old, v, v, al(q), 1.0); one(self, &shown, v, v, al(k), el); }
            }
            ui.ctx().request_repaint();
        } else { one(self, &shown, v, v, Color32::WHITE, el); if walk && !self.full.pause { ui.ctx().request_repaint(); } }
        if self.cfg.slide_names { if let Some(n) = shown.file_stem() { let mut n = n.to_string_lossy().into_owned(); if self.cfg.slide_info { if let Some(i) = self.file(&shown).and_then(|f| f.info.as_ref()) { let l = style::shot_line(i); if !l.is_empty() { n += &format!("   ·   {l}"); } } } let q = v.center_bottom() - vec2(0.0, 30.0); pt.text(q + vec2(1.5, 1.5), Align2::CENTER_CENTER, &n, FontId::proportional(19.0), Color32::from_black_alpha(210)); pt.text(q, Align2::CENTER_CENTER, &n, FontId::proportional(19.0), Color32::WHITE); } }
    }

    // ---------- comparing ----------
    /// Zoom and place of one picture: the common ones, and what was changed only for this picture.
    fn cam_of(&self, p: &std::path::Path, v: Rect, s: Vec2, ppp: f32, grow: bool) -> Cam {
        let mut c = self.cam; let Some((k, d)) = self.alone.get(p) else { return c }; let z = c.scale(v, s, ppp, grow) * k; c.mid += *d; c.zoom = Some(z); c.rect(v, s, ppp, grow); c
    }
    pub fn compare_view(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("cmp").frame(egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(12, 6))).show(ctx, |ui| ui.horizontal(|ui| {
            ui.label(style::bold(t("Compare")).size(17.0)); if self.solo { for i in 0..self.compare.len() { if ui.selectable_label(self.focus == i, style::bold(format!("  {}  ", i + 1)).size(17.0)).clicked() { self.focus = i; } } ui.label(RichText::new(t("The arrow keys go from picture to picture. F or Esc: side by side again.")).weak()); } else { ui.add(egui::Label::new(RichText::new(t("All pictures zoom and move together; with Ctrl or the right mouse button only one. F shows one on the whole screen. Rate with 0 to 5.")).weak()).truncate()); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if style::icon(ui, ic::X, t("Back to the folder (Esc)"), false).clicked() { self.set_mode(Mode::Browse); } if style::icon(ui, ic::ARROWS_OUT, t("One picture on the whole screen (F)"), self.solo).clicked() { self.solo = !self.solo; } if style::icon(ui, ic::MAGNIFYING_GLASS_PLUS, t("Larger"), false).clicked() { self.full.zoom_by = 1.25; } if style::icon(ui, ic::MAGNIFYING_GLASS_MINUS, t("Smaller"), false).clicked() { self.full.zoom_by = 0.8; } if style::icon(ui, ic::FRAME_CORNERS, t("All pixels or whole picture (A)"), self.cam.zoom.is_some()).clicked() { self.full.toggle_zoom = true; } if style::icon(ui, ic::ARROW_SQUARE_OUT, &self.outside_hint(), false).clicked() { self.open_outside(); } { let c = style::icon(ui, ic::CROSSHAIR, t("Focus check: is it sharp, and where? (O)"), self.sharp_mode > 0); if c.clicked() { self.next_sharp_mode(); } c.context_menu(|ui| self.focus_menu(ui)); } if style::icon(ui, ic::CHART_BAR, t("Histogram"), self.cfg.facts).clicked() { self.cfg.facts = !self.cfg.facts; } });
        }));
        egui::CentralPanel::default().frame(egui::Frame::new().fill(ctx.style().visuals.extreme_bg_color)).show(ctx, |ui| {
            let r = ui.max_rect(); let n = self.compare.len(); if n == 0 { self.set_mode(Mode::Browse); return; }
            let solo = self.solo; let (c, rows) = if solo { (1, 1) } else if n == 4 { (2, 2) } else { (n, 1) }; let g = 6.0; let (w, h) = ((r.width() - g * (c as f32 + 1.0)) / c as f32, (r.height() - g * (rows as f32 + 1.0)) / rows as f32);
            let mut drop = None; let dev = self.cfg.develop;
            for i in 0..n {
                if solo && i != self.focus { continue; } let place = if solo { 0 } else { i };
                let p = self.compare[i].clone(); let q = Rect::from_min_size(r.min + vec2(g + (place % c) as f32 * (w + g), g + (place / c) as f32 * (h + g)), vec2(w, h));
                let foot = 62.0; let v = Rect::from_min_max(q.min, pos2(q.right(), q.bottom() - foot));
                ui.painter().rect_filled(q, 8.0, ui.visuals().panel_fill);
                let a = ui.interact(v, ui.id().with(("cmp", i)), Sense::click_and_drag());
                if a.clicked() || a.is_pointer_button_down_on() { self.focus = i; }
                if let Some(s) = self.views.get(&p, dev).and_then(|e| e.size()) { let mine = a.hovered() || a.dragged() || (!ui.rect_contains_pointer(r) && i == self.focus) || (i == self.focus && (self.full.toggle_zoom || self.full.zoom_by != 1.0)); let (ctrl, wheel) = ui.input(|i| (i.modifiers.command, i.raw_scroll_delta.y + i.raw_scroll_delta.x)); let one = a.dragged_by(PointerButton::Secondary) || (ctrl && a.dragged_by(PointerButton::Primary));
                    if (a.hovered() && ctrl && wheel != 0.0) || one { let grow = self.cfg.grow; let ppp = ui.ctx().pixels_per_point(); let now = self.cam_of(&p, v, s, ppp, grow).scale(v, s, ppp, grow); let e = self.alone.entry(p.clone()).or_insert((1.0, Vec2::ZERO)); if one { let d = a.drag_delta(); e.1 -= vec2(d.x / (s.x * now / ppp), d.y / (s.y * now / ppp)); } else { let k = (wheel / 200.0).exp(); if now * k < 32.0 && now * k > 0.01 { e.0 *= k; } } }
                    else if mine && !ctrl { self.pan_zoom(ui, &a, v, s, false); } }
                let th = self.thumb(&p).map(|t| t.id()); let grow = self.cfg.grow; let mut cam = match self.views.get(&p, dev).and_then(|e| e.size()) { Some(s) => self.cam_of(&p, v, s, ui.ctx().pixels_per_point(), grow), None => self.cam }; let own = self.alone.contains_key(&p);
                let l = self.views.draw(ui, ui.painter(), v, &p, dev, &mut cam, grow, true, th, Color32::WHITE); if i == self.focus && !own { self.cam = cam; }
                if let Some(l) = &l { self.draw_sharpness(ui, v, &p, l, false); self.magnifier(ui, v, &p, l); }
                if self.cfg.facts || self.cfg.hist { if let Some(h) = self.views.get(&p, dev).and_then(|e| e.hist.as_deref()) { style::draw_histogram(ui.painter(), Rect::from_min_size(v.right_top() + vec2(-166.0, 6.0), vec2(160.0, 80.0)), h); } }
                if i == self.focus && !solo { ui.painter().rect_stroke(q, 8.0, Stroke::new(3.0_f32, ui.visuals().hyperlink_color), StrokeKind::Inside); }
                let Some(f) = self.file(&p).cloned() else { continue }; let info = f.info.clone().unwrap_or_default();
                ui.scope_builder(egui::UiBuilder::new().max_rect(Rect::from_min_max(pos2(q.left() + 12.0, q.bottom() - foot + 4.0), q.max - vec2(8.0, 4.0))), |ui| {
                    ui.horizontal(|ui| { if let Some(k) = style::stars(ui, info.rating, 19.0) { self.focus = i; self.rate(Some(k), None); } if style::icon_sized(ui, ic::TAG, t("Tag or untag"), self.tags.contains(&p), 28.0).clicked() { self.focus = i; self.toggle_tag(); } if style::icon_sized(ui, ic::PROHIBIT, t("Rejected"), info.rating == -1, 28.0).clicked() { self.focus = i; self.rate(Some(if info.rating == -1 { 0 } else { -1 }), None); } if info.label > 0 { let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover()); style::label_dot(ui.painter(), r, info.label); } ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if n > 2 && style::icon_sized(ui, ic::X, t("Take out of the comparison"), false, 28.0).clicked() { drop = Some(i); } if style::icon_sized(ui, ic::TRASH, t("Delete"), false, 28.0).clicked() { self.focus = i; self.dlg = Some(Dialog::Delete(vec![p.clone()])); } ui.add(egui::Label::new(style::bold(&f.name)).truncate()); }); });
                    ui.add(egui::Label::new(RichText::new(format!("{}{}", style::shot_line(&info), l.map(|l| format!("  ·  {:.0} %", l.scale * 100.0)).unwrap_or_default())).small().weak()).truncate());
                });
            }
            self.full.toggle_zoom = false; self.full.zoom_by = 1.0;
            if let Some(i) = drop { self.compare.remove(i); self.focus = 0; }
        });
        self.flash(ctx);
    }
}
