//! Things that differ between Windows, macOS and Linux.
use std::{path::{Path, PathBuf}, process::Command};

fn run(c: &mut Command) -> Result<(), String> {
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); } // no black window
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(|mut p| { std::thread::spawn(move || p.wait()); }).map_err(|e| e.to_string())
}
/// Places to start from: home folders and drives.
pub fn places() -> Vec<(String, PathBuf)> {
    let mut v = vec![];
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    if let Some(h) = home { for n in ["Pictures", "Desktop", "Downloads"] { let p = h.join(n); if p.is_dir() { v.push((n.to_string(), p)); } } v.push((h.file_name().unwrap_or_default().to_string_lossy().into_owned(), h)); }
    v.extend(drives().into_iter().map(|p| (p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string().trim_end_matches('\\').to_string()), p)));
    v
}
#[cfg(windows)]
fn drives() -> Vec<PathBuf> {
    #[link(name = "kernel32")] extern "system" { fn GetLogicalDrives() -> u32; }
    // SAFETY: takes no arguments; it only asks which letters are in use and does not wake a drive.
    let m = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| m >> i & 1 == 1).map(|i| PathBuf::from(format!("{}:\\", (b'A' + i) as char))).collect()
}
/// The name Explorer shows for a drive, like "Data 1 (Z:)". A sleeping or network drive can take long: call it in a thread.
#[cfg(windows)]
pub fn drive_name(p: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    #[repr(C)] struct Info { icon: *mut std::ffi::c_void, index: i32, attributes: u32, name: [u16; 260], kind: [u16; 80] }
    #[link(name = "shell32")] extern "system" { fn SHGetFileInfoW(p: *const u16, a: u32, i: *mut Info, n: u32, f: u32) -> usize; }
    #[link(name = "ole32")] extern "system" { fn CoInitializeEx(r: *mut std::ffi::c_void, m: u32) -> i32; fn CoUninitialize(); }
    let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
    let mut i = Info { icon: std::ptr::null_mut(), index: 0, attributes: 0, name: [0; 260], kind: [0; 80] };
    // SAFETY: w is null-terminated, i has the layout of SHFILEINFOW and its true size is passed; 0x200 asks for the name only, so no icon has to be freed.
    let ok = unsafe { let c = CoInitializeEx(std::ptr::null_mut(), 2); let r = SHGetFileInfoW(w.as_ptr(), 0, &mut i, std::mem::size_of::<Info>() as u32, 0x200); if c >= 0 { CoUninitialize(); } r };
    let n = String::from_utf16_lossy(&i.name[..i.name.iter().position(|c| *c == 0).unwrap_or(0)]);
    (ok != 0 && !n.trim().is_empty()).then_some(n)
}
#[cfg(not(windows))]
pub fn drive_name(p: &Path) -> Option<String> { p.file_name().map(|n| n.to_string_lossy().into_owned()) }
/// Photo programs on this computer that a picture can be handed to, Photoshop first.
pub fn editors() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = vec![];
    #[cfg(windows)] {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "advapi32")] extern "system" { fn RegGetValueW(k: isize, s: *const u16, v: *const u16, f: u32, t: *mut u32, d: *mut u16, n: *mut u32) -> i32; }
        let wide = |s: &str| -> Vec<u16> { std::ffi::OsStr::new(s).encode_wide().chain([0]).collect() };
        let mut folders = vec![];
        for e in ["ProgramFiles", "ProgramFiles(x86)"] { if let Some(d) = std::env::var_os(e).map(PathBuf::from) { for d in [d.join("Adobe"), d.clone(), d.join("Affinity")] { if let Ok(r) = std::fs::read_dir(d) { let mut l: Vec<PathBuf> = r.flatten().map(|e| e.path()).collect(); l.sort(); l.reverse(); folders.extend(l); } } } }
        for x in ["Photoshop.exe", "Lightroom.exe", "Affinity.exe", "Photo.exe", "CaptureOne.exe", "NXStudio.exe", "gimp-3.exe", "gimp-2.10.exe", "darktable.exe", "rawtherapee.exe", "PaintDotNet.exe"] {
            for root in [0x8000_0001u32 as i32 as isize, 0x8000_0002u32 as i32 as isize] {
                let (k, mut b, mut n) = (wide(&format!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{x}")), [0u16; 1024], 2048u32);
                // SAFETY: both texts are null-terminated and n is the size of b in bytes; 0x2 accepts text only.
                if unsafe { RegGetValueW(root, k.as_ptr(), std::ptr::null(), 2, std::ptr::null_mut(), b.as_mut_ptr(), &mut n) } == 0 { let s = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]); v.push(PathBuf::from(s.trim_matches('"'))); }
            }
            for d in &folders { v.push(d.join(x)); v.push(d.join("bin").join(x)); }
        }
    }
    #[cfg(target_os = "macos")] {
        let mut l: Vec<PathBuf> = ["/Applications"].iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|r| r.flatten().map(|e| e.path())).collect(); l.sort(); l.reverse();
        for n in ["Adobe Photoshop", "Adobe Lightroom", "Affinity", "Capture One", "Pixelmator", "NX Studio", "GIMP", "darktable"] { for d in l.iter().filter(|d| d.file_name().is_some_and(|f| f.to_string_lossy().starts_with(n))) { if d.extension().is_some_and(|e| e == "app") { v.push(d.clone()); } else if let Ok(r) = std::fs::read_dir(d) { v.extend(r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "app") && p.file_name().is_some_and(|f| f.to_string_lossy().starts_with(n)))); } } }
    }
    #[cfg(not(any(windows, target_os = "macos")))] { for n in ["gimp", "krita", "darktable", "rawtherapee"] { for d in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) { v.push(d.join(n)); } } }
    let mut o: Vec<PathBuf> = vec![]; for p in v { if p.exists() && !o.iter().any(|q| q.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) { o.push(p); } }
    o
}
/// "Adobe Photoshop 2026" from its folder, or the name of the program file.
pub fn program_name(p: &Path) -> String {
    let s = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    match p.parent().and_then(|d| d.file_name()).map(|d| d.to_string_lossy().into_owned()) { Some(d) if d.to_lowercase().contains(&s.to_lowercase()) => d, _ => s }
}
#[cfg(target_os = "macos")]
fn drives() -> Vec<PathBuf> { std::fs::read_dir("/Volumes").map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default() }
#[cfg(not(any(windows, target_os = "macos")))]
fn drives() -> Vec<PathBuf> {
    let mut v = vec![PathBuf::from("/")];
    let u = std::env::var("USER").unwrap_or_default();
    for d in [format!("/media/{u}"), format!("/run/media/{u}"), "/mnt".into()] { if let Ok(r) = std::fs::read_dir(d) { v.extend(r.flatten().map(|e| e.path()).filter(|p| p.is_dir())); } }
    v
}
/// A drive or a card, not a folder of the user.
pub fn is_drive(p: &Path) -> bool { p.parent().is_none() || ["/Volumes", "/media", "/run/media", "/mnt"].iter().any(|d| p.starts_with(d)) }
/// Shows the file in the file manager.
pub fn reveal(p: &Path) -> Result<(), String> {
    if cfg!(windows) { #[cfg(windows)] { use std::os::windows::process::CommandExt; return Command::new("explorer").raw_arg(format!("/select,\"{}\"", p.display())).spawn().map(|_| ()).map_err(|e| e.to_string()); } }
    if cfg!(target_os = "macos") { return run(Command::new("open").arg("-R").arg(p)); }
    run(Command::new("xdg-open").arg(p.parent().unwrap_or(p)))
}
/// Opens a file or web address with the usual program.
pub fn open(p: &std::ffi::OsStr) -> Result<(), String> {
    if cfg!(windows) { run(Command::new("rundll32").arg("url.dll,FileProtocolHandler").arg(p)) } else if cfg!(target_os = "macos") { run(Command::new("open").arg(p)) } else { run(Command::new("xdg-open").arg(p)) }
}
pub fn open_with(prog: &Path, files: &[PathBuf]) -> Result<(), String> {
    if cfg!(target_os = "macos") && prog.extension().is_some_and(|e| e == "app") { return run(Command::new("open").arg("-a").arg(prog).args(files)); }
    run(Command::new(prog).args(files))
}
/// How a desktop background is placed: 0 fill, 1 whole picture, 2 stretched, 3 in the middle, 4 tiles.
#[cfg_attr(not(windows), allow(unused_variables))]
pub fn wallpaper(p: Option<&Path>, how: u8) -> Result<(), String> {
    #[cfg(windows)] {
        #[link(name = "user32")] extern "system" { fn SystemParametersInfoW(a: u32, b: u32, c: *const u16, d: u32) -> i32; }
        if p.is_some() { let h = how.min(4) as usize; reg::set("Control Panel\\Desktop", "WallpaperStyle", ["10", "6", "2", "0", "0"][h])?; reg::set("Control Panel\\Desktop", "TileWallpaper", if h == 4 { "1" } else { "0" })?; }
        let w = reg::wide(&p.map(|p| p.display().to_string()).unwrap_or_default());
        // SAFETY: w is a null-terminated path (or an empty text) that lives during the call.
        return if unsafe { SystemParametersInfoW(20, 0, w.as_ptr(), 3) } != 0 { Ok(()) } else { Err("Windows refused the picture".into()) };
    }
    #[cfg(target_os = "macos")] { let Some(p) = p else { return Err("System Settings > Wallpaper".into()) }; return run(Command::new("osascript").args(["-e", "on run a", "-e", "tell application \"System Events\" to tell every desktop to set picture to (item 1 of a)", "-e", "end run"]).arg(p)); }
    #[cfg(not(any(windows, target_os = "macos")))] {
        let set = |k: &str, v: &str| run(Command::new("gsettings").args(["set", "org.gnome.desktop.background", k, v]));
        let Some(p) = p else { return set("picture-options", "none") }; let u = format!("file://{}", p.display());
        set("picture-options", ["zoom", "scaled", "stretched", "centered", "wallpaper"][how.min(4) as usize])?; set("picture-uri-dark", &u)?; set("picture-uri", &u)
    }
}
#[cfg(windows)]
mod reg {
    #[link(name = "advapi32")] extern "system" { fn RegSetKeyValueW(k: isize, s: *const u16, v: *const u16, t: u32, d: *const u16, n: u32) -> i32; fn RegDeleteTreeW(k: isize, s: *const u16) -> i32; fn RegDeleteKeyValueW(k: isize, s: *const u16, v: *const u16) -> i32; }
    const USER: isize = 0x8000_0001u32 as i32 as isize;
    pub fn wide(s: &str) -> Vec<u16> { use std::os::windows::ffi::OsStrExt; std::ffi::OsStr::new(s).encode_wide().chain([0]).collect() }
    /// Only for the present user, so no administrator is needed.
    pub fn set(key: &str, name: &str, text: &str) -> Result<(), String> {
        let (k, n, t) = (wide(key), wide(name), wide(text));
        // SAFETY: all texts are null-terminated; the size is given in bytes with the final zero.
        let r = unsafe { RegSetKeyValueW(USER, k.as_ptr(), n.as_ptr(), 1, t.as_ptr(), (t.len() * 2) as u32) }; if r == 0 { Ok(()) } else { Err(format!("registry {r}")) }
    }
    pub fn drop_tree(key: &str) { let k = wide(key); /* SAFETY: null-terminated */ unsafe { RegDeleteTreeW(USER, k.as_ptr()); } }
    pub fn drop_value(key: &str, name: &str) { let (k, n) = (wide(key), wide(name)); /* SAFETY: null-terminated */ unsafe { RegDeleteKeyValueW(USER, k.as_ptr(), n.as_ptr()); } }
}
/// The logo in the taskbar. The window library sometimes gives it to another, hidden window, so it is set here for the right one.
#[cfg(windows)]
pub fn window_icon(hwnd: isize) {
    use std::ffi::c_void;
    #[link(name = "user32")] extern "system" { fn LoadImageW(i: *mut c_void, n: *const u16, t: u32, w: i32, h: i32, f: u32) -> *mut c_void; fn SendMessageW(h: isize, m: u32, w: usize, l: isize) -> isize; fn GetSystemMetrics(i: i32) -> i32; }
    #[link(name = "kernel32")] extern "system" { fn GetModuleHandleW(n: *const u16) -> *mut c_void; }
    // SAFETY: number 1 is the icon that build.rs puts into the program; the icons live as long as the program.
    unsafe { let me = GetModuleHandleW(std::ptr::null()); for (which, k) in [(1usize, 11), (0, 49)] { let n = GetSystemMetrics(k); let n = if which == 1 { (n * 2).min(256) } else { n }; let i = LoadImageW(me, 1 as *const u16, 1, n, n, 0); if !i.is_null() { SendMessageW(hwnd, 0x80, which, i as isize); } } }
}
/// One place in the taskbar for all windows of this program.
pub fn taskbar_name() {
    #[cfg(windows)] {
        #[link(name = "shell32")] extern "system" { fn SetCurrentProcessExplicitAppUserModelID(n: *const u16) -> i32; }
        let n = reg::wide("PureEye.PurePhotoViewer"); /* SAFETY: null-terminated */ unsafe { SetCurrentProcessExplicitAppUserModelID(n.as_ptr()); }
    }
}
/// Tells the system that this program can open pictures. It does not take over any file type by itself: the user chooses that in the system's own window.
pub fn associate(on: bool) -> Result<(), String> {
    #[cfg(windows)] {
        #[link(name = "shell32")] extern "system" { fn SHChangeNotify(e: i32, f: u32, a: *const u8, b: *const u8); }
        const ID: &str = "Software\\Classes\\PurePhotoViewer.Picture"; const CAP: &str = "Software\\PurePhotoViewer\\Capabilities";
        let types: Vec<&str> = crate::decode::PLAIN.iter().chain(crate::decode::RAW).copied().collect();
        if on {
            let x = std::env::current_exe().map_err(|e| e.to_string())?.display().to_string();
            reg::set(ID, "", "Pure Photo Viewer")?; reg::set(&format!("{ID}\\DefaultIcon"), "", &format!("\"{x}\",0"))?; reg::set(&format!("{ID}\\shell\\open\\command"), "", &format!("\"{x}\" \"%1\""))?;
            reg::set(CAP, "ApplicationName", "Pure Photo Viewer")?; reg::set(CAP, "ApplicationDescription", "Photo viewer")?;
            for t in types { reg::set(&format!("{CAP}\\FileAssociations"), &format!(".{t}"), "PurePhotoViewer.Picture")?; reg::set(&format!("Software\\Classes\\.{t}\\OpenWithProgids"), "PurePhotoViewer.Picture", "")?; }
            reg::set("Software\\RegisteredApplications", "Pure Photo Viewer", CAP)?;
        } else { for t in types { reg::drop_value(&format!("Software\\Classes\\.{t}\\OpenWithProgids"), "PurePhotoViewer.Picture"); } reg::drop_value("Software\\RegisteredApplications", "Pure Photo Viewer"); reg::drop_tree("Software\\PurePhotoViewer"); reg::drop_tree(ID); }
        // SAFETY: this only tells the desktop to read the file types again.
        unsafe { SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null()); }
        return if on { open("ms-settings:defaultapps?registeredAppUser=Pure%20Photo%20Viewer".as_ref()) } else { Ok(()) };
    }
    #[cfg(target_os = "macos")] { let _ = on; return Err("Finder > Get Info > Open with".into()); }
    #[cfg(not(any(windows, target_os = "macos")))] {
        let d = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))).ok_or("HOME")?.join("applications"); let f = d.join("pure-photo-viewer.desktop"); let e = |x: std::io::Error| x.to_string();
        if !on { return std::fs::remove_file(f).map_err(e); }
        std::fs::create_dir_all(&d).map_err(e)?; let x = std::env::current_exe().map_err(e)?;
        std::fs::write(&f, format!("[Desktop Entry]\nType=Application\nName=Pure Photo Viewer\nExec=\"{}\" %f\nIcon=pure-photo-viewer\nCategories=Graphics;Viewer;\nMimeType=image/jpeg;image/png;image/gif;image/webp;image/tiff;image/bmp;image/heic;image/avif;image/jxl;image/svg+xml;image/x-nikon-nef;image/x-canon-cr2;image/x-canon-cr3;image/x-sony-arw;image/x-fuji-raf;image/x-adobe-dng;\n", x.display())).map_err(e)
    }
}
/// The system's own window with the properties of a file.
pub fn properties(p: &Path) -> Result<(), String> {
    #[cfg(windows)] {
        #[link(name = "shell32")] extern "system" { fn SHObjectProperties(h: *mut std::ffi::c_void, t: u32, n: *const u16, page: *const u16) -> i32; }
        let w = reg::wide(&p.display().to_string());
        // SAFETY: w is null-terminated; 2 means that it is a path.
        return if unsafe { SHObjectProperties(std::ptr::null_mut(), 2, w.as_ptr(), std::ptr::null()) } != 0 { Ok(()) } else { Err(p.display().to_string()) };
    }
    #[cfg(not(windows))] reveal(p)
}
/// Starts the scanner program of the system.
pub fn scan() -> Result<(), String> {
    if cfg!(windows) { run(&mut Command::new("wiaacmgr.exe")).or_else(|_| open("ms-windows-store://pdp/?productid=9WZDNCRFJ3PV".as_ref())) } else if cfg!(target_os = "macos") { run(Command::new("open").args(["-a", "Image Capture"])) } else { run(&mut Command::new("simple-scan")) }
}
/// Folders that cameras make on a card.
pub const CARD: [&str; 8] = ["DCIM", "PRIVATE", "CLIP", "XDROOT", "NCFL", "AVCHD", "MISC", "VIDEO"];
fn is_card(d: &Path) -> bool { ["DCIM", "XDROOT", "NCFL"].iter().any(|n| d.join(n).is_dir()) || d.join("PRIVATE").join("M4ROOT").is_dir() }
/// What happened to the drives while the app is running.
#[derive(Clone, Debug, PartialEq)]
pub enum Plug { /// a memory card or camera was put in: place and name
    Card(PathBuf, String), Drives, Gone(PathBuf) }
/// Watches the drives for as long as the app runs. Asking which letters are in use costs nothing and wakes no disk;
/// only drives that can be taken out, and new ones, are looked into.
pub fn watch(tell: impl Fn(Plug) + Send + 'static) {
    let _ = std::thread::Builder::new().name("cards".into()).spawn(move || {
        // no question from Windows when a card reader is empty
        #[cfg(windows)] { #[link(name = "kernel32")] extern "system" { fn SetThreadErrorMode(m: u32, old: *mut u32) -> i32; } /* SAFETY: no pointer is kept */ unsafe { SetThreadErrorMode(0x8001, std::ptr::null_mut()); } }
        let mut w = Watcher::default(); w.step(&drives(), |d| loose(d), |d| is_card(d)); loop { std::thread::sleep(std::time::Duration::from_millis(1000)); for e in w.step(&drives(), |d| loose(d), |d| is_card(d)) { tell(match e { Plug::Card(p, _) => { let n = drive_name(&p).unwrap_or_else(|| p.display().to_string()); Plug::Card(p, n) } e => e }); } }
    });
}
#[derive(Default)]
struct Watcher { seen: Option<Vec<PathBuf>>, cards: Vec<PathBuf>, new: Vec<(PathBuf, u32)> }
impl Watcher {
    fn step(&mut self, now: &[PathBuf], loose: impl Fn(&Path) -> bool, card: impl Fn(&Path) -> bool) -> Vec<Plug> {
        let mut out = vec![]; let first = self.seen.is_none(); let old = self.seen.replace(now.to_vec()).unwrap_or_default();
        if !first { for d in now.iter().filter(|d| !old.contains(d)) { self.new.push((d.clone(), 0)); } if old != now { out.push(Plug::Drives); } }
        self.new.retain(|x| now.contains(&x.0)); for d in old.iter().filter(|d| !now.contains(d)) { if let Some(i) = self.cards.iter().position(|c| c == d) { self.cards.remove(i); out.push(Plug::Gone(d.clone())); } }
        for d in now { let fresh = self.new.iter().any(|x| x.0 == *d); if !fresh && !loose(d) { continue; } let is = card(d); let had = self.cards.contains(d);
            if is && !had { self.cards.push(d.clone()); if !first { out.push(Plug::Card(d.clone(), String::new())); } self.new.retain(|x| x.0 != *d); }
            // a reader keeps its letter when the card is taken out
            else if !is && had && loose(d) { self.cards.retain(|c| c != d); out.push(Plug::Gone(d.clone())); } }
        // a new drive needs some seconds until it can be read; after half a minute it is no card
        for x in &mut self.new { x.1 += 1; } self.new.retain(|x| x.1 < 30); out
    }
}
/// Memory cards and cameras that show up as a drive: they have a folder DCIM.
/// `quick`: drives that can be taken out, they answer at once. Otherwise all others, each asked by its own thread, because one may be asleep.
pub fn cards(quick: bool) -> Vec<PathBuf> { let l: Vec<PathBuf> = drives().into_iter().filter(|d| loose(d) == quick).collect(); let mut l: Vec<PathBuf> = l; l.sort(); l.into_iter().map(|d| std::thread::spawn(move || is_card(&d).then_some(d))).collect::<Vec<_>>().into_iter().filter_map(|t| t.join().ok()?).collect() }
/// Can this drive be taken out? Such drives come first in the list of cards; some fast card readers look like a hard disk, so those are shown too.
#[cfg(windows)]
fn loose(p: &Path) -> bool { #[link(name = "kernel32")] extern "system" { fn GetDriveTypeW(p: *const u16) -> u32; } let w = reg::wide(&p.to_string_lossy()); /* SAFETY: null-terminated */ unsafe { GetDriveTypeW(w.as_ptr()) == 2 } }
#[cfg(not(windows))]
fn loose(_: &Path) -> bool { true }

/// Files (and one picture) on the clipboard, so that they can be pasted in the file manager, a chat or an e-mail.
#[cfg(windows)]
pub mod clip {
    use std::{ffi::c_void, path::PathBuf};
    type H = *mut c_void;
    #[link(name = "user32")] extern "system" { fn OpenClipboard(h: H) -> i32; fn EmptyClipboard() -> i32; fn CloseClipboard() -> i32; fn SetClipboardData(f: u32, h: H) -> H; fn GetClipboardData(f: u32) -> H; fn RegisterClipboardFormatW(n: *const u16) -> u32; fn GetAsyncKeyState(k: i32) -> i16; }
    #[link(name = "kernel32")] extern "system" { fn GlobalAlloc(f: u32, n: usize) -> H; fn GlobalLock(h: H) -> *mut u8; fn GlobalUnlock(h: H) -> i32; fn GlobalSize(h: H) -> usize; }
    #[link(name = "shell32")] extern "system" { fn DragQueryFileW(h: H, i: u32, b: *mut u16, n: u32) -> u32; }
    fn open() -> bool { for _ in 0..10 { /* SAFETY: no window owns the clipboard. */ if unsafe { OpenClipboard(std::ptr::null_mut()) } != 0 { return true; } std::thread::sleep(std::time::Duration::from_millis(15)); } false }
    fn effect() -> u32 { let n = super::reg::wide("Preferred DropEffect"); /* SAFETY: null-terminated */ unsafe { RegisterClipboardFormatW(n.as_ptr()) } }
    fn put(f: u32, d: &[u8]) { /* SAFETY: the memory has d.len() bytes; after SetClipboardData it belongs to Windows. */ unsafe { let h = GlobalAlloc(2, d.len()); if h.is_null() { return; } let p = GlobalLock(h); if p.is_null() { return; } std::ptr::copy_nonoverlapping(d.as_ptr(), p, d.len()); GlobalUnlock(h); SetClipboardData(f, h); } }
    pub fn set(files: &[PathBuf], cut: bool, pic: Option<&crate::decode::Pic>) -> bool {
        if !open() { return false; }
        // SAFETY: the clipboard is open.
        unsafe { EmptyClipboard(); }
        // DROPFILES: where the list starts, a point, two switches (the second: wide letters)
        if !files.is_empty() { let mut d = vec![]; for v in [20u32, 0, 0, 0, 1] { d.extend(v.to_le_bytes()); }
        for f in files { d.extend(super::reg::wide(&f.display().to_string()).iter().flat_map(|c| c.to_le_bytes())); } d.extend([0, 0]); put(15, &d); put(effect(), &(if cut { 2u32 } else { 5 }).to_le_bytes()); }
        if let Some(p) = pic { // a bitmap with 24 bits, from below to above
            let row = (p.w * 3).div_ceil(4) * 4; let mut b = Vec::with_capacity(40 + row * p.h); for v in [40u32, p.w as u32, p.h as u32, 1 | 24 << 16, 0, (row * p.h) as u32, 0, 0, 0, 0] { b.extend(v.to_le_bytes()); }
            for y in (0..p.h).rev() { let n = b.len(); for c in p.px[y * p.w * 4..(y + 1) * p.w * 4].chunks_exact(4) { b.extend([c[2], c[1], c[0]]); } b.resize(n + row, 0); } put(8, &b);
        }
        // SAFETY: it was opened above.
        unsafe { CloseClipboard(); } true
    }
    /// The files on the clipboard, and whether they were cut.
    pub fn get() -> (Vec<PathBuf>, bool) {
        if !open() { return (vec![], false); } let (mut v, mut cut) = (vec![], false); let e = effect();
        // SAFETY: the handles belong to the open clipboard and are only read; sizes are checked.
        unsafe {
            let h = GetClipboardData(15); if !h.is_null() { let n = DragQueryFileW(h, u32::MAX, std::ptr::null_mut(), 0); for i in 0..n { let k = DragQueryFileW(h, i, std::ptr::null_mut(), 0) as usize; let mut b = vec![0u16; k + 1]; DragQueryFileW(h, i, b.as_mut_ptr(), k as u32 + 1); v.push(PathBuf::from(String::from_utf16_lossy(&b[..k]))); } }
            let h = GetClipboardData(e); if !h.is_null() && GlobalSize(h) >= 4 { let p = GlobalLock(h); if !p.is_null() { cut = *p & 2 != 0; GlobalUnlock(h); } }
            CloseClipboard();
        }
        (v, cut)
    }
    pub fn clear() { if open() { /* SAFETY: opened above */ unsafe { EmptyClipboard(); CloseClipboard(); } } }
    /// Ctrl+V: the window library does not report it when only files are on the clipboard.
    /// First: it is down now. Second: it was pressed since the last question, even if only for a moment.
    pub fn v_key() -> (bool, bool) { /* SAFETY: only reads the keyboard */ let k = unsafe { GetAsyncKeyState(0x56) } as u16; (k & 0x8000 != 0, k & 1 != 0) }
}
/// A system font for scripts that the built-in font does not have (Chinese, Japanese, Korean, Thai ...).
pub fn more_fonts() -> Vec<Vec<u8>> {
    let l: &[&str] = if cfg!(windows) { &["C:\\Windows\\Fonts\\msyh.ttc", "C:\\Windows\\Fonts\\malgun.ttf", "C:\\Windows\\Fonts\\YuGothM.ttc", "C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\LeelawUI.ttf", "C:\\Windows\\Fonts\\Nirmala.ttc"] } else if cfg!(target_os = "macos") { &["/System/Library/Fonts/PingFang.ttc", "/System/Library/Fonts/Hiragino Sans GB.ttc", "/System/Library/Fonts/AppleSDGothicNeo.ttc", "/System/Library/Fonts/Supplemental/Arial Unicode.ttf"] } else { &["/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"] };
    let mut n = 0; l.iter().filter_map(|p| std::fs::read(p).ok()).take_while(|b| { n += b.len(); n < 80_000_000 }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_are_noticed() {
        let p = |s: &str| PathBuf::from(s); let mut w = Watcher::default(); let l = |d: &Path| d == Path::new("H"); let base = [p("C"), p("F"), p("H")];
        // what is there at the start is not asked about, also not a hard disk with photos
        assert!(w.step(&base, l, |d| d != Path::new("C")).is_empty()); assert!(w.step(&base, l, |d| d != Path::new("C")).is_empty());
        // a fast reader shows up as a new hard disk, and can be read only a moment later
        let more = [p("C"), p("E"), p("F"), p("H")]; assert_eq!(w.step(&more, l, |d| d == Path::new("H")), [Plug::Drives]); assert_eq!(w.step(&more, l, |d| d != Path::new("C")), [Plug::Card(p("E"), String::new())]); assert!(w.step(&more, l, |_| true).is_empty());
        assert_eq!(w.step(&base, l, |_| true), [Plug::Drives, Plug::Gone(p("E"))]);
        // the reader H stays, its card is changed
        assert_eq!(w.step(&base, l, |_| false), [Plug::Gone(p("H"))]); assert_eq!(w.step(&base, l, |_| true), [Plug::Card(p("H"), String::new())]);
        // and the first card once more
        w.step(&more, l, |_| true); w.step(&base, l, |_| true); assert_eq!(w.step(&more, l, |_| true), [Plug::Drives, Plug::Card(p("E"), String::new())]);
    }
}
