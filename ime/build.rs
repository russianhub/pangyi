//! 构建脚本：把 pangyi.ico 与版本信息编成 Windows 资源，链接进 setup（=桌面上的「旁译.exe」）。
//!
//! - 资源里 ID 为 1 的图标会成为 exe 在资源管理器/任务栏/Alt+Tab 里显示的图标。
//! - VERSIONINFO 让「属性 → 详细信息」显示中文名与版本号。
//! - windres 来自 tools/llvm-mingw/bin（x86_64 / i686 各一个），没找到就退回 PATH 上的 windres。

use std::path::PathBuf;
use windows_icon::path_for_resource;

#[path = "../shared/windows_icon.rs"]
mod windows_icon;

/// "4.0.1" → (4, 0, 1)
fn parse_ver(v: &str) -> (u64, u64, u64) {
    let mut it = v
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u64>().unwrap_or(0));
    (
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
    )
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest.parent().unwrap();
    let brand = root.join("assets/brand");
    let ico = brand.join("pangyi.ico");
    for name in ["pangyi.ico", "tray-dark.ico", "tray-light.ico"] {
        println!("cargo:rerun-if-changed={}", brand.join(name).display());
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=payload/pangyi_ime.dll");
    println!("cargo:rerun-if-changed=payload/pangyi_ime-x86.dll");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let target = std::env::var("TARGET").unwrap_or_default();
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let ver = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let (v0, v1, v2) = parse_ver(&ver);

    // 资源脚本：1=图标（Windows 取编号最小的图标做 exe 图标），外加中英双语版本信息
    let rc_src = format!(
        "#pragma code_page(65001)\n\
         1 ICON \"{ico}\"\n\
         \n\
         VS_VERSION_INFO VERSIONINFO\n\
         \x20FILEVERSION {v0},{v1},{v2},0\n\
         \x20PRODUCTVERSION {v0},{v1},{v2},0\n\
         \x20FILEFLAGSMASK 0x3fL\n\
         \x20FILEFLAGS 0x0L\n\
         \x20FILEOS 0x40004L\n\
         \x20FILETYPE 0x1L\n\
         \x20FILESUBTYPE 0x0L\n\
         BEGIN\n\
         \x20   BLOCK \"StringFileInfo\"\n\
         \x20   BEGIN\n\
         \x20       BLOCK \"080404b0\"\n\
         \x20       BEGIN\n\
         \x20           VALUE \"CompanyName\", \"Pangyi\"\n\
         \x20           VALUE \"FileDescription\", \"\u{65c1}\u{8bd1} \u{2014} \u{4e2d}\u{6587}\u{2192}\u{4fc4}\u{8bed}\u{8f93}\u{5165}\u{6cd5}\"\n\
         \x20           VALUE \"FileVersion\", \"{ver}\"\n\
         \x20           VALUE \"InternalName\", \"pangyi\"\n\
         \x20           VALUE \"LegalCopyright\", \"Pangyi\"\n\
         \x20           VALUE \"OriginalFilename\", \"pangyi.exe\"\n\
         \x20           VALUE \"ProductName\", \"\u{65c1}\u{8bd1}\"\n\
         \x20           VALUE \"ProductVersion\", \"{ver}\"\n\
         \x20       END\n\
         \x20   END\n\
         \x20   BLOCK \"VarFileInfo\"\n\
         \x20   BEGIN\n\
         \x20       VALUE \"Translation\", 0x804, 1200\n\
         \x20   END\n\
         END\n",
        ico = path_for_resource(&ico)
    );

    match windows_icon::compile(manifest.parent().unwrap(), &target, &out_dir, &rc_src) {
        Ok(object) => {
            let resource = path_for_resource(&object);
            println!("cargo:rustc-link-arg-bin=setup={resource}");
            println!("cargo:rustc-link-arg-cdylib={resource}");
        }
        Err(error) => println!("cargo:warning=未能编译 Windows 图标资源：{error}"),
    }
    let companion = out_dir.join("companion");
    let tray_rc = format!(
        "1 ICON \"{}\"\n2 ICON \"{}\"\n3 ICON \"{}\"\n",
        path_for_resource(&ico),
        path_for_resource(&brand.join("tray-dark.ico")),
        path_for_resource(&brand.join("tray-light.ico")),
    );
    match std::fs::create_dir_all(&companion)
        .and_then(|_| windows_icon::compile(root, &target, &companion, &tray_rc))
    {
        Ok(object) => println!(
            "cargo:rustc-link-arg-bin=app={}",
            path_for_resource(&object)
        ),
        Err(error) => println!("cargo:warning=未能编译伴随程序的图标资源：{error}"),
    }
}
