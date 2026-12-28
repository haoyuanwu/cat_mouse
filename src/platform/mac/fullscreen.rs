//! AppKit full-screen Spaces plus on-screen window geometry for borderless apps.
use super::super::fullscreen::{covers, Scan, Visibility};
use super::*;
use std::ffi::c_void;

type Ref = *const c_void;

// Only window metadata is needed. No window image or window title is read.
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowListCopyWindowInfo(options: u32, relative_to: u32) -> Ref;
    fn CGWindowLevelForKey(key: i32) -> i32;
    fn CGRectMakeWithDictionaryRepresentation(input: Ref, output: *mut NSRect) -> bool;
    static kCGWindowBounds: Ref;
    static kCGWindowLayer: Ref;
    static kCGWindowOwnerPID: Ref;
    static kCGWindowAlpha: Ref;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFArrayGetCount(array: Ref) -> isize;
    fn CFArrayGetValueAtIndex(array: Ref, index: isize) -> Ref;
    fn CFDictionaryGetValue(dict: Ref, key: Ref) -> Ref;
    fn CFNumberGetValue(n: Ref, kind: isize, output: *mut f64) -> bool;
    fn CFRelease(object: Ref);
}

unsafe fn number(dict: Ref, key: Ref) -> Option<f64> {
    const FLOAT64: isize = 6;
    let n = CFDictionaryGetValue(dict, key);
    let mut value = 0.;
    (!n.is_null() && CFNumberGetValue(n, FLOAT64, &mut value)).then_some(value)
}

unsafe fn window(dict: Ref, origin: f32) -> Option<(Bounds, i32, i32)> {
    let layer = number(dict, kCGWindowLayer)? as i32;
    let pid = number(dict, kCGWindowOwnerPID)? as i32;
    if layer < 0
        || pid == std::process::id() as i32
        || number(dict, kCGWindowAlpha).is_some_and(|a| a <= 0.)
    {
        return None;
    }
    let info = CFDictionaryGetValue(dict, kCGWindowBounds);
    let mut frame = NSRect::default();
    if info.is_null() || !CGRectMakeWithDictionaryRepresentation(info, &mut frame) {
        return None;
    }
    // Quartz starts at the primary display's top left. The stage uses -AppKit.y.
    let left = frame.origin.x as f32;
    let top = frame.origin.y as f32 + origin;
    Some((
        Bounds {
            left,
            top,
            right: left + frame.size.width as f32,
            bottom: top + frame.size.height as f32,
        },
        layer,
        pid,
    ))
}

fn dock_level() -> i32 {
    const DOCK_WINDOW_LEVEL_KEY: i32 = 7; // kCGDockWindowLevelKey
    unsafe { CGWindowLevelForKey(DOCK_WINDOW_LEVEL_KEY) }
}

fn is_dock(pid: i32) -> bool {
    // The typed binding requires objc2-app-kit's optional libc feature.
    // +runningApplicationWithProcessIdentifier: takes a pid_t (i32) and may return nil.
    let app: Option<Retained<NSRunningApplication>> = unsafe {
        objc2::msg_send![objc2::class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid]
    };
    app.and_then(|app| app.bundleIdentifier())
        .is_some_and(|id| id.isEqualToString(objc2_foundation::ns_string!("com.apple.dock")))
}

fn relevant_window(
    scan: &Scan,
    area: Bounds,
    layer: i32,
    owned_by_dock: impl FnOnce() -> bool,
) -> bool {
    if !scan.needs(area) {
        return false;
    }
    if layer == 0 {
        return true;
    }
    // Skip small floating controls. The Dock can also place a display-sized
    // overlay above normal apps. Keep scanning for the actual window below it.
    scan.covers_display(area) && (layer != dock_level() || !owned_by_dock())
}

pub(super) fn detect(mtm: MainThreadMarker, stage: &Stage, app: &NSApplication) -> Visibility {
    if !stage.prefs.hide_fullscreen || stage.hidden {
        return Visibility::default();
    }
    let presenting = app.currentSystemPresentationOptions().intersects(
        NSApplicationPresentationOptions::FullScreen
            | NSApplicationPresentationOptions::HideMenuBar,
    );
    let fallback = Visibility {
        hide_cat: presenting,
        hide_toy: presenting,
    };
    let screens = NSScreen::screens(mtm);
    if screens.count() == 0 || (presenting && screens.count() == 1) {
        return fallback;
    }
    let origin = screen_bounds(&screens.objectAtIndex(0)).top;
    const ON_SCREEN_ONLY: u32 = 1;
    const EXCLUDE_DESKTOP: u32 = 1 << 4;
    let windows = unsafe { CGWindowListCopyWindowInfo(ON_SCREEN_ONLY | EXCLUDE_DESKTOP, 0) };
    if windows.is_null() {
        return fallback;
    }
    let mut scan = Scan::new(stage);
    // The list owns its dictionaries for the entire traversal. Release the
    // single Copy reference once, also when the scan finishes early.
    for i in 0..unsafe { CFArrayGetCount(windows) } {
        let Some((area, layer, pid)) =
            (unsafe { window(CFArrayGetValueAtIndex(windows, i), origin) })
        else {
            continue;
        };
        if !relevant_window(&scan, area, layer, || is_dock(pid)) {
            continue;
        }
        if scan.visit(area, |screen| {
            if covers(area, screen) {
                return true;
            }
            // A native full-screen Space can leave the camera housing clear.
            presenting
                && (0..screens.count()).any(|i| {
                    let s = screens.objectAtIndex(i);
                    screen_bounds(&s) == screen
                        && covers(
                            area,
                            Bounds {
                                top: screen.top + s.safeAreaInsets().top as f32,
                                ..screen
                            },
                        )
                })
        }) {
            break;
        }
    }
    unsafe {
        CFRelease(windows);
    }
    scan.result()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan_stack(stage: &Stage, windows: &[(Bounds, i32, bool)]) -> Visibility {
        let mut scan = Scan::new(stage);
        for &(area, layer, dock) in windows {
            if relevant_window(&scan, area, layer, || dock)
                && scan.visit(area, |screen| covers(area, screen))
            {
                break;
            }
        }
        scan.result()
    }

    #[test]
    fn dock_overlay_preserves_the_window_below() {
        let stage = Stage::new(Prefs::default(), pt(500., 400.));
        let screen = stage.bounds;
        let dock = (screen, dock_level(), true);
        let normal = Bounds { top: 30., ..screen };
        assert!(!scan_stack(&stage, &[dock]).hide_cat);
        assert!(!scan_stack(&stage, &[dock, (normal, 0, false)]).hide_cat);
        assert!(scan_stack(&stage, &[dock, (screen, 0, false)]).hide_cat);
        assert!(scan_stack(&stage, &[(screen, dock_level(), false)]).hide_cat);
    }

    #[test]
    fn dock_on_one_display_does_not_mask_fullscreen_on_the_other() {
        let p = pt(500., 400.);
        let mut stage = Stage::new(Prefs::default(), p);
        let main = stage.bounds;
        let other = Bounds {
            left: main.right,
            right: main.right + 2560.,
            top: -409.,
            bottom: 1031.,
        };
        stage.command(TOY, p);
        stage.set_toy_screen(other, 1.);
        let windows = [(main, dock_level(), true), (other, 0, false)];
        let v = scan_stack(&stage, &windows);
        assert!(!v.hide_cat && v.hide_toy);
        stage.set_toy_screen(main, 1.);
        stage.bounds = other;
        let v = scan_stack(&stage, &windows);
        assert!(v.hide_cat && !v.hide_toy);
    }
}
