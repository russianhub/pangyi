//! 在 Linux 上把词书书架画成 PNG。不编进安装包，设置程序默认构建也不会带上它。
//! 用法：SHELF_OUT=docs/wordbook-shelf cargo run --features shelf-shot --bin shelf-shot

use std::path::{Path, PathBuf};

use pangyi_settings::{
    added_count, added_label, install_downloaded, shelf_cards, shelf_sections, CardPair, ShelfCard,
};
use slint::{ComponentHandle, ModelRc, VecModel};

slint::include_modules!();

fn main() {
    let dir = std::env::temp_dir().join(format!("pangyi-shelf-shot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("临时目录");
    let out =
        PathBuf::from(std::env::var("SHELF_OUT").unwrap_or_else(|_| "docs/wordbook-shelf".into()));
    std::fs::create_dir_all(&out).expect("截图目录");

    let ui = MainWindow::new().expect("界面");
    light(&ui);
    ui.set_page(4);
    ui.window()
        .set_size(slint::LogicalSize::new(1080.0, 3400.0));
    ui.show().expect("打开窗口");

    // 窗口显示之后才有 OpenGL 画布。在事件循环里等第一帧，再连续截四张。
    let phase = std::rc::Rc::new(std::cell::Cell::new(0u8));
    let waits = std::rc::Rc::new(std::cell::Cell::new(0u8));
    let ui_weak = ui.as_weak();
    let dir_shot = dir.clone();
    let out_shot = out.clone();
    let timer = slint::Timer::default();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(60),
        move || {
            let Some(ui) = ui_weak.upgrade() else {
                return;
            };
            let step = phase.get();
            match step {
                0 => frame(&ui, &dir_shot, 0, ""),
                1 => frame(&ui, &dir_shot, 2, ""),
                2 => frame(&ui, &dir_shot, 0, "租房"),
                3 => {
                    for id in ["a1", "traffic", "numbers"] {
                        let text = std::fs::read_to_string(
                            Path::new(env!("CARGO_MANIFEST_DIR"))
                                .join(format!("../wordbooks/{id}.tsv")),
                        )
                        .unwrap_or_else(|err| panic!("读取 {id}：{err}"));
                        install_downloaded(&dir_shot, id, &text)
                            .unwrap_or_else(|err| panic!("放入 {id}：{err}"));
                    }
                    frame(&ui, &dir_shot, 0, "");
                }
                _ => return,
            }
            let name = [
                "shelf-home.png",
                "shelf-category.png",
                "shelf-search.png",
                "shelf-added.png",
            ][step as usize];
            if save(&ui, &out_shot.join(name)).is_err() {
                let n = waits.get();
                if n > 50 {
                    panic!("截图：界面没有画出来");
                }
                waits.set(n + 1);
                return;
            }
            if step == 3 {
                let _ = slint::quit_event_loop();
            } else {
                phase.set(step + 1);
            }
        },
    );

    slint::run_event_loop().expect("事件循环");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = ui.hide();
}

fn light(ui: &MainWindow) {
    use slint::private_unstable_api::re_exports::ColorScheme;
    ui.global::<Palette>().set_color_scheme(ColorScheme::Light);
}

fn frame(ui: &MainWindow, dir: &Path, tab: i32, query: &str) {
    ui.set_shelf_tab(tab);
    ui.set_shelf_query(query.into());
    let sections = shelf_sections(dir, tab, query);
    let cards = shelf_cards(dir, tab, query);
    ui.set_shelf_empty(cards.is_empty());
    ui.set_shelf_added(added_label(added_count(dir)).into());
    ui.set_shelf_home(sections.home);
    ui.set_shelf_show_featured(sections.featured.is_some());
    ui.set_shelf_featured(
        sections
            .featured
            .as_ref()
            .map(shelf_book)
            .unwrap_or_else(blank_book),
    );
    ui.set_shelf_books(ModelRc::new(VecModel::from(
        cards.iter().map(shelf_book).collect::<Vec<_>>(),
    )));
    ui.set_shelf_mine(ModelRc::new(VecModel::from(
        sections.mine.iter().map(shelf_book).collect::<Vec<_>>(),
    )));
    ui.set_shelf_level(shelf_rows(&sections.level));
    ui.set_shelf_life(shelf_rows(&sections.life));
    ui.set_shelf_tail(shelf_rows(&sections.tail));
    ui.set_shelf_browse(shelf_rows(&sections.browse));
}

fn shelf_book(card: &ShelfCard) -> ShelfBook {
    ShelfBook {
        id: card.id.as_str().into(),
        title: card.title.as_str().into(),
        category: card.category.as_str().into(),
        blurb: card.blurb.as_str().into(),
        words: card.words.as_str().into(),
        added: card.added,
        motif: card.motif,
        slot: card.slot,
        cover_label: card.cover_label.as_str().into(),
        cover_top: slint::Color::from_rgb_u8(card.cover_top.0, card.cover_top.1, card.cover_top.2),
        cover_bottom: slint::Color::from_rgb_u8(
            card.cover_bottom.0,
            card.cover_bottom.1,
            card.cover_bottom.2,
        ),
        tag_bg: slint::Color::from_rgb_u8(card.tag_bg.0, card.tag_bg.1, card.tag_bg.2),
        tag_fg: slint::Color::from_rgb_u8(card.tag_fg.0, card.tag_fg.1, card.tag_fg.2),
    }
}

fn blank_book() -> ShelfBook {
    ShelfBook {
        id: "".into(),
        title: "".into(),
        category: "".into(),
        blurb: "".into(),
        words: "".into(),
        added: false,
        motif: 0,
        slot: 0,
        cover_label: "".into(),
        cover_top: slint::Color::from_rgb_u8(0, 0, 0),
        cover_bottom: slint::Color::from_rgb_u8(0, 0, 0),
        tag_bg: slint::Color::from_rgb_u8(0, 0, 0),
        tag_fg: slint::Color::from_rgb_u8(0, 0, 0),
    }
}

fn shelf_rows(rows: &[CardPair]) -> ModelRc<ShelfPair> {
    let items = rows
        .iter()
        .map(|row| ShelfPair {
            left: shelf_book(&row.left),
            right: shelf_book(row.right.as_ref().unwrap_or(&row.left)),
            has_right: row.right.is_some(),
        })
        .collect::<Vec<_>>();
    ModelRc::new(VecModel::from(items))
}

fn save(ui: &MainWindow, path: &Path) -> Result<(), String> {
    let buffer = ui.window().take_snapshot().map_err(|err| err.to_string())?;
    let image =
        image::RgbaImage::from_raw(buffer.width(), buffer.height(), buffer.as_bytes().to_vec())
            .ok_or_else(|| "像素尺寸对不上".to_string())?;
    image.save(path).map_err(|err| err.to_string())?;
    eprintln!("{}", path.display());
    Ok(())
}
