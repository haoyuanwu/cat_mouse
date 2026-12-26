//! A normal, non-modal Win32 settings window. Its DIB, fonts and preview
//! surfaces are allocated only while it is visible.
use super::super::settings::{Align, Input, Key, Page, CLOSE, HEIGHT, QUICK_MENU, WIDTH};
use super::*;

const NAME: &str = "Mewstep.Desktop.Settings.1";
const TITLE: &str = "爪爪跟班 · 设置";
const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
const PREVIEW_TIMER: usize = 90;
struct State {
    page: Page,
    scale: f32,
    surface: Option<Surface>,
    fonts: Vec<(i32, bool, HFONT)>,
}
thread_local! {static STATE:RefCell<Option<State>>=const{RefCell::new(None)};}

fn rgb(col: u32) -> u32 {
    (col >> 16) | (col & 0x00ff00) | ((col & 0xff) << 16)
}
impl State {
    unsafe fn font(&mut self, size: f32, bold: bool) -> HFONT {
        let height = (size * self.scale).round().max(8.) as i32;
        if let Some(f) = self
            .fonts
            .iter()
            .find(|(pt, b, _)| *pt == height && *b == bold)
        {
            return f.2;
        }
        let h = CreateFontW(
            -height,
            0,
            0,
            0,
            if bold { 650 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            DEFAULT_PITCH as u32,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        if !h.is_null() {
            self.fonts.push((height, bold, h));
        }
        h
    }
    unsafe fn paint(&mut self, dest: HDC) {
        let draw = self.page.draw(self.scale);
        let w = draw.pixels.width();
        let h = draw.pixels.height();
        if self.surface.as_ref().is_none_or(|b| b.size != w) {
            self.surface = Surface::new_rect(w, h).ok();
        }
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        surface.copy(draw.pixels.data());
        let dc = surface.dc;
        SetBkMode(dc, TRANSPARENT as i32);
        let k = self.scale;
        for label in draw.text {
            let handle = self.font(label.size, label.bold);
            let old = if !handle.is_null() {
                SelectObject(dc, handle)
            } else {
                null_mut()
            };
            SetTextColor(dc, rgb(label.color));
            let mut rect = RECT {
                left: (label.x * k).round() as i32,
                top: ((label.y - label.size) * k).round() as i32,
                right: ((label.x + label.width) * k).round() as i32,
                bottom: ((label.y + label.size) * k).round() as i32,
            };
            let align = match label.align {
                Align::Left => DT_LEFT,
                Align::Right => DT_RIGHT,
                Align::Center => DT_CENTER,
            };
            let mut bytes = wide(&label.text);
            DrawTextW(
                dc,
                bytes.as_mut_ptr(),
                -1,
                &mut rect,
                align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            if !old.is_null() {
                SelectObject(dc, old);
            }
        }
        BitBlt(dest, 0, 0, w as i32, h as i32, dc, 0, 0, SRCCOPY);
    }
}
impl Drop for State {
    fn drop(&mut self) {
        unsafe {
            for (_, _, font) in self.fonts.drain(..) {
                DeleteObject(font);
            }
        }
    }
}
unsafe fn hide(h: HWND) {
    KillTimer(h, PREVIEW_TIMER);
    ShowWindow(h, SW_HIDE);
    STATE.with(|s| *s.borrow_mut() = None);
    pending(|q| q.refresh = true);
}
unsafe fn signal(h: HWND, cmd: u16, changed: bool, playing: bool) {
    if cmd == CLOSE {
        hide(h);
        return;
    }
    if cmd == QUICK_MENU {
        pending(|q| q.menu = true);
    } else if cmd != 0 {
        pending(|q| {
            // Dragging a slider can send many updates during one pump.
            if cmd >= OPACITY && q.options.last().is_some_and(|&id| id >= OPACITY) {
                q.options.pop();
            }
            q.options.push(cmd);
        });
    }
    if playing {
        SetTimer(h, PREVIEW_TIMER, 16, None);
    }
    if changed {
        InvalidateRect(h, null(), 0);
    }
}
unsafe fn mouse(h: HWND, kind: Input, l: LPARAM) {
    let x = (l as u16 as i16) as f32;
    let y = ((l >> 16) as u16 as i16) as f32;
    let (cmd, redraw, playing, hand) = STATE.with(|s| {
        let mut state = s.borrow_mut();
        let Some(d) = state.as_mut() else {
            return (0, false, false, false);
        };
        let (x, y) = (x / d.scale, y / d.scale);
        let (cmd, redraw) = d.page.input(kind, x, y);
        (cmd, redraw, d.page.playing(), d.page.hand(x, y))
    });
    if hand {
        SetCursor(LoadCursorW(Z, IDC_HAND));
    }
    signal(h, cmd, redraw, playing);
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => {
            hide(h);
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let playing = STATE.with(|s| {
                let mut current = s.borrow_mut();
                if let Some(state) = current.as_mut() {
                    state.paint(dc);
                    state.page.playing()
                } else {
                    false
                }
            });
            EndPaint(h, &ps);
            if !playing {
                KillTimer(h, PREVIEW_TIMER);
            }
            return 0;
        }
        WM_TIMER if w == PREVIEW_TIMER => {
            InvalidateRect(h, null(), 0);
            return 0;
        }
        WM_MOUSEMOVE => {
            let mut tracking = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut tracking);
            mouse(h, Input::Move, l);
            return 0;
        }
        0x02A3 if GetCapture() != h => {
            mouse(h, Input::Cancel, l);
            return 0;
        } // WM_MOUSELEAVE
        WM_LBUTTONDOWN => {
            SetFocus(h);
            SetCapture(h);
            mouse(h, Input::Down, l);
            return 0;
        }
        WM_LBUTTONUP => {
            mouse(h, Input::Up, l);
            if GetCapture() == h {
                ReleaseCapture();
            }
            return 0;
        }
        WM_CANCELMODE | WM_CAPTURECHANGED => {
            mouse(h, Input::Cancel, l);
            return 0;
        }
        WM_KEYDOWN => {
            let key = match w as u16 {
                VK_ESCAPE => Key::Escape,
                VK_RETURN | VK_SPACE => Key::Enter,
                VK_TAB => Key::Tab,
                VK_LEFT | VK_DOWN => Key::Back,
                VK_RIGHT | VK_UP => Key::Next,
                _ => return DefWindowProcW(h, msg, w, l),
            };
            let (cmd, playing) = STATE.with(|s| {
                let mut state = s.borrow_mut();
                let Some(view) = state.as_mut() else {
                    return (0, false);
                };
                (
                    view.page.key(key, GetKeyState(VK_SHIFT as i32) < 0),
                    view.page.playing(),
                )
            });
            signal(h, cmd, true, playing);
            return 0;
        }
        WM_DPICHANGED => {
            let to = *(l as *const RECT);
            let mon = MonitorFromRect(&to, MONITOR_DEFAULTTONEAREST);
            layout(h, mon, Some(to));
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(h, msg, w, l)
}
unsafe fn layout(h: HWND, monitor: HMONITOR, at: Option<RECT>) {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        return;
    }
    let work = info.rcWork;
    let (_, dpi) = monitor_info(monitor).unwrap_or((
        Bounds {
            left: 0.,
            top: 0.,
            right: 1024.,
            bottom: 768.,
        },
        1.,
    ));
    let sw = work.right - work.left;
    let sh = work.bottom - work.top;
    let mut frame = RECT::default();
    AdjustWindowRectExForDpi(&mut frame, STYLE, 0, 0, (dpi * 96.).round() as u32);
    let dw = frame.right - frame.left;
    let dh = frame.bottom - frame.top;
    let scale = dpi
        .min((sw - dw - 24) as f32 / WIDTH)
        .min((sh - dh - 24) as f32 / HEIGHT)
        .max(0.55);
    let w = (WIDTH * scale).round() as i32 + dw;
    let he = (HEIGHT * scale).round() as i32 + dh;
    let (x, y) = at.map_or((work.left + (sw - w) / 2, work.top + (sh - he) / 2), |p| {
        (p.left, p.top)
    });
    STATE.with(|s| {
        if let Some(state) = s.borrow_mut().as_mut() {
            state.scale = scale;
        }
    });
    SetWindowPos(
        h,
        Z,
        x.clamp(work.left, (work.right - w).max(work.left)),
        y.clamp(work.top, (work.bottom - he).max(work.top)),
        w,
        he,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
    InvalidateRect(h, null(), 0);
}

pub struct Window {
    hwnd: HWND,
}
impl Window {
    pub fn new() -> AppResult<Self> {
        unsafe {
            let module = GetModuleHandleW(null());
            let cls = wide(NAME);
            let wc = WNDCLASSW {
                hInstance: module,
                lpszClassName: cls.as_ptr(),
                lpfnWndProc: Some(procedure),
                hCursor: LoadCursorW(Z, IDC_ARROW),
                hIcon: LoadIconW(module, 1usize as *const u16),
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return Err(os_err("设置窗口注册失败"));
            }
            let hwnd = CreateWindowExW(
                0,
                cls.as_ptr(),
                wide(TITLE).as_ptr(),
                STYLE,
                0,
                0,
                1,
                1,
                Z,
                Z,
                module,
                null(),
            );
            if hwnd.is_null() {
                return Err(os_err("设置窗口创建失败"));
            }
            Ok(Self { hwnd })
        }
    }
    pub fn show(&self, stage: &Stage, p: Point) {
        unsafe {
            if IsWindowVisible(self.hwnd) == 0 {
                STATE.with(|slot| {
                    *slot.borrow_mut() = Some(State {
                        page: Page::new(stage.prefs.clone(), stage.hidden),
                        scale: 1.,
                        surface: None,
                        fonts: Vec::new(),
                    })
                });
                layout(self.hwnd, screen_at(p), None);
            }
            ShowWindow(
                self.hwnd,
                if IsIconic(self.hwnd) != 0 {
                    SW_RESTORE
                } else {
                    SW_SHOW
                },
            );
            SetForegroundWindow(self.hwnd);
            InvalidateRect(self.hwnd, null(), 0);
        }
    }
    pub fn sync(&self, stage: &Stage) {
        STATE.with(|s| {
            if let Some(state) = s.borrow_mut().as_mut() {
                state.page.sync(&stage.prefs, stage.hidden);
                unsafe {
                    InvalidateRect(self.hwnd, null(), 0);
                }
            }
        });
    }
    pub fn contains(&self, p: Point) -> bool {
        unsafe {
            if IsWindowVisible(self.hwnd) == 0 || IsIconic(self.hwnd) != 0 {
                return false;
            }
            GetCapture() == self.hwnd
                || WindowFromPoint(POINT {
                    x: p.x as i32,
                    y: p.y as i32,
                }) == self.hwnd
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        STATE.with(|s| *s.borrow_mut() = None);
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
