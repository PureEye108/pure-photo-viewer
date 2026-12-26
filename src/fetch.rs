//! Gets the large file with the names of other animals, only when the user presses the button. Nothing else in the app uses the internet.
use crate::{know, lang::t, store};
use std::{io::Read, path::{Path, PathBuf}, process::{Child, Command, Stdio}, sync::{atomic::{AtomicBool, Ordering::SeqCst}, Mutex}};

/// The files lie at a release that never changes, so size and checksum are known.
pub struct Item { pub name: &'static str, pub size: u64, sum: &'static str }
pub const ANIMALS: Item = Item { name: know::ANIMAL_FILE, size: 365_161_943, sum: "90b31759e20dc01e391df8f0d63e65c3242253d26470e979c4346acaf8db5c29" };
pub const BIRDS: Item = Item { name: know::BIRD_FILE, size: 55_991_963, sum: "3e77b40b2b5017cb9843ceda3519d352ded0a7fc9e02f59cd4fad910f5c5369d" };
const FROM: &str = "https://github.com/PureEye108/pure-photo-viewer/releases/download/v1.4.2/";
pub fn page(i: &Item) -> String { std::env::var("PPV_FETCH").unwrap_or_else(|_| FROM.into()) + i.name }

#[derive(Clone, PartialEq, Debug)]
pub enum State { Idle, /// share that is here already
    Loading(f32), Checking, Failed(String), Ready }
static NOW: Mutex<(State, bool)> = Mutex::new((State::Idle, false));
static HALT: AtomicBool = AtomicBool::new(false);
fn set(s: State) { let end = matches!(s, State::Ready | State::Failed(_)); *NOW.lock().unwrap_or_else(|e| e.into_inner()) = (s, end); }
pub fn state() -> State { NOW.lock().unwrap_or_else(|e| e.into_inner()).0.clone() }
/// Tells once how a download ended.
pub fn news() -> Option<State> { let mut n = NOW.lock().unwrap_or_else(|e| e.into_inner()); std::mem::take(&mut n.1).then(|| n.0.clone()) }
pub fn busy() -> bool { matches!(state(), State::Loading(_) | State::Checking) }
/// Stops; what is here already stays, and the next time goes on from there.
pub fn stop() { HALT.store(true, SeqCst); }

/// The same without a window, for `--get-animals`.
pub fn now(i: &'static Item) -> Result<(), String> { get(i, &store::data_dir()).map(|_| ()) }
pub fn start(i: &'static Item) {
    { let mut n = NOW.lock().unwrap_or_else(|e| e.into_inner()); if matches!(n.0, State::Loading(_) | State::Checking) { return; } *n = (State::Loading(0.0), false); }
    HALT.store(false, SeqCst);
    std::thread::spawn(move || match get(i, &store::data_dir()) { Ok(true) => set(State::Ready), Ok(false) => *NOW.lock().unwrap_or_else(|e| e.into_inner()) = (State::Idle, false), Err(e) => { store::log(&format!("{}: {e}", i.name)); set(State::Failed(e)) } });
}
fn quiet(mut c: Command) -> std::io::Result<Child> {
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x0800_0000); }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
}
/// curl is a part of Windows (since 2018) and macOS; Linux has curl or wget.
fn load(url: &str, to: &Path) -> std::io::Result<Child> {
    let sys = std::env::var_os("SystemRoot").map(|d| PathBuf::from(d).join("System32").join("curl.exe")).filter(|p| cfg!(windows) && p.is_file()); let mut c = Command::new(sys.unwrap_or_else(|| "curl".into()));
    c.args(["-L", "--fail", "-s", "--retry", "5", "--retry-delay", "2", "--connect-timeout", "20", "--speed-limit", "500", "--speed-time", "40", "-C", "-"]); if cfg!(windows) { c.arg("--ssl-no-revoke"); /* many networks block that question; the checksum decides */ } c.arg("-o").arg(to).arg(url);
    quiet(c).or_else(|e| if cfg!(windows) { Err(e) } else { let mut w = Command::new("wget"); w.args(["-q", "-c", "-t", "5", "-T", "40", "-O"]).arg(to).arg(url); quiet(w) })
}
fn get(i: &Item, dir: &Path) -> Result<bool, String> {
    let no = || t("The download did not work. Check the internet connection and the free space on the disk, then try again.").to_string();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?; let part = dir.join(format!("{}.part", i.name)); let len = || std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if len() > i.size { let _ = std::fs::remove_file(&part); }
    for turn in 0..3 {
        if len() == i.size { break; }
        let mut c = load(&page(i), &part).map_err(|_| no())?;
        loop {
            if HALT.load(SeqCst) { let _ = c.kill(); let _ = c.wait(); return Ok(false); }
            set_share(len() as f32 / i.size as f32); if c.try_wait().map_err(|e| e.to_string())?.is_some() { break; } std::thread::sleep(std::time::Duration::from_millis(200));
        }
        if len() != i.size { if turn == 2 { return Err(no()); } std::thread::sleep(std::time::Duration::from_secs(2)); }
    }
    set(State::Checking); if sum(&part).map_err(|e| e.to_string())? != i.sum { let _ = std::fs::remove_file(&part); return Err(no()); }
    std::fs::rename(&part, dir.join(i.name)).map_err(|e| e.to_string())?; Ok(true)
}
fn set_share(s: f32) { NOW.lock().unwrap_or_else(|e| e.into_inner()).0 = State::Loading(s.min(1.0)); }
fn sum(p: &Path) -> std::io::Result<String> { use sha2::Digest; let mut f = std::fs::File::open(p)?; let mut h = sha2::Sha256::new(); let mut b = vec![0u8; 1 << 20]; loop { let n = f.read(&mut b)?; if n == 0 { break; } h.update(&b[..n]); } Ok(h.finalize().iter().map(|x| format!("{x:02x}")).collect()) }

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn checksum_is_right() { let d = std::env::temp_dir().join(format!("ppv-sum-{}", std::process::id())); std::fs::write(&d, b"abc").unwrap(); assert_eq!(sum(&d).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"); let _ = std::fs::remove_file(d); }
}
