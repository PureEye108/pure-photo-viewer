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
pub fn wallpaper(p: &Path) -> Result<(), String> {
    #[cfg(windows)] {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "user32")] extern "system" { fn SystemParametersInfoW(a: u32, b: u32, c: *const u16, d: u32) -> i32; }
        let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: w is a null-terminated path that lives during the call.
        return if unsafe { SystemParametersInfoW(20, 0, w.as_ptr(), 3) } != 0 { Ok(()) } else { Err("Windows refused the picture".into()) };
    }
    #[cfg(target_os = "macos")] { return run(Command::new("osascript").args(["-e", "on run a", "-e", "tell application \"System Events\" to tell every desktop to set picture to (item 1 of a)", "-e", "end run"]).arg(p)); }
    #[cfg(not(any(windows, target_os = "macos")))] {
        let u = format!("file://{}", p.display());
        run(Command::new("gsettings").args(["set", "org.gnome.desktop.background", "picture-uri-dark", &u]))?;
        run(Command::new("gsettings").args(["set", "org.gnome.desktop.background", "picture-uri", &u]))
    }
}
/// A system font for scripts that the built-in font does not have (Chinese, Japanese, Korean, Thai ...).
pub fn more_fonts() -> Vec<Vec<u8>> {
    let l: &[&str] = if cfg!(windows) { &["C:\\Windows\\Fonts\\msyh.ttc", "C:\\Windows\\Fonts\\malgun.ttf", "C:\\Windows\\Fonts\\YuGothM.ttc", "C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\LeelawUI.ttf", "C:\\Windows\\Fonts\\Nirmala.ttc"] } else if cfg!(target_os = "macos") { &["/System/Library/Fonts/PingFang.ttc", "/System/Library/Fonts/Hiragino Sans GB.ttc", "/System/Library/Fonts/AppleSDGothicNeo.ttc", "/System/Library/Fonts/Supplemental/Arial Unicode.ttf"] } else { &["/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"] };
    let mut n = 0; l.iter().filter_map(|p| std::fs::read(p).ok()).take_while(|b| { n += b.len(); n < 80_000_000 }).collect()
}
