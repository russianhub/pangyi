use std::{io, path::Path};

#[path = "../../shared/turtle_config.rs"]
mod config;

use crate::{read_text_file, write_atomic, TextFile};

pub fn desktop_turtle_enabled(dir: &Path) -> bool {
    matches!(read_text_file(&dir.join(config::ENABLE_FILE)), Ok(TextFile::Text(value)) if config::enabled(&value))
}

pub fn save_desktop_turtle(dir: &Path, enabled: bool) -> io::Result<()> {
    write_atomic(
        &dir.join(config::ENABLE_FILE),
        if enabled { "1\n" } else { "0\n" },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turtle_switch_round_trips_and_tolerates_a_damaged_file() {
        let dir = crate::settings_file::test_dir("desktop-turtle");
        assert!(!desktop_turtle_enabled(&dir));
        save_desktop_turtle(&dir, true).unwrap();
        assert!(desktop_turtle_enabled(&dir));
        save_desktop_turtle(&dir, false).unwrap();
        assert!(!desktop_turtle_enabled(&dir));
        std::fs::write(dir.join(config::ENABLE_FILE), [0xff]).unwrap();
        assert!(!desktop_turtle_enabled(&dir));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
