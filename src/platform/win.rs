//! Window ownership and all Win32 handles stay on the UI thread.
//! The optional yarn cursor replaces only OCR_NORMAL. Input is observed passively.
mod fullscreen;
mod pointer;
mod preferences;
use super::*;
use mewstep_core::{art, motion::*};
use std::{
    cell::RefCell,
    ffi::c_void,
    mem::size_of,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use tiny_skia::Pixmap;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Media::Audio::*,
    System::{
        LibraryLoader::GetModuleHandleW,
        Threading::{
            CreateWaitableTimerExW, SetWaitableTimer, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
            TIMER_ALL_ACCESS,
        },
    },
    UI::{
        HiDpi::*,
        Input::{KeyboardAndMouse::*, *},
        Shell::*,
        WindowsAndMessaging::*,
    },
};
const TRAY_MSG: u32 = WM_APP + 58;
const OPEN_MENU: u32 = WM_APP + 59;
const CLASS: &str = "Mewstep.Native.Desktop.1";
const OWNER: &str = "Mewstep.Tray.1";
const Z: HWND = null_mut();
type AppResult<T> = Result<T, String>;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn os_err(what: &str) -> String {
    format!("{what} · {}", std::io::Error::last_os_error())
}
pub fn error(msg: &str) {
    unsafe {
        MessageBoxW(
            Z,
            wide(msg).as_ptr(),
            wide(APP_NAME).as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
}
fn open_studio() {
    match super::studio_path() {
        Ok(path) => unsafe {
            let p = wide(&path.to_string_lossy());
            let result = ShellExecuteW(
                Z,
                wide("open").as_ptr(),
                p.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
            if result as isize <= 32 {
                error("未能打开游乐场，请在浏览器中打开 Mewstep.html。");
            }
        },
        Err(e) => error(&e),
    }
}
fn cursor() -> Option<Point> {
    let mut p = POINT::default();
    (unsafe { GetCursorPos(&mut p) } != 0).then_some(pt(p.x as f32, p.y as f32))
}
fn message_point(packed: u32) -> Point {
    pt(
        (packed as u16 as i16) as f32,
        ((packed >> 16) as u16 as i16) as f32,
    )
}
fn screen_at(p: Point) -> HMONITOR {
    unsafe {
        MonitorFromPoint(
            POINT {
                x: p.x as i32,
                y: p.y as i32,
            },
            MONITOR_DEFAULTTONEAREST,
        )
    }
}
fn monitor_info(h: HMONITOR) -> AppResult<(Bounds, f32)> {
    let mut mon = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(h, &mut mon) } == 0 {
        return Err(os_err("读取显示器信息失败"));
    }
    let r = mon.rcMonitor;
    let (mut x, mut y) = (96u32, 96u32);
    unsafe {
        GetDpiForMonitor(h, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    Ok((
        Bounds {
            left: r.left as f32,
            top: r.top as f32,
            right: r.right as f32,
            bottom: r.bottom as f32,
        },
        (x as f32 / 96.).clamp(1., 4.),
    ))
}
fn buttons_down() -> [bool; 3] {
    [VK_LBUTTON, VK_MBUTTON, VK_RBUTTON].map(|key| unsafe { GetAsyncKeyState(key as i32) < 0 })
}
fn media_down() -> [bool; 3] {
    [VK_VOLUME_UP, VK_VOLUME_DOWN, VK_VOLUME_MUTE]
        .map(|key| unsafe { GetAsyncKeyState(key as i32) < 0 })
}

#[derive(Default)]
struct Pending {
    options: Vec<u16>,
    open_settings: bool,
    menu: bool,
    exit: bool,
    refresh: bool,
    taskbar: bool,
    moved: bool,
    grab: Option<Point>,
    cancel_grab: bool,
    release: bool,
    buttons: Vec<(u8, Point)>,
    wheel: i32,
    wheel_x: i32,
    hide_toy: bool,
}
thread_local! {
    static PENDING:RefCell<Pending>=RefCell::default();
    static TASKBAR:u32=unsafe{RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())};
}
fn pending(f: impl FnOnce(&mut Pending)) {
    PENDING.with(|p| f(&mut p.borrow_mut()));
}
fn take_pending() -> Pending {
    PENDING.with(RefCell::take)
}
unsafe fn receive_mouse(lp: LPARAM) {
    let mut raw = RAWINPUT::default();
    let mut n = size_of::<RAWINPUT>() as u32;
    let read = GetRawInputData(
        lp as HRAWINPUT,
        RID_INPUT,
        (&mut raw as *mut RAWINPUT).cast(),
        &mut n,
        size_of::<RAWINPUTHEADER>() as u32,
    );
    if read == u32::MAX
        || read < size_of::<RAWINPUTHEADER>() as u32
        || raw.header.dwType != RIM_TYPEMOUSE
    {
        return;
    }
    let m = raw.data.mouse;
    let data = m.Anonymous.Anonymous;
    let flags = data.usButtonFlags as u32;
    pending(|q| {
        q.moved |= m.lLastX != 0 || m.lLastY != 0;
        // Preserve the order and location when a down and up arrive in one
        // message pump. Code 3 is a release of the primary button.
        let mask = RI_MOUSE_LEFT_BUTTON_DOWN
            | RI_MOUSE_RIGHT_BUTTON_DOWN
            | RI_MOUSE_MIDDLE_BUTTON_DOWN
            | RI_MOUSE_LEFT_BUTTON_UP;
        if flags & mask != 0 {
            let location = message_point(GetMessagePos());
            for (bit, key) in [
                (RI_MOUSE_LEFT_BUTTON_DOWN, 0),
                (RI_MOUSE_RIGHT_BUTTON_DOWN, 2),
                (RI_MOUSE_MIDDLE_BUTTON_DOWN, 1),
                (RI_MOUSE_LEFT_BUTTON_UP, 3),
            ] {
                if flags & bit != 0 {
                    q.buttons.push((key, location));
                }
            }
        }
        if flags & RI_MOUSE_WHEEL != 0 {
            q.wheel = q.wheel.saturating_add(data.usButtonData as i16 as i32);
        }
        if flags & RI_MOUSE_HWHEEL != 0 {
            q.wheel_x = q.wheel_x.saturating_add(data.usButtonData as i16 as i32);
        }
        if flags & RI_MOUSE_LEFT_BUTTON_UP != 0 {
            q.release = true;
        }
    });
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        TRAY_MSG => {
            if lp as u32 == WM_LBUTTONUP {
                pending(|q| q.open_settings = true);
            }
            if matches!(lp as u32, WM_RBUTTONUP | WM_CONTEXTMENU) {
                pending(|q| q.menu = true);
            }
            return 0;
        }
        OPEN_MENU => {
            pending(|q| q.open_settings = true);
            return 0;
        }
        WM_INPUT => receive_mouse(lp),
        WM_CLOSE => {
            pending(|q| q.exit = true);
            return 0;
        }
        WM_ENDSESSION if wp != 0 => pending(|q| q.exit = true),
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => pending(|q| q.refresh = true),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
        WM_NCHITTEST => {
            let flags = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            if flags & (WS_EX_LAYERED | WS_EX_TRANSPARENT) == WS_EX_LAYERED {
                // Keep the padding, trailing thread and shadow click-through.
                let mut rect = RECT::default();
                if GetWindowRect(hwnd, &mut rect) != 0 {
                    let c = pt(
                        (rect.left + rect.right) as f32 * 0.5,
                        (rect.top + rect.bottom) as f32 * 0.5,
                    );
                    let radius = (rect.right - rect.left) as f32 / YARN_CANVAS;
                    if (message_point(lp as u32) - c).len() > radius * 1.04 {
                        return HTTRANSPARENT as isize;
                    }
                }
            }
        }
        WM_LBUTTONDOWN => {
            let p = message_point(GetMessagePos());
            SetCapture(hwnd);
            pending(|q| q.grab = Some(p));
            return 0;
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            pending(|q| q.release = true);
            return 0;
        }
        WM_CANCELMODE => pending(|q| q.cancel_grab = true),
        WM_RBUTTONDOWN => {
            pending(|q| q.hide_toy = true);
            return 0;
        }
        _ if msg >= 0xC000 && TASKBAR.with(|&m| m == msg) => pending(|q| q.taskbar = true),
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}
fn window(title: &str, ex: u32) -> AppResult<HWND> {
    let hwnd = unsafe {
        CreateWindowExW(
            ex,
            wide(CLASS).as_ptr(),
            wide(title).as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            Z,
            Z,
            GetModuleHandleW(null()),
            null(),
        )
    };
    if hwnd.is_null() {
        Err(os_err("创建原生窗口失败"))
    } else {
        Ok(hwnd)
    }
}
struct Surface {
    dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    size: u32,
    height: u32,
}
impl Surface {
    fn new(size: u32) -> AppResult<Self> {
        Self::new_rect(size, size)
    }
    fn new_rect(size: u32, height: u32) -> AppResult<Self> {
        unsafe {
            let dc = CreateCompatibleDC(Z);
            if dc.is_null() {
                return Err(os_err("创建绘图环境失败"));
            }
            let mut bitmap = BITMAPINFO::default();
            bitmap.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(height as i32),
                biBitCount: 32,
                biPlanes: 1,
                biCompression: BI_RGB,
                ..Default::default()
            };
            let mut memory: *mut c_void = null_mut();
            let bmp = CreateDIBSection(dc, &bitmap, DIB_RGB_COLORS, &mut memory, Z, 0);
            if bmp.is_null() || memory.is_null() {
                DeleteDC(dc);
                return Err(os_err("创建透明贴图失败"));
            }
            let old = SelectObject(dc, bmp);
            Ok(Self {
                dc,
                bmp,
                old,
                bits: memory.cast(),
                size,
                height,
            })
        }
    }
    fn copy(&mut self, rgba: &[u8]) {
        let n = (self.size * self.height * 4) as usize;
        assert_eq!(n, rgba.len());
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, n) };
        for (s, t) in rgba.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            t.copy_from_slice(&[s[2], s[1], s[0], s[3]]);
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
struct Layer {
    hwnd: HWND,
    surface: Surface,
    shown: bool,
    at: (i32, i32),
    alpha: u8,
}
impl Layer {
    fn new(transparent: bool) -> AppResult<Self> {
        let surface = Surface::new(32)?;
        let flags = WS_EX_LAYERED
            | WS_EX_NOACTIVATE
            | WS_EX_TOOLWINDOW
            | WS_EX_TOPMOST
            | if transparent { WS_EX_TRANSPARENT } else { 0 };
        let hwnd = window(
            if transparent {
                "Mewstep.Cat"
            } else {
                "Mewstep.Yarn"
            },
            flags,
        )?;
        Ok(Self {
            hwnd,
            surface,
            shown: false,
            at: (0, 0),
            alpha: 255,
        })
    }
    fn hide(&mut self) {
        if self.shown {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
            self.shown = false;
        }
    }
    fn present(&mut self, center: Point, px: u32, rgba: Option<&[u8]>, alpha: u8) -> AppResult<()> {
        let pos = POINT {
            x: (center.x - px as f32 * 0.5).round() as i32,
            y: (center.y - px as f32 * 0.5).round() as i32,
        };
        let changed = rgba.is_some() || !self.shown || self.alpha != alpha;
        if self.surface.size != px {
            self.surface = Surface::new(px)?;
        }
        if let Some(data) = rgba {
            self.surface.copy(data);
        }
        unsafe {
            if changed {
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: alpha,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                };
                let size = SIZE {
                    cx: px as i32,
                    cy: px as i32,
                };
                let origin = POINT::default();
                if UpdateLayeredWindow(
                    self.hwnd,
                    Z,
                    &pos,
                    &size,
                    self.surface.dc,
                    &origin,
                    0,
                    &blend,
                    ULW_ALPHA,
                ) == 0
                {
                    return Err(os_err("更新透明贴图失败"));
                }
            } else if self.at != (pos.x, pos.y) {
                SetWindowPos(
                    self.hwnd,
                    Z,
                    pos.x,
                    pos.y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSENDCHANGING,
                );
            }
            if !self.shown {
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                self.shown = true;
            }
        }
        self.at = (pos.x, pos.y);
        self.alpha = alpha;
        Ok(())
    }
}
impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}

struct Audio {
    bank: Vec<Vec<u8>>,
    gain: u8,
}
impl Audio {
    fn new() -> Self {
        Self {
            bank: Vec::new(),
            gain: 0,
        }
    }
    fn stop(&self) {
        unsafe {
            PlaySoundW(null(), Z, 0);
        }
    }
    fn level(&mut self, gain: u8) {
        if gain == self.gain {
            return;
        }
        self.stop();
        self.gain = gain;
        self.bank.clear();
        if gain == 0 {
            return;
        }
        // Each cat keeps its own voice pitch, matching the playground's playback rates.
        let pitch = [[0.97f32, 1.13, 1.04, 0.89], [0.94, 1.02, 1.08, 0.90]];
        for cat in 0..4usize {
            for sound in [Sound::Meow, Sound::Chirp, Sound::Pat, Sound::Purr] {
                let mut buffer = sound.data().to_vec();
                let k = pitch[usize::from(sound == Sound::Purr)][cat];
                let rate = (u32::from_le_bytes(buffer[24..28].try_into().unwrap()) as f32 * k)
                    .round() as u32;
                buffer[24..28].copy_from_slice(&rate.to_le_bytes());
                for chunk in buffer[44..].chunks_exact_mut(2) {
                    let orig = i16::from_le_bytes([chunk[0], chunk[1]]);
                    chunk.copy_from_slice(
                        &((i32::from(orig) * i32::from(gain) / 100) as i16).to_le_bytes(),
                    );
                }
                self.bank.push(buffer);
            }
        }
    }
    fn play(&self, cue: Sound, cat: u8) {
        if let Some(data) = self
            .bank
            .get(usize::from(cat.min(3)) * 4 + cue as usize - 1)
        {
            unsafe {
                PlaySoundW(
                    data.as_ptr().cast(),
                    Z,
                    SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
                );
            }
        }
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        if self.gain > 0 {
            self.stop();
        }
    }
}
unsafe fn menu_handle(items: &[Item]) -> HMENU {
    let m = CreatePopupMenu();
    for item in items {
        match item {
            Item::Choice(id, text, on) => {
                AppendMenuW(
                    m,
                    MF_STRING | if *on { MF_CHECKED } else { 0 },
                    *id as usize,
                    wide(text).as_ptr(),
                );
            }
            Item::Divider => {
                AppendMenuW(m, MF_SEPARATOR, 0, null());
            }
            Item::Group(text, sub) => {
                AppendMenuW(m, MF_POPUP, menu_handle(sub) as usize, wide(text).as_ptr());
            }
        }
    }
    m
}
struct Tray {
    owner: HWND,
    icon: HICON,
    registered: bool,
    reading: bool,
    retry_at: Option<Instant>,
    failures: u8,
}
impl Tray {
    fn new() -> AppResult<Self> {
        let owner = window(OWNER, WS_EX_TOOLWINDOW)?;
        let png = include_bytes!("../../assets/tray.png");
        let icon = unsafe {
            CreateIconFromResourceEx(
                png.as_ptr(),
                png.len() as u32,
                1,
                0x00030000,
                32,
                32,
                LR_DEFAULTCOLOR,
            )
        };
        if icon.is_null() {
            unsafe {
                DestroyWindow(owner);
            }
            return Err(os_err("创建托盘图标失败"));
        }
        Ok(Self {
            owner,
            icon,
            registered: false,
            reading: false,
            retry_at: None,
            failures: 0,
        })
    }
    fn notify(&self, action: u32, text: &str) -> bool {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.owner,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY_MSG,
            hIcon: self.icon,
            ..Default::default()
        };
        for (i, c) in text.encode_utf16().take(127).enumerate() {
            data.szTip[i] = c;
        }
        unsafe { Shell_NotifyIconW(action, &data) != 0 }
    }
    fn show(&mut self, stage: &Stage) {
        let name = if stage.hidden {
            "已暂停"
        } else {
            CAT_NAMES[stage.prefs.cat as usize]
        };
        let text = format!("爪爪跟班 · {name}\n左键打开设置，右键快捷菜单");
        let actions = if self.registered {
            [NIM_MODIFY, NIM_ADD]
        } else {
            [NIM_ADD, NIM_MODIFY]
        };
        self.registered = actions.into_iter().any(|action| self.notify(action, &text));
        if self.registered {
            self.failures = 0;
            self.retry_at = None;
        } else {
            // The shell can restart or reject a notification during sign-in.
            // The input window, settings and desktop layers remain usable.
            let delay = 2_u64 << self.failures.min(4);
            self.failures = self.failures.saturating_add(1);
            self.retry_at = Some(Instant::now() + Duration::from_secs(delay));
        }
    }
    fn listen(&mut self, enabled: bool) {
        if self.reading == enabled {
            return;
        }
        let raw = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 2,
            dwFlags: if enabled {
                RIDEV_INPUTSINK
            } else {
                RIDEV_REMOVE
            },
            hwndTarget: if enabled { self.owner } else { Z },
        };
        if unsafe { RegisterRawInputDevices(&raw, 1, size_of::<RAWINPUTDEVICE>() as u32) } != 0 {
            self.reading = enabled;
        }
    }
    fn choose(&self, p: Point, items: &[Item]) -> u16 {
        unsafe {
            let m = menu_handle(items);
            SetForegroundWindow(self.owner);
            let cmd = TrackPopupMenu(
                m,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                p.x as i32,
                p.y as i32,
                0,
                self.owner,
                null(),
            );
            PostMessageW(self.owner, WM_NULL, 0, 0);
            DestroyMenu(m);
            cmd as u16
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        self.listen(false);
        if self.registered {
            self.notify(NIM_DELETE, "");
        }
        unsafe {
            DestroyIcon(self.icon);
            DestroyWindow(self.owner);
        }
    }
}

struct Display {
    cat: Layer,
    toy: Layer,
    cache: Cache,
    last: Option<(Frame, u32, art::Composition)>,
    ball: Pixmap,
    winding: Option<YarnFrame>,
}
impl Display {
    fn new() -> AppResult<Self> {
        Ok(Self {
            cat: Layer::new(true)?,
            toy: Layer::new(false)?,
            cache: Cache::default(),
            last: None,
            ball: Pixmap::new(48, 48).unwrap(),
            winding: None,
        })
    }
    fn hide(&mut self) {
        self.cat.hide();
        self.toy.hide();
    }
    fn draw(&mut self, s: &Stage) -> AppResult<()> {
        let f = s.pet.frame();
        let px = s.size.round() as u32;
        let scene = s.composition();
        let old_layer = self.last.map(|(_, _, scene)| scene.layer);
        let showing = !self.cat.shown || !self.toy.shown;
        let image = if self.last != Some((f, px, scene)) {
            self.last = Some((f, px, scene));
            Some(self.cache.composed(f, px, scene))
        } else {
            None
        };
        self.cat.present(s.pet.pos, px, image, s.prefs.alpha())?;
        self.draw_toy(s)?;
        // Present both before ordering: showing a layered window also raises
        // it. Explorer can create its drag image several ticks after press.
        let dragging = scene.layer == art::CatLayer::Dragging;
        let reorder = s.toy.visible && (showing || old_layer != Some(scene.layer));
        if reorder || dragging {
            let front = if scene.layer == art::CatLayer::Behind {
                self.toy.hwnd
            } else {
                self.cat.hwnd
            };
            unsafe {
                // Reassert the real window state if the shell hid a topmost
                // layer after it was presented. Never activate it or take capture.
                let reveal = dragging && IsWindowVisible(front) == 0;
                if reveal
                    || reorder
                    || old_layer != Some(scene.layer)
                    || !GetWindow(front, GW_HWNDPREV).is_null()
                {
                    SetWindowPos(
                        front,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE
                            | SWP_NOSIZE
                            | SWP_NOACTIVATE
                            | SWP_NOOWNERZORDER
                            | SWP_NOSENDCHANGING
                            | if reveal { SWP_SHOWWINDOW } else { 0 },
                    );
                }
            }
        }
        Ok(())
    }
    fn draw_toy(&mut self, s: &Stage) -> AppResult<()> {
        if !s.toy.visible {
            self.toy.hide();
            return Ok(());
        }
        let n = (s.toy_radius() * YARN_CANVAS).round() as u32;
        let ball = if self.ball.width() != n || self.winding != Some(s.toy.frame) {
            self.winding = Some(s.toy.frame);
            if self.ball.width() != n {
                self.ball = Pixmap::new(n, n).unwrap();
            }
            art::yarn(&mut self.ball, s.toy.frame);
            Some(self.ball.data())
        } else {
            None
        };
        self.toy.present(s.toy.pos, n, ball, 255)
    }
}
/// Wait on a per-process high-resolution timer and the window queue together.
/// An 8 kHz mouse must not cause an 8 kHz render loop or postpone the next tick.
struct FrameClock {
    timer: HANDLE,
    armed: Option<Instant>,
}
impl FrameClock {
    fn new() -> Self {
        let timer = unsafe {
            CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            )
        };
        Self { timer, armed: None }
    }
    fn wait(&mut self, due: Instant) {
        let remaining = due.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return;
        }
        unsafe {
            if !self.timer.is_null() && remaining < Duration::from_millis(40) {
                if self.armed != Some(due) {
                    let relative = -(remaining.as_nanos().div_ceil(100) as i64);
                    if SetWaitableTimer(self.timer, &relative, 0, None, null(), 0) != 0 {
                        self.armed = Some(due);
                    }
                }
                if self.armed == Some(due) {
                    let result = MsgWaitForMultipleObjectsEx(
                        1,
                        &self.timer,
                        50,
                        QS_ALLINPUT,
                        MWMO_INPUTAVAILABLE,
                    );
                    if result == 0 {
                        self.armed = None;
                    }
                    return;
                }
            }
            let ms = remaining.as_millis() as u32 + 1;
            MsgWaitForMultipleObjectsEx(0, null(), ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}
impl Drop for FrameClock {
    fn drop(&mut self) {
        if !self.timer.is_null() {
            unsafe {
                CloseHandle(self.timer);
            }
        }
    }
}
fn pump() -> bool {
    unsafe {
        let mut msg = MSG::default();
        for _ in 0..512 {
            if PeekMessageW(&mut msg, Z, 0, 0, PM_REMOVE) == 0 {
                break;
            }
            if msg.message == WM_QUIT {
                return false;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    true
}

fn diagnostics(path: PathBuf) -> AppResult<()> {
    let fg = unsafe { GetForegroundWindow() };
    let mut screen = Display::new()?;
    let mut s = Stage::new(Prefs::default(), pt(-5000., -5000.));
    let native = screen.cat.hwnd;
    let ex = unsafe { GetWindowLongPtrW(native, GWL_EXSTYLE) } as u32;
    let required = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW;
    if ex & required != required {
        return Err("Window style check failed".into());
    }
    for n in [32, 48, 64, 96] {
        let icon = pointer::make(n)?;
        let hot = pointer::hotspot(icon);
        unsafe {
            DestroyCursor(icon);
        }
        if hot != Some((n / 2, n / 2)) {
            return Err(format!("Cursor hotspot mismatch at {n}"));
        }
    }
    let start = Instant::now();
    let mut total = 0;
    for cat in 0..CAT_NAMES.len() {
        s.pet.cat = cat as u8;
        for c in CLIPS {
            s.pet.cue(c);
            for i in 0..3 {
                s.pet.age = c.duration() * (i as f32 + 0.25) / 3.;
                s.pet.pos = pt(-5100. + i as f32 * 12., -4950.);
                screen.draw(&s)?;
                total += 1;
            }
        }
    }
    let mut rect = RECT::default();
    unsafe {
        GetWindowRect(native, &mut rect);
    }
    if rect.right - rect.left != 112 {
        return Err("Unexpected pixel size".into());
    }
    s.size = 168.;
    s.toy.place(pt(-4820., -4800.));
    screen.draw(&s)?;
    let menu = unsafe { menu_handle(&s.menu()) };
    if menu.is_null() {
        return Err("Tray menu is empty".into());
    }
    unsafe {
        DestroyMenu(menu);
    }
    // Exercise the live motion controller, the layered window and frame timer.
    // No input is synthesized and every test window stays well outside the desktop.
    let mut clock = FrameClock::new();
    let mut p = pt(-60120., -60260.);
    s = Stage::new(Prefs::default(), p);
    s.size = 312.;
    s.scale = 2.;
    s.bounds = Bounds {
        left: -64000.,
        top: -64000.,
        right: -54000.,
        bottom: -54000.,
    };
    s.align(p);
    let mut last = Instant::now();
    let period = Duration::from_nanos(16_666_667);
    let mut due = last + period;
    let mut times = Vec::new();
    let mut drawing = Vec::new();
    for i in 0..192 {
        while Instant::now() < due {
            clock.wait(due);
            if !pump() {
                return Err("Diagnostic window closed".into());
            }
        }
        let frame = Instant::now();
        let dt = frame.duration_since(last).as_secs_f32();
        last = frame;
        if i >= 12 {
            times.push(dt * 1000.);
        }
        due += period;
        if due <= frame {
            due = frame + period;
        }
        let a = i as f32 * 0.044;
        p = pt(-60120. + 430. * a.sin(), -60260. - 210. * (2. * a).cos());
        if i == 48 {
            s.press_btn(0, p);
        }
        if i == 80 {
            s.lift_btn(p);
        }
        if (108..169).contains(&i) && i % 6 == 0 {
            s.scroll(if i < 139 { 120. } else { -120. });
        }
        let drag = (48..80).contains(&i);
        s.step(dt, p, drag);
        screen.draw(&s)?;
        if i >= 12 {
            drawing.push(frame.elapsed().as_secs_f32() * 1000.);
        }
    }
    times.sort_by(f32::total_cmp);
    drawing.sort_by(f32::total_cmp);
    let frames = times.len();
    let avg = times.iter().sum::<f32>() / frames as f32;
    let p95 = times[frames * 95 / 100];
    let p99 = times[frames * 99 / 100];
    let slow = times.iter().filter(|t| **t > 25.).count();
    let render = drawing[frames * 95 / 100];
    screen.hide();
    let _ = pump();
    let same = fg == unsafe { GetForegroundWindow() };
    let note=format!("OK frames={total} size=112 resized=168 toy=true yarn_cursor=32,48,64,96 menu=true transparent=true noactivate=true foreground_unchanged={same} elapsed_ms={}\nanimated={frames} size=312 high_resolution={} mean_ms={avg:.3} p95_ms={p95:.3} p99_ms={p99:.3} over_25_ms={slow} draw_p95_ms={render:.3} cache_bytes={}",start.elapsed().as_millis(),!clock.timer.is_null(),screen.cache.bytes());
    fs::write(path, note).map_err(|e| e.to_string())
}

pub fn run() -> AppResult<()> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--cursor-guard")) {
        pointer::watch();
        return Ok(());
    }
    let diagnostic = super::diagnostic_file();
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if diagnostic.is_none() {
            let current = FindWindowW(wide(CLASS).as_ptr(), wide(OWNER).as_ptr());
            if !current.is_null() {
                PostMessageW(current, OPEN_MENU, 0, 0);
                return Ok(());
            }
        }
        let class = wide(CLASS);
        let wc = WNDCLASSW {
            hInstance: GetModuleHandleW(null()),
            lpszClassName: class.as_ptr(),
            lpfnWndProc: Some(procedure),
            hCursor: LoadCursorW(Z, IDC_ARROW),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(os_err("注册窗口失败"));
        }
    }
    if let Some(path) = diagnostic {
        return diagnostics(path);
    }
    let mut tray = Tray::new()?;
    let mut display = Display::new()?;
    let mut audio = Audio::new();
    let mut pos = cursor().unwrap_or_else(|| pt(100., 100.));
    let mut stage = Stage::new(super::load(), pos);
    let mut pointer = pointer::Pointer::default();
    let mut screen = screen_at(pos);
    (stage.bounds, stage.scale) = monitor_info(screen)?;
    stage.size = stage.prefs.pixels(stage.scale) as f32;
    stage.align(pos);
    audio.level(stage.prefs.level());
    tray.show(&stage);
    tray.listen(true);
    let settings = preferences::Window::new()?;
    if !std::env::args_os().any(|s| s == "--background") {
        settings.show(&stage, pos);
    }
    let mut over_settings = false;
    let mut last = Instant::now();
    let mut due = last;
    let mut safety = last;
    let mut fullscreen = fullscreen::Watch::default();
    let mut ignore_held = false;
    let mut paused = false;
    let mut clock = FrameClock::new();
    let mut old_buttons = [false; 3];
    let mut old_media = [false; 3];
    while pump() {
        let q = take_pending();
        if q.exit {
            break;
        }
        if q.taskbar {
            tray.registered = false;
            tray.failures = 0;
            tray.show(&stage);
        } else if tray.retry_at.is_some_and(|t| Instant::now() >= t) {
            tray.show(&stage);
        }
        let editing = q.open_settings || !q.options.is_empty() || q.hide_toy;
        let mut force = editing
            || q.refresh
            || q.menu
            || !q.buttons.is_empty()
            || q.grab.is_some()
            || q.cancel_grab
            || q.wheel != 0
            || q.wheel_x != 0
            || q.release
            || q.hide_toy;
        let mut options = q.options;
        if q.hide_toy && stage.toy.visible {
            options.push(TOY);
        }
        if q.open_settings {
            options.push(OPEN_SETTINGS);
        }
        if q.menu {
            let id = tray.choose(cursor().unwrap_or(pos), &stage.menu());
            if take_pending().exit {
                break;
            }
            if id == EXIT {
                break;
            }
            if id != 0 {
                options.push(id);
            }
        }
        if !options.is_empty() {
            pos = cursor().unwrap_or(pos);
            let old = stage.prefs.clone();
            let hidden = stage.hidden;
            for id in options {
                match id {
                    OPEN_SETTINGS => settings.show(&stage, pos),
                    OPEN_STUDIO => open_studio(),
                    _ => stage.command(id, pos),
                }
            }
            if old != stage.prefs {
                if let Err(e) = super::save(&stage.prefs) {
                    error(&format!("设置暂时无法保存 · {e}"));
                }
                if old.cat != stage.prefs.cat {
                    display.cache.clear();
                }
            }
            if tray.registered && (old.cat != stage.prefs.cat || hidden != stage.hidden) {
                tray.show(&stage);
            }
            settings.sync(&stage);
            audio.level(stage.prefs.level());
            if stage.hidden {
                audio.stop();
            }
            safety = Instant::now();
        }
        let now = Instant::now();
        if q.moved
            && !paused
            && stage.wait_ms() > 32
            && now.duration_since(last) >= Duration::from_millis(4)
        {
            force = true;
        }
        if force || now >= due {
            let elapsed = now
                .saturating_duration_since(last)
                .as_secs_f32()
                .clamp(0.00001, 0.16);
            let point = cursor();
            let locked = point.is_none();
            if let Some(p) = point {
                pos = p;
            }
            let current = screen_at(pos);
            let refresh = current != screen || q.refresh || editing || q.menu;
            if (q.refresh || editing || q.menu) && stage.prefs.desktop_yarn && !stage.toy.held {
                if let Ok((bounds, scale)) = monitor_info(screen_at(stage.toy.pos)) {
                    stage.set_toy_screen(bounds, scale);
                }
            }
            if current != screen || q.refresh {
                if let Ok((bounds, scale)) = monitor_info(current) {
                    stage.bounds = bounds;
                    stage.scale = scale;
                    stage.size = stage.prefs.pixels(scale) as f32;
                    if current != screen {
                        stage.reset_screen(pos);
                    } else if stage.toy.held {
                        stage.set_toy_screen(bounds, scale);
                    }
                    screen = current;
                }
                safety = now;
            }
            if now >= safety {
                if let Err(e) = pointer.check() {
                    stage.prefs.yarn_cursor = false;
                    error(&e);
                }
                safety = now + Duration::from_millis(400);
            }
            // Check the physical button and queued raw input before deciding
            // to hide. The motion engine won't enter Drag until later this tick.
            let mut down = if paused { [false; 3] } else { buttons_down() };
            let new_press = q.grab.is_some() || q.buttons.iter().any(|&(key, _)| key == 0);
            ignore_held &= down[0] && !q.release && !new_press;
            let pressed = !paused
                && !locked
                && !ignore_held
                && (new_press || down[0] || stage.pet.primary_down() || stage.toy.held);
            let visibility = fullscreen.update(&stage, now, refresh, pressed);
            visibility.apply(&mut stage);
            let stop = stage.hidden || visibility.hide_cat || locked;
            let resuming = paused && !stop;
            if stop != paused {
                if stop {
                    display.hide();
                    unsafe {
                        if GetCapture() == display.toy.hwnd {
                            ReleaseCapture();
                        }
                    }
                    stage.cancel_grab();
                    audio.stop();
                } else {
                    // Do not turn a press that started inside a game into a drag.
                    down = buttons_down();
                    old_buttons = down;
                    old_media = media_down();
                    ignore_held = old_buttons[0];
                    stage.pet.reset(pos);
                    stage.align(pos);
                }
                tray.listen(!stop);
                paused = stop;
            }
            let yarn_scale =
                (!stop && stage.prefs.yarn_cursor).then(|| stage.prefs.yarn_scale(stage.scale));
            if let Err(e) = pointer.set(yarn_scale) {
                stage.prefs.yarn_cursor = false;
                error(&e);
            }
            // An external drag can pass over our settings window. Keep its
            // original owner and the raised cat until the matching release.
            let inside = !stage.pet.primary_down()
                && !stage.toy.held
                && q.grab.is_none()
                && settings.contains(pos);
            if inside != over_settings {
                if inside {
                    stage.pet.release_at(pos, true);
                    display.cat.hide();
                } else {
                    stage.pet.reset(pos);
                    stage.align(pos);
                }
                over_settings = inside;
            }
            if paused {
                due = now + Duration::from_millis(if visibility.hide_cat { 160 } else { 400 });
            } else if inside {
                stage.tick_toy(elapsed, pos);
                display.draw_toy(&stage)?;
                due = now + Duration::from_millis(if stage.toy.active() { 16 } else { 40 });
            } else {
                stage.size = stage.prefs.pixels(stage.scale) as f32;
                let mut held = down[0] && !ignore_held;
                if !resuming && !q.menu && !editing {
                    if let Some(origin) = q.grab {
                        stage.grab(origin);
                    }
                    // The native toy window and raw input can report the same
                    // button. Consume the entire gesture exactly once.
                    if stage.toy.held && q.cancel_grab {
                        stage.cancel_grab();
                        held = false;
                    } else if stage.toy.held && (q.release || (!down[0] && q.grab.is_none())) {
                        let stop = q
                            .buttons
                            .iter()
                            .rev()
                            .find(|(key, _)| *key == 3)
                            .map_or(pos, |(_, point)| *point);
                        stage.release_toy(stop, elapsed);
                        held = false;
                    } else if !stage.toy.held {
                        for &(key, location) in &q.buttons {
                            match key {
                                0 => {
                                    stage.press_btn(0, location);
                                    held = true;
                                }
                                3 => {
                                    stage.lift_btn(location);
                                    held = false;
                                }
                                _ => stage.press_btn(key, location),
                            }
                        }
                        if q.buttons.is_empty() {
                            if q.release {
                                stage.lift_btn(pos);
                                held = false;
                            } else if !tray.reading {
                                for i in 0..3 {
                                    if down[i] && !old_buttons[i] {
                                        stage.press_btn(i as u8, pos);
                                    } else if i == 0 && !down[i] && old_buttons[i] {
                                        stage.lift_btn(pos);
                                    }
                                }
                            }
                        }
                        if q.wheel != 0 || q.wheel_x != 0 {
                            stage.scroll2(q.wheel_x as f32, q.wheel as f32);
                        }
                    }
                }
                old_buttons = down;
                // The media volume keys double as the cat's call: up meows, down chirps, mute mutes.
                let media = media_down();
                if media[0] && !old_media[0] {
                    stage.pet.cue(Clip::Meow);
                }
                if media[1] && !old_media[1] {
                    stage.pet.sound(Sound::Chirp);
                }
                if media[2] && !old_media[2] {
                    stage.command(MUTE, pos);
                    audio.level(stage.prefs.level());
                    settings.sync(&stage);
                    if let Err(e) = super::save(&stage.prefs) {
                        error(&format!("设置暂时无法保存 · {e}"));
                    }
                }
                old_media = media;
                let dt = if !q.buttons.is_empty()
                    || q.grab.is_some()
                    || q.wheel != 0
                    || q.wheel_x != 0
                    || q.menu
                    || q.moved && stage.wait_ms() > 32
                {
                    elapsed.min(0.01667)
                } else {
                    elapsed
                };
                stage.step(dt, pos, held);
                if let Some(s) = stage.pet.take_sound() {
                    audio.play(s, stage.pet.cat);
                }
                display.draw(&stage)?;
                let ms = stage.wait_ms();
                let period = if ms == 16 {
                    Duration::from_nanos(16_666_667)
                } else {
                    Duration::from_millis(ms as u64)
                };
                due = if !force
                    && ms == 16
                    && now.saturating_duration_since(due) < Duration::from_millis(5)
                {
                    due + period
                } else {
                    now + period
                };
            }
            last = now;
        }
        clock.wait(due);
    }
    Ok(())
}
