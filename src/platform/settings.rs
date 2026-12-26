//! Native settings page. Both hosts share the layout, artwork, hit regions
//! and command IDs. System text is drawn with the platform's own type rasterizer.
use mewstep_core::{
    art,
    motion::{Clip, Frame, CAT_NAMES},
    poses,
    stage::*,
};
use std::time::Instant;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke,
    Transform,
};

pub const WIDTH: f32 = 760.;
pub const HEIGHT: f32 = 544.;
pub const CLOSE: u16 = 802;
pub const QUICK_MENU: u16 = 803;
const LOOK: u16 = 800;
const BEHAVIOR: u16 = 801;
const ALPHA_SLIDER: u16 = 810;
const SOUND_SLIDER: u16 = 811;
const DEMO: u16 = 820;
const PREVIEW_CAT: u16 = 824;
const PURPLE: u32 = 0x6551D8;
const TYPE: u32 = 0x29263D;
const SOFT: u32 = 0x69667B;
const PALE: u32 = 0xEFECFF;
const EDGE: u32 = 0xE7E5EF;
const WHITE: u32 = 0xFFFFFF;
const PANEL: f32 = 272.;
const X: f32 = 304.;
const END: f32 = 728.;
const BAR_X: f32 = 423.;
const BAR_W: f32 = 239.;

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}
pub struct Label {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub size: f32,
    pub bold: bool,
    pub color: u32,
    pub align: Align,
}
pub struct Drawing {
    pub pixels: Pixmap,
    pub text: Vec<Label>,
    t: Transform,
    scale: f32,
}
#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    id: u16,
}
impl Area {
    fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}
fn paint(color: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((color >> 16) as u8, (color >> 8) as u8, color as u8, 255);
    p
}
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> tiny_skia::Path {
    let mut b = PathBuilder::new();
    let r = r.min(w * 0.5).min(h * 0.5);
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.quad_to(x + w, y, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.quad_to(x + w, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.quad_to(x, y + h, x, y + h - r);
    b.line_to(x, y + r);
    b.quad_to(x, y, x + r, y);
    b.close();
    b.finish().unwrap()
}
impl Drawing {
    fn new(scale: f32) -> Self {
        let mut pixels = Pixmap::new(
            (scale * WIDTH).round() as u32,
            (scale * HEIGHT).round() as u32,
        )
        .unwrap();
        pixels.fill(Color::WHITE);
        Self {
            pixels,
            t: Transform::from_scale(scale, scale),
            scale,
            text: Vec::with_capacity(36),
        }
    }
    fn box_fill(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) {
        if w <= 0.01 || h <= 0.01 {
            return;
        }
        if r < 0.01 {
            self.pixels.fill_rect(
                Rect::from_xywh(x, y, w, h).unwrap(),
                &paint(c),
                self.t,
                None,
            );
        } else {
            self.pixels.fill_path(
                &rounded(x, y, w, h, r),
                &paint(c),
                FillRule::Winding,
                self.t,
                None,
            );
        }
    }
    fn stroke(&mut self, path: &tiny_skia::Path, c: u32, w: f32) {
        let pen = Stroke {
            width: w,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        self.pixels.stroke_path(path, &paint(c), &pen, self.t, None);
    }
    fn circle(&mut self, x: f32, y: f32, r: f32, c: u32) {
        let p = PathBuilder::from_circle(x, y, r).unwrap();
        self.pixels
            .fill_path(&p, &paint(c), FillRule::Winding, self.t, None);
    }
    fn check(&mut self, x: f32, y: f32, c: u32) {
        let mut p = PathBuilder::new();
        p.move_to(x - 4.3, y - 0.3);
        p.line_to(x - 1.3, y + 2.8);
        p.line_to(x + 4.6, y - 3.2);
        self.stroke(&p.finish().unwrap(), c, 1.85);
    }
    fn label(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        text: impl Into<String>,
        size: f32,
        bold: bool,
        c: u32,
        align: Align,
    ) {
        self.text.push(Label {
            text: text.into(),
            x,
            y,
            width: w,
            size,
            bold,
            color: c,
            align,
        });
    }
    fn title(&mut self, y: f32, text: &str) {
        self.label(X, y, 109., text, 14., true, TYPE, Align::Left);
    }
    fn picture(&mut self, src: &Pixmap, x: f32, y: f32, w: f32, opacity: f32) {
        let paint = PixmapPaint {
            opacity,
            ..Default::default()
        };
        let s = self.scale * w / src.width() as f32;
        let t = Transform::from_row(
            s,
            0.,
            0.,
            s,
            (x * self.scale).round(),
            (y * self.scale).round(),
        );
        self.pixels.draw_pixmap(0, 0, src.as_ref(), &paint, t, None);
    }
    fn star(&mut self, x: f32, y: f32, r: f32, c: u32) {
        let mut p = PathBuilder::new();
        p.move_to(x, y - r);
        p.quad_to(x + 0.13 * r, y - 0.12 * r, x + r, y);
        p.quad_to(x + 0.13 * r, y + 0.12 * r, x, y + r);
        p.quad_to(x - 0.13 * r, y + 0.12 * r, x - r, y);
        p.quad_to(x - 0.13 * r, y - 0.12 * r, x, y - r);
        p.close();
        self.pixels.fill_path(
            &p.finish().unwrap(),
            &paint(c),
            FillRule::Winding,
            self.t,
            None,
        );
    }
}
#[derive(Clone, Copy)]
pub enum Input {
    Move,
    Down,
    Up,
    Cancel,
}
#[derive(Clone, Copy)]
pub enum Key {
    Tab,
    Back,
    Next,
    Enter,
    Escape,
}

pub struct Page {
    pub prefs: Prefs,
    pub hidden: bool,
    areas: Vec<Area>,
    tab: u16,
    hover: u16,
    press: u16,
    focus: u16,
    animation: Option<(u16, Instant)>,
    faces: Vec<Pixmap>,
    ball: Pixmap,
    portrait: Option<(Frame, u32, Pixmap)>,
}
impl Page {
    pub fn new(prefs: Prefs, hidden: bool) -> Self {
        let faces = (0..4)
            .map(|id| {
                let mut pix = Pixmap::new(146, 146).unwrap();
                art::portrait(&mut pix, id);
                pix
            })
            .collect();
        let mut ball = Pixmap::new(120, 120).unwrap();
        art::yarn(&mut ball, Default::default());
        Self {
            prefs,
            hidden,
            areas: Vec::with_capacity(30),
            tab: LOOK,
            hover: 0,
            press: 0,
            focus: 0,
            animation: None,
            faces,
            ball,
            portrait: None,
        }
    }
    pub fn sync(&mut self, p: &Prefs, hidden: bool) {
        if self.prefs.cat != p.cat {
            self.animation = None;
        }
        self.prefs = p.clone();
        self.hidden = hidden;
    }
    pub fn playing(&self) -> bool {
        self.animation.is_some()
    }
    fn hit(&self, x: f32, y: f32) -> u16 {
        self.areas
            .iter()
            .rev()
            .find(|r| r.contains(x, y))
            .map_or(0, |r| r.id)
    }
    pub fn hand(&self, x: f32, y: f32) -> bool {
        self.hit(x, y) != 0
    }
    fn register(&mut self, id: u16, x: f32, y: f32, w: f32, h: f32) {
        self.areas.push(Area { id, x, y, w, h });
    }
    fn selected(&self, id: u16) -> bool {
        self.press == id || self.hover == id
    }
    fn click(&mut self, id: u16) -> u16 {
        match id {
            LOOK | BEHAVIOR => {
                self.tab = id;
                self.hover = 0;
                self.focus = 0;
                0
            }
            DEMO..=822 | PREVIEW_CAT => {
                self.animation = Some((if id == PREVIEW_CAT { DEMO } else { id }, Instant::now()));
                0
            }
            ALPHA_SLIDER | SOUND_SLIDER => 0,
            _ => id,
        }
    }
    fn slide(&self, x: f32) -> u16 {
        let t = ((x - BAR_X) / BAR_W).clamp(0., 1.);
        if self.press == ALPHA_SLIDER {
            OPACITY + 10 + (t * 90.).round() as u16
        } else {
            VOLUME + (t * 4.).round() as u16
        }
    }
    /// Returns a desktop command and whether the window needs redrawing.
    pub fn input(&mut self, event: Input, x: f32, y: f32) -> (u16, bool) {
        let old = (self.hover, self.press, self.focus);
        self.hover = self.hit(x, y);
        let mut cmd = 0;
        match event {
            Input::Down => {
                self.focus = 0;
                self.press = self.hover;
            }
            Input::Up => {
                let pressed = std::mem::take(&mut self.press);
                if pressed == self.hover {
                    cmd = self.click(pressed);
                }
            }
            Input::Cancel => {
                self.press = 0;
                self.hover = 0;
            }
            Input::Move => {}
        }
        if matches!(self.press, ALPHA_SLIDER | SOUND_SLIDER) {
            cmd = self.slide(x);
        }
        let changed = old != (self.hover, self.press, self.focus) || cmd != 0;
        (cmd, changed)
    }
    pub fn key(&mut self, key: Key, shift: bool) -> u16 {
        let len = self.areas.len();
        if len == 0 {
            return 0;
        }
        let index = self.areas.iter().position(|a| a.id == self.focus);
        let forward = match key {
            Key::Escape => return CLOSE,
            Key::Enter => return self.click(self.focus),
            Key::Tab => !shift,
            Key::Back => false,
            Key::Next => true,
        };
        if matches!(key, Key::Back | Key::Next) {
            let d = if forward { 1 } else { -1 };
            match self.focus {
                ALPHA_SLIDER => {
                    return OPACITY + (self.prefs.opacity as i32 + d * 5).clamp(10, 100) as u16
                }
                SOUND_SLIDER => return VOLUME + (self.prefs.volume as i32 + d).clamp(0, 4) as u16,
                _ => {}
            }
        }
        let idx = match (index, forward) {
            (Some(i), true) => (i + 1) % len,
            (Some(i), false) => (i + len - 1) % len,
            (None, true) => 0,
            _ => len - 1,
        };
        self.focus = self.areas[idx].id;
        0
    }
    fn toggle(&mut self, b: &mut Drawing, id: u16, x: f32, y: f32, w: f32, label: &str, on: bool) {
        self.register(id, x - 6., y - 20., w + 12., 40.);
        if self.selected(id) {
            b.box_fill(x - 6., y - 20., w + 12., 40., 9., 0xF6F5FC);
        }
        b.label(x, y, w - 50., label, 14., true, TYPE, Align::Left);
        b.box_fill(
            x + w - 40.,
            y - 11.,
            40.,
            22.,
            11.,
            if on { PURPLE } else { 0xC7C6D2 },
        );
        b.circle(x + w - if on { 11. } else { 29. }, y, 8., WHITE);
    }
    fn segments(
        &mut self,
        b: &mut Drawing,
        y: f32,
        title: &str,
        id: u16,
        items: &[&str],
        value: u8,
    ) {
        b.title(y, title);
        let x = 413.;
        let w = END - x;
        b.box_fill(x, y - 19., w, 38., 10., 0xF1F0F6);
        let cw = (w - 6.) / items.len() as f32;
        for (i, item) in items.iter().enumerate() {
            let pos = x + 3. + cw * i as f32;
            let cmd = id + i as u16;
            self.register(cmd, pos, y - 17., cw, 34.);
            let selected = i == value as usize;
            if selected {
                b.box_fill(pos, y - 14.5, cw, 32., 8., 0xDFDDEA);
                b.box_fill(pos, y - 16., cw, 32., 8., WHITE);
            } else if self.selected(cmd) {
                b.box_fill(pos, y - 16., cw, 32., 8., 0xE4E1F5);
            }
            b.label(
                pos,
                y,
                cw,
                *item,
                13.,
                selected,
                if selected { PURPLE } else { SOFT },
                Align::Center,
            );
        }
    }
    fn slider(&mut self, b: &mut Drawing, id: u16, y: f32, title: &str, t: f32, value: u8) {
        b.title(y, title);
        self.register(id, BAR_X - 12., y - 19., BAR_W + 24., 38.);
        b.box_fill(BAR_X, y - 2.5, BAR_W, 5., 2.5, EDGE);
        b.box_fill(BAR_X, y - 2.5, BAR_W * t, 5., 2.5, PURPLE);
        let pos = BAR_X + BAR_W * t;
        if self.selected(id) {
            b.circle(pos, y, 14., 0xE8E4FF);
        }
        b.circle(pos, y, 9., PURPLE);
        b.circle(pos, y, 5.2, WHITE);
        b.label(
            671.,
            y,
            57.,
            if value == 0 {
                "静音".into()
            } else {
                format!("{value}%")
            },
            13.,
            true,
            TYPE,
            Align::Right,
        );
    }
    fn appearance(&mut self, b: &mut Drawing) {
        b.title(91., "猫咪样式");
        for (i, name) in CAT_NAMES.iter().enumerate() {
            let x = X + 109. * i as f32;
            let cmd = CAT + i as u16;
            let on = self.prefs.cat as usize == i;
            self.register(cmd, x, 112., 97., 104.);
            b.box_fill(
                x,
                112.,
                97.,
                104.,
                14.,
                if on {
                    PALE
                } else if self.selected(cmd) {
                    0xF0EEF9
                } else {
                    0xF6F6F9
                },
            );
            if on {
                b.stroke(&rounded(x + 1., 113., 95., 102., 13.), PURPLE, 1.7);
                b.circle(x + 82., 127., 8., PURPLE);
                b.check(x + 82., 127., WHITE);
            }
            b.picture(&self.faces[i], x + 17., 118., 63., 1.);
            b.label(
                x,
                194.,
                97.,
                *name,
                13.,
                on,
                if on { PURPLE } else { TYPE },
                Align::Center,
            );
        }
        self.segments(
            b,
            261.,
            "猫咪大小",
            SIZE,
            &["迷你", "小", "中", "大", "超大"],
            self.prefs.size,
        );
        self.slider(
            b,
            ALPHA_SLIDER,
            320.,
            "不透明度",
            (self.prefs.opacity as f32 - 10.) / 90.,
            self.prefs.opacity,
        );
        self.slider(
            b,
            SOUND_SLIDER,
            373.,
            "动作音量",
            self.prefs.volume as f32 * 0.25,
            self.prefs.level(),
        );
        self.toggle(
            b,
            YARN_CURSOR,
            X,
            429.,
            END - X,
            if cfg!(target_os = "macos") {
                "指针旁显示毛线球"
            } else {
                "毛线球光标"
            },
            self.prefs.yarn_cursor,
        );
    }
    fn behavior(&mut self, b: &mut Drawing) {
        self.segments(
            b,
            106.,
            "跟随速度",
            SPEED,
            &["悠闲", "自然", "敏捷"],
            self.prefs.speed,
        );
        self.segments(
            b,
            161.,
            "休息间隔",
            AUTO_REST,
            &["很快", "适中", "稍晚"],
            self.prefs.rest,
        );
        b.box_fill(X, 200., END - X, 1., 0., EDGE);
        let p = self.prefs.clone();
        for (i, (id, label, on)) in [
            (NEAR, "贴近指针", p.near),
            (CLICK_REACTIONS, "响应点击、拖动和滚轮", p.click_reactions),
            (DIZZY, "猛摇鼠标时眩晕", p.dizzy),
            (CALM, "减少动态效果", p.calm),
            (FULLSCREEN, "全屏时自动隐藏", p.hide_fullscreen),
        ]
        .into_iter()
        .enumerate()
        {
            self.toggle(b, id, X, 231. + 50. * i as f32, END - X, label, on);
        }
    }
    fn scene(&mut self, b: &mut Drawing) {
        b.box_fill(0., 0., PANEL, HEIGHT, 0., 0xF0EDFD);
        // Paw mark and a loose strand of yarn around the preview.
        for (x, y, r) in [
            (31., 36., 3.1),
            (37., 31., 3.1),
            (44., 31., 3.1),
            (50., 36., 3.1),
            (40.5, 41., 6.8),
            (36., 44., 4.5),
            (45., 44., 4.5),
        ] {
            b.circle(x, y, r, PURPLE);
        }
        b.label(62., 39., 174., "Mewstep", 20., true, TYPE, Align::Left);
        b.circle(135., 195., 97., 0xE7E2FA);
        b.circle(135., 195., 83., 0xEDE9FB);
        b.star(56., 138., 9., 0xF5B940);
        b.star(74., 113., 5., WHITE);
        b.star(215., 152., 6., 0xAC9CF0);
        b.star(222., 134., 3.5, WHITE);
        let mut thread = PathBuilder::new();
        thread.move_to(-4., 260.);
        thread.cubic_to(12., 250., 34., 247., 49., 260.);
        thread.cubic_to(74., 284., 34., 283., 51., 259.);
        thread.cubic_to(73., 231., 96., 294., 150., 273.);
        thread.cubic_to(184., 258., 185., 275., 226., 260.);
        b.stroke(&thread.finish().unwrap(), 0xE89BA6, 2.2);
        self.register(PREVIEW_CAT, 24., 68., 224., 237.);
        let cat = self.prefs.cat;
        let mut f = Frame::new(cat, Clip::Sit, 60, 2);
        if let Some((id, since)) = self.animation {
            let c = [Clip::Left, Clip::Roll, Clip::Fall][(id - DEMO) as usize];
            let t = since.elapsed().as_secs_f32() / c.duration();
            if t < 1. {
                f = Frame::new(
                    cat,
                    c,
                    if c == Clip::Roll { 16 } else { 4 },
                    c.frame_at(t * c.duration()),
                );
                if c != Clip::Roll {
                    f.live = Some(poses::pose_at(c, t));
                }
            } else {
                self.animation = None;
            }
        }
        let n = [190., 225., 260., 297., 333.][self.prefs.size as usize];
        let px = (n * b.scale).ceil().clamp(140., 620.) as u32;
        if self
            .portrait
            .as_ref()
            .is_none_or(|(key, w, _)| *key != f || *w != px)
        {
            let mut p = Pixmap::new(px, px).unwrap();
            art::draw(&mut p, f, false);
            self.portrait = Some((f, px, p));
        }
        let (_, _, sprite) = self.portrait.as_ref().unwrap();
        b.picture(
            sprite,
            131. - n * 0.5,
            193. - n * 0.5,
            n,
            self.prefs.opacity as f32 / 100.,
        );
        b.label(
            0.,
            327.,
            PANEL,
            CAT_NAMES[cat as usize],
            24.,
            true,
            TYPE,
            Align::Center,
        );
        b.label(0., 363., PANEL, "动作预览", 12., false, SOFT, Align::Center);
        for (i, caption) in ["拍地", "翻滚", "眩晕"].into_iter().enumerate() {
            let id = DEMO + i as u16;
            let x = 27. + 76. * i as f32;
            self.register(id, x, 386., 66., 34.);
            let on = self.animation.is_some_and(|(a, _)| a == id);
            b.box_fill(
                x,
                386.,
                66.,
                34.,
                17.,
                if on {
                    PURPLE
                } else if self.selected(id) {
                    0xDED8FA
                } else {
                    WHITE
                },
            );
            b.label(
                x,
                403.,
                66.,
                caption,
                13.,
                true,
                if on { WHITE } else { PURPLE },
                Align::Center,
            );
        }
        b.box_fill(27., 438., 218., 1., 0., 0xDBD6F1);
        self.toggle(
            b,
            TOY,
            27.,
            463.,
            218.,
            "丢个毛线球",
            self.prefs.desktop_yarn,
        );
        // At the largest setting the winding still fits the 40-point row.
        let span = 30. * self.prefs.yarn_scale(1.);
        b.picture(&self.ball, 129. - span * 0.5, 463. - span * 0.5, span, 1.);
        self.toggle(b, HIDE, 27., 508., 218., "桌面跟随", !self.hidden);
    }
    pub fn draw(&mut self, scale: f32) -> Drawing {
        self.areas.clear();
        let mut b = Drawing::new(scale);
        self.scene(&mut b);
        b.box_fill(X, 63., END - X, 1., 0., EDGE);
        for (x, id, caption) in [(X, LOOK, "外观与声音"), (416., BEHAVIOR, "跟随与动作")]
        {
            self.register(id, x - 3., 14., 97., 49.);
            if self.tab == id {
                b.box_fill(x, 61., 81., 3., 1.5, PURPLE);
            }
            let color = if self.tab == id {
                TYPE
            } else if self.selected(id) {
                PURPLE
            } else {
                SOFT
            };
            b.label(x, 37., 100., caption, 16., true, color, Align::Left);
        }
        b.check(660., 37., 0x398C71);
        b.label(672., 37., 56., "自动保存", 12., false, SOFT, Align::Right);
        if self.tab == LOOK {
            self.appearance(&mut b);
        } else {
            self.behavior(&mut b);
        }
        b.box_fill(X, 473., END - X, 1., 0., EDGE);
        self.register(DEFAULTS, X - 6., 489., 94., 38.);
        b.label(
            X,
            508.,
            90.,
            "恢复默认",
            13.,
            false,
            if self.selected(DEFAULTS) {
                PURPLE
            } else {
                SOFT
            },
            Align::Left,
        );
        if cfg!(windows) {
            self.register(QUICK_MENU, 408., 489., 92., 38.);
            b.label(
                414.,
                508.,
                86.,
                "快捷菜单",
                13.,
                false,
                if self.selected(QUICK_MENU) {
                    PURPLE
                } else {
                    SOFT
                },
                Align::Left,
            );
        }
        self.register(CLOSE, 632., 489., 96., 38.);
        b.box_fill(
            632.,
            489.,
            96.,
            38.,
            10.,
            if self.selected(CLOSE) {
                0x503EC1
            } else {
                PURPLE
            },
        );
        b.label(632., 508., 96., "完成", 14., true, WHITE, Align::Center);
        if let Some(a) = self.areas.iter().find(|a| a.id == self.focus) {
            b.stroke(
                &rounded(a.x - 2., a.y - 2., a.w + 4., a.h + 4., 10.),
                0x4C42AA,
                1.5,
            );
        }
        b
    }
}
