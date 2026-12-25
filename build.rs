//! Compiles LibRaw (vendor/LibRaw) with a small C interface, and adds the icon on Windows.
use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut v: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    v.sort();
    for p in v {
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|e| e == "cpp") && !p.file_stem().unwrap().to_string_lossy().ends_with("_ph") {
            out.push(p);
        }
    }
}

fn main() {
    let mut files = vec![PathBuf::from("csrc/raw.cpp")];
    sources(Path::new("vendor/LibRaw/src"), &mut files);
    let mut b = cc::Build::new();
    b.cpp(true).warnings(false).opt_level(3).include("vendor/LibRaw");
    b.define("NO_JASPER", None).define("NO_LCMS", None).define("LIBRAW_NODLL", None).define("NO_JPEG", None).define("USE_X3FTOOLS", None);
    b.flag_if_supported("-std=c++14").flag_if_supported("/EHsc").flag_if_supported("-w");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        b.define("WIN32", None).define("_USE_MATH_DEFINES", None);
        println!("cargo:rustc-link-lib=ws2_32");
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            // everything inside one program file, no extra DLL
            b.cpp_link_stdlib(None);
        }
    }
    b.files(files).compile("ppvraw");
    if std::env::var("TARGET").is_ok_and(|t| t.ends_with("windows-gnu")) {
        for d in ["libstdc++.a", "libgcc_eh.a"] {
            let o = std::process::Command::new("x86_64-w64-mingw32-g++").arg(format!("-print-file-name={d}")).output().expect("mingw");
            println!("cargo:rustc-link-search=native={}", Path::new(String::from_utf8_lossy(&o.stdout).trim()).parent().unwrap().display());
        }
        println!("cargo:rustc-link-lib=static=stdc++");
        println!("cargo:rustc-link-lib=static=gcc_eh");
        println!("cargo:rustc-link-lib=static=pthread");
    }
    println!("cargo:rerun-if-changed=csrc");
    println!("cargo:rerun-if-changed=vendor");
    println!("cargo:rerun-if-changed=assets");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set("ProductName", "Pure Photo Viewer").set("FileDescription", "Pure Photo Viewer");
        if Path::new("assets/icon.ico").exists() {
            r.set_icon("assets/icon.ico");
        }
        let _ = r.compile();
    }
}
