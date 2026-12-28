//! Small, dependency-free WebAssembly ABI. All pixels, poses, and mouse behavior are shared with the desktop host.
use crate::{art, motion::*};
use std::cell::RefCell;
use tiny_skia::Pixmap;
struct Play {
    pet: Pet,
    ball: Yarn,
    rect: Bounds,
    size: f32,
    ball_radius: f32,
    goal: Point,
    last_ball: Option<YarnFrame>,
    ball_revision: u32,
    scratch: Pixmap,
    current: Frame,
    composition: art::Composition,
    revision: u32,
    lift: f32,
}
impl Play {
    fn new() -> Self {
        Self {
            pet: Pet::new(pt(400., 300.)),
            ball: Yarn::default(),
            rect: Bounds {
                left: 0.,
                top: 0.,
                right: 800.,
                bottom: 600.,
            },
            size: 300.,
            ball_radius: 300. * 0.078,
            goal: pt(400., 300.),
            last_ball: None,
            ball_revision: 0,
            current: Frame::default(),
            composition: art::Composition::default(),
            revision: 0,
            lift: 0.,
            scratch: Pixmap::new(64, 64).unwrap(),
        }
    }
    fn center(&mut self) {
        let middle = pt(self.rect.width() * 0.5, self.rect.height() * 0.51);
        self.pet.reset(middle);
        self.goal = middle + self.pet.ground_shift() + self.pet.reach();
        self.pet.reset(self.goal);
        self.pet.pos = middle;
        self.lift = 0.;
        self.ball.cancel();
    }
    fn place_toy(&mut self) {
        let (w, h) = (self.rect.width(), self.rect.height());
        self.ball.place(pt(w * 0.75, h * 0.74));
        self.ball.cancel();
    }
    fn step(&mut self, dt: f32) -> u32 {
        let radius = self.ball_radius;
        if self.ball.held {
            self.ball.tick(dt, self.goal, self.rect, radius);
        }
        self.pet.hold_up = self
            .lift
            .min(0.13)
            .max(self.pet.drag_height(self.goal))
            .max(if self.ball.dragging() { 0.075 } else { 0. });
        let aim = if self.ball.dragging() {
            self.ball.pos - pt(0., radius * 0.20)
        } else {
            self.goal
        };
        let target = self.pet.follow_point(dt, aim);
        let inset = (self.rect.width().min(self.rect.height()) * 0.3).min(self.size * 0.39);
        let dest = if self.pet.clip == Clip::Drag {
            self.rect.clamp(
                target,
                inset.min(self.size * 0.16),
                inset.min(self.size * 0.25),
            )
        } else {
            self.rect.clamp(target, inset, inset)
        };
        self.pet.tick(dt, dest);
        self.ball.roll_past(&mut self.pet, dt, self.rect, radius);
        if self.last_ball != Some(self.ball.frame) {
            self.last_ball = Some(self.ball.frame);
            self.ball_revision = (self.ball_revision + 1) % 1_000_000;
        }
        let next = self.pet.frame();
        let scene = art::Composition::new(&self.pet, &self.ball, radius);
        if self.current != next || self.composition != scene {
            self.current = next;
            self.composition = scene;
            self.revision = (self.revision + 1) % 1_000_000;
        }
        self.pet.take_sound().map_or(0, |s| s as u32)
    }
}
thread_local! {static APP:RefCell<Play>=RefCell::new(Play::new());}
fn session<R>(f: impl FnOnce(&mut Play) -> R) -> R {
    APP.with(|s| f(&mut s.borrow_mut()))
}
#[no_mangle]
pub extern "C" fn resize(w: f32, h: f32, px: f32, speed: f32, calm: u32, zoom: f32) {
    session(|app| {
        let changed = app.rect.width() != w || app.rect.height() != h;
        app.rect = Bounds {
            left: 0.,
            top: 0.,
            right: w.max(1.),
            bottom: h.max(1.),
        };
        let old_radius = app.ball_radius;
        let zoom = if zoom.is_finite() && zoom > 0. {
            zoom
        } else {
            1.
        };
        // Clamp the default size to the viewport before applying the slider.
        // Otherwise the ball stays fixed at the lower limit on small screens.
        app.ball_radius = (px * 0.078 / zoom).clamp(17., 33.) * zoom;
        app.size = px;
        app.pet.speed_factor = speed;
        app.pet.reduced = calm != 0;
        app.pet.scale = (px / 300.).clamp(0.55, 1.5);
        app.pet.rest_delay = 1.30;
        app.pet.span = px;
        if changed {
            app.center();
            app.place_toy();
        } else if old_radius != app.ball_radius {
            app.ball.fit(app.rect, old_radius, app.ball_radius);
        }
    });
}
#[no_mangle]
pub extern "C" fn select_cat(id: u32, quiet: u32) {
    session(|app| {
        if quiet != 0 {
            app.pet.cat = (id as u8).min(3);
        } else {
            app.pet.change_cat(id as u8);
        }
    });
}
#[no_mangle]
pub extern "C" fn point(x: f32, y: f32, down: u32) {
    session(|s| {
        s.goal = pt(x, y);
        s.pet.sample(s.goal, s.ball.held || down != 0);
    });
}
#[no_mangle]
pub extern "C" fn interact(kind: u32, arg: f32) {
    session(|a| match kind {
        0 => a.pet.press(arg as u8),
        1 => a.pet.wheel(0., -arg),
        2 => a.pet.cue(Clip::from_id(arg as u8)),
        3 => {
            a.pet.press_at(0, a.goal);
            let center = a
                .ball
                .hit_center(a.goal, a.ball_radius)
                .unwrap_or(a.ball.pos);
            a.ball.grab_at(a.goal, center, a.pet.scale);
        }
        4 => {
            if a.ball.held {
                let tap = a.ball.release_at(a.goal, 1. / 60., a.rect, a.ball_radius);
                a.pet.release_on_yarn(a.goal, tap);
            }
        }
        5 => {
            a.center();
            a.place_toy();
        }
        6 => {
            if a.ball.held {
                a.pet.release_at(a.goal, true);
            }
            if a.ball.visible {
                a.ball.hide();
            } else {
                a.ball.visible = true;
            }
        }
        7 => a.center(),
        8 => a.pet.sample(a.goal, false),
        9 => a.lift = arg.clamp(0., 1.),
        10 => {
            a.pet.press_at(arg as u8, a.goal);
        }
        11 => {
            a.ball.cancel();
            a.pet.release_at(a.goal, true);
            a.lift = 0.;
        }
        12 => a.pet.end_wheel(),
        _ => {}
    });
}
#[no_mangle]
pub extern "C" fn step(dt: f32) -> u32 {
    session(|s| s.step(dt))
}
#[no_mangle]
pub extern "C" fn wheel2(dx: f32, dy: f32) {
    session(|a| {
        a.pet.wheel(dx, -dy);
    })
}
#[no_mangle]
pub extern "C" fn prop(n: u32) -> f32 {
    session(|a| {
        let f = a.current;
        match n {
            0 => a.pet.pos.x,
            1 => a.pet.pos.y,
            2 => f.clip as u8 as f32,
            3 => f.dir as f32,
            4 => f.index as f32,
            5 => a.ball.pos.x,
            6 => a.ball.pos.y,
            7 => a.ball_revision as f32,
            8 => a.ball_radius,
            9 => u8::from(f.reverse) as f32,
            10 => f.aim as f32,
            11 => f.lift as f32,
            12 => a.revision as f32,
            13 => YARN_CANVAS,
            14 => u8::from(a.ball.visible) as f32,
            15 => u8::from(a.ball.held) as f32,
            17 => u8::from(a.ball.hit_center(a.goal, a.ball_radius).is_some()) as f32,
            16 => match a.composition.layer {
                art::CatLayer::Behind => 3.,
                art::CatLayer::InFront => 5.,
                art::CatLayer::Dragging => 100.,
            },
            _ => 0.,
        }
    })
}
#[no_mangle]
pub extern "C" fn frames(clip: u32) -> u32 {
    Clip::from_id(clip as u8).frames() as u32
}
#[no_mangle]
pub extern "C" fn duration(clip: u32) -> f32 {
    Clip::from_id(clip as u8).duration()
}
#[no_mangle]
pub extern "C" fn pixels(
    cat: u32,
    clip: u32,
    dir: u32,
    index: u32,
    n: u32,
    flags: u32,
) -> *const u8 {
    session(|s| {
        let n = n.clamp(if flags & 16 != 0 { 16 } else { 24 }, 1024);
        if s.scratch.width() != n {
            s.scratch = Pixmap::new(n, n).unwrap();
        }
        let mut f = Frame::new(cat as u8, Clip::from_id(clip as u8), dir as u8, index as u8);
        f.reverse = flags & 2 != 0;
        f.aim = ((flags >> 5) & 3) as u8;
        f.lift = ((flags >> 7) & 3) as u8;
        if flags & 512 != 0 {
            f = s.current;
        }
        if flags & 4 != 0 {
            art::portrait(&mut s.scratch, f.cat);
        } else if flags & 8 != 0 {
            art::yarn(&mut s.scratch, s.ball.frame);
        } else if flags & 16 != 0 {
            art::yarn_cursor(&mut s.scratch);
        } else if flags & 512 != 0 {
            art::draw_composed(&mut s.scratch, f, flags & 1 != 0, s.composition);
        } else {
            art::draw(&mut s.scratch, f, flags & 1 != 0);
        }
        for c in s.scratch.data_mut().chunks_exact_mut(4) {
            let a = c[3] as u32;
            if a > 0 && a < 255 {
                for v in c.iter_mut().take(3) {
                    *v = (((*v as u32) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        s.scratch.data().as_ptr()
    })
}
fn wav(n: u32) -> &'static [u8] {
    match n {
        1 => Sound::Meow,
        2 => Sound::Chirp,
        3 => Sound::Pat,
        _ => Sound::Purr,
    }
    .data()
}
#[no_mangle]
pub extern "C" fn sound_ptr(n: u32) -> *const u8 {
    wav(n).as_ptr()
}
#[no_mangle]
pub extern "C" fn sound_len(n: u32) -> usize {
    wav(n).len()
}
