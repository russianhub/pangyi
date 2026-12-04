//! Compile a Windows resource with the repository's Windows toolchain.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// 目标三元组 → windres 可执行文件名
fn windres_name(target: &str) -> &'static str {
    if target.starts_with("i686") || target.starts_with("i586") {
        "i686-w64-mingw32-windres.exe"
    } else if target.starts_with("aarch64") {
        "aarch64-w64-mingw32-windres.exe"
    } else {
        "x86_64-w64-mingw32-windres.exe"
    }
}

fn find_windres(root: &Path, target: &str) -> PathBuf {
    let mut cands: Vec<PathBuf> = Vec::new();
    let bin = root.join("tools").join("llvm-mingw").join("bin");
    cands.push(bin.join(windres_name(target)));
    cands.push(bin.join("llvm-windres.exe"));
    cands.push(bin.join("windres.exe"));
    for c in &cands {
        if c.is_file() {
            return c.clone();
        }
    }
    PathBuf::from("windres")
}

pub fn compile(root: &Path, target: &str, out: &Path, rc: &str) -> io::Result<PathBuf> {
    let source = out.join("pangyi.rc");
    let object = out.join("pangyi_res.o");
    std::fs::write(&source, rc)?;
    let status = Command::new(find_windres(root, target))
        .arg("--codepage=65001")
        .args(["-O", "coff", "-i"])
        .arg(&source)
        .arg("-o")
        .arg(&object)
        .status()?;
    if status.success() && object.is_file() {
        Ok(object)
    } else {
        Err(io::Error::other(format!("windres failed: {status}")))
    }
}

#[allow(dead_code)] // The IME also compiles a resource containing VERSIONINFO.
pub fn link_bin(root: &Path, bin: &str) {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let ico = root.join("assets/brand/pangyi.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    let target = std::env::var("TARGET").unwrap();
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let rc = format!("1 ICON \"{}\"\n", path_for_resource(&ico));
    match compile(root, &target, &out, &rc) {
        Ok(object) => println!(
            "cargo:rustc-link-arg-bin={bin}={}",
            path_for_resource(&object)
        ),
        Err(error) => println!("cargo:warning=未能编译 {bin} 的图标资源：{error}"),
    }
}

pub fn path_for_resource(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}
