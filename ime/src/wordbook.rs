//! 本机已下载并启用的词书。
//!
//! 设置程序下载后写到 `%LOCALAPPDATA%\Pangyi\wordbooks\<id>.tsv`，
//! id 列表写在同目录的 `wordbooks-enabled.txt`。这里只读这两个地方。
//! 下载在设置程序里完成。这个模块不联网，也不写文件。
//!
//! 候选上的俄语：手写覆盖之后、用户自己的俄语之前，用已启用词书的释义整条换掉。
//! 后启用的书优先。用户词库仍然盖过词书。
//! 词书里有、内置词典里没有的词，按完整拼音插到第一条精确候选后面，不改已有词的顺序。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

use crate::dict::Hit;

#[path = "../../shared/wordbook_format.rs"]
mod format;
use format::{parse_book, parse_enabled, BookRow, MAX_BOOK_BYTES};

const ENABLED_FILE: &str = "wordbooks-enabled.txt";
const BOOKS_DIR: &str = "wordbooks";
const CHECK_INTERVAL_MS: u64 = 1_000;

#[derive(Clone, Debug)]
struct Entry {
    word: String,
    ascii: String,
    display: String,
    ru: String,
}

#[derive(Clone, Debug, Default)]
struct Snapshot {
    /// (词头, 无调拼音) → 俄语。后一本书覆盖前一本。
    gloss: HashMap<(String, String), String>,
    by_key: HashMap<String, Vec<Entry>>,
    /// 这个词在已启用词书里只有一种俄语时，整句翻译没有读音也能用。
    lone: HashMap<String, String>,
}

struct LoadState {
    snap: std::sync::Arc<Snapshot>,
    sig: Vec<FileSig>,
    last_check_ms: u64,
    loaded: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileSig {
    name: String,
    mtime: Option<SystemTime>,
    len: u64,
}

impl LoadState {
    fn empty() -> Self {
        Self {
            snap: std::sync::Arc::new(Snapshot::default()),
            sig: Vec::new(),
            last_check_ms: 0,
            loaded: false,
        }
    }
}

static STORE: OnceLock<Mutex<LoadState>> = OnceLock::new();

fn store() -> &'static Mutex<LoadState> {
    STORE.get_or_init(|| Mutex::new(LoadState::empty()))
}

thread_local! {
    static ACTIVE: std::cell::RefCell<Option<std::sync::Arc<Snapshot>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    static TEST_SNAP: std::cell::RefCell<Option<std::sync::Arc<Snapshot>>> =
        const { std::cell::RefCell::new(None) };
}

pub(crate) struct SnapGuard;

impl Drop for SnapGuard {
    fn drop(&mut self) {
        ACTIVE.with(|c| *c.borrow_mut() = None);
    }
}

pub(crate) fn activate_snap() -> SnapGuard {
    let snap = current_snap();
    ACTIVE.with(|c| *c.borrow_mut() = Some(snap));
    SnapGuard
}

fn current_snap() -> std::sync::Arc<Snapshot> {
    #[cfg(test)]
    if let Some(snap) = TEST_SNAP.with(|cell| cell.borrow().clone()) {
        return snap;
    }
    if let Some(snap) = ACTIVE.with(|cell| cell.borrow().clone()) {
        return snap;
    }
    ensure_loaded();
    store()
        .lock()
        .unwrap_or_else(|err| err.into_inner())
        .snap
        .clone()
}

fn active_snap() -> std::sync::Arc<Snapshot> {
    if let Some(snap) = ACTIVE.with(|cell| cell.borrow().clone()) {
        return snap;
    }
    current_snap()
}

fn user_dir() -> PathBuf {
    match std::env::var_os("LOCALAPPDATA") {
        Some(base) if !base.is_empty() => PathBuf::from(base).join("Pangyi"),
        _ => PathBuf::from("Pangyi"),
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn ensure_loaded() {
    let dir = user_dir();
    let mut state = store().lock().unwrap_or_else(|err| err.into_inner());
    let now = now_ms();
    if state.loaded && now.saturating_sub(state.last_check_ms) < CHECK_INTERVAL_MS {
        return;
    }
    state.last_check_ms = now;
    let sig = signature(&dir);
    if state.loaded && sig == state.sig {
        return;
    }
    state.snap = std::sync::Arc::new(snapshot_from_dir(&dir));
    state.sig = sig;
    state.loaded = true;
}

fn signature(dir: &Path) -> Vec<FileSig> {
    let enabled = dir.join(ENABLED_FILE);
    let mut sig = vec![file_sig(&enabled)];
    let text = std::fs::read_to_string(&enabled).unwrap_or_default();
    for id in parse_enabled(&text) {
        sig.push(file_sig(&dir.join(BOOKS_DIR).join(format!("{id}.tsv"))));
    }
    sig
}

fn file_sig(path: &Path) -> FileSig {
    let meta = std::fs::metadata(path).ok();
    FileSig {
        name: path.to_string_lossy().into_owned(),
        mtime: meta.as_ref().and_then(|m| m.modified().ok()),
        len: meta.map(|m| m.len()).unwrap_or(0),
    }
}

pub(crate) fn snapshot_from_dir(dir: &Path) -> Snapshot {
    let enabled = std::fs::read_to_string(dir.join(ENABLED_FILE)).unwrap_or_default();
    let mut books = Vec::new();
    for id in parse_enabled(&enabled) {
        let path = dir.join(BOOKS_DIR).join(format!("{id}.tsv"));
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let bytes = if bytes.len() > MAX_BOOK_BYTES {
            &bytes[..MAX_BOOK_BYTES]
        } else {
            &bytes
        };
        let Ok(text) = std::str::from_utf8(bytes) else {
            continue;
        };
        books.push(text.to_string());
    }
    snapshot_from_texts(&books)
}

fn snapshot_from_texts(books: &[String]) -> Snapshot {
    let mut snap = Snapshot::default();
    let mut lone_state: HashMap<String, Option<String>> = HashMap::new();
    for text in books {
        let (rows, _) = parse_book(text);
        for row in rows {
            let Some(entry) = entry_of(row) else {
                continue;
            };
            match lone_state.get(&entry.word) {
                None => {
                    lone_state.insert(entry.word.clone(), Some(entry.ru.clone()));
                }
                Some(Some(prev)) if prev == &entry.ru => {}
                Some(_) => {
                    lone_state.insert(entry.word.clone(), None);
                }
            }
            snap.gloss
                .insert((entry.word.clone(), entry.ascii.clone()), entry.ru.clone());
            let list = snap.by_key.entry(entry.ascii.clone()).or_default();
            if let Some(existing) = list.iter_mut().find(|item| item.word == entry.word) {
                *existing = entry;
            } else {
                list.push(entry);
            }
        }
    }
    snap.lone = lone_state
        .into_iter()
        .filter_map(|(word, ru)| ru.map(|ru| (word, ru)))
        .collect();
    snap
}

fn entry_of(row: BookRow) -> Option<Entry> {
    let reading = crate::user_dict::analyze_reading(&row.pinyin).ok()?;
    if reading.ascii != row.pinyin {
        return None;
    }
    Some(Entry {
        word: row.word,
        ascii: reading.ascii,
        display: reading.raw,
        ru: row.ru,
    })
}

/// 词书释义盖住 `base`。没有就原样返回。调用方应先套用手写覆盖，再套用户词库。
pub(crate) fn overlay_ru<'a>(
    word: &str,
    py_ascii: &str,
    py_display: &str,
    base: &'a str,
) -> std::borrow::Cow<'a, str> {
    let snap = active_snap();
    if snap.gloss.is_empty() {
        return std::borrow::Cow::Borrowed(base);
    }
    let key = ascii_of(py_ascii).or_else(|| ascii_of(py_display));
    if let Some(key) = key {
        if let Some(ru) = snap.gloss.get(&(word.to_string(), key)) {
            return std::borrow::Cow::Owned(ru.clone());
        }
    }
    std::borrow::Cow::Borrowed(base)
}

pub(crate) fn lone_gloss(word: &str) -> Option<String> {
    active_snap().lone.get(word).cloned()
}

fn ascii_of(py: &str) -> Option<String> {
    if py.is_empty() {
        return None;
    }
    if py.bytes().all(|b| b.is_ascii_lowercase()) {
        return Some(py.to_string());
    }
    crate::user_dict::analyze_reading(py)
        .ok()
        .map(|reading| reading.ascii)
}

/// 把词书里有、候选里还没有的词插到第一条精确候选后面。
pub(crate) fn merge_hits(hits: &mut Vec<Hit>, head: usize, ascii: &str) {
    let snap = active_snap();
    let Some(entries) = snap.by_key.get(ascii) else {
        return;
    };
    let head = head.min(hits.len());
    let mut insert_at = hits
        .iter()
        .enumerate()
        .skip(head)
        .find(|(_, hit)| hit.exact)
        .map(|(index, _)| index + 1)
        .unwrap_or(head);
    for entry in entries {
        if hits.iter().any(|hit| hit.word == entry.word) {
            continue;
        }
        hits.insert(
            insert_at,
            Hit {
                word: entry.word.clone(),
                pinyin: entry.display.clone(),
                ru: entry.ru.clone(),
                freq: 0,
                tier: 0,
                exact: true,
                rank_band: 2,
            },
        );
        insert_at += 1;
    }
}

#[cfg(test)]
pub(crate) struct TestInstall;

#[cfg(test)]
impl Drop for TestInstall {
    fn drop(&mut self) {
        TEST_SNAP.with(|cell| *cell.borrow_mut() = None);
    }
}

#[cfg(test)]
pub(crate) fn testing_install(books: &[&str]) -> TestInstall {
    let owned: Vec<String> = books.iter().map(|text| (*text).to_string()).collect();
    let snap = snapshot_from_texts(&owned);
    TEST_SNAP.with(|cell| *cell.borrow_mut() = Some(std::sync::Arc::new(snap)));
    TestInstall
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(word: &str, exact: bool) -> Hit {
        Hit {
            word: word.to_string(),
            pinyin: String::new(),
            ru: "词典".into(),
            freq: 1,
            tier: 0,
            exact,
            rank_band: 0,
        }
    }

    #[test]
    fn later_book_replaces_gloss_and_unknown_words_stay() {
        let _guard = testing_install(&[
            "朋友\tpengyou\tдруг\n登机口\tdengjikou\tвыход\n",
            "朋友\tpengyou\tтова́рищ\n",
        ]);
        assert_eq!(
            overlay_ru("朋友", "pengyou", "péngyou", "старое").as_ref(),
            "това́рищ"
        );
        assert_eq!(overlay_ru("水", "shui", "shuǐ", "вода́").as_ref(), "вода́");
        assert_eq!(lone_gloss("登机口").as_deref(), Some("выход"));
    }

    #[test]
    fn user_gloss_still_wins_over_the_wordbook() {
        let _books = testing_install(&["朋友\tpengyou\tКНИГА\n"]);
        let _user = crate::user_dict::testing_install("", "朋友\tpengyou\tСВОЁ\n");
        let ru = overlay_ru("朋友", "pengyou", "pengyou", "словарь");
        let ru = crate::user_dict::overlay_ru("朋友", "pengyou", "pengyou", ru.as_ref());
        assert_eq!(ru.as_ref(), "СВОЁ");
    }

    #[test]
    fn merge_inserts_only_missing_words_after_the_first_exact() {
        let _guard =
            testing_install(&["登机口\tdengjikou\tвыход на посадку\n丙\tdengjikou\tтре́тий\n"]);
        let mut hits = vec![hit("甲", true), hit("登机口", true), hit("乙", true)];
        hits[1].ru = "旧".into();
        merge_hits(&mut hits, 0, "dengjikou");
        let words: Vec<&str> = hits.iter().map(|hit| hit.word.as_str()).collect();
        // 丙是词书里多出来的词，紧跟第一条精确候选。登机口本来就在候选里，位置和释义不动。
        assert_eq!(words, vec!["甲", "丙", "登机口", "乙"]);
        assert_eq!(hits[1].ru, "тре́тий");
        assert!(hits[1].exact);
        assert_eq!(hits[2].ru, "旧");
    }

    #[test]
    fn directory_roundtrip_uses_only_the_enabled_file() {
        let dir = std::env::temp_dir().join(format!(
            "pangyi-wordbook-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(BOOKS_DIR)).unwrap();
        std::fs::write(dir.join(ENABLED_FILE), "a1\n").unwrap();
        std::fs::write(
            dir.join(BOOKS_DIR).join("a1.tsv"),
            "朋友\tpengyou\tдруг\n坏\t\n",
        )
        .unwrap();
        std::fs::write(dir.join(BOOKS_DIR).join("hidden.tsv"), "水\tshui\tвода́\n").unwrap();
        let snap = snapshot_from_dir(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            snap.gloss
                .get(&("朋友".into(), "pengyou".into()))
                .map(String::as_str),
            Some("друг")
        );
        assert!(snap.gloss.get(&("水".into(), "shui".into())).is_none());
    }

    #[test]
    fn lookup_prefers_the_book_gloss_and_keeps_order() {
        let plain: Vec<String> = crate::dict::lookup("pengyou")
            .into_iter()
            .map(|hit| hit.word)
            .collect();
        let friend_before = crate::dict::lookup("pengyou")
            .into_iter()
            .find(|hit| hit.word == "朋友")
            .map(|hit| hit.ru);
        let _guard =
            testing_install(&["朋友\tpengyou\tКНИГА-ДРУГ\n登机口\tdengjikou\tвыход на посадку\n"]);
        let hits = crate::dict::lookup("pengyou");
        let words: Vec<String> = hits.iter().map(|hit| hit.word.clone()).collect();
        assert_eq!(words, plain);
        let friend = hits.iter().find(|hit| hit.word == "朋友").expect("朋友");
        assert_eq!(friend.ru, "КНИГА-ДРУГ");
        assert_ne!(friend_before.as_deref(), Some("КНИГА-ДРУГ"));
        let gate = crate::dict::lookup("dengjikou");
        assert!(
            gate.iter()
                .any(|hit| hit.word == "登机口" && hit.ru == "выход на посадку"),
            "{:?}",
            gate.iter()
                .map(|hit| (&hit.word, &hit.ru))
                .collect::<Vec<_>>()
        );
    }
}
