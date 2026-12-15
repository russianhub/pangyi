//! 词书书架。书名和简介随设置程序发布，词条正文由设置程序下载。
//!
//! 下载后写到 `wordbooks/<id>.tsv`，并把 id 加进 `wordbooks-enabled.txt` 的末尾。
//! 输入法只读这两个地方。下载实现在 `wordbook_fetch`，不进输入法。
//! 不改 settings.txt，避免旧的整文件保存把未知键丢掉。

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::Deserialize;

use crate::settings_file::write_atomic;

#[path = "../../shared/wordbook_format.rs"]
mod format;
use format::{format_enabled, parse_book, parse_enabled, MAX_BOOK_BYTES, MAX_ENABLED};

const MANIFEST: &str = include_str!("../../wordbooks/manifest.json");
const ENABLED_FILE: &str = "wordbooks-enabled.txt";
const BOOKS_DIR: &str = "wordbooks";

#[derive(Deserialize)]
struct Manifest {
    categories: Vec<String>,
    books: Vec<ManifestBook>,
}

#[derive(Clone, Deserialize)]
struct ManifestBook {
    id: String,
    title: String,
    category: String,
    description: String,
    cover_label: String,
    motif: i32,
    count: usize,
    /// 发布到下载地址上的文件名。书架展示不读这份正文。
    #[allow(dead_code)]
    file: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelfCard {
    pub id: String,
    pub title: String,
    pub category: String,
    pub blurb: String,
    pub words: String,
    pub added: bool,
    pub motif: i32,
    /// 同一组里的序号。首页把「俄语入门」放在横幅上，序号为 -1。
    pub slot: i32,
    pub cover_label: String,
    pub cover_top: (u8, u8, u8),
    pub cover_bottom: (u8, u8, u8),
    pub tag_bg: (u8, u8, u8),
    pub tag_fg: (u8, u8, u8),
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelfChange {
    pub added: bool,
    pub title: String,
    pub count: usize,
}

fn manifest() -> &'static Manifest {
    static M: OnceLock<Manifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(MANIFEST).expect("词书目录"))
}

pub fn categories() -> &'static [String] {
    &manifest().categories
}

pub fn added_label(count: usize) -> String {
    if count == 0 {
        "尚未下载".to_string()
    } else {
        format!("已下载 {count} 本")
    }
}

fn enabled_path(dir: &Path) -> PathBuf {
    dir.join(ENABLED_FILE)
}

fn books_dir(dir: &Path) -> PathBuf {
    dir.join(BOOKS_DIR)
}

fn read_enabled(dir: &Path) -> Vec<String> {
    fs::read_to_string(enabled_path(dir))
        .map(|text| parse_enabled(&text))
        .unwrap_or_default()
}

fn paint(id: &str, category: &str) -> ((u8, u8, u8), (u8, u8, u8), (u8, u8, u8), (u8, u8, u8)) {
    let cover = match id {
        "intro" => ((47, 102, 214), (24, 58, 140)),
        "talk" => ((14, 148, 136), (10, 92, 86)),
        "a1" => ((196, 64, 96), (132, 32, 64)),
        "a2" => ((176, 72, 156), (110, 36, 100)),
        "b1" => ((124, 92, 214), (61, 42, 120)),
        "advance" => ((140, 40, 64), (88, 22, 44)),
        "daily" => ((214, 112, 72), (150, 62, 36)),
        "culture" => ((176, 92, 64), (110, 48, 36)),
        "traffic" => ((48, 144, 176), (24, 88, 116)),
        "shopping" => ((226, 85, 122), (142, 35, 72)),
        "rent" => ((62, 155, 90), (30, 92, 52)),
        "study" => ((58, 124, 165), (26, 62, 88)),
        "exam" => ((200, 150, 62), (122, 84, 16)),
        "numbers" => ((76, 110, 245), (43, 58, 143)),
        _ => ((59, 111, 224), (30, 58, 138)),
    };
    let tag = match category {
        "基础等级" => ((231, 238, 255), (39, 71, 166)),
        "生活场景" => ((229, 246, 238), (29, 107, 69)),
        "留学办事" => ((230, 243, 250), (26, 82, 118)),
        "等级考试" => ((255, 244, 222), (138, 90, 16)),
        "数字时间" => ((238, 233, 255), (74, 46, 138)),
        "社会文化" => ((255, 236, 228), (140, 64, 40)),
        _ => ((238, 238, 242), (60, 60, 67)),
    };
    (cover.0, cover.1, tag.0, tag.1)
}

pub fn shelf_cards(dir: &Path, tab: i32, query: &str) -> Vec<ShelfCard> {
    let enabled: HashSet<String> = read_enabled(dir).into_iter().collect();
    let categories = categories();
    let tab_name = categories
        .get(tab.max(0) as usize)
        .map(String::as_str)
        .unwrap_or("全部");
    let query = query.trim().to_lowercase();
    let home = tab_name == "全部" && query.is_empty();
    let mut cards: Vec<ShelfCard> = manifest()
        .books
        .iter()
        .filter(|book| tab_name == "全部" || book.category == tab_name)
        .filter(|book| query.is_empty() || haystack(book).contains(&query))
        .map(|book| {
            let (top, bottom, tag_bg, tag_fg) = paint(&book.id, &book.category);
            let count = book.count;
            ShelfCard {
                id: book.id.clone(),
                title: book.title.clone(),
                category: book.category.clone(),
                blurb: book.description.clone(),
                words: format!("{count} 词"),
                added: enabled.contains(&book.id) && book_ready(dir, &book.id),
                motif: book.motif,
                slot: 0,
                cover_label: book.cover_label.clone(),
                cover_top: top,
                cover_bottom: bottom,
                tag_bg,
                tag_fg,
                count,
            }
        })
        .collect();
    let mut level = 0i32;
    let mut life = 0i32;
    let mut tail = 0i32;
    for (index, card) in cards.iter_mut().enumerate() {
        if !home {
            card.slot = index as i32;
            continue;
        }
        // 首页横幅单独放「俄语入门」。其余按组从 0 编号，方便排成两列。
        if card.id == "intro" {
            card.slot = -1;
        } else if card.category == "基础等级" {
            card.slot = level;
            level += 1;
        } else if card.category == "生活场景" {
            card.slot = life;
            life += 1;
        } else {
            card.slot = tail;
            tail += 1;
        }
    }
    cards
}

fn haystack(book: &ManifestBook) -> String {
    format!(
        "{} {} {} {}",
        book.title, book.category, book.description, book.cover_label
    )
    .to_lowercase()
}

/// 首页按组排成两列。分类和搜索仍用一份列表，单数时右格空着。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardPair {
    pub left: ShelfCard,
    pub right: Option<ShelfCard>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelfSections {
    pub home: bool,
    pub featured: Option<ShelfCard>,
    pub mine: Vec<ShelfCard>,
    pub level: Vec<CardPair>,
    pub life: Vec<CardPair>,
    pub tail: Vec<CardPair>,
    pub browse: Vec<CardPair>,
}

pub fn shelf_sections(dir: &Path, tab: i32, query: &str) -> ShelfSections {
    let cards = shelf_cards(dir, tab, query);
    let home = tab == 0 && query.trim().is_empty();
    if !home {
        return ShelfSections {
            home: false,
            featured: None,
            mine: Vec::new(),
            level: Vec::new(),
            life: Vec::new(),
            tail: Vec::new(),
            browse: pair_cards(&cards),
        };
    }
    let featured = cards.iter().find(|card| card.id == "intro").cloned();
    let mine = cards
        .iter()
        .filter(|card| card.added)
        .cloned()
        .collect::<Vec<_>>();
    let level = cards
        .iter()
        .filter(|card| card.category == "基础等级" && card.id != "intro")
        .cloned()
        .collect::<Vec<_>>();
    let life = cards
        .iter()
        .filter(|card| card.category == "生活场景")
        .cloned()
        .collect::<Vec<_>>();
    let tail = cards
        .iter()
        .filter(|card| card.category != "基础等级" && card.category != "生活场景")
        .cloned()
        .collect::<Vec<_>>();
    ShelfSections {
        home: true,
        featured,
        mine,
        level: pair_cards(&level),
        life: pair_cards(&life),
        tail: pair_cards(&tail),
        browse: Vec::new(),
    }
}

fn pair_cards(cards: &[ShelfCard]) -> Vec<CardPair> {
    cards
        .chunks(2)
        .map(|chunk| CardPair {
            left: chunk[0].clone(),
            right: chunk.get(1).cloned(),
        })
        .collect()
}

pub fn added_count(dir: &Path) -> usize {
    let known: HashSet<&str> = manifest()
        .books
        .iter()
        .map(|book| book.id.as_str())
        .collect();
    read_enabled(dir)
        .into_iter()
        .filter(|id| known.contains(id.as_str()) && book_ready(dir, id))
        .count()
}

/// 下载在 `wordbook_fetch`，只在这个程序里用 HTTP 取文件。
/// 占位地址不会连接；已在本机的词书只启用，不再下载。
pub fn shelf_toggle(dir: &Path, id: &str) -> Result<ShelfChange, String> {
    toggle_with(dir, id, crate::wordbook_fetch::http_get)
}

/// 把已经拿到的词书正文写入本机并启用。截图和测试用它代替一台下载服务器。
pub fn install_downloaded(dir: &Path, id: &str, text: &str) -> Result<ShelfChange, String> {
    let book = find_book(id)?;
    validate_book(text)?;
    write_book(dir, id, text).map_err(|err| format!("没能保存词书：{err}"))?;
    enable(dir, &book.title, id)
}

fn toggle_with(
    dir: &Path,
    id: &str,
    fetch: impl FnOnce(&str) -> Result<Vec<u8>, String>,
) -> Result<ShelfChange, String> {
    let book = find_book(id)?;
    let mut ids = read_enabled(dir);
    if ids.iter().any(|existing| existing == id) && book_ready(dir, id) {
        ids.retain(|existing| existing != id);
        let path = books_dir(dir).join(format!("{id}.tsv"));
        if path.is_file() {
            fs::remove_file(&path).map_err(|err| format!("没能移除词书：{err}"))?;
        }
        write_enabled(dir, &ids)?;
        return Ok(ShelfChange {
            added: false,
            title: book.title.clone(),
            count: ids.len(),
        });
    }
    if !book_ready(dir, id) {
        let url = crate::wordbook_fetch::download_url(dir, id)?;
        if crate::wordbook_fetch::is_placeholder(&url) {
            return Err(crate::wordbook_fetch::PLACEHOLDER_HINT.to_string());
        }
        let bytes = fetch(&url)?;
        let text = crate::wordbook_fetch::book_text_from_download(&bytes)?;
        return install_downloaded(dir, id, &text);
    }
    enable(dir, &book.title, id)
}

fn find_book(id: &str) -> Result<&ManifestBook, String> {
    manifest()
        .books
        .iter()
        .find(|book| book.id == id)
        .ok_or_else(|| "没有这本词书".to_string())
}

fn enable(dir: &Path, title: &str, id: &str) -> Result<ShelfChange, String> {
    let mut ids = read_enabled(dir);
    if !ids.iter().any(|existing| existing == id) {
        if ids.len() >= MAX_ENABLED {
            return Err("启用的词书已满".to_string());
        }
        ids.push(id.to_string());
    }
    write_enabled(dir, &ids)?;
    Ok(ShelfChange {
        added: true,
        title: title.to_string(),
        count: ids.len(),
    })
}

fn write_enabled(dir: &Path, ids: &[String]) -> Result<(), String> {
    write_atomic(&enabled_path(dir), &format_enabled(ids))
        .map_err(|err| format!("没能保存词书列表：{err}"))
}

fn book_ready(dir: &Path, id: &str) -> bool {
    let path = books_dir(dir).join(format!("{id}.tsv"));
    let Ok(text) = fs::read_to_string(&path) else {
        return false;
    };
    validate_book(&text).is_ok()
}

fn validate_book(text: &str) -> Result<(), String> {
    if text.len() > MAX_BOOK_BYTES {
        return Err("词书太大".to_string());
    }
    let (rows, warnings) = parse_book(text);
    if let Some(warning) = warnings.first() {
        return Err(format!("词书格式不对：{warning}"));
    }
    if rows.is_empty() {
        return Err("词书里没有可用词条".to_string());
    }
    Ok(())
}

fn write_book(dir: &Path, id: &str, text: &str) -> io::Result<()> {
    let path = books_dir(dir).join(format!("{id}.tsv"));
    if fs::read(&path).ok().as_deref() == Some(text.as_bytes()) {
        return Ok(());
    }
    write_atomic(&path, text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp() -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "pangyi-shelf-{}-{}-{}",
            std::process::id(),
            stamp,
            n
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    const ROW: &str = "你好\tnihao\tпривет\n";

    fn source(dir: &Path) {
        fs::write(
            dir.join("wordbook-source.txt"),
            "https://files.example.com/pangyi\n",
        )
        .unwrap();
    }

    #[test]
    fn catalog_is_original_themes_with_counts() {
        let books = &manifest().books;
        assert!(books.len() >= 9);
        let mut ids = HashSet::new();
        for book in books {
            assert!(ids.insert(book.id.clone()), "重复 {}", book.id);
            assert!(
                !book.title.contains("东方")
                    && !book.title.contains("人教")
                    && !book.title.contains("必修")
            );
            assert_eq!(book.file, format!("{}.tsv", book.id));
            assert!(categories().iter().any(|cat| cat == &book.category));
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../wordbooks")
                .join(&book.file);
            let text = fs::read_to_string(path).unwrap();
            let (rows, warnings) = parse_book(&text);
            assert!(warnings.is_empty(), "{warnings:?}");
            assert!(rows.len() >= 20, "{} 只有 {} 词", book.title, rows.len());
            assert_eq!(book.count, rows.len());
            assert!(text.contains(&book.title));
        }
        assert_eq!(categories()[0], "全部");
    }

    #[test]
    fn home_puts_intro_on_the_banner_and_splits_the_rest() {
        let dir = tmp();
        let home = shelf_sections(&dir, 0, "");
        assert!(home.home);
        assert_eq!(
            home.featured.as_ref().map(|card| card.id.as_str()),
            Some("intro")
        );
        assert!(home.mine.is_empty());
        assert!(home.browse.is_empty());
        let level = pair_ids(&home.level);
        assert!(!level.iter().any(|id| *id == "intro"));
        assert!(level.iter().any(|id| *id == "a1"));
        assert!(level.iter().any(|id| *id == "advance"));
        assert!(home.level.last().is_some_and(|pair| pair.right.is_none()));
        let life = pair_ids(&home.life);
        assert!(life.len() >= 3);
        assert!(home
            .life
            .iter()
            .all(|pair| pair.left.category == "生活场景"));
        let tail = pair_ids(&home.tail);
        assert!(tail.iter().any(|id| *id == "study"));
        assert!(tail.iter().any(|id| *id == "culture"));
        assert!(!tail.iter().any(|id| *id == "traffic"));

        let scene = shelf_sections(&dir, 2, "");
        assert!(!scene.home);
        assert!(scene.featured.is_none());
        assert!(scene.level.is_empty());
        let browse = pair_ids(&scene.browse);
        assert!(browse.len() >= 3);
        assert!(scene
            .browse
            .iter()
            .all(|pair| pair.left.category == "生活场景"));
    }

    fn pair_ids(pairs: &[CardPair]) -> Vec<&str> {
        pairs
            .iter()
            .flat_map(|pair| {
                std::iter::once(pair.left.id.as_str())
                    .chain(pair.right.as_ref().map(|card| card.id.as_str()))
            })
            .collect()
    }

    #[test]
    fn download_stores_the_body_and_leaves_settings_txt() {
        let dir = tmp();
        source(&dir);
        fs::write(dir.join("settings.txt"), "max=9\nemoji=1\n").unwrap();
        let added = toggle_with(&dir, "a1", |url| {
            assert_eq!(url, "https://files.example.com/pangyi/a1.tsv");
            Ok(ROW.as_bytes().to_vec())
        })
        .unwrap();
        assert!(added.added);
        assert_eq!(added.count, 1);
        let again = toggle_with(&dir, "traffic", |_| {
            Ok("车站\tchezhan\tвокзал\n".as_bytes().to_vec())
        })
        .unwrap();
        assert_eq!(again.count, 2);
        assert_eq!(
            read_enabled(&dir),
            vec!["a1".to_string(), "traffic".to_string()]
        );
        assert_eq!(
            fs::read_to_string(books_dir(&dir).join("a1.tsv")).unwrap(),
            ROW
        );
        assert_eq!(
            fs::read_to_string(dir.join("settings.txt")).unwrap(),
            "max=9\nemoji=1\n"
        );
        let removed = toggle_with(&dir, "a1", |_| panic!("移除不应下载")).unwrap();
        assert!(!removed.added);
        assert!(!books_dir(&dir).join("a1.tsv").exists());
        assert_eq!(read_enabled(&dir), vec!["traffic".to_string()]);
        assert!(toggle_with(&dir, "nope", |_| panic!("没有这本书")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn placeholder_does_not_download_or_enable() {
        let dir = tmp();
        fs::write(
            dir.join("wordbook-source.txt"),
            "https://wordbooks.example.invalid/pangyi/v1\n",
        )
        .unwrap();
        let err = toggle_with(&dir, "a1", |_| panic!("占位地址不应下载")).unwrap_err();
        assert!(err.contains("占位"));
        assert!(!books_dir(&dir).join("a1.tsv").exists());
        assert!(read_enabled(&dir).is_empty());
        source(&dir);
        let bad = toggle_with(&dir, "a1", |_| Ok("不是词书\n".as_bytes().to_vec())).unwrap_err();
        assert!(bad.contains("格式"));
        let page = toggle_with(&dir, "a1", |_| {
            Ok(b"<!DOCTYPE html><html><body>not a book</body></html>".to_vec())
        })
        .unwrap_err();
        assert!(page.contains("网页"));
        assert!(!books_dir(&dir).join("a1.tsv").exists());
        assert!(read_enabled(&dir).is_empty());
        fs::create_dir_all(books_dir(&dir)).unwrap();
        fs::write(books_dir(&dir).join("a1.tsv"), ROW).unwrap();
        let enabled = toggle_with(&dir, "a1", |_| panic!("本机已有词书不应下载")).unwrap();
        assert!(enabled.added);
        assert_eq!(added_count(&dir), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_and_tabs_filter_the_shelf() {
        let dir = tmp();
        install_downloaded(&dir, "rent", "房子\tfangzi\tдом\n").unwrap();
        let life = shelf_cards(&dir, 2, "");
        assert!(life.iter().all(|card| card.category == "生活场景"));
        assert!(life.len() >= 3);
        let found = shelf_cards(&dir, 0, "租房");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "rent");
        assert!(found[0].added);
        assert!(found[0].words.ends_with(" 词"));
        assert!(shelf_cards(&dir, 0, "不会有这本书").is_empty());
        assert_eq!(added_count(&dir), 1);
        assert_eq!(added_label(0), "尚未下载");
        assert_eq!(added_label(2), "已下载 2 本");
        let waiting = shelf_cards(&dir, 0, "交通");
        assert_eq!(waiting.len(), 1);
        assert!(!waiting[0].added);
        let _ = fs::remove_dir_all(&dir);
    }
}
