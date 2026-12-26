//! The languages of the app. The English text is the key; `assets/lang.txt` holds the translations.
use std::{collections::HashMap, sync::{atomic::{AtomicUsize, Ordering::Relaxed}, OnceLock}};

pub const NAMES: [&str; 5] = ["English", "Tiếng Việt", "Français", "Español", "Deutsch"];
static NOW: AtomicUsize = AtomicUsize::new(0);
const FILE: &str = include_str!("../assets/lang.txt");

fn table() -> &'static HashMap<&'static str, Vec<&'static str>> {
    static T: OnceLock<HashMap<&'static str, Vec<&'static str>>> = OnceLock::new();
    T.get_or_init(|| FILE.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(|l| { let mut v = l.split('|').map(str::trim); (v.next().unwrap(), v.collect()) }).collect())
}
/// Translates a text of the app.
pub fn t(s: &'static str) -> &'static str {
    let n = NOW.load(Relaxed);
    if n == 0 { return s; }
    table().get(s).and_then(|v| v.get(n - 1)).copied().filter(|x| !x.is_empty()).unwrap_or(s)
}
pub fn set(n: usize) { NOW.store(n.min(NAMES.len() - 1), Relaxed); }
pub fn is_vi() -> bool { NOW.load(Relaxed) == 1 }
/// The country of this computer. The language setting often says "US" everywhere, so the clock has to fit too: Vietnam for its own time, or nothing.
pub fn region() -> String {
    static R: OnceLock<String> = OnceLock::new();
    R.get_or_init(|| { use chrono::Offset; let h = chrono::Local::now().offset().fix().local_minus_utc() as f32 / 3600.0; let r = home().or_else(|| sys_lang().split(['-', '_', '.']).skip(1).find(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_uppercase())).map(str::to_string)).unwrap_or_default(); if (r == "US" && h > -4.0) || (r == "GB" && !(0.0..=1.0).contains(&h)) { if h == 7.0 { "VN".into() } else { String::new() } } else { r } }).clone()
}
/// The country that is chosen in the settings of Windows.
#[cfg(windows)]
fn home() -> Option<String> {
    #[link(name = "kernel32")] extern "system" { fn GetUserDefaultGeoName(p: *mut u16, n: i32) -> i32; }
    let mut b = [0u16; 16];
    // SAFETY: the buffer has the size that is passed.
    let n = unsafe { GetUserDefaultGeoName(b.as_mut_ptr(), 16) }; let s = String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]); (s.len() == 2 && s.chars().all(|c| c.is_ascii_uppercase())).then_some(s)
}
#[cfg(not(windows))]
fn home() -> Option<String> { None }
/// The language of this computer, if the app knows it.
pub fn system() -> usize {
    let l = sys_lang().to_lowercase();
    ["en", "vi", "fr", "es", "de"].iter().position(|c| l.starts_with(c)).unwrap_or(0)
}
#[cfg(windows)]
fn sys_lang() -> String {
    #[link(name = "kernel32")] extern "system" { fn GetUserDefaultLocaleName(p: *mut u16, n: i32) -> i32; }
    let mut b = [0u16; 85];
    // SAFETY: the buffer has the size that is passed.
    let n = unsafe { GetUserDefaultLocaleName(b.as_mut_ptr(), 85) };
    String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])
}
#[cfg(target_os = "macos")]
fn sys_lang() -> String { std::process::Command::new("defaults").args(["read", "-g", "AppleLocale"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default() }
#[cfg(not(any(windows, target_os = "macos")))]
fn sys_lang() -> String { ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default() }

#[cfg(test)]
mod tests {
    /// Every text used in the program must exist in all languages.
    #[test]
    fn nothing_is_missing() {
        let mut used = std::collections::BTreeSet::new();
        let mut files = vec![std::path::PathBuf::from("src")];
        while let Some(f) = files.pop() {
            if f.is_dir() { files.extend(std::fs::read_dir(f).unwrap().map(|e| e.unwrap().path())); continue; }
            let s = std::fs::read_to_string(&f).unwrap();
            for (i, _) in s.match_indices("t(\"") { let b = s[..i].chars().last().unwrap_or(' '); if b.is_alphanumeric() || b == '_' || b == '.' { continue; } used.insert(s[i + 3..].split('"').next().unwrap().replace("\\n", "\n")); }
        }
        let bad: Vec<_> = used.iter().filter(|k| super::table().get(k.as_str()).is_none_or(|v| v.len() != 4 || v.iter().any(|x| x.is_empty()))).collect();
        assert!(bad.is_empty(), "{} not translated:\n{}", bad.len(), bad.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"));
        assert!(used.len() > 100);
    }
}
