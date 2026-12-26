//! AppKit full-screen Spaces plus on-screen window geometry for borderless apps.
use super::super::fullscreen::{covers, Scan, Visibility};
use super::*;
use std::ffi::c_void;

type Ref = *const c_void;

// Only window metadata is needed. No window image or window title is read.
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowListCopyWindowInfo(options: u32, relative_to: u32) -> Ref;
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

unsafe fn window(dict: Ref, origin: f32) -> Option<(Bounds, bool)> {
    let layer = number(dict, kCGWindowLayer)?;
    if layer < 0.
        || number(dict, kCGWindowOwnerPID)? == std::process::id() as f64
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
        layer > 0.,
    ))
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
        let Some((area, floating)) =
            (unsafe { window(CFArrayGetValueAtIndex(windows, i), origin) })
        else {
            continue;
        };
        if !scan.needs(area) {
            continue;
        }
        // Player controls and transient menus often float over the video.
        if floating && !scan.covers_display(area) {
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
