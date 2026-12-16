//! Opt-in, passive desktop pet on the active TSF UI thread.
mod art;
#[path = "../../../shared/turtle_config.rs"]
mod config;

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    ffi::OsStr,
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::PathBuf,
    rc::Rc,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::*,
        Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING},
        System::{
            LibraryLoader::{
                GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            },
            Threading::GetCurrentThreadId,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, ReleaseCapture, SetCapture, VK_LBUTTON, VK_RBUTTON,
            },
            WindowsAndMessaging::*,
        },
    },
};

const CLASS: PCWSTR = w!("PangyiDesktopTurtle");
const TIMER: usize = 1;
const POSITION_FILE: &str = "desktop-turtle-position.txt";
static WINDOW_THREADS: Mutex<BTreeSet<u32>> = Mutex::new(BTreeSet::new());

thread_local! {
    static PET: RefCell<ThreadPet> = RefCell::new(ThreadPet::default());
}

#[derive(Default)]
struct ThreadPet {
    users: usize,
    window: Option<Window>,
}

#[derive(Default)]
pub(super) struct Host(Cell<bool>);

impl Host {
    pub(super) fn start(&self) {
        if self.0.replace(true) {
            return;
        }
        PET.with_borrow_mut(|pet| {
            pet.users += 1;
            if pet.window.is_none() {
                pet.window = Window::new();
                if pet.window.is_none() {
                    crate::log("桌宠窗口初始化失败");
                }
            }
        });
    }

    pub(super) fn stop(&self) {
        if !self.0.replace(false) {
            return;
        }
        let _ = PET.try_with(|pet| {
            let window = {
                let mut pet = pet.borrow_mut();
                pet.users -= 1;
                if pet.users == 0 {
                    pet.window.take()
                } else {
                    None
                }
            };
            drop(window);
        });
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The only composition information received by the pet (pinyin is ASCII).
pub(super) fn composition_length(length: usize) {
    let _ = PET.try_with(|pet| {
        let Ok(pet) = pet.try_borrow() else { return };
        if let Some(window) = &pet.window {
            if let Ok(mut state) = window.state.try_borrow_mut() {
                let target = art::target(length);
                if state.target != target {
                    state.target = target;
                    if state.visible {
                        unsafe {
                            state.interval(window.hwnd, 16);
                        }
                    }
                }
            }
        }
    });
}

struct Window {
    hwnd: HWND,
    instance: HINSTANCE,
    state: Rc<RefCell<State>>,
}

impl Window {
    fn new() -> Option<Self> {
        unsafe {
            let dir = PathBuf::from(crate::settings::cfg_file())
                .parent()?
                .to_owned();
            let mut module = Default::default();
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                    | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                PCWSTR(window_proc as *const () as *const u16),
                &mut module,
            )
            .ok()?;
            let instance = HINSTANCE(module.0);
            let mut threads = WINDOW_THREADS.lock().ok()?;
            if threads.is_empty() {
                let class = WNDCLASSW {
                    hInstance: instance,
                    lpszClassName: CLASS,
                    lpfnWndProc: Some(window_proc),
                    hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
                    ..Default::default()
                };
                if RegisterClassW(&class) == 0 {
                    return None;
                }
            }
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                instance,
                None,
            );
            if hwnd.0 == 0 {
                if threads.is_empty() {
                    let _ = UnregisterClassW(CLASS, instance);
                }
                return None;
            }
            threads.insert(GetCurrentThreadId());
            drop(threads);

            let state = Rc::new(RefCell::new(State::new(dir)));
            set_userdata(hwnd, Rc::as_ptr(&state) as isize);
            let window = Self {
                hwnd,
                instance,
                state,
            };
            if SetTimer(hwnd, TIMER, 150, None) == 0 {
                return None;
            }
            Some(window)
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = KillTimer(self.hwnd, TIMER);
            set_userdata(self.hwnd, 0);
            let _ = DestroyWindow(self.hwnd);
            if let Ok(mut threads) = WINDOW_THREADS.lock() {
                threads.remove(&GetCurrentThreadId());
                if threads.is_empty() {
                    let _ = UnregisterClassW(CLASS, self.instance);
                }
            }
        }
    }
}

struct State {
    dir: PathBuf,
    enabled: bool,
    config_read: Option<Instant>,
    visible: bool,
    target: f32,
    drawn: f32,
    last_frame: Instant,
    interval_ms: u32,
    pos: (i32, i32),
    anchored: bool,
    dpi: u32,
    drag: Option<POINT>,
}

impl State {
    fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            enabled: false,
            config_read: None,
            visible: false,
            target: 0.,
            drawn: 0.,
            last_frame: Instant::now(),
            interval_ms: 150,
            pos: (0, 0),
            anchored: false,
            dpi: 96,
            drag: None,
        }
    }

    fn size(&self) -> (i32, i32) {
        let scale = |n: i32| (n * self.dpi as i32 + 48) / 96;
        (scale(art::WIDTH), scale(art::HEIGHT))
    }

    unsafe fn interval(&mut self, hwnd: HWND, ms: u32) {
        if self.interval_ms != ms && SetTimer(hwnd, TIMER, ms, None) != 0 {
            self.interval_ms = ms;
        }
    }

    unsafe fn tick(&mut self, hwnd: HWND) {
        let now = Instant::now();
        let fg = GetForegroundWindow();
        let mut gui = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        let focus = if GetGUIThreadInfo(0, &mut gui).is_ok() && gui.hwndFocus.0 != 0 {
            gui.hwndFocus
        } else {
            fg
        };
        let mut foreground_pid = 0;
        let foreground_thread = if fg.0 != 0 {
            GetWindowThreadProcessId(fg, Some(&mut foreground_pid))
        } else {
            0
        };
        let focus_thread = if focus.0 != 0 {
            GetWindowThreadProcessId(focus, None)
        } else {
            0
        };
        let focused = WINDOW_THREADS.lock().is_ok_and(|threads| {
            art::display_thread(
                foreground_pid == std::process::id(),
                foreground_thread,
                focus_thread,
                &threads,
            ) == Some(GetCurrentThreadId())
        });
        if focused
            && self
                .config_read
                .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(500))
        {
            self.enabled = std::fs::read_to_string(self.dir.join(config::ENABLE_FILE))
                .is_ok_and(|value| config::enabled(&value));
            self.config_read = Some(now);
        }
        if !focused || !self.enabled {
            if self.visible {
                let _ = ShowWindow(hwnd, SW_HIDE);
                self.visible = false;
                self.drawn = 0.;
                if self.drag.take().is_some() {
                    let _ = ReleaseCapture();
                }
            }
            self.interval(hwnd, 150);
            return;
        }

        // A non-activating window may receive limited mouse capture. Continue
        // following the pointer during an explicit drag, even outside the pet.
        if self.drag.is_some() {
            self.update_drag(hwnd);
            let button = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
                VK_LBUTTON
            } else {
                VK_RBUTTON
            };
            if GetAsyncKeyState(i32::from(button.0)) >= 0 {
                self.drag = None;
                let _ = ReleaseCapture();
                self.finish_drag(hwnd);
            }
        }

        let mut redraw = !self.visible;
        let dpi = GetDpiForWindow(fg).clamp(96, 480);
        if dpi != self.dpi && self.drag.is_none() {
            self.dpi = dpi;
            redraw = true;
        }
        let mut position_changed = false;
        if redraw && self.drag.is_none() {
            let saved = std::fs::read_to_string(self.dir.join(POSITION_FILE))
                .ok()
                .and_then(|text| art::parse_point(&text));
            self.anchored = saved.is_some();
            let area = if let Some((x, y)) = saved {
                MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST)
            } else {
                MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST)
            };
            if let Some(work) = work_area(area) {
                let new = art::home(work, self.size(), saved, (16 * self.dpi / 96) as i32);
                position_changed = new != self.pos;
                self.pos = new;
            }
        } else if !self.anchored && self.drag.is_none() {
            if let Some(work) = work_area(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST)) {
                let new = art::home(work, self.size(), None, (16 * self.dpi / 96) as i32);
                position_changed = new != self.pos;
                self.pos = new;
            }
        }
        if position_changed && !redraw {
            self.move_window(hwnd);
        }

        let target = if crate::settings::english() {
            0.
        } else {
            self.target
        };
        let dt = if self.interval_ms == 16 {
            now.duration_since(self.last_frame)
                .as_secs_f32()
                .clamp(0.001, 0.05)
        } else {
            0.016
        };
        let next = art::advance(self.drawn, target, dt);
        if redraw || next != self.drawn {
            if draw_window(hwnd, self.pos, self.size(), next) {
                self.drawn = next;
                if !self.visible {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    self.visible = true;
                }
            }
        }
        self.last_frame = now;
        self.interval(
            hwnd,
            if self.drawn != target || self.drag.is_some() {
                16
            } else {
                80
            },
        );
    }

    unsafe fn move_window(&self, hwnd: HWND) {
        let _ = SetWindowPos(
            hwnd,
            None,
            self.pos.0,
            self.pos.1,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER,
        );
    }

    unsafe fn update_drag(&mut self, hwnd: HWND) {
        let Some(last) = self.drag else { return };
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() && (pt.x != last.x || pt.y != last.y) {
            self.pos.0 += pt.x - last.x;
            self.pos.1 += pt.y - last.y;
            self.drag = Some(pt);
            self.move_window(hwnd);
        }
    }

    unsafe fn finish_drag(&mut self, hwnd: HWND) {
        if let Some(work) = work_area(MonitorFromPoint(
            POINT {
                x: self.pos.0 + self.size().0 / 2,
                y: self.pos.1 + self.size().1 / 2,
            },
            MONITOR_DEFAULTTONEAREST,
        )) {
            self.pos = art::home(work, self.size(), Some(self.pos), 0);
            self.move_window(hwnd);
        }
        if let Err(error) = save_position(&self.dir, self.pos) {
            crate::log(&format!("桌宠位置保存失败: {error}"));
        }
    }
}

unsafe fn work_area(monitor: HMONITOR) -> Option<[i32; 4]> {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(monitor, &mut info).as_bool().then(|| {
        let r = info.rcWork;
        [r.left, r.top, r.right, r.bottom]
    })
}

fn save_position(dir: &std::path::Path, (x, y): (i32, i32)) -> io::Result<()> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    std::fs::create_dir_all(dir)?;
    let temp = dir.join(format!(
        ".turtle-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let result = (|| {
        let written = writeln!(file, "{x},{y}");
        drop(file);
        written?;
        let wide = |path: &OsStr| path.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
        let from = wide(temp.as_os_str());
        let to = wide(dir.join(POSITION_FILE).as_os_str());
        unsafe {
            MoveFileExW(
                PCWSTR(from.as_ptr()),
                PCWSTR(to.as_ptr()),
                MOVEFILE_REPLACE_EXISTING,
            )
        }
        .map_err(io::Error::other)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(temp);
    }
    result
}

// UpdateLayeredWindow consumes a premultiplied BGRA buffer. Pixels with alpha zero
// pass through to windows underneath, including windows in other processes.
unsafe fn draw_window(hwnd: HWND, pos: (i32, i32), size: (i32, i32), stretch: f32) -> bool {
    let (width, height) = size;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let dc = CreateCompatibleDC(None);
    if dc.0 == 0 {
        return false;
    }
    let mut bits = std::ptr::null_mut();
    let ok = if let Ok(bitmap) = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
        let old = SelectObject(dc, bitmap);
        let painted = if old.0 != 0 && !bits.is_null() {
            let pixels =
                std::slice::from_raw_parts_mut(bits.cast::<u32>(), (width * height) as usize);
            art::draw(pixels, width, height, stretch);
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let painted = UpdateLayeredWindow(
                hwnd,
                None,
                Some(&POINT { x: pos.0, y: pos.1 }),
                Some(&SIZE {
                    cx: width,
                    cy: height,
                }),
                dc,
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
            .is_ok();
            SelectObject(dc, old);
            painted
        } else {
            false
        };
        let _ = DeleteObject(bitmap);
        painted
    } else {
        false
    };
    let _ = DeleteDC(dc);
    ok
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    let ptr = userdata(hwnd) as *const RefCell<State>;
    if !ptr.is_null() {
        // Window operations below may dispatch messages synchronously.
        Rc::increment_strong_count(ptr);
        let state = Rc::from_raw(ptr);
        if let Ok(mut state) = state.try_borrow_mut() {
            match msg {
                WM_TIMER if wparam.0 == TIMER => state.tick(hwnd),
                WM_LBUTTONDOWN => {
                    let mut pt = POINT::default();
                    if GetCursorPos(&mut pt).is_ok() {
                        SetCapture(hwnd);
                        state.drag = Some(pt);
                        state.anchored = true;
                        state.interval(hwnd, 16);
                    }
                }
                WM_MOUSEMOVE if state.drag.is_some() => state.update_drag(hwnd),
                WM_LBUTTONUP | WM_CAPTURECHANGED | WM_CANCELMODE if state.drag.take().is_some() => {
                    if msg != WM_CAPTURECHANGED {
                        let _ = ReleaseCapture();
                    }
                    state.finish_drag(hwnd);
                }
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
            return LRESULT(0);
        };
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn userdata(hwnd: HWND) -> isize {
    #[cfg(target_pointer_width = "64")]
    return GetWindowLongPtrW(hwnd, GWLP_USERDATA);
    #[cfg(target_pointer_width = "32")]
    return GetWindowLongW(hwnd, GWLP_USERDATA) as isize;
}

unsafe fn set_userdata(hwnd: HWND, value: isize) {
    #[cfg(target_pointer_width = "64")]
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, value);
    #[cfg(target_pointer_width = "32")]
    SetWindowLongW(hwnd, GWLP_USERDATA, value as i32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_position_is_replaced_and_read_from_a_unicode_path() {
        let dir = std::env::temp_dir().join(format!("旁译-桌宠-{}", std::process::id()));
        save_position(&dir, (-500, 73)).unwrap();
        let read = || art::parse_point(&std::fs::read_to_string(dir.join(POSITION_FILE)).unwrap());
        assert_eq!(read(), Some((-500, 73)));
        save_position(&dir, (840, 200)).unwrap();
        assert_eq!(read(), Some((840, 200)));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
