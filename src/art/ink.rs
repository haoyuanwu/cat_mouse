use tiny_skia::{
    BlendMode, Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path,
    PathBuilder, Pixmap, Point, Rect, SpreadMode, Stroke, Transform,
};

pub type T = Transform;
pub type C = u32;
pub const INK: C = 0x372942;
pub const PAPER: C = 0xFFFEF9;
pub fn blend(a: C, b: C, t: f32) -> C {
    let f = |s: u32| {
        let x = ((a >> s) & 255) as f32;
        let y = ((b >> s) & 255) as f32;
        (x * (1. - t) + y * t).round() as C
    };
    f(16) << 16 | f(8) << 8 | f(0)
}
fn rgba(c: C, a: u8) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a)
}
pub fn oval(x: f32, y: f32, w: f32, h: f32) -> Path {
    PathBuilder::from_oval(Rect::from_xywh(x - w, y - h, w * 2., h * 2.).unwrap()).unwrap()
}
pub struct Pen(PathBuilder);
pub fn pen(x: f32, y: f32) -> Pen {
    let mut a = PathBuilder::new();
    a.move_to(x, y);
    Pen(a)
}
impl Pen {
    pub fn l(mut self, x: f32, y: f32) -> Self {
        self.0.line_to(x, y);
        self
    }
    pub fn q(mut self, a: f32, b: f32, x: f32, y: f32) -> Self {
        self.0.quad_to(a, b, x, y);
        self
    }
    pub fn c(mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) -> Self {
        self.0.cubic_to(a, b, c, d, x, y);
        self
    }
    pub fn end(self) -> Path {
        self.0.finish().unwrap()
    }
    pub fn z(mut self) -> Path {
        self.0.close();
        self.end()
    }
}
fn ink(c: C, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgba(c, a));
    p
}
fn stroke(w: f32) -> Stroke {
    Stroke {
        width: w,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    }
}
pub struct Board<'a> {
    pub pix: &'a mut Pixmap,
    pub t: T,
    clip: Option<Mask>,
    edges: Vec<(T, Path, f32)>,
}
impl<'a> Board<'a> {
    pub fn new(pix: &'a mut Pixmap) -> Self {
        let scale = pix.width() as f32 / 256.;
        Self {
            pix,
            t: T::from_scale(scale, scale),
            clip: None,
            edges: Vec::with_capacity(16),
        }
    }
    pub fn outline(&mut self, p: &Path, w: f32) {
        self.edges.push((self.t, p.clone(), w));
    }
    pub fn finish_edges(&mut self) {
        let mut p = ink(PAPER, 255);
        p.blend_mode = BlendMode::DestinationOver;
        for (t, path, w) in self.edges.drain(..) {
            self.pix.stroke_path(&path, &p, &stroke(w + 10.2), t, None);
        }
    }
    pub fn mask(&mut self, p: &Path) {
        let mut m = Mask::new(self.pix.width(), self.pix.height()).unwrap();
        m.fill_path(p, FillRule::Winding, true, self.t);
        self.clip = Some(m);
    }
    pub fn unmask(&mut self) {
        self.clip = None;
    }
    pub fn fill(&mut self, p: &Path, c: C) {
        self.alpha(p, c, 255);
    }
    pub fn alpha(&mut self, p: &Path, c: C, a: u8) {
        self.pix
            .fill_path(p, &ink(c, a), FillRule::Winding, self.t, self.clip.as_ref());
    }
    pub fn shade(&mut self, p: &Path, a: C, b: C) {
        let r = p.bounds();
        let paint = Paint {
            shader: LinearGradient::new(
                Point::from_xy(r.left() + r.width() * 0.35, r.top()),
                Point::from_xy(r.left() + r.width() * 0.6, r.bottom()),
                vec![
                    GradientStop::new(0., rgba(a, 255)),
                    GradientStop::new(0.64, rgba(a, 255)),
                    GradientStop::new(1., rgba(b, 255)),
                ],
                SpreadMode::Pad,
                T::identity(),
            )
            .unwrap(),
            ..Default::default()
        };
        self.pix
            .fill_path(p, &paint, FillRule::Winding, self.t, self.clip.as_ref());
    }
    pub fn line(&mut self, p: &Path, c: C, w: f32) {
        self.fade_line(p, c, w, 255);
    }
    pub fn fade_line(&mut self, p: &Path, c: C, w: f32, a: u8) {
        self.pix
            .stroke_path(p, &ink(c, a), &stroke(w), self.t, self.clip.as_ref());
    }
    pub fn part(&mut self, p: &Path, c: C, w: f32) {
        self.shade(p, c, blend(c, 0x96647C, 0.17));
        self.line(p, INK, w);
        self.outline(p, w);
    }
    pub fn spot(&mut self, x: f32, y: f32, w: f32, h: f32, c: C) {
        self.fill(&oval(x, y, w, h), c);
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: C) {
        self.spot(x, y, r, r, c);
    }
    pub fn shadow(&mut self, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        for (k, a) in [(1.1, 9), (0.98, 16), (0.82, 18), (0.59, 19)] {
            let mut p = ink(0x332141, (a as f32 * opacity) as u8);
            p.blend_mode = BlendMode::DestinationOver;
            self.pix.fill_path(
                &oval(x, y, w * k, h * k),
                &p,
                FillRule::Winding,
                self.t,
                None,
            );
        }
    }
}
