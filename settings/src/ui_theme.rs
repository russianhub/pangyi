//! Settings-window color preference. It is separate from the IME settings file,
//! which older installed binaries can rewrite.

use std::io;
use std::path::Path;

use crate::{read_text_file, write_atomic, TextFile};

const FILE: &str = "settings-theme.txt";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UiTheme {
    #[default]
    Orange,
    ClassicPurple,
}

pub fn load_ui_theme(dir: &Path) -> UiTheme {
    match read_text_file(&dir.join(FILE)) {
        Ok(TextFile::Text(value)) if value.trim() == "classic-purple" => UiTheme::ClassicPurple,
        _ => UiTheme::Orange,
    }
}

pub fn save_ui_theme(dir: &Path, theme: UiTheme) -> io::Result<()> {
    let value = match theme {
        UiTheme::Orange => "orange\n",
        UiTheme::ClassicPurple => "classic-purple\n",
    };
    write_atomic(&dir.join(FILE), value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_file::test_dir;

    fn token(role: &str, dark: bool) -> slint::Color {
        let source = include_str!("../ui/pangyi-theme.slint");
        let prefix = format!("out property <color> {role}:");
        let line = source
            .lines()
            .find(|line| line.trim_start().starts_with(&prefix))
            .unwrap();
        let values: Vec<_> = line
            .split('#')
            .skip(1)
            .map(|part| hex(&part[..6]))
            .collect();
        values[if dark || values.len() == 1 { 0 } else { 1 }]
    }

    fn hex(value: &str) -> slint::Color {
        slint::Color::from_argb_encoded(0xff000000 | u32::from_str_radix(value, 16).unwrap())
    }

    fn luminance(color: slint::Color) -> f64 {
        let linear = |value| {
            let srgb = f64::from(value) / 255.0;
            if srgb <= 0.04045 {
                srgb / 12.92
            } else {
                ((srgb + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(color.red())
            + 0.7152 * linear(color.green())
            + 0.0722 * linear(color.blue())
    }

    fn check(fg: slint::Color, bg: slint::Color, minimum: f64, name: &str) {
        let (a, b) = (luminance(fg), luminance(bg));
        let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
        assert!(ratio >= minimum, "{name}: {ratio:.2} < {minimum}");
    }

    #[test]
    fn orange_text_button_border_and_focus_tokens_meet_wcag() {
        for dark in [false, true] {
            for bg in ["bg", "surface", "selected"] {
                for fg in ["text", "secondary", "accent-text", "danger"] {
                    check(
                        token(fg, dark),
                        token(bg, dark),
                        4.5,
                        &format!("{fg}/{bg}, dark={dark}"),
                    );
                }
                for fg in ["focus", "orange-control-border"] {
                    check(
                        token(fg, dark),
                        token(bg, dark),
                        3.0,
                        &format!("{fg}/{bg}, dark={dark}"),
                    );
                }
            }
            for state in ["accent-fill", "accent-hover", "accent-pressed"] {
                check(token("on-accent", dark), token(state, dark), 4.5, state);
            }
        }
    }

    #[test]
    fn classic_purple_and_control_outlines_meet_wcag() {
        let purple = token("legacy-purple", false).darker(0.22);
        check(hex("FFFFFF"), purple, 4.5, "classic light purple control");
        check(
            hex("1A102E"),
            hex("A882E4"),
            4.5,
            "classic dark purple control",
        );
        let blend = |front: slint::Color, back: slint::Color, amount: f32| {
            let channel =
                |a, b| (f32::from(a) * amount + f32::from(b) * (1.0 - amount)).round() as u8;
            slint::Color::from_rgb_u8(
                channel(front.red(), back.red()),
                channel(front.green(), back.green()),
                channel(front.blue(), back.blue()),
            )
        };
        let source = include_str!("../ui/pangyi-theme.slint");
        let pressed: f32 = source
            .lines()
            .find_map(|line| {
                line.trim()
                    .strip_prefix("out property <float> legacy-pressed-opacity: ")
            })
            .unwrap()
            .trim_end_matches(';')
            .parse()
            .unwrap();
        for (background, accent, foreground) in [
            ("FFFFFF", "005FB8", "FFFFFF"),
            ("2C2C2C", "60CDFF", "000000"),
        ] {
            for amount in [1.0, 0.9, pressed] {
                check(
                    hex(foreground),
                    blend(hex(accent), hex(background), amount),
                    4.5,
                    "classic Fluent button",
                );
            }
            check(
                hex(foreground),
                hex("0078D4"),
                4.5,
                "classic Fluent text selection",
            );
        }
        for (dark, surface) in [(false, "FAFAFA"), (true, "2C2C2C")] {
            for (fg, min) in [("legacy-control-border", 3.0), ("danger", 4.5)] {
                check(token(fg, dark), hex(surface), min, fg);
            }
        }
    }

    #[test]
    fn theme_survives_reopening_and_keeps_old_settings_bytes() {
        let dir = test_dir("theme-roundtrip");
        let existing = b"theme=2\r\naccent=3\r\nunknown=keep\r\n";
        let path = crate::settings_path(&dir);
        std::fs::write(&path, existing).unwrap();
        assert_eq!(load_ui_theme(&dir), UiTheme::Orange);
        save_ui_theme(&dir, UiTheme::ClassicPurple).unwrap();
        assert_eq!(load_ui_theme(&dir), UiTheme::ClassicPurple);
        save_ui_theme(&dir, UiTheme::Orange).unwrap();
        assert_eq!(load_ui_theme(&dir), UiTheme::Orange);
        assert_eq!(std::fs::read(path).unwrap(), existing);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_malformed_or_unreadable_preferences_default_to_orange() {
        let dir = test_dir("theme-default");
        let path = dir.join(FILE);
        assert_eq!(load_ui_theme(&dir), UiTheme::Orange);
        for value in [&b"unknown\r\n"[..], b"", b"\xff\xfe"] {
            std::fs::write(&path, value).unwrap();
            assert_eq!(load_ui_theme(&dir), UiTheme::Orange);
            assert_eq!(std::fs::read(&path).unwrap(), value);
        }
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert_eq!(load_ui_theme(&dir), UiTheme::Orange);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
