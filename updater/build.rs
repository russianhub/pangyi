#[path = "../shared/windows_icon.rs"]
mod windows_icon;

fn main() {
    let dir = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    windows_icon::link_bin(dir.parent().unwrap(), "pangyi-updater");
}
