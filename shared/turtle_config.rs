// Shared by the settings application and the Windows text service.
pub const ENABLE_FILE: &str = "desktop-turtle.txt";

pub fn enabled(value: &str) -> bool {
    value.trim() == "1"
}
