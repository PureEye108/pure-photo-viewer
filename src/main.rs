#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Pure Photo Viewer: looks at photos quickly, rates, compares, edits and converts them.
mod batch; mod decode; mod deep; mod edit; mod extra; mod fetch; mod focus; mod know; mod lang; mod meta; mod raw; mod save; mod store; mod subject; mod sys; mod ui;
use std::path::{Path, PathBuf};

/// Commands without a window, also used by the tests:
///   --check FILES...                          opens every file and prints size and time
///   --convert OUT_FOLDER [--size N] [--format jpg] [--develop] FILES...
///   --rate STARS FILES...
///   --register, --unregister                  puts the app on the system's list of programs for pictures
fn cli(a: &[String]) -> Result<(), String> {
    let opt = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let with = ["--size", "--format", "--convert", "--rate", "--birds"];
    let mut files = vec![]; let mut skip = false;
    for x in a { if skip { skip = false; continue; } if with.contains(&x.as_str()) { skip = true; } else if !x.starts_with("--") { let p = PathBuf::from(x); if p.is_dir() { let mut v: Vec<PathBuf> = std::fs::read_dir(&p).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).filter(|p| decode::is_picture(p)).collect(); v.sort(); files.extend(v); } else { files.push(p); } } }
    if a.iter().any(|x| x == "--check") {
        let (mut ok, mut bad) = (0, 0);
        for f in &files {
            let t = std::time::Instant::now(); let i = meta::read(f); let ti = t.elapsed(); let t = std::time::Instant::now(); let s = decode::open(f, 1920, a.iter().any(|x| x == "--develop")); let n = f.file_name().unwrap_or_default().to_string_lossy();
            match s { Ok(s) => { ok += 1; println!("ok   {n}: {}x{}, shown {}x{} in {} ms, info {} ms, {} stars, {} {}{}", s.full.0, s.full.1, s.pic.w, s.pic.h, t.elapsed().as_millis(), ti.as_millis(), i.rating, i.model, meta::date_text(i.taken), if s.developed { ", developed" } else { "" }); } Err(e) => { bad += 1; println!("FAIL {n}: {e}"); } }
        }
        println!("{ok} opened, {bad} not"); return Ok(());
    }
    if a.iter().any(|x| x == "--focus") { for f in &files { let t = std::time::Instant::now(); match focus::check(f) { Ok(r) => println!("{}: {:?} {:?} of {:?}; {:?} at {:?} blur {:?} best {:?} squares {} camera {:?} {} ms", f.display(), focus::verdict(r.on_subject), r.on_subject, r.subject, focus::verdict(r.at_spot), r.af.spots.first(), r.at_spot, r.best.map(|b| b.blur), r.cells.len(), r.af.camera, t.elapsed().as_millis()), Err(e) => println!("{}: {e}", f.display()) } } return Ok(()); }
    if a.iter().any(|x| x == "--get-animals") { fetch::now(&fetch::ANIMALS)?; println!("animal names ok: {}", know::have_animals()); return Ok(()); }
    if let Some(c) = opt("--birds") { let b = know::names().ok_or("bird-names.ppv is missing")?; for f in &files { let t = std::time::Instant::now(); let mo = (meta::date_parts(meta::read(f).taken)[1]) as usize; match b.look(f, 0) { Ok((s, _)) => { let l = b.rank(&s, &c, mo); println!("{}|{}|{}|{} ms", f.display(), if s.bird { "bird" } else if s.animal { "animal" } else { "-" }, l.iter().take(3).map(|x| { let n = b.name(x.0, &c); format!("{} / {} / {} {:.0}%", n.en, n.vi, n.sci, x.1 * 100.0) }).collect::<Vec<_>>().join("|"), t.elapsed().as_millis()) } Err(e) => println!("FAIL {}: {e}", f.display()) } } return Ok(()); }
    if a.iter().any(|x| x == "--faces") { let mut l = vec![]; for f in &files { let t = std::time::Instant::now(); let r = know::faces(f)?; println!("{}: {} faces, {} ms", f.display(), r.len(), t.elapsed().as_millis()); for (x, _) in r { l.push((know::wide(&x.v), f.clone())); } } let v: Vec<Vec<f32>> = l.iter().map(|x| x.0.clone()).collect(); for g in know::together(&v) { println!("GROUP {}", g.iter().map(|i| l[*i].1.file_name().unwrap_or_default().to_string_lossy()).collect::<Vec<_>>().join(" ")); } return Ok(()); }
    if let Some(o) = opt("--convert") {
        let j = batch::Job { folder: Some(o.into()), size: if opt("--size").is_some() { batch::Size::LongSide } else { batch::Size::Keep }, amount: opt("--size").and_then(|s| s.parse().ok()).unwrap_or(2048), develop: a.iter().any(|x| x == "--develop"), save: save::SaveOpt { format: opt("--format").unwrap_or("jpg".into()), ..Default::default() }, ..Default::default() };
        let p = batch::Progress::default(); let t = std::time::Instant::now(); let v = batch::convert(&files, &j, &p); println!("{} converted in {:.1} s", v.len(), t.elapsed().as_secs_f32());
        let e = p.errors.into_inner().unwrap(); for x in &e { println!("FAIL {x}"); } return if e.is_empty() { Ok(()) } else { Err(format!("{} files had a problem", e.len())) };
    }
    if let Some(n) = opt("--rate").and_then(|n| n.parse().ok()) { for f in &files { let i = meta::read(f); meta::write_rating(f, n, i.label, true)?; println!("{}: {}", Path::new(f).display(), meta::read(f).rating); } return Ok(()); }
    if a.iter().any(|x| x == "--register" || x == "--unregister") { return sys::associate(a.iter().any(|x| x == "--register")); }
    if a.iter().any(|x| x == "--version") { println!("Pure Photo Viewer {}", env!("CARGO_PKG_VERSION")); return Ok(()); }
    Err("Use: pure-photo-viewer [FILE or FOLDER] | --check FILES | --convert FOLDER [--size N] [--format jpg] [--develop] FILES | --rate STARS FILES".into())
}
fn main() {
    std::panic::set_hook(Box::new(|i| store::log(&format!("error: {i}"))));
    let _ = std::fs::create_dir_all(store::data_dir());
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.iter().any(|x| x.starts_with("--")) { if let Err(e) = cli(&a) { eprintln!("{e}"); std::process::exit(1); } return; }
    sys::taskbar_name();
    let r = std::panic::catch_unwind(|| ui::run(a.first().map(PathBuf::from))).unwrap_or_else(|_| Err("The window failed.".into()));
    if let Err(e) = r {
        store::log(&e);
        // some computers have no OpenGL (virtual machines, Windows on ARM): try again with Direct3D
        #[cfg(windows)] if std::env::var_os("PPV_D3D").is_none() { if let Ok(x) = std::env::current_exe() { if std::process::Command::new(x).args(&a).env("PPV_D3D", "1").spawn().is_ok() { return; } } }
        rfd::MessageDialog::new().set_title("Pure Photo Viewer").set_description(format!("The window could not open.\n{e}")).show(); std::process::exit(1);
    }
}
