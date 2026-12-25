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
    v.extend(drives().into_iter().map(|p| (p.display().to_string().trim_end_matches('\\').to_string(), p)));
    v
}
#[cfg(windows)]
fn drives() -> Vec<PathBuf> {
    #[link(name = "kernel32")] extern "system" { fn GetLogicalDrives() -> u32; }
    // SAFETY: takes no arguments; it only asks which letters are in use and does not wake a drive.
    let m = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| m >> i & 1 == 1).map(|i| PathBuf::from(format!("{}:\\", (b'A' + i) as char))).collect()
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
