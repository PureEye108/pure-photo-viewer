//! Camera RAW files through LibRaw: camera previews, shooting data and developing.
use std::ffi::c_void;

#[repr(C)]
pub struct CInfo {
    pub width: i32, pub height: i32, pub flip: i32, pub thumbs: i32, pub iso: i32, _unused: i32,
    pub shutter: f32, pub aperture: f32, pub focal: f32,
    pub time: i64,
    pub lat: f64, pub lon: f64,
    pub has_gps: i32,
    make: [u8; 64], model: [u8; 64], lens: [u8; 128],
}
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct CThumb { width: i32, height: i32, jpeg: i32 }

extern "C" {
    fn ppv_open(data: *const u8, len: usize, err: *mut i32) -> *mut c_void;
    fn ppv_close(h: *mut c_void);
    fn ppv_info(h: *mut c_void, o: *mut CInfo);
    fn ppv_thumb_info(h: *mut c_void, i: i32, o: *mut CThumb);
    fn ppv_thumb(h: *mut c_void, i: i32, p: *mut *const u8, len: *mut usize, w: *mut i32, ht: *mut i32, kind: *mut i32) -> i32;
    fn ppv_develop(h: *mut c_void, half: i32, p: *mut *mut u8, w: *mut i32, ht: *mut i32) -> i32;
    fn ppv_free(p: *mut u8);
}

/// An opened RAW file. It borrows the file's bytes.
pub struct Raw<'a> { h: *mut c_void, _data: &'a [u8] }

pub enum Preview { Jpeg(Vec<u8>), Rgb(usize, usize, Vec<u8>) }

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]).trim().to_string()
}

impl CInfo {
    pub fn make(&self) -> String { text(&self.make) }
    pub fn model(&self) -> String { text(&self.model) }
    pub fn lens(&self) -> String { text(&self.lens) }
    /// EXIF orientation number for LibRaw's flip value.
    pub fn orientation(&self) -> u8 { match self.flip { 3 => 3, 5 => 8, 6 => 6, _ => 1 } }
}

impl<'a> Raw<'a> {
    pub fn open(data: &'a [u8]) -> Result<Raw<'a>, String> {
        let mut e = 0;
        // SAFETY: LibRaw reads `data` only while the handle lives, and the handle borrows it.
        let h = unsafe { ppv_open(data.as_ptr(), data.len(), &mut e) };
        if h.is_null() { Err(format!("not a RAW file this version knows (code {e})")) } else { Ok(Raw { h, _data: data }) }
    }
    pub fn info(&self) -> CInfo {
        // SAFETY: CInfo is plain data that ppv_info fills completely.
        unsafe { let mut i = std::mem::zeroed(); ppv_info(self.h, &mut i); i }
    }
    /// The camera's own preview: the smallest one at least `want` pixels long, otherwise the largest.
    pub fn preview(&self, want: u32) -> Result<Preview, String> {
        let n = self.info().thumbs;
        let mut list: Vec<(i32, i32)> = (0..n).map(|i| {
            let mut t = CThumb::default();
            // SAFETY: i is below the count LibRaw reported.
            unsafe { ppv_thumb_info(self.h, i, &mut t) };
            (if t.width > 0 { t.width.max(t.height) } else { 1500 }, i) // 0: size not known yet
        }).collect();
        list.sort();
        let start = list.iter().position(|t| t.0 >= want as i32).unwrap_or(list.len().saturating_sub(1));
        // the best fit first, then larger ones, then smaller ones
        let order = list[start.min(list.len())..].iter().chain(list[..start.min(list.len())].iter().rev()).map(|t| t.1);
        let mut err = -9;
        for i in order.chain(std::iter::once(-1)) {
            let (mut p, mut len, mut w, mut h, mut k) = (std::ptr::null(), 0usize, 0, 0, 0);
            // SAFETY: on success p points to len bytes owned by the handle; they are copied at once.
            err = unsafe { ppv_thumb(self.h, i, &mut p, &mut len, &mut w, &mut h, &mut k) };
            if err != 0 || p.is_null() || len == 0 { continue; }
            let v = unsafe { std::slice::from_raw_parts(p, len) }.to_vec();
            if k == 1 { return Ok(Preview::Jpeg(v)); }
            let (w, h) = (w.max(0) as usize, h.max(0) as usize);
            if w * h > 0 && v.len() >= w * h * 3 { return Ok(Preview::Rgb(w, h, v)); }
        }
        Err(format!("no preview inside (code {err})"))
    }
    /// Develops the sensor data. Returns width, height and RGB pixels, already turned upright.
    pub fn develop(&self, half: bool) -> Result<(usize, usize, Vec<u8>), String> {
        let (mut p, mut w, mut h) = (std::ptr::null_mut(), 0, 0);
        // SAFETY: on success p points to w*h*3 bytes that we copy and free.
        unsafe {
            let e = ppv_develop(self.h, half as i32, &mut p, &mut w, &mut h);
            if e != 0 { return Err(format!("this RAW compression cannot be developed (code {e})")); }
            let v = std::slice::from_raw_parts(p, w as usize * h as usize * 3).to_vec();
            ppv_free(p);
            Ok((w as usize, h as usize, v))
        }
    }
}
impl Drop for Raw<'_> { fn drop(&mut self) { unsafe { ppv_close(self.h) } } }
