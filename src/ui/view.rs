//! The picture view with zoom. A small version appears at once, a sharp one follows, and all pixels when zoomed in.
use super::work::{Msg, ViewJob, ViewKey, Work};
use crate::decode::{Pic, Shot};
use eframe::egui::{self, pos2, vec2, Color32, ColorImage, Pos2, Rect, TextureFilter, TextureHandle, TextureOptions, Vec2};
use std::{collections::HashMap, path::{Path, PathBuf}, sync::Arc, time::Instant};

pub fn smooth() -> TextureOptions { TextureOptions { magnification: TextureFilter::Linear, minification: TextureFilter::Linear, mipmap_mode: Some(TextureFilter::Linear), ..Default::default() } }
pub fn texture(ctx: &egui::Context, p: &Pic, o: TextureOptions) -> TextureHandle {
    let m = ctx.input(|i| i.max_texture_side).min(8192);
    if p.w.max(p.h) > m { let (w, h) = p.fit(m, m); return texture(ctx, &p.resized(w, h), o); }
    ctx.load_texture("p", ColorImage::from_rgba_unmultiplied([p.w, p.h], &p.px), o)
}

/// A very large picture on the graphics card, in tiles. Only visible tiles are sent.
pub struct Tiles { pub pic: Arc<Pic>, t: HashMap<(usize, usize), TextureHandle> }
const SIDE: usize = 1024;
impl Tiles {
    pub fn new(pic: Arc<Pic>) -> Tiles { Tiles { pic, t: HashMap::new() } }
    /// Forgets the tiles that touch this area, after painting on the picture.
    pub fn changed(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) { self.t.retain(|(x, y), _| { let (a, b) = ((x * SIDE) as f32, (y * SIDE) as f32); a > x1 + 4.0 || b > y1 + 4.0 || a + (SIDE as f32) < x0 - 4.0 || b + (SIDE as f32) < y0 - 4.0 }); }
    pub fn draw(&mut self, ctx: &egui::Context, p: &egui::Painter, r: Rect, near: bool, shape: Option<&[Pos2]>) {
        let k = r.width() / self.pic.w as f32;
        let c = p.clip_rect().intersect(r);
        if !c.is_positive() { return; }
        let f = |v: f32, o: f32, m: usize| (((v - o) / k).max(0.0) as usize / SIDE).min(m.saturating_sub(1) / SIDE);
        let mut left = 5; let mut seen = vec![];
        for y in f(c.top(), r.top(), self.pic.h)..=f(c.bottom(), r.top(), self.pic.h) { for x in f(c.left(), r.left(), self.pic.w)..=f(c.right(), r.left(), self.pic.w) {
            let (px, py) = (x * SIDE, y * SIDE);
            let (w, h) = (SIDE.min(self.pic.w - px), SIDE.min(self.pic.h - py));
            // a small overlap hides the seams
            let (ax, ay) = (px.saturating_sub(4), py.saturating_sub(4));
            let (bx, by) = ((px + w + 4).min(self.pic.w), (py + h + 4).min(self.pic.h));
            let (tw, th) = (bx - ax, by - ay);
            if !self.t.contains_key(&(x, y)) {
                if left == 0 { ctx.request_repaint(); continue; } left -= 1;
                let mut b = Vec::with_capacity(tw * th * 4);
                for row in ay..by { b.extend_from_slice(&self.pic.px[(row * self.pic.w + ax) * 4..(row * self.pic.w + bx) * 4]); }
                self.t.insert((x, y), ctx.load_texture("t", ColorImage::from_rgba_unmultiplied([tw, th], &b), TextureOptions { magnification: if near { TextureFilter::Nearest } else { TextureFilter::Linear }, ..smooth() }));
            }
            seen.push((x, y));
            let q = Rect::from_min_size(r.min + vec2(px as f32, py as f32) * k, vec2(w as f32, h as f32) * k);
            let uv = Rect::from_min_max(pos2((px - ax) as f32 / tw as f32, (py - ay) as f32 / th as f32), pos2((px + w - ax) as f32 / tw as f32, (py + h - ay) as f32 / th as f32));
            match shape { Some(s) => cut_image(p, self.t[&(x, y)].id(), q, uv, s), None => { p.image(self.t[&(x, y)].id(), q, uv, Color32::WHITE); } }
        } }
        if self.t.len() > 90 { self.t.retain(|k, _| seen.contains(k)); }
    }
}

/// A picture that is only seen inside a shape without dents (the round magnifier).
fn cut_image(p: &egui::Painter, id: egui::TextureId, q: Rect, uv: Rect, shape: &[Pos2]) {
    // the four sides of the picture cut the shape one after the other
    let mut s = shape.to_vec();
    for (vertical, edge, keep_more) in [(true, q.left(), true), (true, q.right(), false), (false, q.top(), true), (false, q.bottom(), false)] {
        let d = |a: Pos2| { let v = if vertical { a.x } else { a.y } - edge; if keep_more { v } else { -v } }; let mut o = vec![];
        for i in 0..s.len() { let (a, b) = (s[i], s[(i + 1) % s.len()]); let (x, y) = (d(a), d(b)); if x >= 0.0 { o.push(a); } if (x >= 0.0) != (y >= 0.0) { o.push(a + (b - a) * (x / (x - y))); } } s = o;
    }
    if s.len() < 3 { return; } let mut m = egui::Mesh::with_texture(id);
    for a in &s { let t = pos2(uv.left() + (a.x - q.left()) / q.width() * uv.width(), uv.top() + (a.y - q.top()) / q.height() * uv.height()); m.vertices.push(egui::epaint::Vertex { pos: *a, uv: t, color: Color32::WHITE }); }
    for i in 1..s.len() as u32 - 1 { m.add_triangle(0, i, i + 1); } p.add(m);
}

/// What part of the picture is seen. `zoom` is screen pixels per picture pixel; none = fit to the window.
#[derive(Clone, Copy, PartialEq)]
pub struct Cam { pub zoom: Option<f32>, pub mid: Pos2 }
impl Default for Cam { fn default() -> Self { Cam { zoom: None, mid: pos2(0.5, 0.5) } } }
impl Cam {
    /// Place of the whole picture on the screen.
    pub fn rect(&mut self, view: Rect, size: Vec2, ppp: f32, grow: bool) -> Rect {
        let fit = (view.width() / size.x).min(view.height() / size.y);
        let fit = if grow { fit } else { fit.min(1.0 / ppp) };
        let k = self.zoom.map(|z| z / ppp).unwrap_or(fit);
        let s = size * k;
        if self.zoom.is_none() { self.mid = pos2(0.5, 0.5); }
        // keep the picture inside the view
        for (m, s, v) in [(&mut self.mid.x, s.x, view.width()), (&mut self.mid.y, s.y, view.height())] { if s <= v { *m = 0.5; } else { let h = v / s / 2.0; *m = m.clamp(h, 1.0 - h); } }
        let mut r = Rect::from_center_size(view.center() + vec2((0.5 - self.mid.x) * s.x, (0.5 - self.mid.y) * s.y), s);
        // whole screen pixels, so that nothing gets soft
        let o = pos2((r.min.x * ppp).round() / ppp, (r.min.y * ppp).round() / ppp); r = Rect::from_min_size(o, r.size());
        r
    }
    pub fn zoom_at(&mut self, view: Rect, size: Vec2, ppp: f32, grow: bool, at: Pos2, to: f32) {
        let r = self.rect(view, size, ppp, grow);
        let u = vec2((at.x - r.left()) / r.width(), (at.y - r.top()) / r.height());
        let s = size * to / ppp;
        self.mid = pos2(u.x - (at.x - view.center().x) / s.x, u.y - (at.y - view.center().y) / s.y);
        self.zoom = Some(to);
    }
    pub fn scale(&mut self, view: Rect, size: Vec2, ppp: f32, grow: bool) -> f32 { self.rect(view, size, ppp, grow).width() * ppp / size.x }
}

#[derive(Default)]
pub struct Entry {
    pub small: Option<Arc<Shot>>, tex: Option<TextureHandle>, pub full: Option<Tiles>, sharp: Option<(usize, usize, TextureHandle)>, sharp_asked: (usize, usize), still: Option<(usize, usize, Instant)>,
    pub error: Option<String>, frames: Vec<TextureHandle>, started: Option<Instant>, pub hist: Option<Box<crate::edit::Hist>>,
}
impl Entry { pub fn size(&self) -> Option<Vec2> { self.small.as_ref().map(|s| vec2(s.full.0 as f32, s.full.1 as f32)) } }

/// All pictures that are open or prepared for the next step.
pub struct Views { pub e: HashMap<(PathBuf, bool), Entry>, pub want: usize, jobs: Vec<ViewJob>, asked: HashMap<ViewKey, ()> }
impl Default for Views { fn default() -> Self { Views { e: HashMap::new(), want: 2048, jobs: vec![], asked: HashMap::new() } } }

pub struct Look { pub rect: Rect, pub scale: f32, pub size: Vec2 }

impl Views {
    pub fn get(&self, p: &Path, dev: bool) -> Option<&Entry> { self.e.get(&(p.to_path_buf(), dev)) }
    pub fn take(&mut self, ctx: &egui::Context, k: ViewKey, r: Result<Arc<Shot>, String>) {
        self.asked.remove(&k);
        let Some(e) = self.e.get_mut(&(k.path.clone(), k.develop)) else { return };
        match r {
            Ok(s) if k.want == 0 => { if let Some(sm) = &mut e.small { if sm.full != s.full { *sm = Arc::new(Shot { pic: sm.pic.clone(), full: s.full, frames: vec![], developed: sm.developed }); } } e.full = Some(Tiles::new(Arc::new(match Arc::try_unwrap(s) { Ok(s) => s.pic, Err(s) => s.pic.clone() }))); }
            Ok(s) => { e.tex = Some(texture(ctx, &s.pic, smooth())); e.frames = s.frames.iter().take(600).map(|f| texture(ctx, &f.0, smooth())).collect(); e.hist = Some(Box::new(crate::edit::histogram(&s.pic))); e.small = Some(s); e.error = None; }
            Err(x) => e.error = Some(x),
        }
    }
    pub fn take_sharp(&mut self, ctx: &egui::Context, p: PathBuf, dev: bool, s: Pic) { if let Some(e) = self.e.get_mut(&(p, dev)) { e.sharp = Some((s.w, s.h, ctx.load_texture("s", ColorImage::from_rgba_unmultiplied([s.w, s.h], &s.px), TextureOptions::NEAREST))); } }
    fn ask(&mut self, k: ViewKey, first: bool) { if self.asked.contains_key(&k) { return; } self.asked.insert(k.clone(), ()); if first { self.jobs.insert(0, ViewJob::Open(k)); } else { self.jobs.push(ViewJob::Open(k)); } }
    /// Makes sure a picture is loaded or on its way.
    pub fn prepare(&mut self, p: &Path, dev: bool, first: bool) {
        let e = self.e.entry((p.to_path_buf(), dev)).or_default();
        if e.small.is_none() && e.error.is_none() { let want = self.want; self.ask(ViewKey { path: p.into(), want, develop: dev }, first); }
    }
    pub fn forget(&mut self, p: &Path) { self.e.retain(|k, _| k.0 != p); self.asked.retain(|k, _| k.path != p); }
    /// Drops everything that is not in the list, and sends the waiting work to the threads.
    pub fn finish(&mut self, keep: &[PathBuf], full: &[PathBuf], work: &Work) {
        self.e.retain(|k, _| keep.contains(&k.0));
        for (k, e) in &mut self.e { if !full.contains(&k.0) { e.full = None; } }
        if !self.jobs.is_empty() {
            let j = std::mem::take(&mut self.jobs);
            let live: Vec<_> = j.into_iter().filter(|j| match j { ViewJob::Open(k) => keep.contains(&k.path), _ => true }).collect();
            work.add_views(live, |k| keep.contains(&k.path));
        }
        self.asked.retain(|k, _| keep.contains(&k.path));
    }
    /// The magnifier: `r` is where the picture is on the screen, `at` the place that is looked at, `scale` screen pixels per picture pixel.
    #[allow(clippy::too_many_arguments)]
    pub fn lens(&mut self, ctx: &egui::Context, p: &egui::Painter, path: &Path, dev: bool, r: Rect, at: Pos2, scale: f32, shape: &[Pos2]) {
        let Some(e) = self.e.get_mut(&(path.to_path_buf(), dev)) else { return }; let (Some(s), Some(tex)) = (e.small.clone(), e.tex.clone()) else { return };
        let z = vec2(s.full.0 as f32, s.full.1 as f32) * scale / ctx.pixels_per_point(); let u = vec2((at.x - r.left()) / r.width(), (at.y - r.top()) / r.height()); let b = Rect::from_min_size(at - vec2(u.x * z.x, u.y * z.y), z);
        cut_image(p, tex.id(), b, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), shape);
        if s.pic.w < s.full.0 { let mut c = Rect::from_points(shape); c = c.intersect(p.clip_rect()); match &mut e.full { Some(f) => f.draw(ctx, &p.with_clip_rect(c), b, scale >= 4.0, Some(shape)), None => self.ask(ViewKey { path: path.into(), want: 0, develop: dev }, true) } }
    }
    /// Draws one picture. Returns where it is, or nothing while it is still loading.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, ui: &egui::Ui, p: &egui::Painter, view: Rect, path: &Path, dev: bool, cam: &mut Cam, grow: bool, sharp: bool, stand_in: Option<egui::TextureId>, tint: Color32) -> Option<Look> {
        self.prepare(path, dev, true);
        let ctx = ui.ctx().clone(); let ppp = ctx.pixels_per_point();
        let key = (path.to_path_buf(), dev);
        let p = p.with_clip_rect(p.clip_rect().intersect(view));
        let e = self.e.get_mut(&key).unwrap();
        let mut need_full = false;
        let out = if let (Some(s), Some(tex)) = (e.small.clone(), e.tex.clone()) {
            let size = vec2(s.full.0 as f32, s.full.1 as f32);
            let r = cam.rect(view, size, ppp, grow);
            let scale = r.width() * ppp / size.x;
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            if s.pic.px.len() < 4 || !s.pic.px.iter().skip(3).step_by(4 * 61).all(|a| *a == 255) { checks(&p, r.intersect(view)); }
            if e.frames.len() > 1 {
                let all: u32 = s.frames.iter().map(|f| f.1).sum(); let t0 = *e.started.get_or_insert_with(Instant::now);
                let mut t = (t0.elapsed().as_millis() as u64 % all.max(1) as u64) as u32; let mut i = 0;
                while i + 1 < e.frames.len() && t >= s.frames[i].1 { t -= s.frames[i].1; i += 1; }
                p.image(e.frames[i].id(), r, uv, tint);
                ctx.request_repaint_after(std::time::Duration::from_millis((s.frames[i].1 - t.min(s.frames[i].1)).max(8) as u64));
            } else {
                let whole = s.pic.w >= s.full.0; // the small version already has every pixel
                let (w, h) = ((r.width() * ppp).round() as usize, (r.height() * ppp).round() as usize);
                match &e.sharp { Some((a, b, t)) if (*a, *b) == (w, h) && tint == Color32::WHITE => { p.image(t.id(), Rect::from_min_size(r.min, vec2(w as f32, h as f32) / ppp), uv, tint); } _ => { p.image(tex.id(), r, uv, tint); } }
                if cam.zoom.is_none() && sharp && w < s.pic.w && w > 1 && h > 1 && e.sharp.as_ref().is_none_or(|x| (x.0, x.1) != (w, h)) {
                    // wait until the window has its final size
                    match e.still { Some((a, b, t)) if (a, b) == (w, h) => if t.elapsed().as_millis() > 60 { if e.sharp_asked != (w, h) { e.sharp_asked = (w, h); self.jobs.insert(0, ViewJob::Sharp(path.into(), dev, s.clone(), w, h)); } } else { ctx.request_repaint_after(std::time::Duration::from_millis(65)); }, _ => { e.still = Some((w, h, Instant::now())); ctx.request_repaint_after(std::time::Duration::from_millis(65)); } }
                }
                if !whole && scale > s.pic.w as f32 / s.full.0 as f32 * 1.02 { if let Some(f) = &mut e.full { f.draw(&ctx, &p, r, scale >= 4.0, None); } else { need_full = true; } }
                else if whole && scale > 4.0 { let e = self.e.get_mut(&key).unwrap(); if e.full.is_none() { e.full = Some(Tiles::new(Arc::new(s.pic.clone()))); } e.full.as_mut().unwrap().draw(&ctx, &p, r, true, None); }
            }
            Some(Look { rect: r, scale, size })
        } else {
            if let Some(x) = &e.error {
                p.text(view.center() - vec2(0.0, 24.0), egui::Align2::CENTER_CENTER, super::style::ic::IMAGE_BROKEN, egui::FontId::proportional(52.0), Color32::GRAY);
                p.text(view.center() + vec2(0.0, 22.0), egui::Align2::CENTER_CENTER, format!("{}\n{x}", crate::lang::t("This file cannot be opened.")), egui::FontId::proportional(15.0), Color32::GRAY);
            } else if let Some(t) = stand_in {
                if let Some(s) = ctx.tex_manager().read().meta(t).map(|m| m.size) { let mut c = Cam::default(); let r = c.rect(view, vec2(s[0] as f32, s[1] as f32), ppp, true); p.image(t, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), tint); }
            }
            None
        };
        if need_full { self.ask(ViewKey { path: path.into(), want: 0, develop: dev }, true); }
        out
    }
}
/// Grey squares behind transparent pictures.
pub fn checks(p: &egui::Painter, r: Rect) {
    p.rect_filled(r, 0.0, Color32::from_gray(150));
    let s = 12.0; let mut m = egui::Mesh::default(); let q = p.with_clip_rect(p.clip_rect().intersect(r));
    let (nx, ny) = ((r.width() / s) as i32 + 1, (r.height() / s) as i32 + 1);
    for y in 0..ny.min(400) { for x in 0..nx.min(400) { if (x + y) % 2 == 0 { m.add_colored_rect(Rect::from_min_size(r.min + vec2(x as f32, y as f32) * s, vec2(s, s)), Color32::from_gray(190)); } } }
    q.add(m);
}
pub fn on_view(a: &mut super::App, m: Msg) { let c = a.work.ctx.clone(); match m { Msg::View(k, r) => a.views.take(&c, k, r), Msg::Sharp(p, d, s) => a.views.take_sharp(&c, p, d, s), _ => {} } }
