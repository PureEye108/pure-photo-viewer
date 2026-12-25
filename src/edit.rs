//! Picture editing. Every function takes a picture and returns a new one.
use crate::decode::{luma, Pic};
use rayon::prelude::*;

fn each(p: &Pic, f: impl Fn(&mut [u8]) + Sync) -> Pic {
    let mut q = p.clone();
    q.px.par_chunks_mut(p.w.max(1) * 4).for_each(|r| r.chunks_exact_mut(4).for_each(&f));
    q
}
fn build(w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 4] + Sync) -> Pic {
    let mut px = vec![0u8; w * h * 4];
    px.par_chunks_exact_mut((w * 4).max(4)).enumerate().for_each(|(y, r)| for x in 0..w { r[x * 4..x * 4 + 4].copy_from_slice(&f(x, y)); });
    Pic { w, h, px }
}
fn c8(v: f32) -> u8 { v.round().clamp(0.0, 255.0) as u8 }

pub fn crop(p: &Pic, x: usize, y: usize, w: usize, h: usize) -> Pic {
    let (x, y) = (x.min(p.w - 1), y.min(p.h - 1));
    let (w, h) = (w.clamp(1, p.w - x), h.clamp(1, p.h - y));
    let mut px = Vec::with_capacity(w * h * 4);
    for r in y..y + h { px.extend_from_slice(&p.px[(r * p.w + x) * 4..(r * p.w + x + w) * 4]); }
    Pic { w, h, px }
}

/// Turns by any angle (degrees, clockwise). `cut` removes the empty corners.
pub fn rotate(p: &Pic, deg: f32, cut: bool, back: [u8; 4]) -> Pic {
    let a = deg.to_radians() as f64;
    let (s, c) = a.sin_cos();
    let (w, h) = (p.w as f64, p.h as f64);
    let (nw, nh) = if cut {
        // the largest upright box with the same shape that fits inside the turned picture
        let (sa, ca) = (s.abs(), c.abs());
        let k = (w / (w * ca + h * sa)).min(h / (w * sa + h * ca));
        (w * k, h * k)
    } else { (w * c.abs() + h * s.abs(), w * s.abs() + h * c.abs()) };
    let (nw, nh) = ((nw.round() as usize).max(1), (nh.round() as usize).max(1));
    build(nw, nh, |x, y| {
        let (dx, dy) = (x as f64 + 0.5 - nw as f64 / 2.0, y as f64 + 0.5 - nh as f64 / 2.0);
        sample(p, dx * c + dy * s + w / 2.0 - 0.5, -dx * s + dy * c + h / 2.0 - 0.5, back)
    })
}
fn sample(p: &Pic, x: f64, y: f64, back: [u8; 4]) -> [u8; 4] {
    if x < -0.5 || y < -0.5 || x > p.w as f64 - 0.5 || y > p.h as f64 - 0.5 { return back; }
    let (x, y) = (x.clamp(0.0, p.w as f64 - 1.0), y.clamp(0.0, p.h as f64 - 1.0));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(p.w - 1), (y0 + 1).min(p.h - 1));
    let (fx, fy) = ((x - x0 as f64) as f32, (y - y0 as f64) as f32);
    let (a, b, c, d) = (p.at(x0, y0), p.at(x1, y0), p.at(x0, y1), p.at(x1, y1));
    std::array::from_fn(|i| c8((a[i] as f32 * (1.0 - fx) + b[i] as f32 * fx) * (1.0 - fy) + (c[i] as f32 * (1.0 - fx) + d[i] as f32 * fx) * fy))
}

/// Light and colour. All values are 0 when nothing is changed; the usual range is -100 to 100.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
pub struct Adjust {
    pub exposure: f32, pub brightness: f32, pub contrast: f32, pub gamma: f32,
    pub shadows: f32, pub highlights: f32, pub black: f32, pub white: f32,
    pub saturation: f32, pub vibrance: f32, pub hue: f32, pub warmth: f32, pub tint: f32,
    pub red: f32, pub green: f32, pub blue: f32,
}

pub fn adjust(p: &Pic, a: &Adjust) -> Pic {
    if *a == Adjust::default() { return p.clone(); }
    let ch = [a.red + a.warmth * 0.5 + a.tint * 0.15, a.green - a.tint * 0.35, a.blue - a.warmth * 0.5 + a.tint * 0.15];
    let lut: Vec<[f32; 256]> = ch.iter().map(|c| std::array::from_fn(|i| {
        let mut v = i as f32 / 255.0;
        // levels: black and white point
        let (lo, hi) = (a.black / 200.0, 1.0 - a.white / 200.0);
        v = ((v - lo) / (hi - lo).max(0.02)).clamp(0.0, 1.0);
        // exposure works on light, not on the stored value
        if a.exposure != 0.0 { v = (v.powf(2.2) * 2f32.powf(a.exposure / 50.0)).min(1.0).powf(1.0 / 2.2); }
        v = v.powf(2f32.powf(-a.gamma / 60.0));
        v += a.brightness / 250.0 + c / 300.0;
        let k = if a.contrast >= 0.0 { 1.0 + a.contrast / 60.0 } else { 1.0 + a.contrast / 125.0 };
        // a soft S shape keeps detail in white and black
        let d = v - 0.5;
        v = 0.5 + if k > 1.0 { 0.5 * (d * 2.0 * k).tanh() / (k).tanh() } else { d * k };
        v.clamp(0.0, 1.0) * 255.0
    })).collect();
    let sat = 1.0 + a.saturation / 100.0;
    let hue = (a.hue * 1.8).to_radians();
    let (hs, hc) = hue.sin_cos();
    let tone = a.shadows != 0.0 || a.highlights != 0.0;
    each(p, |c| {
        let mut v = [lut[0][c[0] as usize], lut[1][c[1] as usize], lut[2][c[2] as usize]];
        if tone {
            let l = (v[0] * 0.2126 + v[1] * 0.7152 + v[2] * 0.0722) / 255.0;
            let s = (1.0 - l).powi(3) * l.min(0.25) * 4.0;
            let h = l.powi(3);
            let g = 1.0 + a.shadows / 100.0 * s * 1.2 + a.highlights / 100.0 * h * 0.45;
            for x in &mut v { *x *= g; }
        }
        if a.hue != 0.0 {
            // turn around the grey axis
            let [r, g, b] = v;
            let k = (1.0 - hc) / 3.0; let q = hs * 0.577_350_3;
            v = [r * (hc + k) + g * (k - q) + b * (k + q), r * (k + q) + g * (hc + k) + b * (k - q), r * (k - q) + g * (k + q) + b * (hc + k)];
        }
        if sat != 1.0 || a.vibrance != 0.0 {
            let l = v[0] * 0.2126 + v[1] * 0.7152 + v[2] * 0.0722;
            let (mx, mn) = (v[0].max(v[1]).max(v[2]), v[0].min(v[1]).min(v[2]));
            let pale = 1.0 - (mx - mn) / mx.max(1.0);
            let k = (sat * (1.0 + a.vibrance / 100.0 * pale)).max(0.0);
            for x in &mut v { *x = l + (*x - l) * k; }
        }
        for i in 0..3 { c[i] = c8(v[i]); }
    })
}

/// A table for a smooth curve through the given points (0..1). It never swings past the points.
pub fn curve_table(pts: &[(f32, f32)]) -> [u8; 256] {
    let mut p = pts.to_vec();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    p.dedup_by(|a, b| (a.0 - b.0).abs() < 0.002);
    if p.is_empty() { return std::array::from_fn(|i| i as u8); }
    let n = p.len();
    let s: Vec<f32> = p.windows(2).map(|w| (w[1].1 - w[0].1) / (w[1].0 - w[0].0)).collect();
    let m: Vec<f32> = (0..n).map(|i| if n < 2 { 0.0 } else if i == 0 { s[0] } else if i == n - 1 { s[n - 2] } else if s[i - 1] * s[i] <= 0.0 { 0.0 } else { 2.0 * s[i - 1] * s[i] / (s[i - 1] + s[i]) }).collect();
    std::array::from_fn(|i| {
        let x = i as f32 / 255.0;
        let y = if x <= p[0].0 { p[0].1 } else if x >= p[n - 1].0 { p[n - 1].1 } else {
            let k = p.windows(2).position(|w| x <= w[1].0).unwrap_or(0);
            let h = p[k + 1].0 - p[k].0; let t = (x - p[k].0) / h; let (t2, t3) = (t * t, t * t * t);
            (2.0 * t3 - 3.0 * t2 + 1.0) * p[k].1 + (t3 - 2.0 * t2 + t) * h * m[k] + (-2.0 * t3 + 3.0 * t2) * p[k + 1].1 + (t3 - t2) * h * m[k + 1]
        };
        c8(y * 255.0)
    })
}
/// Curves: for all colours together, then red, green and blue.
pub fn curves(p: &Pic, c: &[Vec<(f32, f32)>; 4]) -> Pic {
    let t: Vec<_> = c.iter().map(|c| curve_table(c)).collect();
    each(p, |q| for i in 0..3 { q[i] = t[i + 1][t[0][q[i] as usize] as usize]; })
}

pub type Hist = [[u32; 256]; 4];
/// Counts of red, green, blue and brightness.
pub fn histogram(p: &Pic) -> Hist {
    let mut h = [[0; 256]; 4];
    let step = (p.w * p.h / 600_000).max(1);
    for c in p.px.chunks_exact(4).step_by(step) { for i in 0..3 { h[i][c[i] as usize] += 1; } h[3][luma(c) as usize] += 1; }
    h
}
fn ends(h: &[u32; 256], cut: f32) -> (f32, f32) {
    let n = h.iter().sum::<u32>() as f32 * cut;
    let mut s = 0.0; let lo = h.iter().position(|v| { s += *v as f32; s > n }).unwrap_or(0);
    s = 0.0; let hi = 255 - h.iter().rev().position(|v| { s += *v as f32; s > n }).unwrap_or(0);
    (lo as f32, (hi as f32).max(lo as f32 + 8.0))
}
/// Uses the whole range from black to white. `colour` also removes a colour cast.
pub fn auto(p: &Pic, colour: bool) -> Pic {
    let h = histogram(p);
    let r: Vec<(f32, f32)> = (0..3).map(|i| if colour { ends(&h[i], 0.002) } else { ends(&h[3], 0.002) }).collect();
    let t: Vec<[u8; 256]> = r.iter().map(|(a, b)| std::array::from_fn(|i| c8((i as f32 - a) * 255.0 / (b - a)))).collect();
    each(p, |c| for i in 0..3 { c[i] = t[i][c[i] as usize]; })
}

/// Smooth blur (three box blurs, close to a Gaussian).
pub fn blur(p: &Pic, radius: f32) -> Pic {
    if radius < 0.3 { return p.clone(); }
    let r = ((radius * 0.95).round() as usize).max(1);
    let mut q = p.clone();
    for _ in 0..3 { q = turn(&box_rows(&q, r)); q = turn(&box_rows(&q, r)); }
    q
}
fn turn(p: &Pic) -> Pic { p.clone().oriented(5) }
fn box_rows(p: &Pic, r: usize) -> Pic {
    let mut px = vec![0u8; p.px.len()];
    let w = p.w;
    px.par_chunks_exact_mut(w * 4).zip(p.px.par_chunks_exact(w * 4)).for_each(|(d, s)| {
        let n = (2 * r + 1) as u32;
        let at = |i: isize, k: usize| s[i.clamp(0, w as isize - 1) as usize * 4 + k] as u32;
        for k in 0..4 {
            let mut t: u32 = (-(r as isize)..=r as isize).map(|i| at(i, k)).sum();
            for x in 0..w { d[x * 4 + k] = ((t + n / 2) / n) as u8; t = t + at(x as isize + r as isize + 1, k) - at(x as isize - r as isize, k); }
        }
    });
    Pic { w, h: p.h, px }
}
/// Sharpens edges. Amount 0 to 300 percent.
pub fn sharpen(p: &Pic, amount: f32, radius: f32) -> Pic {
    if amount <= 0.0 { return p.clone(); }
    let b = blur(p, radius.max(0.6));
    let mut q = p.clone();
    q.px.par_chunks_mut(4096).zip(b.px.par_chunks(4096)).for_each(|(d, s)| for (c, b) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)) {
        // the same step for all colours, so that edges get no coloured lines
        let k = (luma(c) as f32 - luma(b) as f32) * amount / 100.0;
        let k = if k.abs() < 0.8 { 0.0 } else { k };
        for i in 0..3 { c[i] = c8(c[i] as f32 + k); }
    });
    q
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Effect { Gray, Sepia, Negative, Oil, Sketch, Emboss, Poster, Mosaic, Vignette, Soft, Old, Lens }
pub const EFFECTS: [Effect; 12] = [Effect::Gray, Effect::Sepia, Effect::Negative, Effect::Oil, Effect::Sketch, Effect::Emboss, Effect::Poster, Effect::Mosaic, Effect::Vignette, Effect::Soft, Effect::Old, Effect::Lens];

/// Special effects. `k` is the strength from 0 to 1.
pub fn effect(p: &Pic, e: Effect, k: f32) -> Pic {
    let mix = |a: u8, b: f32| c8(a as f32 + (b - a as f32) * k);
    match e {
        Effect::Gray => each(p, |c| { let l = luma(c) as f32; for i in 0..3 { c[i] = mix(c[i], l); } }),
        Effect::Sepia => each(p, |c| { let l = luma(c) as f32; let t = [l * 1.07 + 12.0, l * 0.92 + 6.0, l * 0.72]; for i in 0..3 { c[i] = mix(c[i], t[i]); } }),
        Effect::Negative => each(p, |c| for i in 0..3 { c[i] = mix(c[i], 255.0 - c[i] as f32); }),
        Effect::Poster => { let n = (16.0 - k * 13.0).round().max(2.0); each(p, |c| for i in 0..3 { c[i] = c8((c[i] as f32 / 255.0 * (n - 1.0)).round() / (n - 1.0) * 255.0); }) }
        Effect::Mosaic => mosaic(p, 0, 0, p.w, p.h, ((p.w.max(p.h) as f32 * (0.004 + 0.036 * k)) as usize).max(2)),
        Effect::Vignette => { let (cx, cy) = (p.w as f32 / 2.0, p.h as f32 / 2.0); let r = (cx * cx + cy * cy).sqrt(); build(p.w, p.h, |x, y| { let mut c = p.at(x, y); let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt() / r; let g = 1.0 - k * ((d - 0.35).max(0.0) / 0.65).powi(2) * 0.9; for v in &mut c[..3] { *v = c8(*v as f32 * g); } c }) }
        Effect::Soft => { let b = blur(p, p.w.max(p.h) as f32 / 220.0); build(p.w, p.h, |x, y| { let (a, s) = (p.at(x, y), b.at(x, y)); let f = |i: usize| { let (u, v) = (a[i] as f32 / 255.0, s[i] as f32 / 255.0); a[i] as f32 + ((1.0 - (1.0 - u) * (1.0 - v)) * 255.0 - a[i] as f32) * k * 0.7 }; [c8(f(0)), c8(f(1)), c8(f(2)), a[3]] }) }
        Effect::Old => { let v = effect(&effect(p, Effect::Sepia, 0.8 * k), Effect::Vignette, 0.7 * k); adjust(&v, &Adjust { contrast: -14.0 * k, black: -18.0 * k, ..Default::default() }) }
        Effect::Emboss => build(p.w, p.h, |x, y| { let a = p.at(x, y); let l = |dx: isize, dy: isize| { let c = p.at((x as isize + dx).clamp(0, p.w as isize - 1) as usize, (y as isize + dy).clamp(0, p.h as isize - 1) as usize); luma(&c) as f32 }; let v = 128.0 + (l(-1, -1) * 2.0 + l(-1, 0) + l(0, -1) - l(1, 1) * 2.0 - l(1, 0) - l(0, 1)) * 0.9; [mix(a[0], v), mix(a[1], v), mix(a[2], v), a[3]] }),
        Effect::Sketch => {
            let g = effect(p, Effect::Gray, 1.0);
            let b = blur(&effect(&g, Effect::Negative, 1.0), (p.w.max(p.h) as f32 / 260.0).max(2.0));
            build(p.w, p.h, |x, y| { let (a, u, v) = (p.at(x, y), g.at(x, y)[0] as f32, b.at(x, y)[0] as f32); let d = if v >= 254.0 { 255.0 } else { (u * 255.0 / (255.0 - v)).min(255.0) }; let d = 255.0 * (d / 255.0).powf(2.2); [mix(a[0], d), mix(a[1], d), mix(a[2], d), a[3]] })
        }
        Effect::Oil => {
            let r = 2 + (k * 4.0) as isize;
            build(p.w, p.h, |x, y| {
                let mut n = [0u32; 16]; let mut s = [[0u32; 3]; 16];
                for dy in -r..=r { for dx in -r..=r { if dx * dx + dy * dy > r * r { continue; } let c = p.at((x as isize + dx).clamp(0, p.w as isize - 1) as usize, (y as isize + dy).clamp(0, p.h as isize - 1) as usize); let b = luma(&c) as usize >> 4; n[b] += 1; for i in 0..3 { s[b][i] += c[i] as u32; } } }
                let b = (0..16).max_by_key(|i| n[*i]).unwrap(); let m = n[b].max(1);
                [(s[b][0] / m) as u8, (s[b][1] / m) as u8, (s[b][2] / m) as u8, p.at(x, y)[3]]
            })
        }
        Effect::Lens => { let (cx, cy) = (p.w as f64 / 2.0, p.h as f64 / 2.0); let r = cx.min(cy); build(p.w, p.h, |x, y| { let (dx, dy) = (x as f64 - cx, y as f64 - cy); let d = (dx * dx + dy * dy).sqrt() / r; if d >= 1.0 { return p.at(x, y); } let f = 1.0 - k as f64 * 0.55 * (1.0 - d * d); sample(p, cx + dx * f, cy + dy * f, [0; 4]) }) }
    }
}
/// Large squares, to make faces or number plates unreadable.
pub fn mosaic(p: &Pic, x0: usize, y0: usize, w: usize, h: usize, s: usize) -> Pic {
    let mut q = p.clone();
    let (x1, y1) = ((x0 + w).min(p.w), (y0 + h).min(p.h));
    for by in (y0..y1).step_by(s) { for bx in (x0..x1).step_by(s) {
        let (ex, ey) = ((bx + s).min(x1), (by + s).min(y1));
        let mut t = [0u64; 4]; let n = ((ex - bx) * (ey - by)) as u64;
        for y in by..ey { for x in bx..ex { let c = p.at(x, y); for i in 0..4 { t[i] += c[i] as u64; } } }
        let c: [u8; 4] = std::array::from_fn(|i| (t[i] / n) as u8);
        for y in by..ey { for x in bx..ex { let i = (y * p.w + x) * 4; q.px[i..i + 4].copy_from_slice(&c); } }
    } }
    q
}

/// Removes red eyes inside a circle.
pub fn red_eye(p: &mut Pic, cx: f32, cy: f32, r: f32) {
    dab(p, cx, cy, r, |c, k, _, _| {
        let (red, o) = (c[0] as f32, (c[1] as f32 + c[2] as f32) / 2.0);
        if red > 50.0 && red > o * 1.45 { let s = ((red / o.max(1.0) - 1.45) / 0.5).min(1.0) * k; c[0] = c8(red + (o - red) * s); }
    });
}
/// Runs `f` for every pixel of a round brush with a soft edge.
fn dab(p: &mut Pic, cx: f32, cy: f32, r: f32, f: impl Fn(&mut [u8], f32, usize, usize)) {
    let (x0, x1) = ((cx - r).max(0.0) as usize, ((cx + r).ceil().max(0.0) as usize).min(p.w));
    let (y0, y1) = ((cy - r).max(0.0) as usize, ((cy + r).ceil().max(0.0) as usize).min(p.h));
    for y in y0..y1 { for x in x0..x1 {
        let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() / r;
        if d < 1.0 { let k = ((1.0 - d) / 0.35).min(1.0); let i = (y * p.w + x) * 4; f(&mut p.px[i..i + 4], k * k * (3.0 - 2.0 * k), x, y); }
    } }
}
/// Copies from (sx, sy) to (cx, cy). `heal` keeps the light and colour of the place it is put on.
pub fn stamp(p: &mut Pic, from: &Pic, (sx, sy): (f32, f32), (cx, cy): (f32, f32), r: f32, heal: bool) {
    let (dx, dy) = ((sx - cx).round() as isize, (sy - cy).round() as isize);
    let get = |x: isize, y: isize| from.at(x.clamp(0, from.w as isize - 1) as usize, y.clamp(0, from.h as isize - 1) as usize);
    // colour difference, measured on rings around both places
    let ring: Vec<(f32, f32, [f32; 3])> = if !heal { vec![] } else { (0..24).map(|i| { let a = i as f32 / 24.0 * std::f32::consts::TAU; let (rx, ry) = (a.cos() * r * 1.05, a.sin() * r * 1.05);
        let mean = |ox: isize, oy: isize| { let mut t = [0f32; 3]; for v in -2..=2 { for u in -2..=2 { let c = get((cx + rx) as isize + u + ox, (cy + ry) as isize + v + oy); for i in 0..3 { t[i] += c[i] as f32 / 25.0; } } } t };
        let (a, b) = (mean(0, 0), mean(dx, dy)); (cx + rx, cy + ry, [a[0] - b[0], a[1] - b[1], a[2] - b[2]]) }).collect() };
    dab(p, cx, cy, r, |c, k, x, y| {
        let s = get(x as isize + dx, y as isize + dy);
        let mut add = [0f32; 3];
        if heal { let mut t = 0.0; for (rx, ry, d) in &ring { let w = 1.0 / ((x as f32 - rx).powi(2) + (y as f32 - ry).powi(2) + 1.0); t += w; for i in 0..3 { add[i] += d[i] * w; } } for v in &mut add { *v /= t; } }
        for i in 0..3 { c[i] = c8(c[i] as f32 + (s[i] as f32 + add[i] - c[i] as f32) * k); }
    });
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Shape { Line, Arrow, Rect, Oval, Marker, Pen }
/// Draws a shape between two points, or a free line through all points.
pub fn draw(p: &mut Pic, s: Shape, pts: &[(f32, f32)], width: f32, color: [u8; 4], fill: bool) {
    if pts.is_empty() { return; }
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let hw = (width / 2.0).max(0.5);
    let seg = |x: f32, y: f32, a: (f32, f32), b: (f32, f32)| { let (dx, dy) = (b.0 - a.0, b.1 - a.1); let l = dx * dx + dy * dy; let t = if l > 0.0 { (((x - a.0) * dx + (y - a.1) * dy) / l).clamp(0.0, 1.0) } else { 0.0 }; ((x - a.0 - t * dx).powi(2) + (y - a.1 - t * dy).powi(2)).sqrt() };
    let (x0, x1, y0, y1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(0.01);
    let u = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    let head = (hw * 7.0).min(len * 0.6);
    let neck = (b.0 - u.0 * head * 0.9, b.1 - u.1 * head * 0.9);
    // signed distance to the shape: negative inside
    let dist = |x: f32, y: f32| -> f32 { match s {
        Shape::Line => seg(x, y, a, b) - hw,
        Shape::Marker => seg(x, y, a, b) - hw * 4.0,
        Shape::Arrow => { let along = (b.0 - x) * u.0 + (b.1 - y) * u.1; let side = ((x - b.0) * u.1 - (y - b.1) * u.0).abs(); (seg(x, y, a, neck) - hw).min((side - along * 0.45).max(along - head) * 0.9) }
        Shape::Rect => { let d = ((x0 - x).max(x - x1)).max((y0 - y).max(y - y1)); if fill { d } else { d.abs() - hw } }
        Shape::Oval => { let (rx, ry) = (((x1 - x0) / 2.0).max(0.5), ((y1 - y0) / 2.0).max(0.5)); let (u, v) = ((x - (x0 + x1) / 2.0) / rx, (y - (y0 + y1) / 2.0) / ry); let k = (u * u + v * v).sqrt(); let g = ((u / rx).powi(2) + (v / ry).powi(2)).sqrt().max(1e-6); let d = if k < 1e-3 { -rx.min(ry) } else { k * (k - 1.0) / g }; if fill { d } else { d.abs() - hw } }
        Shape::Pen => if pts.len() == 1 { seg(x, y, a, a) - hw } else { pts.windows(2).map(|w| seg(x, y, w[0], w[1])).fold(f32::MAX, f32::min) - hw },
    } };
    let m = hw * 8.0 + 2.0;
    let (mut lx, mut hx, mut ly, mut hy) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for q in pts { lx = lx.min(q.0); hx = hx.max(q.0); ly = ly.min(q.1); hy = hy.max(q.1); }
    let (ax, bx) = ((lx - m).max(0.0) as usize, ((hx + m).max(0.0) as usize).min(p.w));
    let (ay, by) = ((ly - m).max(0.0) as usize, ((hy + m).max(0.0) as usize).min(p.h));
    let w = p.w;
    let al = color[3] as f32 / 255.0 * if s == Shape::Marker { 0.4 } else { 1.0 };
    p.px.par_chunks_exact_mut(w * 4).enumerate().skip(ay).take(by.saturating_sub(ay)).for_each(|(y, r)| for x in ax..bx {
        let k = (0.5 - dist(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0) * al;
        if k > 0.0 { over(&mut r[x * 4..x * 4 + 4], color, k); }
    });
}
fn over(d: &mut [u8], c: [u8; 4], k: f32) { for i in 0..3 { d[i] = c8(d[i] as f32 + (c[i] as f32 - d[i] as f32) * k); } d[3] = c8(d[3] as f32 + (255.0 - d[3] as f32) * k); }

pub const FONT: &[u8] = include_bytes!("../assets/BeVietnamPro-Regular.ttf");
pub const FONT_BOLD: &[u8] = include_bytes!("../assets/BeVietnamPro-SemiBold.ttf");

/// Text as a picture with a clear background. `size` is the height of the letters in pixels.
pub fn text(t: &str, size: f32, color: [u8; 4], bold: bool, shadow: bool) -> Pic {
    use ab_glyph::{Font, FontRef, ScaleFont};
    let f = FontRef::try_from_slice(if bold { FONT_BOLD } else { FONT }).unwrap();
    let s = f.as_scaled(size.clamp(4.0, 4000.0));
    let line = (s.height() * 1.1).ceil();
    let pad = (size * 0.12).ceil();
    let lines: Vec<&str> = t.lines().collect();
    let wide = |l: &str| { let mut x = 0.0; let mut last = None; for c in l.chars() { let g = s.glyph_id(c); if let Some(q) = last { x += s.kern(q, g); } x += s.h_advance(g); last = Some(g); } x };
    let w = lines.iter().map(|l| wide(l)).fold(1.0, f32::max) + pad * 2.0;
    let mut p = Pic::new(w.ceil() as usize, (line * lines.len().max(1) as f32 + pad * 2.0) as usize, [color[0], color[1], color[2], 0]);
    let mut lay = |off: f32, col: [u8; 4], al: f32| for (i, l) in lines.iter().enumerate() {
        let mut x = pad + off; let y = pad + off + line * i as f32 + s.ascent(); let mut last = None;
        for c in l.chars() {
            let id = s.glyph_id(c); if let Some(q) = last { x += s.kern(q, id); }
            if let Some(o) = f.outline_glyph(id.with_scale_and_position(s.scale(), ab_glyph::point(x, y))) {
                let b = o.px_bounds();
                o.draw(|gx, gy, k| { let (px, py) = (b.min.x as i32 + gx as i32, b.min.y as i32 + gy as i32); if px >= 0 && py >= 0 && (px as usize) < p.w && (py as usize) < p.h && k > 0.0 {
                    let i = (py as usize * p.w + px as usize) * 4; let k = (k * al).min(1.0); let a0 = p.px[i + 3] as f32 / 255.0; let a1 = k + a0 * (1.0 - k);
                    for j in 0..3 { p.px[i + j] = c8((col[j] as f32 * k + p.px[i + j] as f32 * a0 * (1.0 - k)) / a1.max(1e-4)); } p.px[i + 3] = c8(a1 * 255.0); } });
            }
            x += s.h_advance(id); last = Some(id);
        }
    };
    if shadow { let d = (size * 0.045).max(1.0); lay(d, if luma(&color) > 110 { [0, 0, 0, 255] } else { [255; 4] }, 0.55); }
    lay(0.0, color, color[3] as f32 / 255.0);
    p
}
/// Lays a picture with transparency over another one.
pub fn paste(p: &mut Pic, s: &Pic, x: isize, y: isize, opacity: f32) {
    for sy in 0..s.h { let dy = y + sy as isize; if dy < 0 || dy >= p.h as isize { continue; } for sx in 0..s.w { let dx = x + sx as isize; if dx < 0 || dx >= p.w as isize { continue; }
        let c = s.at(sx, sy); if c[3] > 0 { let i = (dy as usize * p.w + dx as usize) * 4; over(&mut p.px[i..i + 4], c, c[3] as f32 / 255.0 * opacity); } } }
}
/// Position 0..8, like the keys of a telephone: 0 top left, 4 middle, 8 bottom right.
pub fn place(p: &Pic, s: &Pic, pos: usize, margin: usize) -> (isize, isize) {
    let f = |k: usize, a: usize, b: usize| match k { 0 => margin as isize, 1 => (a as isize - b as isize) / 2, _ => a as isize - b as isize - margin as isize };
    (f(pos % 3, p.w, s.w), f(pos / 3, p.h, s.h))
}
/// A frame around the picture, with an optional thin inner line and shadow.
pub fn frame(p: &Pic, width: usize, color: [u8; 4], line: bool, shadow: bool) -> Pic {
    let mut q = Pic::new(p.w + width * 2, p.h + width * 2, color);
    if shadow && width > 4 {
        let o = (width / 6).max(2) as isize;
        let mut m = Pic::new(q.w, q.h, color);
        let dark = Pic::new(p.w, p.h, [color[0] / 4, color[1] / 4, color[2] / 4, 255]);
        paste(&mut m, &dark, width as isize + o, width as isize + o, 0.6);
        q = blur(&m, width as f32 / 7.0);
    }
    paste(&mut q, p, width as isize, width as isize, 1.0);
    if line && width > 8 { let g = (width / 5) as f32; let c = if luma(&color) > 128 { [90, 90, 90, 255] } else { [190, 190, 190, 255] }; let w = width as f32; draw(&mut q, Shape::Rect, &[(w - g, w - g), (w + p.w as f32 + g, w + p.h as f32 + g)], (width as f32 / 40.0).max(1.0), c, false); }
    q
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test() -> Pic { build(90, 60, |x, y| [(x * 2) as u8, (y * 4) as u8, 100, 255]) }
    #[test]
    fn nothing_changes_nothing() {
        let p = test();
        assert!(adjust(&p, &Adjust::default()).px == p.px);
        assert!(curves(&p, &std::array::from_fn(|_| vec![(0.0, 0.0), (1.0, 1.0)])).px == p.px);
        let a = adjust(&p, &Adjust { hue: 0.0001, ..Default::default() }); assert!(a.px.iter().zip(&p.px).all(|(a, b)| a.abs_diff(*b) <= 1));
    }
    #[test]
    fn turning_four_times_is_the_same() { let p = test(); let mut q = p.clone(); for _ in 0..4 { q = q.oriented(6); } assert!(q.px == p.px); assert!(p.clone().oriented(6).oriented(8).px == p.px); assert!(p.clone().oriented(5).oriented(5).px == p.px); assert_eq!(p.clone().oriented(6).at(59, 0), p.at(0, 0)); }
    #[test]
    fn sizes() {
        let p = test();
        let r = rotate(&p, 10.0, true, [0; 4]); assert!(r.w < 90 && r.h < 60); assert!(r.px.chunks(4).all(|c| c[3] == 255));
        let c = crop(&p, 80, 50, 500, 500); assert_eq!((c.w, c.h), (10, 10));
        assert_eq!(rotate(&p, 90.0, false, [0; 4]).w, 60);
        for e in EFFECTS { let q = effect(&p, e, 0.5); assert_eq!((q.w, q.h), (90, 60), "{e:?}"); }
        let tiny = Pic::new(1, 1, [9, 9, 9, 255]); for e in EFFECTS { effect(&tiny, e, 1.0); } blur(&tiny, 5.0); auto(&tiny, true); sharpen(&tiny, 100.0, 1.0); rotate(&tiny, 45.0, true, [0; 4]);
    }
    #[test]
    fn curve_is_smooth() { let t = curve_table(&[(0.0, 0.0), (0.25, 0.4), (0.7, 0.8), (1.0, 1.0)]); assert!(t.windows(2).all(|w| w[1] >= w[0])); assert_eq!((t[0], t[255]), (0, 255)); }
    #[test]
    fn drawing_stays_inside() { let mut p = test(); for s in [Shape::Line, Shape::Arrow, Shape::Rect, Shape::Oval, Shape::Marker, Shape::Pen] { draw(&mut p, s, &[(-50.0, -20.0), (300.0, 200.0)], 5.0, [255, 0, 0, 255], false); draw(&mut p, s, &[(5.0, 5.0)], 5.0, [255, 0, 0, 255], true); } red_eye(&mut p, 0.0, 0.0, 30.0); let f = p.clone(); stamp(&mut p, &f, (80.0, 50.0), (2.0, 2.0), 20.0, true); let t = text("Chào buổi sáng\nẢnh đẹp", 20.0, [255; 4], true, true); assert!(t.w > 80 && t.px.chunks(4).any(|c| c[3] > 200)); paste(&mut p, &t, -10, 50, 0.5); }
}
