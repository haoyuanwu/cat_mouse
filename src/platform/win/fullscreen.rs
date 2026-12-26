//! Visible full-screen surfaces, including borderless players and D3D games.
use super::super::fullscreen::{covers, Scan, Visibility};
use super::*;
use windows_sys::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};

fn bounds(rect: RECT) -> Bounds {
    Bounds {
        left: rect.left as f32,
        top: rect.top as f32,
        right: rect.right as f32,
        bottom: rect.bottom as f32,
    }
}

fn outer_rect(hwnd: HWND) -> Option<Bounds> {
    let mut rect = RECT::default();
    (unsafe { GetWindowRect(hwnd, &mut rect) } != 0).then(|| bounds(rect))
}

fn monitor_for(area: Bounds) -> HMONITOR {
    screen_at(pt(
        (area.left + area.right) * 0.5,
        (area.top + area.bottom) * 0.5,
    ))
}

// A browser may keep WS_MAXIMIZE when it switches to full-screen video.
// Only treat the flag as ordinary maximization if staying inside the work
// area could actually fill this display (e.g. auto-hidden taskbar).
fn work_area_fills(screen: Bounds) -> bool {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetMonitorInfoW(monitor_for(screen), &mut info) == 0 || covers(bounds(info.rcWork), screen)
    }
}

fn client_rect(hwnd: HWND) -> Option<Bounds> {
    let mut rect = RECT::default();
    let mut origin = POINT::default();
    unsafe {
        if GetClientRect(hwnd, &mut rect) == 0 || ClientToScreen(hwnd, &mut origin) == 0 {
            return None;
        }
    }
    Some(Bounds {
        left: origin.x as f32,
        top: origin.y as f32,
        right: origin.x as f32 + rect.right as f32,
        bottom: origin.y as f32 + rect.bottom as f32,
    })
}

// EnumWindows calls this synchronously on the UI thread with the Scan passed by detect().
unsafe extern "system" fn inspect(hwnd: HWND, context: LPARAM) -> i32 {
    inspect_window(hwnd, &mut *(context as *mut Scan))
}

unsafe fn inspect_window(hwnd: HWND, scan: &mut Scan) -> i32 {
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
        return 1;
    }
    let Some(outer) = outer_rect(hwnd).filter(|r| scan.needs(*r)) else {
        return 1;
    };
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if pid == std::process::id()
        || hwnd == GetShellWindow()
        || hwnd == GetDesktopWindow()
        // A drag preview can be a monitor-sized, non-activating tool window.
        // Its backing rectangle says nothing about the size of the dragged icon.
        || ex & WS_EX_NOACTIVATE != 0 && ex & (WS_EX_TOOLWINDOW | WS_EX_LAYERED) != 0
        || ex & WS_EX_TRANSPARENT != 0 && ex & (WS_EX_LAYERED | WS_EX_NOACTIVATE) != 0
        || ex & (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) != 0 && !scan.covers_display(outer)
    {
        return 1;
    }
    let mut name = [0u16; 96];
    let len = GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
    if matches!(
        String::from_utf16_lossy(&name[..len]).as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "SysDragImage32"
            | "#32768"
    ) {
        return 1;
    }

    // IsWindowVisible alone includes windows parked on other virtual desktops.
    let mut cloaked = 0u32;
    if DwmGetWindowAttribute(
        hwnd,
        DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        size_of::<u32>() as u32,
    ) >= 0
        && cloaked != 0
    {
        return 1;
    }
    let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
    let framed = style & WS_CAPTION == WS_CAPTION || style & WS_THICKFRAME != 0;
    let maximized = framed && style & WS_POPUP == 0 && IsZoomed(hwnd) != 0;
    if !scan.covers_display(outer) {
        return i32::from(!scan.visit(outer, |_| false));
    }
    let client = client_rect(hwnd);
    // GetWindowRect may include invisible resize margins. Prefer the visible
    // frame when a borderless renderer gives us an empty or letterboxed client.
    let mut frame = RECT::default();
    let visible = if DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS as u32,
        (&mut frame as *mut RECT).cast(),
        size_of::<RECT>() as u32,
    ) >= 0
    {
        bounds(frame)
    } else {
        outer
    };
    let done = scan.visit(visible, |screen| {
        let fills = client.is_some_and(|r| covers(r, screen)) || covers(visible, screen);
        fills && (!maximized || !work_area_fills(screen))
    });
    i32::from(!done)
}

fn detect(stage: &Stage, foreground: HWND, desktop_press: bool) -> Visibility {
    let mut scan = Scan::new(stage);
    // Once a press starts on a visible desktop, only the actual foreground
    // application can take that display full screen. Explorer's temporary
    // drag/drop surfaces can appear above it before the first drag frame.
    if desktop_press && !foreground.is_null() {
        unsafe {
            inspect_window(foreground, &mut scan);
        }
    }
    // Resolve the pointer's display as visible if the foreground did not
    // cover it. Still enumerate the stack for a ball on a second display.
    if !desktop_press || !scan.finish_pointer_display() {
        unsafe {
            EnumWindows(Some(inspect), (&mut scan as *mut Scan) as LPARAM);
        }
    }
    let mut visibility = scan.result();
    // Exclusive games can switch display modes without resizing their HWND.
    // The shell signal is global, so apply it only to the game's own display.
    if !foreground.is_null()
        && (!visibility.hide_cat || stage.prefs.desktop_yarn && !visibility.hide_toy)
    {
        let mut state = 0;
        if unsafe { SHQueryUserNotificationState(&mut state) } >= 0
            && state == QUNS_RUNNING_D3D_FULL_SCREEN
        {
            let screen = unsafe { MonitorFromWindow(foreground, MONITOR_DEFAULTTONULL) };
            if !screen.is_null() {
                visibility.hide_cat |= monitor_for(stage.bounds) == screen;
                visibility.hide_toy |= monitor_for(stage.toy_bounds()) == screen;
            }
        }
    }
    visibility
}

#[derive(Default)]
pub(super) struct Watch {
    next: Option<Instant>,
    display: Option<Bounds>,
    press_until: Option<Instant>,
    foreground: HWND,
    covering: bool,
    visibility: Visibility,
}

impl Watch {
    pub(super) fn update(
        &mut self,
        stage: &Stage,
        now: Instant,
        refresh: bool,
        pressed: bool,
    ) -> Visibility {
        if !stage.prefs.hide_fullscreen || stage.hidden {
            *self = Self::default();
            return self.visibility;
        }
        // Never unhide a game on mouse down. On a monitor change, check the
        // destination independently before granting a drag the same protection.
        let was_pressed = self.press_until.is_some();
        if self.display != Some(stage.bounds) || self.visibility.hide_cat {
            self.press_until = None;
        } else if pressed {
            // The shell may remove its preview a few frames after button-up.
            self.press_until = Some(now + Duration::from_millis(140));
        } else if self.press_until.is_some_and(|t| now >= t) {
            self.press_until = None;
        }
        let desktop_press = self.press_until.is_some();
        let foreground = unsafe { GetForegroundWindow() };
        // F11 and browser video often keep the same HWND. Detect a transition
        // cheaply on the next frame, without enumerating windows on every move.
        let covering = !foreground.is_null()
            && outer_rect(foreground).is_some_and(|r| covers(r, stage.bounds));
        if refresh
            || self.display != Some(stage.bounds)
            || was_pressed != desktop_press
            || self.foreground != foreground
            || self.covering != covering
            || self.next.is_none_or(|t| now >= t)
        {
            self.display = Some(stage.bounds);
            self.foreground = foreground;
            self.covering = covering;
            self.visibility = detect(stage, foreground, desktop_press);
            self.next = Some(now + Duration::from_millis(160));
        }
        self.visibility
    }
}
