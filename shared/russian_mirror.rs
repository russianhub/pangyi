//! Shared Russian mirror lookup and file format. Chinese data never enters the
//! mirror personal dictionary implicitly.
use std::{
    cmp::Reverse,
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub fn directory(root: &Path) -> PathBuf {
    root.join("russian-mirror")
}

pub fn key(text: &str) -> String {
    let mut result = String::new();
    let mut letters = text.chars().flat_map(char::to_lowercase).peekable();
    while let Some(c) = letters.next() {
        match (c, letters.peek()) {
            ('и', Some('\u{306}')) => {
                letters.next();
                result.push('й');
            }
            ('е', Some('\u{308}')) => {
                letters.next();
                result.push('е');
            }
            ('ё', _) => result.push('е'),
            ('\u{301}' | '\u{341}', _) => {}
            _ => result.push(c),
        }
    }
    result
}

pub fn is_letter(c: char) -> bool {
    matches!(c, 'А'..='Я' | 'а'..='я' | 'Ё' | 'ё')
}

pub fn validate_word(text: &str) -> Result<String, &'static str> {
    let normalized = key(text);
    if normalized.is_empty()
        || normalized.chars().count() > 80
        || !normalized.chars().all(is_letter)
    {
        return Err("俄语词头和输入前缀须为 1–80 个俄文字母");
    }
    Ok(normalized)
}

#[derive(Clone, Debug)]
pub struct Word {
    pub head: String,
    pub chinese: String,
    pub weight: i64,
    pub order: usize,
}

#[derive(Default)]
pub struct Index(BTreeMap<String, Vec<Word>>);

impl Index {
    pub fn from_tsv(text: &str, personal: bool) -> Self {
        let mut words = BTreeMap::<String, BTreeMap<String, Word>>::new();
        for (order, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            if line.trim_start().starts_with('#') {
                continue;
            }
            let parts: Vec<_> = line.split('\t').map(str::trim).collect();
            let [head, trigger, chinese, rest @ ..] = parts.as_slice() else {
                continue;
            };
            if rest.len() > 1
                || validate_word(head).is_err()
                || chinese.is_empty()
                || chinese.chars().any(char::is_control)
                || chinese.chars().count() > 400
            {
                continue;
            }
            let Ok(trigger) = validate_word(trigger) else {
                continue;
            };
            let weight = rest.first().and_then(|s| s.parse().ok()).unwrap_or(0);
            let weight = if personal {
                weight.clamp(-9999, 9999)
            } else {
                weight
            };
            words.entry(trigger).or_default().insert(
                head.to_lowercase(),
                Word {
                    head: (*head).into(),
                    chinese: (*chinese).into(),
                    weight,
                    order,
                },
            );
        }
        Self(
            words
                .into_iter()
                .map(|(key, group)| (key, group.into_values().collect()))
                .collect(),
        )
    }

    pub fn lookup(&self, personal: &Self, prefix: &str) -> Vec<(String, String)> {
        let Ok(prefix) = validate_word(prefix) else {
            return Vec::new();
        };
        let mut matches = BTreeMap::new();
        for (ours, index) in [(true, personal), (false, self)] {
            for (trigger, words) in index.0.range(prefix.clone()..) {
                if !trigger.starts_with(&prefix) {
                    break;
                }
                for word in words {
                    let display = word.head.replace(['\u{301}', '\u{341}'], "");
                    let rank = (
                        trigger != &prefix,
                        !ours,
                        Reverse(word.weight),
                        trigger.len() - prefix.len(),
                        word.order,
                    );
                    let entry = matches
                        .entry(display.to_lowercase())
                        .or_insert_with(|| (rank, display.clone(), word.chinese.clone()));
                    if rank < entry.0 {
                        *entry = (rank, display, word.chinese.clone());
                    }
                }
            }
        }
        let mut rows: Vec<_> = matches.into_values().collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        rows.into_iter()
            .take(256)
            .map(|(_, head, chinese)| (head, chinese))
            .collect()
    }
}

pub fn builtin() -> &'static Index {
    static INDEX: std::sync::OnceLock<Index> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        Index::from_tsv(include_str!("../dictionaries/russian-mirror-core.tsv"), false)
    })
}

#[allow(dead_code)] // called only by the input service
pub fn note_choice(dir: &Path, word: &str) -> std::io::Result<()> {
    use std::{fs, io::{self, Read, Write}};
    if validate_word(word).is_err() { return Ok(()); }
    fs::create_dir_all(dir)?;
    let guard = fs::OpenOptions::new().create(true).truncate(false).read(true).write(true)
        .open(dir.join("learned.lock"))?;
    if guard.try_lock().is_err() { return Ok(()); }
    let path = dir.join("learned.txt");
    let mut body = String::new();
    match fs::File::open(&path) {
        Ok(file) => { file.take(262145).read_to_string(&mut body)?; }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    if body.len() > 262144 { return Ok(()); }
    let mut words = BTreeMap::new();
    for line in body.lines() {
        let Some((head, count)) = line.split_once('\t') else { continue };
        if let Ok(count) = count.parse::<u32>() {
            if validate_word(head).is_ok() { words.insert(head.to_owned(), count); }
        }
    }
    if words.len() >= 5000 && !words.contains_key(word) { return Ok(()); }
    let count = words.entry(word.to_owned()).or_default();
    *count = count.saturating_add(1);
    let temp = dir.join("learned.pending");
    let result = (|| {
        let mut file = fs::File::create(&temp)?;
        for (head, count) in words { writeln!(file, "{head}\t{count}")?; }
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, &path)
    })();
    if result.is_err() { let _ = fs::remove_file(temp); }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_contains_exactly_the_200_original_mirror_words() {
        let expected: Vec<_> = include_str!("../dictionaries/russian-mirror-core.tsv")
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| {
                let mut fields = line.split('\t');
                let word = fields.next().unwrap();
                let trigger = fields.next().unwrap();
                let gloss = fields.next().unwrap();
                (key(trigger), word, gloss)
            })
            .collect();
        let actual: std::collections::BTreeSet<_> = builtin().0.iter()
            .flat_map(|(trigger, words)| words.iter()
                .map(move |word| (trigger.clone(), word.head.as_str(), word.chinese.as_str())))
            .collect();
        assert_eq!(expected.len(), 200);
        assert_eq!(actual.len(), 200);
        assert_eq!(actual, expected.into_iter().collect());
        for excluded in ["авиабилет", "альдегид", "галлий"] {
            assert!(builtin().lookup(&Index::default(), excluded).is_empty());
        }
    }

    #[test]
    fn folds_only_matching_spelling() {
        assert_eq!(
            key("Ёж Е\u{308}ЛКА И\u{306} и при\u{301}"),
            "еж елка й и при"
        );
    }
    #[test]
    fn exact_first_and_personal_order_with_original_spelling() {
        let base = Index::from_tsv(
            "привет\tпривет\t你好\t10\nприезд\tприезд\t到达\t8\nёлка\tёлка\t云杉\t5",
            false,
        );
        let user = Index::from_tsv(
            "\u{feff}привет\tпри\t问候\t2\r\nприезд\tпри\t抵达\t9\r\n",
            true,
        );
        assert_eq!(
            base.lookup(&user, "ПРИ"),
            [
                ("приезд".into(), "抵达".into()),
                ("привет".into(), "问候".into())
            ]
        );
        assert_eq!(base.lookup(&user, "ел")[0].0, "ёлка");
        assert!(base.lookup(&user, "приветами").is_empty());
    }
}
