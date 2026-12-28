//! AppKit host. The cat and cursor decoration use small, non-activating, click-through panels.
//! Only mouse events are observed. No event is suppressed or synthesized.
mod fullscreen;
mod preferences;
use super::*;
use block2::RcBlock;
use mewstep_core::{art, motion::*};
use objc2::{
    define_class,
    rc::{autoreleasepool, Retained},
    runtime::AnyObject,
    sel, AnyThread, MainThreadOnly,
};
use objc2_app_kit::*;
use objc2_foundation::{
    MainThreadMarker, NSData, NSDate, NSObject, NSPoint, NSRect, NSSize, NSString, NSTimer,
};
use std::{
    cell::{Cell, RefCell},
    ptr::{null_mut, NonNull},
    time::{Duration, Instant},
};
use tiny_skia::Pixmap;
type ResultOf<T> = Result<T, String>;

thread_local! {
    static HOST:RefCell<Option<Host>>=const{RefCell::new(None)};
    static EVENTS:Cell<Events>=Cell::default();
}
#[derive(Clone, Copy, Default)]
struct Events {
    key: u16,
    press: Option<u8>,
    grab: Option<Point>,
    release: bool,
    wheel: f32,
    wheel_x: f32,
    wheel_ended: bool,
    hide_ball: bool,
}

fn wheel_input(
    x: f32,
    y: f32,
    precise: bool,
    phase: NSEventPhase,
    momentum: NSEventPhase,
) -> Option<(Point, bool)> {
    // The shared motion engine handles coasting. Ignore AppKit's momentum
    // deltas so a trackpad flick cannot drive the same glide twice.
    if !momentum.is_empty() {
        return momentum
            .contains(NSEventPhase::Began)
            .then_some((Point::default(), true));
    }
    let ended = phase.intersects(NSEventPhase::Ended | NSEventPhase::Cancelled);
    if !ended && x == 0. && y == 0. {
        return None;
    }
    // AppKit reports points for a trackpad, line increments for a conventional wheel.
    let unit = if precise {
        WHEEL_NOTCH / 60.
    } else {
        WHEEL_NOTCH
    };
    Some((pt(-x, y) * unit, ended))
}

fn post(change: impl FnOnce(&mut Events)) {
    EVENTS.with(|inbox| {
        let mut e = inbox.get();
        change(&mut e);
        inbox.set(e);
    });
    HOST.with(|host| {
        if let Ok(controller) = host.try_borrow() {
            if let Some(h) = controller.as_ref() {
                if h.interval > 20 && h.interval < 400 || EVENTS.with(|q| q.get().key != 0) {
                    if let Some(t) = h.timer.as_ref() {
                        t.setFireDate(&NSDate::date());
                    }
                }
            }
        }
    });
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[name="MewstepActions"]
    struct Actions;
    impl Actions{
        #[unsafe(method(choose:))]
        fn choose(&self, sender:&NSMenuItem){
            let id=sender.tag() as u16;
            post(|e|e.key=id);
        }
        #[unsafe(method(update:))]
        fn update(&self,_timer:&NSTimer){
            HOST.with(|controller|{
                if let Ok(mut data)=controller.try_borrow_mut(){
                    if let Some(h)=data.as_mut(){h.frame();}
                }
            });
        }
    }
);
fn read_pointer() -> Point {
    let p = NSEvent::mouseLocation();
    pt(p.x as f32, -p.y as f32)
}
fn screen_bounds(s: &NSScreen) -> Bounds {
    let f = s.frame();
    Bounds {
        left: f.origin.x as f32,
        top: -(f.origin.y + f.size.height) as f32,
        right: (f.origin.x + f.size.width) as f32,
        bottom: -f.origin.y as f32,
    }
}
fn monitor(mtm: MainThreadMarker, p: Point) -> Option<(Bounds, f32)> {
    let screens = NSScreen::screens(mtm);
    let mut first = None;
    for i in 0..screens.count() {
        let s = screens.objectAtIndex(i);
        let bounds = screen_bounds(&s);
        let pair = (bounds, s.backingScaleFactor() as f32);
        if i == 0 {
            first = Some(pair);
        }
        if p.x >= bounds.left && p.x < bounds.right && p.y >= bounds.top && p.y < bounds.bottom {
            return Some(pair);
        }
    }
    first
}
fn rect(x: f64, y: f64, w: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, w))
}
/// Image reps own their backing store, so cached frames may be evicted at any time.
fn rgba_image(src: &[u8], pixels: u32, points: f32) -> Option<Retained<NSImage>> {
    rgba_rectangle(
        src,
        pixels,
        pixels,
        NSSize::new(points as f64, points as f64),
    )
}
fn rgba_rectangle(src: &[u8], width: u32, height: u32, size: NSSize) -> Option<Retained<NSImage>> {
    let n = width as isize;
    if src.len() != width as usize * height as usize * 4 {
        return None;
    }
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),null_mut(),n,height as isize,8,4,true,false,NSDeviceRGBColorSpace,n*4,32)?
    };
    let ptr = rep.bitmapData();
    if ptr.is_null() {
        return None;
    }
    // The interleaved RGBA bytes have premultiplied alpha, AppKit's default format.
    unsafe {
        std::ptr::copy_nonoverlapping(src.as_ptr(), ptr, src.len());
    }
    rep.setSize(size);
    let img = NSImage::initWithSize(NSImage::alloc(), size);
    img.addRepresentation(&rep);
    Some(img)
}
struct Panel {
    win: Retained<NSPanel>,
    view: Retained<NSImageView>,
    visible: bool,
    pts: f32,
    origin: NSPoint,
    alpha: f64,
}
impl Panel {
    fn new(mtm: MainThreadMarker, pass: bool) -> Self {
        let frame = rect(0., 0., 100.);
        let mask = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let win = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(mtm),
            frame,
            mask,
            NSBackingStoreType::Buffered,
            false,
        );
        unsafe {
            win.setReleasedWhenClosed(false);
        }
        win.setOpaque(false);
        win.setBackgroundColor(Some(&NSColor::clearColor()));
        win.setHasShadow(false);
        win.setBecomesKeyOnlyIfNeeded(true);
        win.setHidesOnDeactivate(false);
        win.setIgnoresMouseEvents(pass);
        win.setExcludedFromWindowsMenu(true);
        win.setAnimationBehavior(NSWindowAnimationBehavior::None);
        win.setLevel(if pass { 3 } else { 4 });
        let view = NSImageView::initWithFrame(NSImageView::alloc(mtm), frame);
        view.setWantsLayer(true);
        win.setContentView(Some(&view));
        Self {
            win,
            view,
            visible: false,
            pts: 0.,
            origin: NSPoint::new(0., 0.),
            alpha: 1.,
        }
    }
    fn set_fullscreen_policy(&self, hide: bool) {
        let policy = if hide {
            NSWindowCollectionBehavior::FullScreenNone
        } else {
            NSWindowCollectionBehavior::FullScreenAuxiliary
        };
        self.win.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle
                | policy,
        );
    }
    fn show(&mut self, pos: Point, pts: f32, pixels: u32, bytes: Option<&[u8]>, alpha: f64) {
        let x = (pos.x - pts * 0.5) as f64;
        let y = (-pos.y - pts * 0.5) as f64;
        let backing = pixels as f64 / pts as f64;
        let origin = NSPoint::new(
            (x * backing).round() / backing,
            (y * backing).round() / backing,
        );
        if self.pts != pts {
            self.win.setFrame_display(
                NSRect::new(origin, NSSize::new(pts as f64, pts as f64)),
                false,
            );
            self.view.setFrame(rect(0., 0., pts as f64));
            self.pts = pts;
        } else if self.origin != origin {
            self.win.setFrameOrigin(origin);
        }
        self.origin = origin;
        if self.alpha != alpha {
            self.alpha = alpha;
            self.win.setAlphaValue(alpha);
        }
        if let Some(src) = bytes {
            if let Some(image) = rgba_image(src, pixels, pts) {
                self.view.setImage(Some(&image));
            }
        }
        if !self.visible {
            self.win.orderFrontRegardless();
            self.visible = true;
        }
    }
    fn hide(&mut self) {
        if self.visible {
            self.win.orderOut(None);
            self.visible = false;
        }
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.hide();
        self.win.close();
    }
}

fn make_menu(mtm: MainThreadMarker, commands: &[Item], actions: &Actions) -> Retained<NSMenu> {
    let menu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(APP_NAME));
    menu.setAutoenablesItems(false);
    for entry in commands {
        let item = match entry {
            Item::Divider => NSMenuItem::separatorItem(mtm),
            Item::Choice(id, title, checked) => {
                let item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &NSString::from_str(title),
                        Some(sel!(choose:)),
                        &NSString::from_str(""),
                    )
                };
                item.setTag(*id as isize);
                item.setState(isize::from(*checked));
                unsafe {
                    item.setTarget(Some(actions));
                }
                item
            }
            Item::Group(title, entries) => {
                let item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        NSMenuItem::alloc(mtm),
                        &NSString::from_str(title),
                        None,
                        &NSString::from_str(""),
                    )
                };
                item.setSubmenu(Some(&make_menu(mtm, entries, actions)));
                item
            }
        };
        menu.addItem(&item);
    }
    menu
}
struct Listeners {
    global: Option<Retained<AnyObject>>,
    local: Option<Retained<AnyObject>>,
}
impl Listeners {
    fn register(toy: isize) -> Self {
        let listen = RcBlock::new(|event: NonNull<NSEvent>| {
            let event = unsafe { event.as_ref() };
            match event.r#type() {
                NSEventType::LeftMouseDown => post(|q| q.press = Some(0)),
                NSEventType::RightMouseDown => post(|q| q.press = Some(2)),
                NSEventType::OtherMouseDown if event.buttonNumber() == 2 => {
                    post(|q| q.press = Some(1))
                }
                NSEventType::LeftMouseUp => post(|q| q.release = true),
                NSEventType::ScrollWheel => {
                    if let Some((delta, ended)) = wheel_input(
                        event.scrollingDeltaX() as f32,
                        event.scrollingDeltaY() as f32,
                        event.hasPreciseScrollingDeltas(),
                        event.phase(),
                        event.momentumPhase(),
                    ) {
                        post(|q| {
                            q.wheel += delta.y;
                            q.wheel_x += delta.x;
                            q.wheel_ended = ended;
                        });
                    }
                }
                _ => post(|_| {}),
            }
        });
        let mask = NSEventMask::LeftMouseDown
            | NSEventMask::RightMouseDown
            | NSEventMask::OtherMouseDown
            | NSEventMask::LeftMouseUp
            | NSEventMask::ScrollWheel
            | NSEventMask::MouseMoved
            | NSEventMask::LeftMouseDragged;
        let global = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &listen);
        let own = RcBlock::new(move |event: NonNull<NSEvent>| {
            let e = unsafe { event.as_ref() };
            if e.windowNumber() == toy {
                match e.r#type() {
                    NSEventType::LeftMouseDown => post(|q| q.grab = Some(read_pointer())),
                    NSEventType::LeftMouseUp => post(|q| q.release = true),
                    NSEventType::RightMouseDown => post(|q| q.hide_ball = true),
                    _ => {}
                }
            }
            event.as_ptr()
        });
        let local = unsafe {
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(
                NSEventMask::LeftMouseDown | NSEventMask::LeftMouseUp | NSEventMask::RightMouseDown,
                &own,
            )
        };
        Self { global, local }
    }
}
impl Drop for Listeners {
    fn drop(&mut self) {
        for handler in [&self.global, &self.local].into_iter().flatten() {
            unsafe {
                NSEvent::removeMonitor(handler);
            }
        }
    }
}

struct Host {
    mtm: MainThreadMarker,
    app: Retained<NSApplication>,
    actions: Retained<Actions>,
    status: Retained<NSStatusItem>,
    timer: Option<Retained<NSTimer>>,
    interval: u32,
    listeners: Option<Listeners>,
    cat: Panel,
    toy: Panel,
    decoration: Panel,
    yarn_px: u32,
    stage: Stage,
    cache: Cache,
    last: Option<(Frame, u32, art::Composition)>,
    ball: Pixmap,
    winding: Option<YarnFrame>,
    toy_backing: f32,
    audio: Vec<Option<Retained<NSSound>>>,
    buttons: usize,
    ignore_held: bool,
    last_time: Instant,
    next_check: Instant,
    backing: f32,
    suppressed: bool,
    settings: preferences::Window,
    inside_settings: bool,
}
impl Host {
    fn new(mtm: MainThreadMarker, app: Retained<NSApplication>) -> ResultOf<Self> {
        let p = read_pointer();
        let (bounds, backing) = monitor(mtm, p).ok_or("找不到显示器")?;
        let mut stage = Stage::new(super::load(), p);
        stage.bounds = bounds;
        stage.size = stage.prefs.pixels(1.) as f32;
        stage.align(p);
        let cat = Panel::new(mtm, true);
        let toy = Panel::new(mtm, false);
        let decoration = Panel::new(mtm, true);
        decoration.win.setLevel(6);
        for panel in [&cat, &toy, &decoration] {
            panel.set_fullscreen_policy(stage.prefs.hide_fullscreen);
        }
        let actions: Retained<Actions> = unsafe { objc2::msg_send![Actions::alloc(mtm), init] };
        let status = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength);
        let button = status.button(mtm).ok_or("无法添加菜单栏图标")?;
        if let Some(icon) = NSImage::initWithData(
            NSImage::alloc(),
            &NSData::with_bytes(include_bytes!("../../assets/tray.png")),
        ) {
            icon.setSize(NSSize::new(20., 20.));
            button.setImage(Some(&icon));
        } else {
            button.setTitle(&NSString::from_str("猫"));
        }
        button.setToolTip(Some(&NSString::from_str(APP_NAME)));
        status.setMenu(Some(&make_menu(mtm, &stage.menu(), &actions)));
        let listeners = Some(Listeners::register(toy.win.windowNumber()));
        let settings = preferences::Window::new(mtm, &stage);
        let now = Instant::now();
        Ok(Self {
            mtm,
            app,
            actions,
            status,
            timer: None,
            interval: 0,
            listeners,
            cat,
            toy,
            decoration,
            yarn_px: 0,
            stage,
            cache: Cache::default(),
            last: None,
            ball: Pixmap::new(80, 80).unwrap(),
            winding: None,
            toy_backing: backing,
            audio: (0..4).map(|_| None).collect(),
            buttons: 0,
            ignore_held: false,
            last_time: now,
            next_check: now,
            backing,
            suppressed: false,
            settings,
            inside_settings: false,
        })
    }
    fn schedule(&mut self, ms: u32) {
        if self.interval == ms {
            return;
        }
        if let Some(old) = self.timer.take() {
            old.invalidate();
        }
        let t = unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                if ms == 16 {
                    1. / 60.
                } else {
                    ms as f64 / 1000.
                },
                &self.actions,
                sel!(update:),
                None,
                true,
            )
        };
        t.setTolerance(if ms >= 80 { 0.008 } else { 0.001 });
        self.interval = ms;
        self.timer = Some(t);
    }
    fn silence(&self) {
        for s in self.audio.iter().flatten() {
            s.stop();
        }
    }
    fn play(&mut self, cue: Sound) {
        let level = self.stage.prefs.level();
        if level == 0 {
            return;
        }
        let entry = &mut self.audio[cue as usize - 1];
        if entry.is_none() {
            *entry = NSSound::initWithData(NSSound::alloc(), &NSData::with_bytes(cue.data()));
        }
        if let Some(sound) = entry {
            sound.stop();
            sound.setCurrentTime(0.);
            sound.setVolume(level as f32 / 100.);
            sound.play();
        }
    }
    fn handle_menu(&mut self, key: u16, p: Point) {
        match key {
            OPEN_SETTINGS => {
                self.settings.sync(&self.stage);
                self.settings.show(&self.app);
            }
            OPEN_STUDIO => match super::studio_path() {
                Ok(path) => {
                    if let Err(e) = std::process::Command::new("/usr/bin/open")
                        .arg(path)
                        .status()
                    {
                        error(&e.to_string());
                    }
                }
                Err(e) => error(&e),
            },
            0 => {}
            _ => {
                let prev = self.stage.prefs.clone();
                self.stage.command(key, p);
                if prev != self.stage.prefs {
                    if prev.hide_fullscreen != self.stage.prefs.hide_fullscreen {
                        for panel in [&self.cat, &self.toy, &self.decoration] {
                            panel.set_fullscreen_policy(self.stage.prefs.hide_fullscreen);
                        }
                    }
                    if prev.cat != self.stage.prefs.cat {
                        self.cache.clear();
                    }
                    if self.stage.prefs.level() == 0 {
                        self.silence();
                    }
                    if let Err(e) = super::save(&self.stage.prefs) {
                        error(&format!("设置暂时无法保存 · {e}"));
                    }
                }
                self.status.setMenu(Some(&make_menu(
                    self.mtm,
                    &self.stage.menu(),
                    &self.actions,
                )));
                self.settings.sync(&self.stage);
                self.next_check = Instant::now();
            }
        }
    }
    fn draw_toy(&mut self, p: Point) {
        let s = &self.stage;
        if !s.toy.visible {
            self.toy.hide();
            return;
        }
        let size = s.toy_radius() * YARN_CANVAS;
        let n = (size * self.toy_backing).round() as u32;
        let ball = if self.winding != Some(s.toy.frame)
            || self.ball.width() != n
            || self.toy.pts != size
        {
            if self.ball.width() != n {
                self.ball = Pixmap::new(n, n).unwrap();
            }
            self.winding = Some(s.toy.frame);
            art::yarn(&mut self.ball, s.toy.frame);
            Some(self.ball.data())
        } else {
            None
        };
        let gap = (p - s.toy.pos).len() / s.toy_radius();
        let pass = !s.toy.held && (1.04..2.4).contains(&gap);
        if self.toy.win.ignoresMouseEvents() != pass {
            self.toy.win.setIgnoresMouseEvents(pass);
        }
        self.toy.show(s.toy.pos, size, n, ball, 1.);
    }
    fn frame(&mut self) {
        let q = EVENTS.with(Cell::take);
        if q.key == EXIT {
            self.silence();
            self.cat.hide();
            self.toy.hide();
            self.decoration.hide();
            self.app.terminate(None);
            return;
        }
        let now = Instant::now();
        let p = read_pointer();
        if q.key != 0 {
            self.handle_menu(q.key, p);
        }
        if q.hide_ball && self.stage.toy.visible {
            self.handle_menu(TOY, p);
        }
        let playing = self.settings.render();
        let inside = !self.stage.pet.primary_down()
            && !self.stage.toy.held
            && q.grab.is_none()
            && self.settings.contains(p);
        if inside != self.inside_settings {
            if inside {
                self.stage.pet.release_at(p, true);
            } else {
                self.stage.pet.reset(p);
                self.stage.align(p);
            }
            self.inside_settings = inside;
        }
        let dt = now
            .saturating_duration_since(self.last_time)
            .as_secs_f32()
            .clamp(0.001, 0.16);
        self.last_time = now;
        let b = self.stage.bounds;
        if now >= self.next_check
            || (self.suppressed && self.interval >= 200)
            || p.x < b.left
            || p.x >= b.right
            || p.y < b.top
            || p.y >= b.bottom
        {
            if let Some((rect, dpi)) = monitor(self.mtm, p) {
                self.stage.bounds = rect;
                self.backing = dpi;
                if rect.left != b.left || rect.top != b.top {
                    self.stage.reset_screen(p);
                }
                if self.stage.toy.held {
                    self.toy_backing = dpi;
                    self.stage.set_toy_screen(rect, 1.);
                } else if self.stage.prefs.desktop_yarn {
                    if let Some((area, scale)) = monitor(self.mtm, self.stage.toy.pos) {
                        self.toy_backing = scale;
                        self.stage.set_toy_screen(area, 1.);
                    }
                }
            }
            let visibility = fullscreen::detect(self.mtm, &self.stage, &self.app);
            visibility.apply(&mut self.stage);
            self.suppressed = visibility.hide_cat;
            self.next_check = now + Duration::from_millis(200);
        }
        if self.stage.hidden || self.suppressed {
            if self.listeners.take().is_some() {
                self.stage.cancel_grab();
                self.cat.hide();
                self.toy.hide();
                self.decoration.hide();
                self.silence();
            }
            self.schedule(if playing {
                16
            } else if self.suppressed {
                200
            } else {
                400
            });
            return;
        } else if self.listeners.is_none() {
            self.buttons = NSEvent::pressedMouseButtons();
            self.ignore_held = self.buttons & 1 != 0;
            self.listeners = Some(Listeners::register(self.toy.win.windowNumber()));
            self.stage.pet.reset(p);
            self.stage.align(p);
        }
        if inside {
            self.cat.hide();
            self.decoration.hide();
            self.stage.tick_toy(dt, p);
            self.draw_toy(p);
            self.schedule(if playing || self.stage.toy.active() {
                16
            } else {
                50
            });
            return;
        }
        let down = NSEvent::pressedMouseButtons();
        let s = &mut self.stage;
        s.size = s.prefs.pixels(1.) as f32;
        if let Some(origin) = q.grab {
            s.grab(origin);
        }
        let on_toy = s.toy.held || q.hide_ball;
        if s.toy.held && (q.release || (q.grab.is_none() && down & 1 == 0)) {
            s.release_toy(p, dt);
        }
        if !on_toy {
            if let Some(key) = q.press {
                s.press_btn(key, p);
            } else if self.listeners.as_ref().is_some_and(|m| m.global.is_none()) {
                let changed = down & (!self.buttons);
                if changed & 1 != 0 {
                    s.press_btn(0, p);
                } else if changed & 2 != 0 {
                    s.press_btn(2, p);
                } else if changed & 4 != 0 {
                    s.press_btn(1, p);
                }
            }
            if q.release {
                s.lift_btn(p);
            } else if self.listeners.as_ref().is_some_and(|m| m.global.is_none()) {
                if (!down) & self.buttons & 1 != 0 {
                    s.lift_btn(p);
                }
            }
            if q.wheel != 0. || q.wheel_x != 0. {
                s.scroll2(q.wheel_x, q.wheel);
            }
            if q.wheel_ended {
                s.pet.end_wheel();
            }
        }
        self.buttons = down;
        let dt = if q.grab.is_some()
            || q.press.is_some()
            || q.wheel != 0.
            || q.wheel_x != 0.
            || q.key != 0
        {
            dt.min(0.016)
        } else {
            dt
        };
        self.ignore_held &= down & 1 != 0 && !q.release && q.press != Some(0);
        let held = !self.ignore_held && !q.release && (q.press == Some(0) || down & 1 != 0);
        s.step(dt, p, held);
        let frame = s.pet.frame();
        let scene = s.composition();
        let old_layer = self.last.map(|(_, _, previous)| previous.layer);
        let px = s.prefs.pixels(self.backing);
        let pixels = if self.last != Some((frame, px, scene)) {
            self.last = Some((frame, px, scene));
            Some(self.cache.composed(frame, px, scene))
        } else {
            None
        };
        if old_layer != Some(scene.layer) {
            // Passive panels only. Keep the pointer decoration above the
            // drag preview, and return to floating-window levels on release.
            let level = match scene.layer {
                art::CatLayer::Behind => NSFloatingWindowLevel,
                art::CatLayer::InFront => NSFloatingWindowLevel + 2,
                art::CatLayer::Dragging => NSScreenSaverWindowLevel - 2,
            };
            self.cat.win.setLevel(level);
            self.decoration.win.setLevel((level + 1).max(6));
        }
        self.cat
            .show(s.pet.pos, s.size, px, pixels, s.prefs.opacity as f64 / 100.);
        // A background app cannot reliably hide other apps’ cursors. Keep the real hotspot
        // unobstructed and place the optional winding beside it using a passive panel.
        if s.prefs.yarn_cursor {
            let size = 32. * s.prefs.yarn_scale(1.);
            let n = (self.backing * size).round() as u32;
            let x = if p.x + size > s.bounds.right {
                -0.5
            } else {
                0.5
            };
            let y = if p.y + size > s.bounds.bottom {
                -0.5
            } else {
                0.5
            };
            let image = if n != self.yarn_px || self.decoration.pts != size {
                let mut pix = Pixmap::new(n, n).unwrap();
                art::yarn_cursor(&mut pix);
                self.yarn_px = n;
                Some(pix)
            } else {
                None
            };
            self.decoration.show(
                p + pt(x, y) * size,
                size,
                n,
                image.as_ref().map(|i| i.data()),
                1.,
            );
        } else {
            self.decoration.hide();
        }
        let cue = s.pet.take_sound();
        let ms = s.wait_ms();
        self.draw_toy(p);
        if let Some(cue) = cue {
            self.play(cue);
        }
        self.schedule(if playing { 16 } else { ms });
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        if let Some(t) = self.timer.take() {
            t.invalidate();
        }
        NSStatusBar::systemStatusBar().removeStatusItem(&self.status);
    }
}
pub fn error(msg: &str) {
    eprintln!("Mewstep · {msg}");
}
pub fn run() -> ResultOf<()> {
    let mtm = MainThreadMarker::new().ok_or("AppKit 必须在主线程启动")?;
    autoreleasepool(|_| {
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let mut host = Host::new(mtm, app.clone())?;
        if let Some(path) = super::diagnostic_file() {
            host.frame();
            let ok = host.cat.win.ignoresMouseEvents()
                && host.decoration.win.ignoresMouseEvents()
                && !host.toy.win.ignoresMouseEvents();
            if !ok {
                return Err("macOS hit testing".into());
            }
            fs::write(path, "OK nonactivating panel and toy").map_err(|e| e.to_string())?;
            return Ok(());
        }
        if !std::env::args_os().any(|s| s == "--background") {
            host.settings.show(&app);
        }
        host.schedule(16);
        HOST.with(|slot| *slot.borrow_mut() = Some(host));
        app.run();
        HOST.with(|slot| {
            slot.take();
        });
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_distinguishes_detents_and_fractional_trackpad_motion() {
        let none = NSEventPhase::None;
        assert_eq!(
            wheel_input(0., -1., false, none, none),
            Some((pt(0., -WHEEL_NOTCH), false))
        );
        assert_eq!(
            wheel_input(0.5, 0., true, NSEventPhase::Changed, none),
            Some((pt(-1., 0.), false))
        );
        assert_eq!(
            wheel_input(0., 0., true, NSEventPhase::MayBegin, none),
            None
        );
    }

    #[test]
    fn finger_lift_signals_release_without_forwarding_native_momentum() {
        let none = NSEventPhase::None;
        for phase in [NSEventPhase::Ended, NSEventPhase::Cancelled] {
            assert_eq!(
                wheel_input(0., 0., true, phase, none),
                Some((pt(0., 0.), true))
            );
        }
        assert_eq!(
            wheel_input(0., 30., true, none, NSEventPhase::Began),
            Some((pt(0., 0.), true))
        );
        for phase in [NSEventPhase::Changed, NSEventPhase::Ended] {
            assert_eq!(wheel_input(20., -50., true, none, phase), None);
        }
    }
}
