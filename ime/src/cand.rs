//! 候选窗 —— v4.7.0 换成设置面板同款设计语言：圆角卡片 + 强调色选中条 +
//! 悬停高亮 + 页码药丸（配色照 settings.rs 的 Palette/ACCENTS）。
//! 排版仍是青简同款：竖排为「序号 中文 俄语」三列对齐，
//! 横排为「序号 中文」一行排开、当前项的俄语另起一行。
//! v4.8.0：去掉拼音列（拼音只在顶行输入串里显示，候选词旁不再展示）。
//! v4.9.0：俄语义项选择 —— 多义项词在俄语侧按 → 循环挑义项 / 鼠标点义项上屏。
//! v4.10.0：多配色 —— 选中条/☁提示/页码药丸随 settings.txt 的 accent（0..4）走。
//! v4.11.0：义项拆到单词级 —— `|`/`;`/`,` 都当义项分隔符（括号内不动），
//! 一格 = 一个俄语单词（dict::split_senses）。
//! v4.12.0：义项滑动窗 —— 高亮义项越出 44 字符截断点时显示串滑窗跟进
//! （sense_window），被藏起的义项随 → 循环逐个现身，左 "…" 让位。
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicUsize, Ordering};
use windows::core::{PCWSTR, w};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_KEYBOARD, KEYEVENTF_KEYUP, VK_RETURN,
    TrackMouseEvent, TRACKMOUSEEVENT, TME_LEAVE,
};
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Item {
    pub word: String,
    pub ru: String,
    pub fresh: bool,
}

static ITEMS: Mutex<Vec<Item>> = Mutex::new(Vec::new());
static PREEDIT: Mutex<String> = Mutex::new(String::new());
static ADD_SERIAL: AtomicUsize = AtomicUsize::new(0);
static ADD_FEEDBACK: AtomicIsize = AtomicIsize::new(0);
const ADD_FEEDBACK_TIMER: usize = 27;
static SENTENCE: Mutex<Option<String>> = Mutex::new(None);
static SEL: AtomicUsize = AtomicUsize::new(0);
/// 青条选中哪一侧：false = 中文（默认），true = 俄语侧 —— 上屏只出俄语，
/// 中文不输入。←/→ 切换，鼠标点俄语列同样进入；每次换新候选组自动回中文侧。
static RU_SEL: AtomicBool = AtomicBool::new(false);
static MIRROR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn set_mirror(enabled: bool) {
    MIRROR.store(enabled, Ordering::Relaxed);
}

/// 俄语侧选中第几个义项（0 起）。只在 ru_sel 且该行义项 ≥2 时有意义；
/// 换候选组 / 换行 / 切侧都归零，→ 循环、鼠标点哪个义项就落在哪个（v4.9.0）。
static RU_SENSE: AtomicUsize = AtomicUsize::new(0);
/// 鼠标悬停哪一行（-1 = 没有）。只影响悬停高亮和手型光标，不碰选中/提交。
static HOT_ROW: AtomicI32 = AtomicI32::new(-1);
/// 悬停行落在哪一侧（和 RU_SEL 同一套 x_ru 判定，画悬停条用）
static HOT_RU: AtomicBool = AtomicBool::new(false);
/// 已经申请过 TrackMouseEvent 了；申请一次就能收到 WM_MOUSELEAVE（防重复挂）
static TRACKED: AtomicBool = AtomicBool::new(false);
/// 当前页号（0 起）和总页数，画右下角那个「▲▼ 2/59」用。总页数 1 就不画。
static PAGE_CUR: AtomicUsize = AtomicUsize::new(0);
static PAGE_TOT: AtomicUsize = AtomicUsize::new(1);
static DARK: AtomicBool = AtomicBool::new(true);
// 句柄和 DPI 是全进程共享的（同一进程里可能有好几个线程在用输入法），
// 原来用 static mut 属于数据竞争 —— 换成原子量。
static WND: AtomicIsize = AtomicIsize::new(0);
static DPI: AtomicI32 = AtomicI32::new(96);

fn hwnd() -> HWND {
    HWND(WND.load(Ordering::Relaxed))
}

fn set_hwnd(h: HWND) {
    WND.store(h.0, Ordering::Relaxed);
}

/// 窗口还活着吗？
/// 关键：候选窗是在「第一次激活输入法」的那个线程上创建的，
/// 那个线程一退出，窗口就被销毁，但句柄还留在全局变量里 ——
/// 这就是"切过去候选窗再也不出现"的原因。所以每次用之前都要验一次。
pub unsafe fn alive() -> bool {
    let h = hwnd();
    h.0 != 0 && IsWindow(h).as_bool()
}

/// 窗口现在是否可见（status 看门狗用：宿主丢了前台就收窗）。
pub unsafe fn visible() -> bool {
    alive() && IsWindowVisible(hwnd()).as_bool()
}

// ---- v4.7.0 配色：设置面板同款设计语言（与 settings.rs Palette 同名字段同值）。
// v4.10.0 强调位（bar_fill/bar_text/cloud）改从 settings::ACCENTS 取，随配色走。----
struct Palette {
    text: COLORREF,     // 主文字（词）
    faint: COLORREF,    // 次要文字（拼音/序号/页码/未选中俄语）
    fresh: COLORREF,    // 生词橙色（语义色，两主题保持一致）
    cloud: COLORREF,    // ☁ 整句提示（= 面板 accent）
    card: COLORREF,     // 窗口卡片底
    border: COLORREF,   // 卡片 1px 描边
    bar_fill: COLORREF, // 选中条填充（= 面板 pill_sel_fill）
    bar_text: COLORREF, // 选中条上的文字（= 面板 pill_sel_text）
    hover: COLORREF,    // 悬停行填充（= 面板 pill_hover）
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

fn palette(accent: i32, dark: bool) -> Palette {
    let mut p = if dark {
        Palette {
            text: rgb(0xf5, 0xf5, 0xf7),
            faint: rgb(0xae, 0xae, 0xb2),
            fresh: rgb(0xff, 0x9f, 0x0a),
            cloud: rgb(0x40, 0xc8, 0xe0),
            card: rgb(0x2a, 0x2a, 0x2d),
            border: rgb(0x3a, 0x3a, 0x3e),
            bar_fill: rgb(0x1e, 0x3a, 0x44),
            bar_text: rgb(0xb7, 0xe6, 0xf0),
            hover: rgb(0x33, 0x33, 0x37),
        }
    } else {
        Palette {
            text: rgb(0x1d, 0x1d, 0x1f),
            faint: rgb(0x6b, 0x6b, 0x70),
            fresh: rgb(0xff, 0x95, 0x00),
            cloud: rgb(0x2f, 0xb8, 0xcc),
            card: rgb(0xff, 0xff, 0xff),
            border: rgb(0xe3, 0xe6, 0xea),
            bar_fill: rgb(0xdd, 0xf2, 0xf6),
            bar_text: rgb(0x17, 0x60, 0x6c),
            hover: rgb(0xe9, 0xeb, 0xee),
        }
    };
    // v4.10.0 配色：只覆写强调位（选中条 + ☁ 提示），基板全配色共用
    let a = &crate::settings::ACCENTS[accent as usize][dark as usize];
    p.bar_fill = a.fill;
    p.bar_text = a.text;
    p.cloud = a.strong;
    p
}

pub fn is_dark() -> bool {
    DARK.load(Ordering::Relaxed)
}

pub fn dpi() -> i32 {
    let d = DPI.load(Ordering::Relaxed);
    if d <= 0 { 96 } else { d }
}

pub fn horizontal() -> bool {
    crate::settings::horizontal()
}

pub unsafe fn set_horizontal(v: bool) {
    crate::settings::set_horizontal(v);
    refresh_settings();
}

/// 设置改了以后让候选窗按新配置重画/重新量尺寸。
pub unsafe fn refresh_settings() {
    clear_font_cache();
    if alive() {
        let _ = InvalidateRect(hwnd(), None, TRUE);
    }
}

fn sc(px: i32) -> i32 {
    (px * dpi()) / 96
}

// ---- 绘制助手（照 settings.rs 同款：区域/刷子成对创建删除，GDI 对象不漏）----

/// 圆角矩形填充
unsafe fn fill_round(dc: HDC, r: &RECT, radius: i32, color: COLORREF) {
    let rb = CreateSolidBrush(color);
    let rgn = CreateRoundRectRgn(r.left, r.top, r.right, r.bottom, radius, radius);
    FillRgn(dc, rgn, rb);
    let _ = DeleteObject(rgn);
    let _ = DeleteObject(rb);
}

/// 圆角矩形 1px 描边（画在矩形内侧）
unsafe fn frame_round(dc: HDC, r: &RECT, radius: i32, color: COLORREF) {
    let rb = CreateSolidBrush(color);
    let rgn = CreateRoundRectRgn(r.left, r.top, r.right, r.bottom, radius, radius);
    let _ = FrameRgn(dc, rgn, rb, 1, 1);
    let _ = DeleteObject(rgn);
    let _ = DeleteObject(rb);
}

/// 无边框矩形填充
unsafe fn fill_rect(dc: HDC, l: i32, t: i32, r: i32, b: i32, color: COLORREF) {
    let rb = CreateSolidBrush(color);
    FillRect(dc, &RECT { left: l, top: t, right: r, bottom: b }, rb);
    let _ = DeleteObject(rb);
}

/// 字体缓存。
/// 原来每次重绘 / 每次测宽都要 CreateFontW 三个字体再删掉，
/// 敲一个字母最多要建 9 次字体。字体对象按 (字号, 缩放, DPI) 复用。
static FONTS: Mutex<Vec<(i32, i32, i32, HFONT)>> = Mutex::new(Vec::new());

fn font(px: i32) -> HFONT {
    let scale = crate::settings::font_scale();
    let d = dpi();
    {
        let g = FONTS.lock().unwrap();
        if let Some((_, _, _, h)) = g.iter().find(|(p, s, dd, _)| *p == px && *s == scale && *dd == d) {
            return *h;
        }
    }
    let h = unsafe { make_font(px) };
    FONTS.lock().unwrap().push((px, scale, d, h));
    h
}

unsafe fn make_font(px: i32) -> HFONT {
    {
        CreateFontW(
            -sc(px * crate::settings::font_scale() / 100), 0, 0, 0, 400, 0, 0, 0,
            DEFAULT_CHARSET.0 as u32,
            OUT_TT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (VARIABLE_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Microsoft YaHei UI"),
        )
    }
}

/// 设置/DPI 变了就把缓存清掉重建
pub fn clear_font_cache() {
    let mut g = FONTS.lock().unwrap();
    for (_, _, _, h) in g.drain(..) {
        unsafe { let _ = DeleteObject(h); }
    }
}

const PAD: i32 = 8;
const ROW_PAD: i32 = 4;
const GAP: i32 = 8;
/// 窗口圆角（卡片风）：SetWindowRgn 的角椭圆直径 = WIN_RADIUS*2
const WIN_RADIUS: i32 = 10;
/// 选中条 / 悬停条 / 页码药丸的圆角
const BAR_RADIUS: i32 = 8;
/// 页码药丸的内边距
const PAGE_PAD_X: i32 = 6;
const PAGE_PAD_Y: i32 = 2;
const TEXT_PX: i32 = 16;
const ANNO_PX: i32 = 12;
const INDEX_PX: i32 = 11;
const MAX_RU_CHARS: usize = 44;

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('\u{2026}');
    out
}

/// v4.12.0 义项滑动窗：(起始义项 a, 结束义项 b, 显示串头有没有左省略号, 显示串)。
/// k = 当前高亮义项（全义项序号）。k 在锚定视图内（老版显示，左无省略号）→ 窗口不变；
/// k 越过右缘 → 窗口右移包住 k（先向右贪心扩给后文，再向左贪心扩留前文），
/// 左边让出的义项由 "…" 占位 —— 用户报「选中省略号前一个单词后，后面的单词自动出现」。
/// 预算 = MAX_RU_CHARS 字符（含省略号与 " · " 分隔）；单词本身超预算退化为截断单字。
/// 显示串是唯一真源：sense_spans/sense_at/上屏高亮全部由它切分，点画一致。
fn sense_window(it: &Item, k: usize) -> (usize, usize, bool, String) {
    let senses = senses_of(it);
    let n = senses.len();
    if n == 0 { return (0, 0, false, String::new()); }
    let k = k.min(n - 1);
    let fits = |v: &[&str]| -> bool {
        v.iter().map(|s| s.chars().count()).sum::<usize>()
            + 3 * v.len().saturating_sub(1) <= MAX_RU_CHARS
    };
    let build = |a: usize, b: usize| -> Vec<&str> {
        let mut v: Vec<&str> = Vec::new();
        if a > 0 { v.push("…"); }
        v.extend(&senses[a..=b]);
        if b < n - 1 { v.push("…"); }
        v
    };
    if !fits(&build(0, 0)) {
        return (0, 0, false, truncate(senses[0], MAX_RU_CHARS));
    }
    // 锚定视图：从 0 起放得下的最长义项段（截断让位给 "…"，不再把单词腰斩）
    let mut b0 = 0usize;
    while b0 + 1 < n && fits(&build(0, b0 + 1)) { b0 += 1; }
    if k <= b0 {
        return (0, b0, false, truncate(&build(0, b0).join(" · "), MAX_RU_CHARS));
    }
    // 滑窗：右扩优先（后文先出现），再左扩；都进不去就只显示这个单词的截断
    let mut a = k;
    let mut b = k;
    while b + 1 < n && fits(&build(a, b + 1)) { b += 1; }
    while a > 0 && fits(&build(a - 1, b)) { a -= 1; }
    let v = build(a, b);
    if !fits(&v) {
        return (k, k, false, truncate(senses[k], MAX_RU_CHARS));
    }
    (a, b, a > 0, truncate(&v.join(" · "), MAX_RU_CHARS))
}

fn gloss_of(it: &Item) -> String {
    // v4.11.0 义项拆到单词级：显示串由 senses_of join 出来（而不是对原始 ru
    // 做字符替换）—— sense_spans 按 " · " 切的就是这些段，点画一致由构造保证。
    // v4.12.0 起非选中路径（中文侧/横排/布局测量）一律取锚定视图（k=0）。
    sense_window(it, 0).3
}

// ---- v4.9.0 俄语义项选择（多义项挑一个上屏）----

/// 义项列表。注意与显示串是两回事：显示串由 gloss_of 截断，
/// 提交/计数一律用这里的完整义项。
/// v4.11.0 起拆到单词级：| ; , 都算分隔符（括号内不动）—— 词典里义项组内
/// 还有近义词连接（如 反 → "противоположность; анти | повторить"、
/// 你 → "ты, вы | твой, ваш"），选中一格一次上屏 2~3 个单词 ——
/// 一格 = 一个俄语单词。切分逻辑在 dict::split_senses。
fn senses_of(it: &Item) -> Vec<&str> {
    crate::dict::split_senses(&it.ru)
}

/// 显示串 disp（sense_window 出品）的精确切分：(片段文本, 相对俄语列左缘的偏移, 右缘)。
/// 对显示串本身按 " · " 切分 —— 与 WM_PAINT 画的是同一字符串、同一字体，
/// 点画一致由构造保证（不是从原始 ru 重算，那样要复刻 truncate 的截断语义）。
/// 末段右缘 = 显示串总宽（截断截到一半的义项也能点到最后）。
/// v4.12.0 起调用方把 sense_window 的显示串传进来（含左右 "…" 伪段）。
fn sense_spans(dc: HDC, f: HFONT, disp: &str) -> Vec<(String, i32, i32)> {
    let sep_w = measure(dc, f, " · ").0;
    let mut x = 0i32;
    let mut out = Vec::new();
    for p in disp.split(" · ") {
        let w = measure(dc, f, p).0;
        out.push((p.to_string(), x, x + w));
        x += w + sep_w;
    }
    out
}

/// 客户区 x 落在第 i 行俄语列的哪个义项（返回**全义项序号**）：段内取该段；
/// 段间空隙取近侧；两端夹紧（首段前取 0、末段后取最后一段）。义项数 ≤1 时恒 0。
/// v4.12.0 滑窗：按当前高亮义项取显示窗（和 WM_PAINT 同一套 sense_window），
/// span 序号映射回全义项序号 —— 左 "…" 伪段取首可见义项，右 "…" 伪段取
/// 第一个被藏起的义项（点了正好滑窗揭示）。
/// 注意锁序：ITEMS 锁必须释放后才调 v_geom（它内部也要锁 ITEMS，Mutex 不可重入）。
unsafe fn sense_at(i: usize, client_x: i32) -> usize {
    let h = hwnd();
    let dc = GetDC(h);
    if dc.0 == 0 { return 0; }
    let g = ITEMS.lock().unwrap();
    let n = g.get(i).map(|it| senses_of(it).len()).unwrap_or(0);
    if n <= 1 {
        drop(g);
        let _ = ReleaseDC(h, dc);
        return 0;
    }
    let f = font(ANNO_PX);
    let k = RU_SENSE.load(Ordering::Relaxed);
    let (a, _b, left_off, disp) = sense_window(&g[i], k);
    let spans = sense_spans(dc, f, &disp);
    drop(g);
    let x_ru = v_geom(dc).map(|(_, _, _, xr, _)| xr).unwrap_or(0);
    let _ = ReleaseDC(h, dc);
    let x = client_x - x_ru;
    if spans.is_empty() { return 0; }
    let s = if x < spans[0].2 { 0 } else {
        let mut s = spans.len() - 1;
        for t in 1..spans.len() {
            let l = spans[t].1;
            let r = spans[t].2;
            if x < l {
                // 落在分隔符空隙：离前段右缘近取前段，离后段左缘近取后段
                let pr = spans[t - 1].2;
                s = if x * 2 < pr + l { t - 1 } else { t };
                break;
            }
            if x < r { s = t; break; }
        }
        s
    };
    if left_off && s == 0 { a } else { (a + s - (left_off as usize)).min(n - 1) }
}

/// 当前高亮的是第几个义项（0 起；无义项/中文侧无意义时为 0）。
pub fn ru_sense() -> usize {
    RU_SENSE.load(Ordering::Relaxed)
}

/// → 在俄语侧时循环到下一个义项（回绕）；义项 ≤1 时无操作。只自增不切侧。
pub unsafe fn ru_sense_next() {
    let n = {
        let g = ITEMS.lock().unwrap();
        let sel = SEL.load(Ordering::Relaxed);
        g.get(sel).map(|it| senses_of(it).len()).unwrap_or(0)
    };
    if n <= 1 { return; }
    RU_SENSE.store((RU_SENSE.load(Ordering::Relaxed) + 1) % n, Ordering::Relaxed);
    if alive() { let _ = InvalidateRect(hwnd(), None, TRUE); }
}

/// 选中行已经解析好的俄语释义。只认高亮这一行：页面里两个「重」读音不同，
/// 按汉字找第一行会把另一行的义项拿来上屏。这一行没有释义就返回 None，
/// 调用方回退汉字本身，不再去词典借别的读音。
pub unsafe fn ru_commit_for(word: &str) -> Option<String> {
    let g = ITEMS.lock().unwrap();
    let sel = SEL.load(Ordering::Relaxed);
    let it = g.get(sel).filter(|it| it.word == word)?;
    let senses = senses_of(it);
    if senses.is_empty() {
        return None;
    }
    let k = if ru_sel() {
        RU_SENSE.load(Ordering::Relaxed) % senses.len()
    } else {
        0
    };
    Some(senses[k].to_string())
}

fn measure(dc: HDC, f: HFONT, s: &str) -> (i32, i32) {
    let u: Vec<u16> = s.encode_utf16().collect();
    let mut sz = SIZE::default();
    unsafe {
        SelectObject(dc, f);
        let _ = GetTextExtentPoint32W(dc, &u, &mut sz);
    }
    (sz.cx, sz.cy)
}

struct Layout {
    index_w: i32,
    word_w: i32,
    item_w: Vec<i32>,
    /// 横排时每条目的命中 x 跨度 (l, r)，和 WM_PAINT 同一套累加；竖排空着
    hitem: Vec<(i32, i32)>,
    row_h: i32,
    line_h: i32,
    anno_h: i32,
    width: i32,
    height: i32,
}

unsafe fn compute_layout(dc: HDC, items: &[Item]) -> Layout {
    let f_text = font(TEXT_PX);
    let f_anno = font(ANNO_PX);
    let f_idx = font(INDEX_PX);
    let pad = sc(PAD);
    let gap = sc(GAP);
    let nth = items.len().min(9);

    let mut index_w = 0;
    let mut word_w = 0;
    let mut ru_w = 0;
    let mut row_h = 0;
    let mut line_h = 0;
    let mut item_w: Vec<i32> = Vec::new();
    for (i, it) in items.iter().take(crate::settings::max_cands()).enumerate() {
        let idx = format!("{}.", i + 1);
        let a = measure(dc, f_idx, &idx).0;
        let (bw, bh) = measure(dc, f_text, &it.word);
        // v4.12.0 滑窗：选中行俄语侧按当前高亮义项取窗，其余行锚定视图
        // （窗恒 ≤ MAX_RU_CHARS，不会比老版更宽）
        let k = if i == SEL.load(Ordering::Relaxed) && RU_SEL.load(Ordering::Relaxed) {
            RU_SENSE.load(Ordering::Relaxed)
        } else { 0 };
        let d = measure(dc, f_anno, &sense_window(it, k).3).0;
        if a > index_w { index_w = a; }
        if bw > word_w { word_w = bw; }
        if d > ru_w { ru_w = d; }
        let rh = bh + sc(ROW_PAD) * 2;
        if rh > row_h { row_h = rh; }
        line_h = bh;
        item_w.push(a + gap / 2 + bw);
    }
    if row_h == 0 {
        row_h = sc(TEXT_PX) + sc(ROW_PAD) * 2;
    }

    // 高亮项的注释行（横排时另起一行）；无释义的条目不占这行（v4.8.0 去拼音后没内容可画）
    let mut anno_w = 0;
    let mut anno_h = 0;
    if let Some(it) = items.get(SEL.load(Ordering::Relaxed)) {
        let s = gloss_of(it);
        if !s.is_empty() {
            anno_w = measure(dc, f_anno, &s).0;
            anno_h = measure(dc, f_anno, "x").1 + sc(ROW_PAD);
        }
    }

    let pre = PREEDIT.lock().unwrap().clone();
    let sent = SENTENCE.lock().unwrap().clone();
    let has_top = !pre.is_empty() || sent.is_some();
    let top_w = if !has_top { 0 } else {
        let mut w = if pre.is_empty() { 0 } else { measure(dc, f_anno, &pre).0 };
        if let Some(s) = sent.as_ref() {
            w += gap + measure(dc, f_anno, "☁").0 + gap / 2 + measure(dc, f_anno, s).0;
        }
        w
    };
    let pre_h = if !has_top { 0 } else { measure(dc, f_anno, "x").1 + sc(ROW_PAD) * 2 };

    // 右下角页码「▲▼ 2/59」——只有一页时不出，老尺寸完全不变
    let pages = PAGE_TOT.load(Ordering::Relaxed);
    let (footer_w, footer_h) = if pages > 1 {
        let s = format!("▲▼ {}/{}", PAGE_CUR.load(Ordering::Relaxed) + 1, pages);
        // v4.7.0 页码装进小药丸：宽度加药丸左右内边距，高度不变
        (measure(dc, f_anno, &s).0 + sc(PAGE_PAD_X) * 2, measure(dc, f_anno, "x").1 + sc(ROW_PAD))
    } else {
        (0, 0)
    };

    let mut hitem: Vec<(i32, i32)> = Vec::new();
    let (width, height) = if crate::settings::horizontal() {
        let inset = sc(PAD) / 2;
        let mut w = pad * 2 + inset * 2;
        let mut x = pad + inset;
        for (i, iw) in item_w.iter().take(nth).enumerate() {
            if i > 0 { w += gap; }
            w += iw;
            // 条目的悬停跨度 = 选中条矩形（x-inset .. x+iw+inset）
            hitem.push((x - inset, x + iw + inset));
            x += iw + gap;
        }
        let h = pad * 2 + pre_h + row_h + if anno_h > 0 { anno_h } else { 0 } + footer_h;
        (w.max(pad * 2 + anno_w).max(pad * 2 + top_w).max(pad * 2 + footer_w).max(sc(120)), h)
    } else {
        let w = (pad * 2 + index_w + gap + word_w + gap + ru_w)
            .max(pad * 2 + top_w)
            .max(pad * 2 + footer_w);
        let h = pad * 2 + pre_h + (nth as i32) * row_h + footer_h;
        (w, h)
    };

    Layout { index_w, word_w, item_w, hitem, row_h, line_h, anno_h, width, height }
}

pub unsafe fn detect_theme() {
    use windows::Win32::System::Registry::*;
    let mut h = HKEY::default();
    let sub: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0".encode_utf16().collect();
    if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(sub.as_ptr()), 0, KEY_READ, &mut h).is_ok() {
        let name: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();
        let mut v: u32 = 0;
        let mut cb = 4u32;
        let mut ty = REG_DWORD;
        if RegQueryValueExW(h, PCWSTR(name.as_ptr()), None, Some(&mut ty),
            Some(&mut v as *mut u32 as *mut u8), Some(&mut cb)).is_ok() {
            DARK.store(v == 0, Ordering::Relaxed);
        }
        let _ = RegCloseKey(h);
    }
    let dc = GetDC(None);
    if dc.0 != 0 {
        DPI.store(GetDeviceCaps(dc, LOGPIXELSY), Ordering::Relaxed);
        let _ = ReleaseDC(None, dc);
    }
    if DPI.load(Ordering::Relaxed) <= 0 { DPI.store(96, Ordering::Relaxed); }
    crate::settings::load();
}

unsafe extern "system" fn proc_cand(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        crate::quick_add::COMPLETE => {
            if h == hwnd() && visible() && w.0 == ADD_SERIAL.load(Ordering::Relaxed) {
                set_add_feedback(h, l.0);
            }
            LRESULT(0)
        }
        WM_TIMER if w.0 == ADD_FEEDBACK_TIMER => {
            ADD_FEEDBACK.store(0, Ordering::Relaxed);
            let _ = KillTimer(h, ADD_FEEDBACK_TIMER);
            let _ = InvalidateRect(h, None, FALSE);
            LRESULT(0)
        }
        // 我们自己把整块客户区画满，不让系统擦背景，避免闪一下白
        WM_ERASEBKGND => LRESULT(1),
        // 窗口被销毁（宿主线程退出等）：把句柄清掉，下次要显示时会重建
        WM_DESTROY | WM_NCDESTROY => {
            if hwnd().0 == h.0 {
                clear_add_feedback(h);
                set_hwnd(HWND(0));
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let wdc = BeginPaint(h, &mut ps);
            let p = palette(
                crate::settings::accent(),
                crate::settings::dark(DARK.load(Ordering::Relaxed)),
            );
            let mut rc = RECT::default();
            let _ = GetClientRect(h, &mut rc);
            // 双缓冲（v4.16.0）：整页先画到内存 DC，再一次 BitBlt 上屏 ——
            // 悬停/按键刷新再频繁，屏幕上永远只有完整的帧，不闪不撕裂
            let mem = CreateCompatibleDC(wdc);
            let bmp = CreateCompatibleBitmap(wdc, rc.right, rc.bottom);
            let old_bmp = SelectObject(mem, bmp);
            let dc = mem;
            // 窗口本体 = 一张圆角卡片：先铺卡片底色，最后描一圈 1px 边框
            fill_rect(dc, 0, 0, rc.right, rc.bottom, p.card);
            SetBkMode(dc, TRANSPARENT);

            let items = ITEMS.lock().unwrap();
            let lay = compute_layout(dc, &items);
            let f_text = font(TEXT_PX);
            let f_anno = font(ANNO_PX);
            let f_idx = font(INDEX_PX);
            let pad = sc(PAD);
            let gap = sc(GAP);
            let mut y = pad;

            // 顶行：左边是正在输入的拼音，右边是「☁ 补全」（照青简的整句补全位）
            let pre = PREEDIT.lock().unwrap().clone();
            let sent = SENTENCE.lock().unwrap().clone();
            if !pre.is_empty() || sent.is_some() {
                let (_, ph) = measure(dc, f_anno, "x");
                let ty = y + sc(ROW_PAD);
                SelectObject(dc, f_anno);
                let mut tx = pad;
                let feedback = crate::quick_add::Feedback::from_message(ADD_FEEDBACK.load(Ordering::Relaxed));
                let show_pre = feedback.is_none_or(|feedback|
                    measure(dc, f_anno, &pre).0 + gap + measure(dc, f_anno, feedback.label()).0
                        <= rc.right - 2 * pad
                );
                if !pre.is_empty() && show_pre {
                    SetTextColor(dc, p.faint);
                    let s: Vec<u16> = pre.encode_utf16().collect();
                    TextOutW(dc, tx, ty, &s);
                    tx += measure(dc, f_anno, &pre).0;
                }
                if let Some(feedback) = feedback {
                    if show_pre && !pre.is_empty() { tx += gap; }
                    SetTextColor(dc, p.text);
                    let tip: Vec<u16> = feedback.label().encode_utf16().collect();
                    TextOutW(dc, tx, ty, &tip);
                } else if let Some(s) = sent.as_ref() {
                    tx += gap;
                    SetTextColor(dc, p.cloud);
                    let c: Vec<u16> = "☁".encode_utf16().collect();
                    TextOutW(dc, tx, ty, &c);
                    tx += measure(dc, f_anno, "☁").0 + gap / 2;
                    SetTextColor(dc, p.faint);
                    let g: Vec<u16> = s.encode_utf16().collect();
                    TextOutW(dc, tx, ty, &g);
                }
                y += ph + sc(ROW_PAD) * 2;
                // 顶行和候选之间的分隔线：画在顶行自带的下留白里，不改变几何
                fill_rect(dc, pad, y - sc(ROW_PAD), rc.right - pad, y - sc(ROW_PAD) + 1, p.border);
            }

            let sel = SEL.load(Ordering::Relaxed);
            let hot = HOT_ROW.load(Ordering::Relaxed);
            let hot_ru = HOT_RU.load(Ordering::Relaxed);
            let small_idx = ((lay.line_h - measure(dc, f_idx, "x").1) / 2).max(0);
            let small_anno = ((lay.line_h - measure(dc, f_anno, "x").1) / 2).max(0);

            if crate::settings::horizontal() {
                let inset = sc(PAD) / 2;
                let mut x = pad + inset;
                let baseline = y + sc(ROW_PAD);
                for (i, it) in items.iter().take(crate::settings::max_cands()).enumerate() {
                    let iw = lay.item_w.get(i).copied().unwrap_or(0);
                    let bar = RECT { left: x - inset, top: y, right: x + iw + inset, bottom: y + lay.row_h };
                    if i == sel {
                        fill_round(dc, &bar, sc(BAR_RADIUS), p.bar_fill);
                    } else if i as i32 == hot {
                        fill_round(dc, &bar, sc(BAR_RADIUS), p.hover);
                    }
                    let idx = format!("{}.", i + 1);
                    let iwid = measure(dc, f_idx, &idx).0;
                    let on_bar = i == sel;
                    SelectObject(dc, f_idx);
                    SetTextColor(dc, if on_bar { p.bar_text } else { p.faint });
                    let n: Vec<u16> = idx.encode_utf16().collect();
                    TextOutW(dc, x, baseline + small_idx, &n);

                    SelectObject(dc, f_text);
                    SetTextColor(dc, if on_bar { p.bar_text } else { p.text });
                    let word: Vec<u16> = it.word.encode_utf16().collect();
                    TextOutW(dc, x + iwid + gap / 2, baseline, &word);
                    x += iw + gap;
                }
                if lay.anno_h > 0 {
                    if let Some(it) = items.get(sel) {
                        let s = gloss_of(it);
                        SelectObject(dc, f_anno);
                        SetTextColor(dc, if it.fresh { p.fresh } else { p.faint });
                        let g: Vec<u16> = s.encode_utf16().collect();
                        TextOutW(dc, pad, y + lay.row_h + sc(ROW_PAD) / 2, &g);
                    }
                }
            } else {
                let x_index = pad;
                let x_word = x_index + lay.index_w + gap;
                let x_ru = x_word + lay.word_w + gap;
                for (i, it) in items.iter().take(crate::settings::max_cands()).enumerate() {
                    let ry = y + (i as i32) * lay.row_h;
                    let ru = RU_SEL.load(Ordering::Relaxed);
                    // 选中俄语侧时青条只罩住俄语那一列（←→/点俄语列进入）
                    let bar_l = |ru_side: bool| if ru_side { x_ru - pad / 2 } else { pad / 2 };
                    let bar = RECT { left: 0, top: ry, right: rc.right - pad / 2, bottom: ry + lay.row_h };
                    if i == sel {
                        let mut b = bar;
                        b.left = bar_l(ru);
                        fill_round(dc, &b, sc(BAR_RADIUS), p.bar_fill);
                    } else if i as i32 == hot {
                        let mut b = bar;
                        b.left = bar_l(hot_ru);
                        fill_round(dc, &b, sc(BAR_RADIUS), p.hover);
                    }
                    // 中文侧选中：序号/词都压在青条上；俄语列两种选中侧都压着
                    let on_bar_word = i == sel && !ru;
                    let on_bar_ru = i == sel;
                    let ty = ry + sc(ROW_PAD);
                    SelectObject(dc, f_idx);
                    SetTextColor(dc, if on_bar_word { p.bar_text } else { p.faint });
                    let n: Vec<u16> = format!("{}.", i + 1).encode_utf16().collect();
                    TextOutW(dc, x_index, ty + small_idx, &n);

                    SelectObject(dc, f_text);
                    SetTextColor(dc, if on_bar_word { p.bar_text } else { p.text });
                    let word: Vec<u16> = it.word.encode_utf16().collect();
                    TextOutW(dc, x_word, ty, &word);

                    // 俄语列字体（v4.8.0 去拼音列后这行 SelectObject 仍要给下面的
                    // 俄语 TextOutW 用，不能跟拼音块一起删）
                    SelectObject(dc, f_anno);

                    // 压着青条的列一律用条上文字色（生词橙在浅色青底上对比太弱）；
                    // 非选中行的生词照旧橙色
                    // v4.9.0 多义项 + 俄语侧选中：整串 faint 打底、当前义项
                    // bar_text 覆盖（覆盖段与整串同位置同文本，点画一致）；
                    // 中文侧选中或义项 ≤1 时照旧整串一条。
                    // v4.12.0 高亮义项越出截断点时显示串滑动跟进（sense_window），
                    // 覆盖段索引 = k - a + 左 "…" 伪段，恒落在窗口内
                    if ru && i == sel && senses_of(it).len() >= 2 {
                        let k = RU_SENSE.load(Ordering::Relaxed);
                        let (a, _b, left_off, disp) = sense_window(it, k);
                        let gloss: Vec<u16> = disp.encode_utf16().collect();
                        let spans = sense_spans(dc, f_anno, &disp);
                        SetTextColor(dc, p.faint);
                        TextOutW(dc, x_ru, ty + small_anno, &gloss);
                        let si = (k - a) + (left_off as usize);
                        if let Some((piece, l, _)) = spans.get(si) {
                            SetTextColor(dc, p.bar_text);
                            let g: Vec<u16> = piece.encode_utf16().collect();
                            TextOutW(dc, x_ru + l, ty + small_anno, &g);
                        }
                    } else {
                        let gloss: Vec<u16> = gloss_of(it).encode_utf16().collect();
                        SetTextColor(dc, if on_bar_ru { p.bar_text } else if it.fresh { p.fresh } else { p.faint });
                        TextOutW(dc, x_ru, ty + small_anno, &gloss);
                    }
                }
            }

            // 右下角页码：▲▼ 2/59（只有一页时不画）。它就是"还能往下翻"的提示，
            // 没有它用户根本不知道候选不止窗口里这几个
            let pages = PAGE_TOT.load(Ordering::Relaxed);
            if pages > 1 {
                let s = format!("▲▼ {}/{}", PAGE_CUR.load(Ordering::Relaxed) + 1, pages);
                let (_, hh) = measure(dc, f_anno, "x");
                let wpx = measure(dc, f_anno, &s).0;
                // 页码装进一个小药丸（配色底 + 细描边），文字位置和老版完全一样
                let pill = RECT {
                    left: rc.right - pad - wpx - sc(PAGE_PAD_X) * 2,
                    top: rc.bottom - pad - hh - sc(ROW_PAD) / 2 - sc(PAGE_PAD_Y),
                    right: rc.right - pad,
                    bottom: rc.bottom - pad - sc(ROW_PAD) / 2 + sc(PAGE_PAD_Y),
                };
                // v4.10.0：页码药丸随配色（选中条同款底色 + 条上字色）
                fill_round(dc, &pill, sc(BAR_RADIUS), p.bar_fill);
                frame_round(dc, &pill, sc(BAR_RADIUS), p.border);
                SelectObject(dc, f_anno);
                SetTextColor(dc, p.bar_text);
                let t: Vec<u16> = s.encode_utf16().collect();
                TextOutW(dc, pill.left + sc(PAGE_PAD_X), pill.top + sc(PAGE_PAD_Y), &t);
            }

            // 卡片外描边最后画，盖在所有内容上（窗口区域是圆角的，描边跟着圆角走）
            frame_round(dc, &RECT { left: 0, top: 0, right: rc.right, bottom: rc.bottom }, sc(WIN_RADIUS) * 2, p.border);

            // 注意：f_text / f_anno / f_idx 是缓存的字体对象，这里不能删
            let _ = (f_text, f_anno, f_idx);
            // 内存帧一次上屏，然后释放临时 GDI 对象（成对创建/删除）
            let _ = BitBlt(wdc, 0, 0, rc.right, rc.bottom, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old_bmp);
            let _ = DeleteObject(bmp);
            let _ = DeleteDC(mem);
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        // 悬停高亮 + 手型光标（v4.7.0）：只改视觉，不碰选中/提交。
        // 悬停行用 hit_test 同一套几何，画的和点的一致（v4.5.0 教训）。
        WM_MOUSEMOVE => {
            let x = (l.0 & 0xFFFF) as i16 as i32;
            let y = ((l.0 >> 16) & 0xFFFF) as i16 as i32;
            let (nr, nru) = match hover_at(x, y) {
                Some((i, ru)) => (i as i32, ru),
                None => (-1, false),
            };
            if nr != HOT_ROW.load(Ordering::Relaxed) || nru != HOT_RU.load(Ordering::Relaxed) {
                HOT_ROW.store(nr, Ordering::Relaxed);
                HOT_RU.store(nru, Ordering::Relaxed);
                // FALSE = 不擦背景只重画，防闪
                let _ = InvalidateRect(h, None, FALSE);
            }
            // 只挂一次 MouseLeave 追踪（TRACKED 防重复挂）。而且只有光标真在
            // 客户区里才挂：光标本来在窗外时（比如台架 PostMessage 模拟的
            // WM_MOUSEMOVE），TrackMouseEvent 会立刻回发 WM_MOUSELEAVE，
            // 悬停刚设上就被清掉。光标在窗外时由本消息自己负责清悬停。
            if !TRACKED.load(Ordering::Relaxed) {
                let mut cp = POINT::default();
                if GetCursorPos(&mut cp).is_ok() && ScreenToClient(h, &mut cp).as_bool() {
                    let mut cr = RECT::default();
                    if GetClientRect(h, &mut cr).is_ok()
                        && cp.x >= 0 && cp.y >= 0 && cp.x < cr.right && cp.y < cr.bottom
                    {
                        TRACKED.store(true, Ordering::Relaxed);
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            dwHoverTime: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                    }
                }
            }
            LRESULT(0)
        }
        // windows-rs 0.52 的 WM_MOUSELEAVE 是复合常量表达式，不能当 match 模式：
        // rustc 会把它当通配臂、把后面所有臂判成不可达直接从二进制里删掉（v4.6.0 大坑）。
        // 这里用字面量 0x02A3（= WM_MOUSELEAVE）。
        0x02A3 => {
            HOT_ROW.store(-1, Ordering::Relaxed);
            HOT_RU.store(false, Ordering::Relaxed);
            TRACKED.store(false, Ordering::Relaxed);
            let _ = InvalidateRect(h, None, FALSE);
            LRESULT(0)
        }
        WM_SETCURSOR => {
            // 悬停在候选行上时给手型光标
            if ((l.0 & 0xFFFF) as u16 as u32) == HTCLIENT && HOT_ROW.load(Ordering::Relaxed) >= 0 {
                if let Ok(cur) = LoadCursorW(None, IDC_HAND) {
                    let _ = SetCursor(cur);
                }
                LRESULT(1)
            } else {
                DefWindowProcW(h, msg, w, l)
            }
        }
        // 鼠标点候选直接上屏：点哪条选哪条；竖排点俄语列＝选中俄语侧。
        // 然后合成一次回车，走和真键盘完全一样的 TSF 提交路径 —— 自学习、
        // 逐字/整句翻译、句子缓冲一个不落，不另开一条提交逻辑。
        WM_LBUTTONDOWN => {
            // 客户区坐标：l 低 16 位是 x、高 16 位是 y（有符号）
            let x = (l.0 as i16) as i32;
            let y = ((l.0 >> 16) as i16) as i32;
            if let Some((i, ru)) = hit_test(x, y) {
                select(i);
                set_ru_sel(ru && !MIRROR.load(Ordering::Relaxed) && !crate::settings::horizontal());
                // 点俄语列时记下点中的义项（v4.9.0）：必须先 set_ru_sel 再 store，
                // 顺序承重 —— set_ru_sel 内部会归零，先 store 会被抹掉
                if ru && !crate::settings::horizontal() {
                    RU_SENSE.store(sense_at(i, x), Ordering::Relaxed);
                }
                click_commit();
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(h, msg, w, l),
    }
}

/// 合成一次回车（按下+抬起）：候选窗点选后触发提交。
/// 候选窗是 WS_EX_NOACTIVATE，点它不抢焦点，回车照旧落回宿主应用，
/// 由 TSF 正常接管 —— 和用户手按回车一模一样。
unsafe fn click_commit() {
    let mut down = INPUT::default();
    down.r#type = INPUT_KEYBOARD;
    down.Anonymous.ki.wVk = VK_RETURN;
    let mut up = INPUT::default();
    up.r#type = INPUT_KEYBOARD;
    up.Anonymous.ki.wVk = VK_RETURN;
    up.Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
    let ins = [down, up];
    let _ = SendInput(&ins, std::mem::size_of::<INPUT>() as i32);
}

pub unsafe fn init() {
    if alive() { return; }
    // 句柄已经失效（建窗线程没了）：清掉重新建
    if WND.load(Ordering::Relaxed) != 0 { set_hwnd(HWND(0)); }
    detect_theme();
    let hinst = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
    let cls: Vec<u16> = "PangyiCandModern\0".encode_utf16().collect();
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc_cand),
        lpszClassName: PCWSTR(cls.as_ptr()),
        hInstance: hinst.into(),
        // 背景全部由 WM_PAINT 自己画；类背景给空刷子，再吃掉 WM_ERASEBKGND，避免闪白
        hbrBackground: HBRUSH(0),
        ..Default::default()
    };
    // 同一个进程里重复注册会失败，无所谓，类已经在了
    let _ = RegisterClassW(&wc);
    let title: Vec<u16> = "旁译候选\0".encode_utf16().collect();
    let h = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
        PCWSTR(cls.as_ptr()), PCWSTR(title.as_ptr()), WS_POPUP,
        0, 0, sc(400), sc(40), None, None, hinst, None);
    set_hwnd(h);
}

pub unsafe fn set_items(items: Vec<Item>) {
    { let mut g = ITEMS.lock().unwrap(); *g = items; }
    SEL.store(0, Ordering::Relaxed);
    // 新一组候选重新从中文侧开始（上次 ←→ 选中的俄语侧不再沿用）
    RU_SEL.store(false, Ordering::Relaxed);
    RU_SENSE.store(0, Ordering::Relaxed);
    // 悬停状态跟着清掉（行数可能变了，旧行号没意义）
    HOT_ROW.store(-1, Ordering::Relaxed);
    HOT_RU.store(false, Ordering::Relaxed);
    // 数据变了立即重画：翻页键（PageDown/-/=）只走 set_items/set_page，
    // 以前不重画，窗口要等别的重绘触发才更新（v4.7.0 修）
    if alive() { let _ = InvalidateRect(hwnd(), None, TRUE); }
}

/// 记下页码（画右下角的「▲▼ n/总」）。cur 是 0 起的页号。
pub unsafe fn set_page(cur: usize, total: usize) {
    PAGE_CUR.store(cur, Ordering::Relaxed);
    PAGE_TOT.store(total.max(1), Ordering::Relaxed);
    if alive() { let _ = InvalidateRect(hwnd(), None, TRUE); }
}

/// 给测试台架用：当前页号和总页数
pub unsafe fn page_info() -> (usize, usize) {
    (PAGE_CUR.load(Ordering::Relaxed), PAGE_TOT.load(Ordering::Relaxed))
}

pub unsafe fn set_preedit(s: &str) {
    let mut preedit = PREEDIT.lock().unwrap();
    if *preedit != s {
        clear_add_feedback(hwnd());
        *preedit = s.to_string();
    }
}

unsafe fn clear_add_feedback(h: HWND) {
    ADD_SERIAL.fetch_add(1, Ordering::Relaxed);
    if ADD_FEEDBACK.swap(0, Ordering::Relaxed) != 0 && h.0 != 0 {
        let _ = KillTimer(h, ADD_FEEDBACK_TIMER);
    }
}

unsafe fn set_add_feedback(h: HWND, feedback: isize) {
    ADD_FEEDBACK.store(feedback, Ordering::Relaxed);
    SetTimer(h, ADD_FEEDBACK_TIMER, 1800, None);
    let _ = InvalidateRect(h, None, FALSE);
}

pub(crate) unsafe fn quick_add(candidate: crate::quick_add::Candidate) {
    quick_add_for(candidate, false);
}

pub(crate) unsafe fn quick_add_for(candidate: crate::quick_add::Candidate, mirror: bool) {
    let h = hwnd();
    let serial = ADD_SERIAL.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    if !crate::quick_add::start(h, serial, candidate, mirror) {
        set_add_feedback(h, crate::quick_add::Feedback::Busy as isize);
    }
}

pub unsafe fn set_sentence(s: Option<String>) { *SENTENCE.lock().unwrap() = s; }

/// 蓝条现在选中哪一侧（true = 俄语侧）。提交路径据此决定上屏中文还是俄语。
pub fn ru_sel() -> bool {
    RU_SEL.load(Ordering::Relaxed)
}

/// ←/→ 切换选中侧：青条从整行挪到俄语那一列（或挪回来），触发重画。
/// 切侧同时把义项选择归零（v4.9.0：点选路径会在调完本函数后再存点击到的义项，
/// 顺序承重 —— RU_SENSE 的 store 必须放在 set_ru_sel 之后，否则被这里抹掉）。
pub unsafe fn set_ru_sel(v: bool) {
    RU_SEL.store(v, Ordering::Relaxed);
    RU_SENSE.store(0, Ordering::Relaxed);
    if alive() { let _ = InvalidateRect(hwnd(), None, TRUE); }
}

/// 竖排几何（和 WM_PAINT 同一套算法）：首行 y、行高、词列 x、俄语列 x。
/// 顶行（拼音 / ☁ 提示）占多高就先加多高，这样点击和画的位置对得上。
unsafe fn v_geom(dc: HDC) -> Option<(i32, i32, i32, i32, Layout)> {
    let items = ITEMS.lock().unwrap();
    if items.is_empty() { return None; }
    let lay = compute_layout(dc, &items);
    drop(items);
    let pad = sc(PAD);
    let gap = sc(GAP);
    let mut y = pad;
    let pre = PREEDIT.lock().unwrap().clone();
    let sent = SENTENCE.lock().unwrap().clone();
    if !pre.is_empty() || sent.is_some() {
        let f_anno = font(ANNO_PX);
        let (_, ph) = measure(dc, f_anno, "x");
        y += ph + sc(ROW_PAD) * 2;
    }
    let x_word = pad + lay.index_w + gap;
    let x_ru = x_word + lay.word_w + gap;
    Some((y, lay.row_h, x_word, x_ru, lay))
}

/// 一页里真正画出来的条数：设置里的候选个数，并且数字键最多到 9。
fn visible_count(item_count: usize, limit: usize) -> usize {
    item_count.min(limit).min(9)
}

fn contains_point(rect: RECT, point: (i32, i32)) -> bool {
    point.0 >= rect.left && point.0 < rect.right && point.1 >= rect.top && point.1 < rect.bottom
}

fn clip_rect(rect: RECT, client: RECT) -> Option<RECT> {
    let clipped = RECT {
        left: rect.left.max(client.left),
        top: rect.top.max(client.top),
        right: rect.right.min(client.right),
        bottom: rect.bottom.min(client.bottom),
    };
    (clipped.left < clipped.right && clipped.top < clipped.bottom).then_some(clipped)
}

/// 页脚盖住的那一截不能当候选点。bottom 用 saturating，负坐标工作区也不会下溢。
fn exclude_footer(client: RECT, footer_space: i32) -> RECT {
    RECT {
        bottom: client.bottom.saturating_sub(footer_space.max(0)).max(client.top),
        ..client
    }
}

/// 横排第 index 条的点击矩形。widths 是每条实测宽度，不是整列均分。
fn horizontal_item_rect(
    index: usize,
    widths: &[i32],
    origin: (i32, i32),
    row_h: i32,
    spacing: (i32, i32),
) -> Option<RECT> {
    let width = *widths.get(index)?;
    if width <= 0 || row_h <= 0 {
        return None;
    }
    let (gap, inset) = spacing;
    let x = widths[..index]
        .iter()
        .fold(origin.0, |x, width| x.saturating_add(*width).saturating_add(gap));
    Some(RECT {
        left: x.saturating_sub(inset),
        top: origin.1,
        right: x.saturating_add(width).saturating_add(inset),
        bottom: origin.1.saturating_add(row_h),
    })
}

fn horizontal_hit(
    point: (i32, i32),
    widths: &[i32],
    origin: (i32, i32),
    row_h: i32,
    spacing: (i32, i32),
) -> Option<usize> {
    (0..widths.len()).find(|&i| {
        horizontal_item_rect(i, widths, origin, row_h, spacing)
            .is_some_and(|r| contains_point(r, point))
    })
}

/// 竖排一行的中文侧或俄语侧。俄语侧宽度是这一行释义的实测宽度；
/// 空释义（gloss_w <= 0）没有俄语点击区。超出可见行数的行没有矩形。
fn vertical_item_rect(
    index: usize,
    count: usize,
    russian_side: bool,
    origin: (i32, i32),
    row_h: i32,
    gloss_w: i32,
    client: RECT,
) -> Option<RECT> {
    if index >= count || row_h <= 0 {
        return None;
    }
    let (x_ru, y0) = origin;
    let top = y0.saturating_add((index as i32).saturating_mul(row_h));
    clip_rect(
        RECT {
            left: if russian_side { x_ru } else { client.left },
            top,
            right: if russian_side {
                x_ru.saturating_add(gloss_w.max(0))
            } else {
                x_ru
            },
            bottom: top.saturating_add(row_h),
        },
        client,
    )
}

/// 页码药丸占的底边。只有一页时没有页脚。窗口被工作区裁短时，
/// 页脚画在客户区底部，会盖住本来的候选行，那一块不能上屏。
unsafe fn footer_space(dc: HDC) -> i32 {
    if PAGE_TOT.load(Ordering::Relaxed) <= 1 {
        return 0;
    }
    sc(PAD) + measure(dc, font(ANNO_PX), "x").1 + sc(ROW_PAD)
}

/// 这一行俄语列实际画出来的宽度。空释义是 0（点上去不算俄语侧）。
/// 选中行且在俄语侧时跟滑动窗走，和 WM_PAINT 同一串。
unsafe fn row_gloss_width(dc: HDC, index: usize) -> i32 {
    let disp = {
        let g = ITEMS.lock().unwrap();
        let Some(it) = g.get(index) else { return 0 };
        let k = if index == SEL.load(Ordering::Relaxed) && RU_SEL.load(Ordering::Relaxed) {
            RU_SENSE.load(Ordering::Relaxed)
        } else {
            0
        };
        sense_window(it, k).3
    };
    if disp.is_empty() {
        0
    } else {
        measure(dc, font(ANNO_PX), &disp).0
    }
}

/// 鼠标点 (x, y)（客户区坐标）落在哪一行、哪一侧：(行号, 是否俄语列)。
/// 只认可见候选和这一行实际画出的释义：窗口外、页脚、空释义、藏起来的行都不算。
/// 索引列和词列都算中文侧。横排按每条实测宽度，不把整行都当成第 0 条。
pub unsafe fn hit_test(x: i32, y: i32) -> Option<(usize, bool)> {
    let h = hwnd();
    let mut client = RECT::default();
    if GetClientRect(h, &mut client).is_err() || !contains_point(client, (x, y)) {
        return None;
    }
    let dc = GetDC(h);
    if dc.0 == 0 {
        return None;
    }
    let result = (|| {
        let client = exclude_footer(client, footer_space(dc));
        if !contains_point(client, (x, y)) {
            return None;
        }
        let (y0, row_h, _x_word, x_ru, lay) = v_geom(dc)?;
        let count = visible_count(ITEMS.lock().unwrap().len(), crate::settings::max_cands());
        if count == 0 || row_h <= 0 {
            return None;
        }
        if crate::settings::horizontal() {
            let pad = sc(PAD);
            let origin = (pad + pad / 2, y0);
            let spacing = (sc(GAP), pad / 2);
            let widths: Vec<i32> = lay.item_w.iter().take(count).copied().collect();
            let i = horizontal_hit((x, y), &widths, origin, row_h, spacing)?;
            let rect = horizontal_item_rect(i, &widths, origin, row_h, spacing)?;
            let rect = clip_rect(rect, client)?;
            return contains_point(rect, (x, y)).then_some((i, false));
        }
        let dy = y - y0;
        if dy < 0 {
            return None;
        }
        let i = (dy / row_h) as usize;
        if i >= count {
            return None;
        }
        let gloss_w = row_gloss_width(dc, i);
        for ru in [true, false] {
            if vertical_item_rect(i, count, ru, (x_ru, y0), row_h, gloss_w, client)
                .is_some_and(|rect| contains_point(rect, (x, y)))
            {
                return Some((i, ru));
            }
        }
        None
    })();
    let _ = ReleaseDC(h, dc);
    result
}

/// 悬停和点击用同一套几何（v4.5.0：画的和点的必须一致）。
unsafe fn hover_at(x: i32, y: i32) -> Option<(usize, bool)> {
    hit_test(x, y)
}

/// 第 row 行中文侧/俄语侧的可点击矩形（客户区坐标），测试台架算点击点用。
/// 和 hit_test 同一套裁剪：中心点一定落在真正能点中的区域里。
/// 空释义的俄语侧、看不见的行返回 None。
pub unsafe fn hit_rect(row: usize, ru: bool) -> Option<(i32, i32, i32, i32)> {
    let h = hwnd();
    let mut client = RECT::default();
    if GetClientRect(h, &mut client).is_err() {
        return None;
    }
    let dc = GetDC(h);
    if dc.0 == 0 {
        return None;
    }
    let result = (|| {
        let client = exclude_footer(client, footer_space(dc));
        let (y0, row_h, _x_word, x_ru, lay) = v_geom(dc)?;
        let count = visible_count(ITEMS.lock().unwrap().len(), crate::settings::max_cands());
        if crate::settings::horizontal() {
            if ru {
                return None;
            }
            let pad = sc(PAD);
            let widths: Vec<i32> = lay.item_w.iter().take(count).copied().collect();
            let r = horizontal_item_rect(row, &widths, (pad + pad / 2, y0), row_h, (sc(GAP), pad / 2))?;
            let r = clip_rect(r, client)?;
            return Some((r.left, r.top, r.right, r.bottom));
        }
        if row >= count {
            return None;
        }
        let gloss_w = row_gloss_width(dc, row);
        let r = vertical_item_rect(row, count, ru, (x_ru, y0), row_h, gloss_w, client)?;
        Some((r.left, r.top, r.right, r.bottom))
    })();
    let _ = ReleaseDC(h, dc);
    result
}

// ---- 测试台架专用导出（side_e2e 用 GetProcAddress 拿，不挂在正常 API 上）----

/// 候选窗句柄：台架 PostMessage 鼠标点击用
#[no_mangle]
pub unsafe extern "system" fn cand_hwnd_export() -> isize {
    hwnd().0
}

/// 第 row 行中文侧(ru=0)/俄语侧(ru=1)的可点击矩形写进 out[4] = l,t,r,b
#[no_mangle]
pub unsafe extern "system" fn cand_hit_rect_export(row: u32, ru: u32, out: *mut i32) -> u32 {
    if out.is_null() { return 0; }
    match hit_rect(row as usize, ru != 0) {
        Some((l, t, r, b)) => {
            *out.add(0) = l;
            *out.add(1) = t;
            *out.add(2) = r;
            *out.add(3) = b;
            1
        }
        None => 0,
    }
}

/// 第 row 行第 sense 个义项（**全义项序号**）的点击矩形写进 out[4] = l,t,r,b
/// （客户区坐标）。v4.9.0 台架精确点击义项用（和 WM_PAINT/sense_at 同一套
/// sense_window + sense_spans）。v4.12.0 起 sense 不在当前显示窗内（滑窗让位后）
/// 返回 0 —— 台架借此断言滑窗状态。
#[no_mangle]
pub unsafe extern "system" fn cand_sense_rect_export(row: u32, sense: u32, out: *mut i32) -> u32 {
    if out.is_null() { return 0; }
    let h = hwnd();
    let dc = GetDC(h);
    if dc.0 == 0 { return 0; }
    let r = v_geom(dc);
    let (y0, row_h, _xw, x_ru, _lay) = match r {
        Some(v) => v,
        None => { let _ = ReleaseDC(h, dc); return 0; }
    };
    let g = ITEMS.lock().unwrap();
    let Some(it) = g.get(row as usize) else {
        drop(g);
        let _ = ReleaseDC(h, dc);
        return 0;
    };
    let (a, b, left_off, disp) = sense_window(it, RU_SENSE.load(Ordering::Relaxed));
    let s = sense as usize;
    if s < a || s > b {
        drop(g);
        let _ = ReleaseDC(h, dc);
        return 0;
    }
    let spans = sense_spans(dc, font(ANNO_PX), &disp);
    drop(g);
    let _ = ReleaseDC(h, dc);
    let Some((_, l, rr)) = spans.get(s - a + (left_off as usize)) else { return 0 };
    let top = y0 + row as i32 * row_h;
    *out.add(0) = x_ru + l;
    *out.add(1) = top;
    *out.add(2) = x_ru + rr;
    *out.add(3) = top + row_h;
    1
}

/// 横排第 row 条目的悬停跨度 (l, r) 写进 out[2]（竖排没有跨度，返回 0）。
/// 台架横排悬停模拟用 —— hit_rect 是竖排几何，横排条目没有对应矩形，只能走跨度。
#[no_mangle]
pub unsafe extern "system" fn cand_span_export(row: u32, out: *mut i32) -> u32 {
    if out.is_null() { return 0; }
    let h = hwnd();
    let dc = GetDC(h);
    if dc.0 == 0 { return 0; }
    let r = v_geom(dc);
    let _ = ReleaseDC(h, dc);
    let (_y0, _row_h, _xw, _xr, lay) = match r { Some(v) => v, None => return 0 };
    match lay.hitem.get(row as usize) {
        Some((l, rr)) => {
            *out.add(0) = *l;
            *out.add(1) = *rr;
            1
        }
        None => 0,
    }
}

pub unsafe fn select(i: usize) {
    let n = ITEMS.lock().unwrap().len();
    if n > 0 {
        SEL.store(i.min(n - 1), Ordering::Relaxed);
        // 换行后俄语侧保持（↑↓ 不动侧是既有行为），义项归零（v4.9.0）；
        // 点击路径随后会存点击到的义项，覆盖这里
        RU_SENSE.store(0, Ordering::Relaxed);
        if alive() { let _ = InvalidateRect(hwnd(), None, TRUE); }
    }
}

pub unsafe fn current_index() -> usize { SEL.load(Ordering::Relaxed) }

pub unsafe fn current() -> Option<String> {
    let g = ITEMS.lock().unwrap();
    let i = SEL.load(Ordering::Relaxed);
    if g.is_empty() || i >= g.len() { None } else { Some(g[i].word.clone()) }
}

pub unsafe fn at(i: usize) -> Option<String> {
    let g = ITEMS.lock().unwrap();
    if i < g.len() { Some(g[i].word.clone()) } else { None }
}

pub unsafe fn count() -> usize { ITEMS.lock().unwrap().len() }

/// 把候选窗放进光标所在显示器的工作区。保留副屏的负坐标，避开任务栏。
/// 下方放不下就翻到光标上方；窗口比工作区还大就缩进工作区里。
fn fit_popup(anchor: (i32, i32), size: (i32, i32), work: RECT, margin: i32, above_gap: i32) -> RECT {
    let span_w = work.right.saturating_sub(work.left).max(1);
    let span_h = work.bottom.saturating_sub(work.top).max(1);
    let mx = margin.max(0).min((span_w - 1) / 2);
    let my = margin.max(0).min((span_h - 1) / 2);
    let left = work.left.saturating_add(mx);
    let top = work.top.saturating_add(my);
    let right = work.right.saturating_sub(mx).max(left.saturating_add(1));
    let bottom = work.bottom.saturating_sub(my).max(top.saturating_add(1));
    let width = size.0.max(1).min(right.saturating_sub(left).max(1));
    let height = size.1.max(1).min(bottom.saturating_sub(top).max(1));
    let x = anchor.0.clamp(left, right.saturating_sub(width).max(left));
    let y = if anchor.1.saturating_add(height) > bottom {
        anchor.1.saturating_sub(height).saturating_sub(above_gap.max(0))
    } else {
        anchor.1
    }
    .clamp(top, bottom.saturating_sub(height).max(top));
    RECT {
        left: x,
        top: y,
        right: x.saturating_add(width),
        bottom: y.saturating_add(height),
    }
}

pub unsafe fn show_at(x: i32, y: i32) {
    // 每次显示前都确认窗口还在：宿主进程换了线程、原来的窗口没了就重建一个，
    // 而不是直接 return（那会让候选窗永久消失）
    if !alive() { init(); }
    if !alive() { return; }
    let h = hwnd();
    let n = visible_count(ITEMS.lock().unwrap().len(), crate::settings::max_cands());
    if n == 0 { hide(); return; }
    let dc = GetDC(h);
    let (mut cw, mut ch) = (sc(400), sc(40));
    if dc.0 != 0 {
        let items = ITEMS.lock().unwrap();
        let lay = compute_layout(dc, &items);
        cw = lay.width;
        ch = lay.height;
        let _ = ReleaseDC(h, dc);
    }
    // SM_CXSCREEN / SM_CYSCREEN 只有主屏，副屏和负坐标会被夹到主屏甚至夹成 0。
    // 用光标所在显示器的工作区（rcWork 已经扣掉任务栏）。
    let monitor = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = if GetMonitorInfoW(monitor, &mut info).as_bool() {
        info.rcWork
    } else {
        RECT {
            left: 0,
            top: 0,
            right: GetSystemMetrics(SM_CXSCREEN).max(1),
            bottom: GetSystemMetrics(SM_CYSCREEN).max(1),
        }
    };
    let bounds = fit_popup((x, y), (cw, ch), work, sc(4), sc(30));
    let px = bounds.left;
    let py = bounds.top;
    cw = bounds.right - bounds.left;
    ch = bounds.bottom - bounds.top;
    let rgn = CreateRoundRectRgn(0, 0, cw + 1, ch + 1, sc(WIN_RADIUS) * 2, sc(WIN_RADIUS) * 2);
    let _ = SetWindowRgn(h, rgn, TRUE);
    // 只在“从隐藏变显示”的那一次抬高到置顶带的最前面（保证能盖住置顶窗口），
    // 后续按键只挪位置、不动 z 序——每次按键都抢顶层会让某些宿主丢焦点、上屏失败。
    let was_visible = IsWindowVisible(h).as_bool();
    if was_visible {
        let _ = SetWindowPos(h, HWND(0), px, py, cw, ch, SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    } else {
        let _ = SetWindowPos(h, HWND_TOPMOST, px, py, cw, ch, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    let _ = InvalidateRect(h, None, TRUE);
}

pub unsafe fn hide() {
    clear_add_feedback(hwnd());
    // 窗口可能是在鼠标下面被藏掉的（那样发不出 WM_MOUSELEAVE）：
    // 悬停状态在这里清掉，不然下次显示会闪一下残留的悬停条
    HOT_ROW.store(-1, Ordering::Relaxed);
    HOT_RU.store(false, Ordering::Relaxed);
    TRACKED.store(false, Ordering::Relaxed);
    if alive() { let _ = ShowWindow(hwnd(), SW_HIDE); }
}

#[cfg(test)]
mod geometry_tests {
    use super::*;

    fn bounds(anchor: (i32, i32), size: (i32, i32), work: RECT) -> (i32, i32, i32, i32) {
        let r = fit_popup(anchor, size, work, 4, 30);
        (r.left, r.top, r.right, r.bottom)
    }

    #[test]
    fn right_monitor_keeps_its_screen_coordinates() {
        let work = RECT { left: 1920, top: 0, right: 3840, bottom: 1040 };
        assert_eq!(bounds((2500, 100), (400, 200), work), (2500, 100, 2900, 300));
        assert_eq!(bounds((3800, 100), (400, 200), work), (3436, 100, 3836, 300));
    }

    #[test]
    fn left_monitor_preserves_negative_coordinates() {
        let work = RECT { left: -1920, top: 0, right: 0, bottom: 1040 };
        assert_eq!(bounds((-1700, 100), (400, 200), work), (-1700, 100, -1300, 300));
        assert_eq!(bounds((-100, 100), (400, 200), work), (-404, 100, -4, 300));
    }

    #[test]
    fn monitor_above_primary_preserves_negative_y() {
        let work = RECT { left: 0, top: -1200, right: 1920, bottom: -40 };
        assert_eq!(bounds((200, -1100), (400, 200), work), (200, -1100, 600, -900));
    }

    #[test]
    fn bottom_taskbar_moves_popup_above_caret() {
        let work = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        assert_eq!(bounds((200, 1000), (400, 250), work), (200, 720, 600, 970));
    }

    #[test]
    fn top_and_left_taskbars_define_the_usable_origin() {
        let work = RECT { left: 80, top: 40, right: 1920, bottom: 1080 };
        assert_eq!(bounds((5, 5), (400, 200), work), (84, 44, 484, 244));
    }

    #[test]
    fn oversized_popup_is_bounded_by_small_work_area() {
        let work = RECT { left: -800, top: -600, right: 0, bottom: 0 };
        assert_eq!(bounds((-300, -100), (2000, 1500), work), (-796, -596, -4, -4));
    }

    #[test]
    fn tiny_work_area_and_empty_size_do_not_panic() {
        let work = RECT { left: -10, top: -10, right: -9, bottom: -9 };
        assert_eq!(bounds((0, 0), (0, 0), work), (-10, -10, -9, -9));
    }

    #[test]
    fn horizontal_clicks_select_the_candidate_under_the_pointer() {
        let widths = [80, 120, 60];
        for (point, expected) in [((12, 35), 0), ((150, 35), 1), ((260, 35), 2)] {
            assert_eq!(horizontal_hit(point, &widths, (12, 30), 24, (8, 4)), Some(expected));
        }
    }

    #[test]
    fn horizontal_header_annotation_and_outer_padding_are_not_candidates() {
        for point in [(12, 29), (12, 54), (7, 35), (292, 35), (-1, 35)] {
            assert_eq!(horizontal_hit(point, &[80, 120, 60], (12, 30), 24, (8, 4)), None);
        }
    }

    #[test]
    fn horizontal_shared_edge_belongs_to_the_next_candidate() {
        assert_eq!(horizontal_hit((95, 35), &[80, 120], (12, 30), 24, (8, 4)), Some(0));
        assert_eq!(horizontal_hit((96, 35), &[80, 120], (12, 30), 24, (8, 4)), Some(1));
    }

    #[test]
    fn horizontal_hit_rect_matches_the_painted_candidate_extent() {
        let r = horizontal_item_rect(1, &[80, 120, 60], (12, 30), 24, (8, 4)).unwrap();
        assert_eq!((r.left, r.top, r.right, r.bottom), (96, 30, 224, 54));
        assert!(horizontal_item_rect(3, &[80, 120, 60], (12, 30), 24, (8, 4)).is_none());
    }

    #[test]
    fn visible_candidates_respect_page_setting_and_digit_limit() {
        for (items, limit, expected) in [(0, 9, 0), (9, 3, 3), (2, 7, 2), (12, 20, 9)] {
            assert_eq!(visible_count(items, limit), expected);
        }
    }

    #[test]
    fn clipped_horizontal_rect_excludes_invisible_candidates() {
        let client = RECT { left: 0, top: 0, right: 150, bottom: 80 };
        let second = horizontal_item_rect(1, &[80, 120, 60], (12, 30), 24, (8, 4)).unwrap();
        let second = clip_rect(second, client).unwrap();
        assert_eq!((second.left, second.top, second.right, second.bottom), (96, 30, 150, 54));
        assert!(contains_point(second, (149, 53)));
        assert!(!contains_point(second, (150, 53)));
        let third = horizontal_item_rect(2, &[80, 120, 60], (12, 30), 24, (8, 4)).unwrap();
        assert!(clip_rect(third, client).is_none());
    }

    #[test]
    fn short_gloss_target_matches_its_visible_width() {
        let client = RECT { left: 0, top: 0, right: 132, bottom: 80 };
        let r = vertical_item_rect(0, 3, true, (100, 30), 24, 18, client).unwrap();
        assert_eq!((r.left, r.top, r.right, r.bottom), (100, 30, 118, 54));
        assert!(contains_point(r, (100, 30)));
        assert!(contains_point(r, (117, 53)));
        for point in [(99, 40), (118, 40), (110, 54)] {
            assert!(!contains_point(r, point));
        }
    }

    #[test]
    fn empty_gloss_has_no_russian_target_and_hidden_rows_have_no_target() {
        let client = RECT { left: 0, top: 0, right: 132, bottom: 200 };
        assert!(vertical_item_rect(0, 3, true, (100, 30), 24, 0, client).is_none());
        let chinese = vertical_item_rect(0, 3, false, (100, 30), 24, 0, client).unwrap();
        assert!(contains_point(chinese, (5, 40)));
        assert!(!contains_point(chinese, (100, 40)));
        for ru in [false, true] {
            assert!(vertical_item_rect(3, 3, ru, (100, 30), 24, 18, client).is_none());
        }
    }

    #[test]
    fn clipped_vertical_rectangles_preserve_side_boundary() {
        let client = RECT { left: 0, top: 0, right: 105, bottom: 43 };
        let chinese = vertical_item_rect(0, 3, false, (100, 30), 24, 18, client).unwrap();
        let russian = vertical_item_rect(0, 3, true, (100, 30), 24, 18, client).unwrap();
        assert_eq!((chinese.left, chinese.top, chinese.right, chinese.bottom), (0, 30, 100, 43));
        assert_eq!((russian.left, russian.top, russian.right, russian.bottom), (100, 30, 105, 43));
        assert!(!contains_point(chinese, (100, 40)));
        assert!(contains_point(russian, (100, 40)));
        assert!(!contains_point(russian, (105, 40)));
        assert!(vertical_item_rect(1, 3, false, (100, 30), 24, 18, client).is_none());
    }

    #[test]
    fn clipped_popup_footer_cannot_commit_the_candidate_beneath_it() {
        let client = RECT { left: 0, top: 0, right: 160, bottom: 70 };
        let candidates = exclude_footer(client, 24);
        assert_eq!(candidates.bottom, 46);
        assert!(contains_point(client, (30, 50)));
        assert!(!contains_point(candidates, (30, 50)));
        let vertical = vertical_item_rect(0, 3, false, (100, 30), 24, 18, candidates).unwrap();
        let horizontal = horizontal_item_rect(0, &[80], (12, 30), 24, (8, 4)).unwrap();
        let horizontal = clip_rect(horizontal, candidates).unwrap();
        for rect in [vertical, horizontal] {
            assert_eq!(rect.bottom, 46);
            assert!(contains_point(rect, (30, 45)));
            assert!(!contains_point(rect, (30, 46)));
        }
    }

    #[test]
    fn selected_row_gloss_is_not_the_other_reading() {
        let _guard = crate::lock_state();
        unsafe {
            set_items(vec![
                Item { word: "重".into(), ru: "повторять".into(), fresh: false },
                Item { word: "重".into(), ru: "тяжёлый".into(), fresh: false },
            ]);
            select(1);
            set_ru_sel(true);
            assert_eq!(ru_commit_for("重").as_deref(), Some("тяжёлый"));
            // 空释义不能借上一行的读音。
            set_items(vec![
                Item { word: "重".into(), ru: "повторять".into(), fresh: false },
                Item { word: "重".into(), ru: String::new(), fresh: false },
            ]);
            select(1);
            set_ru_sel(true);
            assert_eq!(ru_commit_for("重"), None);
            set_items(vec![Item {
                word: "重".into(),
                ru: "повторять | тяжёлый".into(),
                fresh: false,
            }]);
            set_ru_sel(true);
            assert_eq!(ru_commit_for("重").as_deref(), Some("повторять"));
            ru_sense_next();
            assert_eq!(ru_commit_for("重").as_deref(), Some("тяжёлый"));
            set_items(Vec::new());
        }
    }
}
