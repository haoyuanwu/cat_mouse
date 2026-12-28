//! Per-screen placement and a shared, bounded animation cache for native hosts.
use crate::{art, motion::*};
use std::collections::VecDeque;
use tiny_skia::Pixmap;

// The canvas includes room for the extended tail and rotating limbs.
pub const SIZES: [u32; 5] = [116, 156, 196, 244, 310];
const DEFAULT_SIZE: u8 = 1;
pub const LEVELS: [u8; 5] = [0, 20, 40, 70, 100];
pub const HIDE: u16 = 1;
pub const TOY: u16 = 2;
pub const NEAR: u16 = 3;
pub const CALM: u16 = 4;
pub const FULLSCREEN: u16 = 5;
pub const OPEN_STUDIO: u16 = 6;
pub const EXIT: u16 = 7;
pub const MUTE: u16 = 8;
pub const YARN_CURSOR: u16 = 9;
pub const DIZZY: u16 = 10;
pub const OPEN_SETTINGS: u16 = 11;
pub const DEFAULTS: u16 = 12;
pub const OPACITY: u16 = 200;
pub const CAT: u16 = 20;
pub const SIZE: u16 = 40;
pub const VOLUME: u16 = 60;
pub const ACTION: u16 = 100;
pub const SPEED: u16 = 130;
pub const AUTO_REST: u16 = 140;
pub const CLICK_REACTIONS: u16 = 150;
pub const SETTINGS: &str = "settings.ini";
pub const APP_NAME: &str = "爪爪跟班 · Mewstep";
pub const STUDIO_NAME: &str = "Mewstep.html";

#[derive(Clone, Debug, PartialEq)]
pub struct Prefs {
    pub cat: u8,
    pub size: u8,
    pub opacity: u8,
    pub volume: u8,
    pub speed: u8,
    pub near: bool,
    pub calm: bool,
    pub hide_fullscreen: bool,
    pub rest: u8,
    pub click_reactions: bool,
    pub yarn_cursor: bool,
    pub desktop_yarn: bool,
    pub dizzy: bool,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            cat: 0,
            size: DEFAULT_SIZE,
            opacity: 100,
            volume: 0,
            speed: 1,
            near: true,
            calm: false,
            hide_fullscreen: true,
            rest: 1,
            click_reactions: true,
            yarn_cursor: false,
            desktop_yarn: false,
            dizzy: true,
        }
    }
}
impl Prefs {
    pub fn decode(text: &str) -> Self {
        let mut p = Self::default();
        for line in text.lines() {
            if let Some((k, v)) = line.trim().split_once('=') {
                let Ok(n) = v.parse::<u8>() else { continue };
                match k {
                    "cat" if n < 4 => p.cat = n,
                    "size" if n < 5 => p.size = n,
                    "opacity" => p.opacity = n.clamp(10, 100),
                    "volume" if n < 5 => p.volume = n,
                    "speed" if n < 3 => p.speed = n,
                    "near" => p.near = n == 1,
                    "calm" => p.calm = n == 1,
                    "fullscreen" => p.hide_fullscreen = n == 1,
                    "rest" if n < 3 => p.rest = n,
                    "click" => p.click_reactions = n == 1,
                    "yarn_cursor" => p.yarn_cursor = n == 1,
                    "desktop_yarn" => p.desktop_yarn = n == 1,
                    "dizzy" => p.dizzy = n == 1,
                    _ => {}
                }
            }
        }
        p
    }
    pub fn encode(&self) -> String {
        format!("cat={}\nsize={}\nopacity={}\nvolume={}\nspeed={}\nnear={}\ncalm={}\nfullscreen={}\nrest={}\nclick={}\nyarn_cursor={}\ndesktop_yarn={}\ndizzy={}\n",
        self.cat,self.size,self.opacity,self.volume,self.speed,u8::from(self.near),u8::from(self.calm),u8::from(self.hide_fullscreen),self.rest,u8::from(self.click_reactions),u8::from(self.yarn_cursor),u8::from(self.desktop_yarn),u8::from(self.dizzy))
    }
    pub fn alpha(&self) -> u8 {
        ((u16::from(self.opacity) * 255 + 50) / 100) as u8
    }
    pub fn level(&self) -> u8 {
        LEVELS[self.volume as usize]
    }
    pub fn pixels(&self, dpi: f32) -> u32 {
        (SIZES[self.size as usize] as f32 * dpi)
            .round()
            .clamp(64., 640.) as u32
    }
    /// Relative to the original small cat at 100% display scaling. Use the
    /// rendered span so that the high-DPI pixel cap also applies to the yarn.
    pub fn yarn_scale(&self, dpi: f32) -> f32 {
        self.pixels(dpi) as f32 / SIZES[DEFAULT_SIZE as usize] as f32
    }
}
#[derive(Clone, Debug)]
pub enum Item {
    Choice(u16, String, bool),
    Group(&'static str, Vec<Item>),
    Divider,
}
impl Item {
    pub fn command(id: u16, text: &str, on: bool) -> Self {
        Self::Choice(id, text.into(), on)
    }
    fn options(id: u16, label: &'static str, names: &[&str], now: u8) -> Self {
        Self::Group(
            label,
            names
                .iter()
                .enumerate()
                .map(|(i, s)| Self::command(id + i as u16, s, i == now as usize))
                .collect(),
        )
    }
}
pub struct Stage {
    pub prefs: Prefs,
    pub pet: Pet,
    pub toy: Yarn,
    pub hidden: bool,
    flip_x: bool,
    flip_y: bool,
    // An unattended toy stays on its own monitor as the cat follows the mouse.
    toy_screen: Option<(Bounds, f32)>,
    pub size: f32,
    pub scale: f32,
    pub bounds: Bounds,
    last_volume: u8,
}
impl Stage {
    pub fn new(prefs: Prefs, pos: Point) -> Self {
        let mut pet = Pet::new(pos);
        pet.cat = prefs.cat;
        let last_volume = if prefs.volume == 0 { 2 } else { prefs.volume };
        Self {
            prefs,
            pet,
            toy: Yarn::default(),
            hidden: false,
            flip_x: false,
            flip_y: false,
            toy_screen: None,
            size: 112.,
            scale: 1.,
            bounds: Bounds {
                left: 0.,
                top: 0.,
                right: 1920.,
                bottom: 1080.,
            },
            last_volume,
        }
    }
    pub fn menu(&self) -> Vec<Item> {
        use Item::*;
        let p = &self.prefs;
        vec![
            Item::command(OPEN_SETTINGS, "猫咪设置…", false),
            Item::command(
                HIDE,
                if self.hidden {
                    "继续跟随"
                } else {
                    "暂停并隐藏"
                },
                false,
            ),
            Item::options(CAT, "选择猫咪", &CAT_NAMES, p.cat),
            Item::options(
                SIZE,
                "猫咪大小",
                &["迷你", "小", "中", "大", "超大"],
                p.size,
            ),
            Item::options(
                VOLUME,
                "音量",
                &["静音", "20%", "40%", "70%", "100%"],
                p.volume,
            ),
            Divider,
            Item::command(
                YARN_CURSOR,
                if cfg!(target_os = "macos") {
                    "指针旁显示毛线球"
                } else {
                    "毛线球光标"
                },
                p.yarn_cursor,
            ),
            Item::command(TOY, "丢个毛线球", p.desktop_yarn),
            Item::options(ACTION, "表演动作", &CLIP_NAMES, 255),
            Item::command(OPEN_STUDIO, "动作图鉴与导出（浏览器）", false),
            Divider,
            Group(
                "跟随设置",
                vec![
                    Item::options(SPEED, "跟随速度", &["悠闲", "自然", "敏捷"], p.speed),
                    Item::options(AUTO_REST, "休息间隔", &["很快", "适中", "稍晚"], p.rest),
                    Item::command(NEAR, "贴近指针", p.near),
                    Item::command(CLICK_REACTIONS, "响应点击、拖动和滚轮", p.click_reactions),
                    Item::command(DIZZY, "大幅甩动时触发眩晕", p.dizzy),
                    Item::command(CALM, "减少动态效果", p.calm),
                    Item::command(FULLSCREEN, "全屏时自动隐藏", p.hide_fullscreen),
                ],
            ),
            Divider,
            Item::command(EXIT, "退出爪爪跟班", false),
        ]
    }
    pub fn command(&mut self, id: u16, pointer: Point) {
        match id {
            HIDE => {
                self.hidden = !self.hidden;
                self.cancel_grab();
                self.pet.reset(pointer);
                self.align(pointer);
            }
            DEFAULTS => {
                self.prefs = Prefs::default();
                self.toy = Yarn::default();
                self.toy_screen = None;
                self.last_volume = 2;
                self.pet.cat = self.prefs.cat;
                self.pet.reset(pointer);
                self.size = self.prefs.pixels(self.scale) as f32;
                self.align(pointer);
            }
            OPACITY..=300 => self.prefs.opacity = (id - OPACITY).clamp(10, 100) as u8,
            TOY => {
                self.prefs.desktop_yarn = !self.prefs.desktop_yarn;
                if self.prefs.desktop_yarn {
                    self.show_toy(pointer);
                } else {
                    self.cancel_grab();
                    self.toy.hide();
                }
            }
            YARN_CURSOR => self.prefs.yarn_cursor = !self.prefs.yarn_cursor,
            NEAR => self.prefs.near = !self.prefs.near,
            DIZZY => self.prefs.dizzy = !self.prefs.dizzy,
            CALM => self.prefs.calm = !self.prefs.calm,
            FULLSCREEN => self.prefs.hide_fullscreen = !self.prefs.hide_fullscreen,
            CLICK_REACTIONS => self.prefs.click_reactions = !self.prefs.click_reactions,
            MUTE => {
                if self.prefs.volume > 0 {
                    self.last_volume = self.prefs.volume;
                    self.prefs.volume = 0;
                } else {
                    self.prefs.volume = self.last_volume;
                    self.pet.cue(Clip::Meow);
                }
            }
            CAT..=23 => {
                self.prefs.cat = (id - CAT) as u8;
                self.pet.change_cat(self.prefs.cat);
                self.hidden = false;
            }
            SIZE..=44 => {
                let old_radius = self.toy_radius();
                self.prefs.size = (id - SIZE) as u8;
                self.size = self.prefs.pixels(self.scale) as f32;
                self.pet.span = self.size;
                self.fit_toy(old_radius);
            }
            SPEED..=132 => self.prefs.speed = (id - SPEED) as u8,
            AUTO_REST..=142 => self.prefs.rest = (id - AUTO_REST) as u8,
            VOLUME..=64 => {
                self.prefs.volume = (id - VOLUME) as u8;
                if self.prefs.volume > 0 {
                    self.last_volume = self.prefs.volume;
                    self.pet.cue(Clip::Meow);
                }
            }
            ACTION..=116 => {
                self.hidden = false;
                self.pet.cue(Clip::from_id((id - ACTION) as u8));
            }
            _ => {}
        }
    }
    fn show_toy(&mut self, pointer: Point) {
        if self.toy_screen.is_some() {
            self.toy.visible = true;
            return;
        }
        let b = self.bounds;
        self.toy_screen = Some((b, self.scale));
        let side = if pointer.x > (b.left + b.right) * 0.5 {
            0.12
        } else {
            0.88
        };
        let first = pt(b.left + b.width() * side, b.top + b.height() * 0.64);
        let margin = self.toy_radius() * 1.5;
        self.toy.place(b.clamp(first, margin, margin));
    }
    pub fn set_toy_screen(&mut self, bounds: Bounds, scale: f32) {
        if self.toy_screen.is_some_and(|old| old != (bounds, scale)) {
            let old_radius = self.toy_radius();
            self.toy_screen = Some((bounds, scale));
            self.fit_toy(old_radius);
        }
    }
    fn fit_toy(&mut self, old_radius: f32) {
        if let Some((bounds, _)) = self.toy_screen {
            self.toy.fit(bounds, old_radius, self.toy_radius());
        }
    }
    pub fn toy_radius(&self) -> f32 {
        // The ball may remain on a different display from the pointer.
        let dpi = self.toy_screen.map_or(self.scale, |(_, scale)| scale);
        YARN_RADIUS * self.prefs.yarn_scale(dpi)
    }
    pub fn composition(&self) -> art::Composition {
        art::Composition::new(&self.pet, &self.toy, self.toy_radius())
    }
    pub fn toy_bounds(&self) -> Bounds {
        self.toy_screen.map_or(self.bounds, |(b, _)| b)
    }
    pub fn tick_toy(&mut self, dt: f32, p: Point) {
        if self.toy.visible {
            self.toy.tick(dt, p, self.toy_bounds(), self.toy_radius());
        }
    }
    pub fn grab(&mut self, p: Point) {
        if self.toy.visible && !self.toy.held && !self.hidden {
            self.pet.release_at(p, true);
            self.press_cat_button(0, p);
            let center = self
                .toy
                .hit_center(p, self.toy_radius())
                .unwrap_or(self.toy.pos);
            self.toy.grab_at(p, center, self.scale);
        }
    }
    pub fn release_toy(&mut self, p: Point, elapsed: f32) {
        if self.toy.held {
            let tap = self
                .toy
                .release_at(p, elapsed, self.toy_bounds(), self.toy_radius());
            self.pet.release_on_yarn(p, tap);
        }
    }
    pub fn cancel_grab(&mut self) {
        if self.toy.held {
            self.toy.cancel();
            self.pet.release_at(self.pet.pointer, true);
        }
    }
    pub fn react(&mut self, button: u8) {
        if !self.hidden && self.prefs.click_reactions && !self.toy.held {
            self.pet.press(button);
        }
    }
    /// The primary gesture starts on down. Release confirms a short tap.
    /// The other two buttons have no drag action and strike immediately.
    pub fn press_btn(&mut self, button: u8, p: Point) {
        // Raw button events and the toy's native window do not always arrive
        // together during a fast roll. Both routes use the same grip.
        if button == 0
            && !self.pet.primary_down()
            && self.toy.hit_center(p, self.toy_radius()).is_some()
        {
            self.grab(p);
            return;
        }
        self.press_cat_button(button, p);
    }
    fn press_cat_button(&mut self, button: u8, p: Point) {
        if self.hidden || !self.prefs.click_reactions || self.toy.held {
            return;
        }
        self.pet.span = self.size;
        self.pet.scale = self.scale;
        self.pet.press_at(button, p);
    }
    pub fn lift_btn(&mut self, p: Point) {
        if self.toy.held {
            self.release_toy(p, 1. / 60.);
        } else {
            self.pet.release_at(p, false);
        }
    }
    pub fn scroll(&mut self, delta: f32) {
        self.scroll2(0., delta);
    }
    pub fn scroll2(&mut self, dx: f32, dy: f32) {
        if !self.hidden && self.prefs.click_reactions && !self.toy.held {
            self.pet.reduced = self.prefs.calm;
            self.pet.wheel(dx, dy);
        }
    }
    pub fn reset_screen(&mut self, p: Point) {
        if self.toy.held {
            self.set_toy_screen(self.bounds, self.scale);
        }
        if self.pet.primary_down() || self.pet.rolling() {
            self.pet.move_gesture_to_screen(p, self.size);
        } else {
            self.pet.reset(p);
            self.align(p);
        }
    }
    /// Side changes use hysteresis so that a pointer near the screen edge never makes the pet oscillate.
    fn offset(&mut self, p: Point) -> Point {
        let s = self.size;
        if self.prefs.near || self.pet.clip.strike() {
            return (self.pet.ground_shift() + self.pet.reach()) * (-1.);
        }
        let x = 0.46;
        let y = 0.35;
        let b = self.bounds;
        if p.x + s * (x + 0.4) > b.right {
            self.flip_x = true;
        } else if p.x + s * (x + 0.87) < b.right {
            self.flip_x = false;
        }
        if p.y + s * (y + 0.42) > b.bottom {
            self.flip_y = true;
        } else if p.y + s * (y + 0.84) < b.bottom {
            self.flip_y = false;
        }
        pt(
            if self.flip_x { -x * s } else { x * s },
            if self.flip_y { -y * s } else { y * s },
        )
    }
    pub fn align(&mut self, p: Point) {
        if self.prefs.desktop_yarn && self.toy_screen.is_none() {
            self.show_toy(p);
        }
        self.pet.span = self.size;
        self.pet.scale = self.scale;
        let goal = p + self.offset(p);
        self.pet.pos = self.bounds.clamp(goal, self.size * 0.415, self.size * 0.39);
    }
    pub fn step(&mut self, dt: f32, p: Point, drag: bool) {
        if self.hidden {
            return;
        }
        let scale = self.scale.max(0.1);
        self.pet.scale = scale;
        self.pet.span = self.size;
        self.pet.rest_delay = [0.75, 1.30, 8.5][self.prefs.rest as usize];
        self.pet.speed_factor = [0.62, 1., 1.65][self.prefs.speed as usize];
        self.pet.reduced = self.prefs.calm;
        self.pet.allow_dizzy = self.prefs.dizzy;
        if self.toy.held {
            self.tick_toy(dt, p);
        }
        let drag = (drag || self.toy.held) && self.prefs.click_reactions;
        self.pet.sample(p, drag);
        self.pet.hold_active = false;
        self.pet.hold_up = if self.pet.clip == Clip::Drag {
            self.pet
                .drag_height(p)
                .max(if self.toy.dragging() { 0.075 } else { 0. })
        } else {
            0.
        };
        let tracking = self.prefs.near
            || self.pet.clip.strike()
            || self.pet.primary_down()
            || self.pet.rolling();
        // A toy drag owns the same directional grip as an icon drag. Keep the
        // paws near the top of the ball even when grabbed by its outer edge.
        let aim = if self.toy.dragging() && self.pet.primary_down() {
            self.toy.pos - pt(0., self.toy_radius() * 0.20)
        } else {
            p
        };
        let goal = if tracking {
            self.pet.follow_point(dt, aim)
        } else {
            aim + self.offset(aim)
        };
        let dest = if self.pet.clip == Clip::Drag {
            self.bounds.clamp(goal, self.size * 0.16, self.size * 0.25)
        } else {
            self.bounds.clamp(goal, self.size * 0.415, self.size * 0.39)
        };
        self.pet.tick(dt, dest);
        if self.toy.visible && !self.toy.held {
            let (bounds, r) = (self.toy_bounds(), self.toy_radius());
            self.toy.roll_past(&mut self.pet, dt, bounds, r);
        }
    }
    pub fn wait_ms(&self) -> u32 {
        if self.hidden {
            500
        } else if self.toy.active() {
            16
        } else {
            self.pet.update_ms()
        }
    }
}

pub struct Cache {
    pixels: Pixmap,
    entries: VecDeque<(Frame, Vec<u8>)>,
    limit: usize,
    pub hits: u64,
    pub misses: u64,
}
impl Default for Cache {
    fn default() -> Self {
        Self::new(112)
    }
}
impl Cache {
    pub fn new(px: u32) -> Self {
        let size = px.clamp(32, 768);
        let limit = (12 * 1024 * 1024 / (size * size * 4)).clamp(4, 224) as usize;
        Self {
            pixels: Pixmap::new(size, size).unwrap(),
            entries: VecDeque::new(),
            limit,
            hits: 0,
            misses: 0,
        }
    }
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    pub fn bytes(&self) -> usize {
        self.entries.len() * self.pixels.data().len()
    }
    /// Returns premultiplied RGBA. Cached sprite memory is bounded independently of the number of cats.
    pub fn get(&mut self, frame: Frame, px: u32) -> &[u8] {
        self.composed(frame, px, art::Composition::default())
    }
    pub fn composed(&mut self, frame: Frame, px: u32, scene: art::Composition) -> &[u8] {
        if self.pixels.width() != px {
            *self = Self::new(px);
        }
        // A continuous pose (world-space foot locks, yaw and blend) will not
        // recur. Drawing it straight into scratch preserves the sleep frames,
        // avoids a full copy per frame and keeps allocation out of motion.
        if scene.overlapping()
            || frame.live.is_some()
            || (frame.clip == Clip::Sleep && self.limit < frame.clip.frames() as usize)
        {
            self.misses += 1;
            art::draw_composed(&mut self.pixels, frame, false, scene);
            return self.pixels.data();
        }
        if let Some(i) = self.entries.iter().position(|e| e.0 == frame) {
            self.hits += 1;
            if i > 0 {
                let e = self.entries.remove(i).unwrap();
                self.entries.push_front(e);
            }
        } else {
            self.misses += 1;
            art::draw(&mut self.pixels, frame, false);
            let mut dst = if self.entries.len() >= self.limit {
                self.entries.pop_back().unwrap().1
            } else {
                vec![0; self.pixels.data().len()]
            };
            dst.copy_from_slice(self.pixels.data());
            self.entries.push_front((frame, dst));
        }
        &self.entries[0].1
    }
}

#[cfg(test)]
mod playback_tests;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefs_sanitize() {
        let p = Prefs::decode("cat=3\nsize=100\nvolume=99\nrest=2\ninvalid");
        assert_eq!(p.cat, 3);
        assert_eq!(p.size, 1);
        assert_eq!(p.level(), 0);
        assert_eq!(Prefs::decode(&p.encode()), p);
    }
    #[test]
    fn pause_mute_switch() {
        let p = pt(600., 400.);
        let mut s = Stage::new(Prefs::default(), p);
        s.command(MUTE, p);
        assert!(s.prefs.level() > 0);
        s.command(CAT + 3, p);
        assert_eq!(s.pet.cat, 3);
        s.command(HIDE, p);
        assert!(s.hidden);
        // Near mode aligns the paws with the pointer.
        assert!((s.pet.ground() + s.pet.reach() - p).len() < 0.001);
        let paused = s.pet.pos;
        s.step(0.04, pt(900., 600.), false);
        assert_eq!(s.pet.pos, paused);
        s.command(HIDE, pt(900., 600.));
        assert!(!s.hidden);
        assert!((s.pet.ground() + s.pet.reach() - pt(900., 600.)).len() < 0.001);
    }
    #[test]
    fn handles_negative_coordinates() {
        let p = pt(-180., -60.);
        let mut s = Stage::new(Prefs::default(), p);
        s.bounds = Bounds {
            left: -1280.,
            top: -1200.,
            right: -179.,
            bottom: -59.,
        };
        for _ in 0..40 {
            s.step(0.04, p, false);
        }
        assert!(s.pet.pos.x < -225. && s.pet.pos.y < -100.);
    }
    #[test]
    fn cache_hits_and_invalidates() {
        let mut c = Cache::new(96);
        let f = Frame::new(0, Clip::Sleep, 0, 2);
        assert_eq!(c.get(f, 96).len(), 96 * 96 * 4);
        c.get(f, 96);
        assert_eq!(c.hits, 1);
        assert_eq!(c.get(f, 120).len(), 120 * 120 * 4);
        assert_eq!(c.hits, 0);
    }
}
