//! 词书文件格式。设置程序和输入法各抄一份，避免设置程序链进输入法。
//!
//! `wordbooks-enabled.txt`：一行一个 id，`#` 开头是注释。越靠后越优先。
//! 词书 tsv：`简体<TAB>拼音<TAB>俄语`。`#` 开头和空行跳过。拼音是无声调小写，ü 写 v。

use std::collections::HashSet;

pub const MAX_ENABLED: usize = 32;
pub const MAX_BOOK_BYTES: usize = 256 * 1024;
pub const MAX_ROWS: usize = 2_000;

pub struct BookRow {
    pub word: String,
    pub pinyin: String,
    pub ru: String,
}

pub fn is_book_id(id: &str) -> bool {
    let mut chars = id.chars();
    match chars.next() {
        Some(ch) if ch.is_ascii_lowercase() => {}
        _ => return false,
    }
    let mut n = 1usize;
    for ch in chars {
        if !(ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-') {
            return false;
        }
        n += 1;
        if n > 32 {
            return false;
        }
    }
    true
}

/// 启用列表。重复的 id 留在最后一次出现的位置。非法行跳过。
pub fn parse_enabled(text: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let id = line.split_whitespace().next().unwrap_or("");
        if !is_book_id(id) {
            continue;
        }
        ids.retain(|existing| existing != id);
        ids.push(id.to_string());
        if ids.len() == MAX_ENABLED {
            break;
        }
    }
    ids
}

pub fn format_enabled(ids: &[String]) -> String {
    let mut out = String::from(
        "# 旁译已启用词书\n\
         # 一行一个 id。越靠后，这本书的俄语释义越优先。\n\
         # 输入法只读这个文件和 wordbooks 目录里的 tsv，不会联网。\n",
    );
    for id in ids.iter().take(MAX_ENABLED) {
        if is_book_id(id) {
            out.push_str(id);
            out.push('\n');
        }
    }
    out
}

pub fn parse_book(text: &str) -> (Vec<BookRow>, Vec<String>) {
    let mut rows: Vec<BookRow> = Vec::new();
    let mut warnings = Vec::new();
    let mut seen = HashSet::new();
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.trim_end_matches('\r').trim_start_matches('\u{feff}');
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if rows.len() >= MAX_ROWS {
            warnings.push(format!("第{line_no}行: 超过 {MAX_ROWS} 行，后面的不再收"));
            break;
        }
        let mut fields = line.split('\t');
        let word = fields.next().unwrap_or("").trim();
        let pinyin = fields.next().unwrap_or("").trim();
        let ru = fields.next().unwrap_or("").trim();
        if word.is_empty() || pinyin.is_empty() || ru.is_empty() || fields.next().is_some() {
            warnings.push(format!("第{line_no}行: 应为 3 列"));
            continue;
        }
        if word.chars().count() > 32 || !word.chars().any(is_han) {
            warnings.push(format!("第{line_no}行: 词头不合法"));
            continue;
        }
        if !pinyin.bytes().all(|b| b.is_ascii_lowercase()) || pinyin.len() > 48 {
            warnings.push(format!("第{line_no}行: 拼音应为无声调小写"));
            continue;
        }
        if ru.chars().count() > 400 || !ru.chars().any(is_cyrillic) {
            warnings.push(format!("第{line_no}行: 俄语不合法"));
            continue;
        }
        if !seen.insert(word.to_string()) {
            if let Some(row) = rows.iter_mut().find(|row| row.word == word) {
                row.pinyin = pinyin.to_string();
                row.ru = ru.to_string();
            }
            continue;
        }
        rows.push(BookRow {
            word: word.to_string(),
            pinyin: pinyin.to_string(),
            ru: ru.to_string(),
        });
    }
    (rows, warnings)
}

fn is_han(ch: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&ch)
}

fn is_cyrillic(ch: char) -> bool {
    ('\u{0400}'..='\u{04FF}').contains(&ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabled_list_keeps_the_later_copy_and_skips_noise() {
        let ids = parse_enabled("# 注释\n\na1\n不是id\ntraffic\na1\n");
        assert_eq!(ids, vec!["traffic".to_string(), "a1".to_string()]);
        let again = parse_enabled(&format_enabled(&ids));
        assert_eq!(again, ids);
    }

    #[test]
    fn book_parser_skips_bad_rows_and_keeps_neighbors() {
        let text = "\
# name: 测试
你好\tnihao\tприве́т
坏行\n\
只有两列\tnihao\n\
读\tdu\tчита́ть\t多余\n\
朋友\tpengyou\tдруг
";
        let (rows, warnings) = parse_book(text);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].word, "你好");
        assert_eq!(rows[1].ru, "друг");
        assert_eq!(warnings.len(), 3, "{warnings:?}");
    }
}
