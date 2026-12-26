//! AppKit host for the same settings layout as the Windows desktop.
use super::super::settings::{Align, Input, Key, Page, CLOSE, HEIGHT, WIDTH};
use super::*;

pub(super) struct Window {
    win: Retained<NSWindow>,
    canvas: Retained<NSImageView>,
    labels: Vec<Retained<NSTextField>>,
    page: Page,
    monitor: Option<Retained<AnyObject>>,
    mtm: MainThreadMarker,
    dirty: bool,
    scale: f32,
}
impl Window {
    pub(super) fn new(mtm: MainThreadMarker, s: &Stage) -> Self {
        let frame = NSRect::new(
            NSPoint::new(0., 0.),
            NSSize::new(WIDTH as f64, HEIGHT as f64),
        );
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable;
        let win = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                frame,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe {
            win.setReleasedWhenClosed(false);
        }
        win.setTitle(&NSString::from_str("爪爪跟班 · 设置"));
        win.setAcceptsMouseMovedEvents(true);
        let canvas = NSImageView::initWithFrame(NSImageView::alloc(mtm), frame);
        win.setContentView(Some(&canvas));
        win.center();
        let handle = win.clone();
        let local = RcBlock::new(move |ptr: NonNull<NSEvent>| {
            let event = unsafe { ptr.as_ref() };
            if !handle.isVisible() || event.windowNumber() != handle.windowNumber() {
                return ptr.as_ptr();
            }
            let kind = event.r#type();
            let loc = event.locationInWindow();
            let y = HEIGHT - loc.y as f32;
            if kind != NSEventType::KeyDown && y < 0. && kind != NSEventType::LeftMouseUp {
                return ptr.as_ptr();
            }
            let result = HOST.with(|host| {
                let mut owner = host.try_borrow_mut().ok()?;
                let h = owner.as_mut()?;
                let view = &mut h.settings;
                let (cmd, update) = if kind == NSEventType::KeyDown {
                    let key = match event.keyCode() {
                        48 => Key::Tab,
                        53 => Key::Escape,
                        36 | 49 | 76 => Key::Enter,
                        123 | 125 => Key::Back,
                        124 | 126 => Key::Next,
                        _ => return None,
                    };
                    (
                        view.page.key(
                            key,
                            event.modifierFlags().contains(NSEventModifierFlags::Shift),
                        ),
                        true,
                    )
                } else {
                    let mouse = match kind {
                        NSEventType::LeftMouseDown => Input::Down,
                        NSEventType::LeftMouseUp => Input::Up,
                        NSEventType::MouseMoved | NSEventType::LeftMouseDragged => Input::Move,
                        NSEventType::MouseExited => Input::Cancel,
                        _ => return None,
                    };
                    let _over_control = view.page.hand(loc.x as f32, y);
                    view.page.input(mouse, loc.x as f32, y)
                };
                view.dirty |= update;
                Some((cmd, update))
            });
            if let Some((cmd, update)) = result {
                if cmd == CLOSE {
                    handle.orderOut(None);
                } else if update {
                    post(|q| {
                        if cmd != 0 {
                            q.key = cmd;
                        }
                    });
                }
                if kind == NSEventType::KeyDown {
                    return null_mut();
                }
            }
            ptr.as_ptr()
        });
        let mask = NSEventMask::LeftMouseDown
            | NSEventMask::LeftMouseUp
            | NSEventMask::MouseMoved
            | NSEventMask::LeftMouseDragged
            | NSEventMask::KeyDown
            | NSEventMask::MouseExited;
        let monitor =
            unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) };
        Self {
            win,
            canvas,
            labels: Vec::new(),
            page: Page::new(s.prefs.clone(), s.hidden),
            monitor,
            mtm,
            dirty: true,
            scale: 0.,
        }
    }
    pub(super) fn sync(&mut self, stage: &Stage) {
        self.page.sync(&stage.prefs, stage.hidden);
        self.dirty = true;
    }
    pub(super) fn show(&mut self, app: &NSApplication) {
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
        self.dirty = true;
        self.win.makeKeyAndOrderFront(None);
        self.render();
    }
    pub(super) fn contains(&self, p: Point) -> bool {
        if !self.win.isVisible() || !self.win.isKeyWindow() {
            return false;
        }
        let f = self.win.frame();
        let (x, y) = (p.x as f64, -p.y as f64);
        x >= f.origin.x
            && x <= f.origin.x + f.size.width
            && y >= f.origin.y
            && y <= f.origin.y + f.size.height
    }
    pub(super) fn render(&mut self) -> bool {
        if !self.win.isVisible() {
            return false;
        }
        let scale = (self.win.backingScaleFactor() as f32).clamp(1., 3.);
        if !self.dirty && self.scale == scale && !self.page.playing() {
            return false;
        }
        self.scale = scale;
        self.dirty = false;
        let drawing = self.page.draw(scale);
        if let Some(image) = rgba_rectangle(
            drawing.pixels.data(),
            drawing.pixels.width(),
            drawing.pixels.height(),
            NSSize::new(WIDTH as f64, HEIGHT as f64),
        ) {
            self.canvas.setImage(Some(&image));
        }
        let count = drawing.text.len();
        while self.labels.len() < count {
            let field = NSTextField::labelWithString(&NSString::from_str(""), self.mtm);
            self.canvas.addSubview(&field);
            self.labels.push(field);
        }
        for (idx, f) in self.labels.iter().enumerate() {
            f.setHidden(idx >= count);
        }
        for (item, field) in drawing.text.into_iter().zip(&self.labels) {
            let c = item.color;
            let color = NSColor::colorWithSRGBRed_green_blue_alpha(
                (c >> 16) as f64 / 255.,
                ((c >> 8) & 255) as f64 / 255.,
                (c & 255) as f64 / 255.,
                1.,
            );
            let font = if item.bold {
                NSFont::boldSystemFontOfSize(item.size as f64)
            } else {
                NSFont::systemFontOfSize(item.size as f64)
            };
            field.setStringValue(&NSString::from_str(&item.text));
            field.setTextColor(Some(&color));
            field.setFont(Some(&font));
            field.sizeToFit();
            let size = field.frame().size;
            let gap = (item.width as f64 - size.width)
                * match item.align {
                    Align::Left => 0.,
                    Align::Center => 0.5,
                    Align::Right => 1.,
                };
            field.setFrameOrigin(NSPoint::new(
                (item.x as f64 + gap).round(),
                ((HEIGHT - item.y) as f64 - size.height / 2.).round(),
            ));
        }
        self.page.playing()
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        if let Some(handle) = self.monitor.take() {
            unsafe {
                NSEvent::removeMonitor(&handle);
            }
        }
        self.win.orderOut(None);
    }
}
