//! Orthographic depth buffer for the small desktop sprite. Every bone sweeps
//! a varying-radius sphere. Only the projected bounding boxes are rasterized.
use super::{
    head,
    ink::{blend, C},
    layers::Sphere,
    rig::*,
};
use crate::motion::Clip;
use std::cell::RefCell;
use tiny_skia::Pixmap;

#[derive(Clone, Copy)]
struct Hit {
    depth: f32,
    part: u8,
    u: f32,
}
const NONE: Hit = Hit {
    depth: -9999.,
    part: 0,
    u: 0.,
};
const BODY: u8 = 1;
const HEAD: u8 = 2;
const TAIL: u8 = 3;
const LEGS: u8 = 4;
const EARS: u8 = 8;

struct Volume {
    data: Vec<Hit>,
    n: usize,
    unit: f32,
    origin_x: f32,
    origin_y: f32,
    box_px: [usize; 4],
}
thread_local! {static BUFFER:RefCell<Volume>=const{RefCell::new(Volume{data:Vec::new(),n:0,unit:0.,origin_x:0.,origin_y:0.,box_px:[0;4]})};}
impl Volume {
    fn surface_at(&self, x: usize, y: usize) -> Hit {
        let original = self.data[y * self.n + x];
        if original.part != 0 {
            return original;
        }
        // The ink rim extends just beyond the rasterized bones. Give these
        // pixels the depth of adjacent fur to avoid a disconnected white halo.
        for distance in [0.009, 0.023] {
            let d = (self.n as f32 * distance).round().max(1.) as usize;
            let l = x.saturating_sub(d);
            let t = y.saturating_sub(d);
            let r = (x + d).min(self.n - 1);
            let b = (y + d).min(self.n - 1);
            for (col, row) in [
                (l, y),
                (r, y),
                (x, t),
                (x, b),
                (l, t),
                (r, t),
                (l, b),
                (r, b),
            ] {
                let hit = self.data[row * self.n + col];
                if hit.part != 0 {
                    return hit;
                }
            }
        }
        original
    }
    fn clear(&mut self, n: usize, origin: V, unit: f32) {
        // A change of drawing size also changes the row stride. Otherwise
        // only clear samples touched by the previous pose.
        if self.n != n {
            self.data.resize(n * n, NONE);
            self.data.fill(NONE);
        } else {
            let [x0, y0, x1, y1] = self.box_px;
            for y in y0..y1 {
                self.data[y * n + x0..y * n + x1].fill(NONE);
            }
        }
        self.n = n;
        self.unit = unit;
        self.origin_x = origin.x;
        self.origin_y = origin.y;
        self.box_px = [n, n, 0, 0];
    }
    fn cover(&mut self, x0: usize, y0: usize, x1: usize, y1: usize) {
        let [l, t, r, b] = self.box_px;
        self.box_px = [l.min(x0), t.min(y0), r.max(x1), b.max(y1)];
    }
    fn project(&self, p: V) -> V {
        v(
            p.x * self.unit + self.origin_x - 0.5,
            p.y * self.unit + self.origin_y - 0.5,
            p.z * self.unit,
        )
    }
    fn tube(&mut self, a: V, b: V, ra: f32, rb: f32, part: u8, u0: f32, u1: f32) {
        let (a, b, ra, rb) = (
            self.project(a),
            self.project(b),
            ra * self.unit,
            rb * self.unit,
        );
        let x0 = ((a.x - ra).min(b.x - rb).ceil() as usize).min(self.n);
        let y0 = ((a.y - ra).min(b.y - rb).ceil() as usize).min(self.n);
        let x1 = (((a.x + ra).max(b.x + rb) + 1.) as usize).min(self.n);
        let y1 = (((a.y + ra).max(b.y + rb) + 1.) as usize).min(self.n);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        self.cover(x0, y0, x1, y1);
        let d = b - a;
        let dr = rb - ra;
        let det = d.x * d.x + d.y * d.y - dr * dr;
        let sphere = d.x == 0. && d.y == 0. && d.z == 0. && dr == 0.;
        let inv = 1. / det.max(0.0001);
        let along = d.z / ((det * (det + d.z * d.z)).max(0.0001)).sqrt();
        for y in y0..y1 {
            let py = y as f32 - a.y;
            let c = ra * ra - py * py;
            let offset = py * d.y + ra * dr;
            let line = &mut self.data[y * self.n + x0..y * self.n + x1];
            for (j, p) in line.iter_mut().enumerate() {
                let px = (j + x0) as f32 - a.x;
                let start = c - px * px;
                let (z, t) = if sphere {
                    if start < 0. {
                        continue;
                    }
                    (a.z + start.sqrt(), 0.)
                } else if det > 0.0001 {
                    // Highest point on the union of spheres along the segment.
                    let q = px * d.x + offset;
                    let h = start + q * q * inv;
                    if h < 0. {
                        continue;
                    }
                    let t = (q * inv + along * h.sqrt()).clamp(0., 1.);
                    let z = start + t * (2. * q - t * det);
                    if z < 0. {
                        continue;
                    }
                    (a.z + t * d.z + z.sqrt(), t)
                } else {
                    // The widening axis points at the viewer.
                    let end = rb * rb - (px - d.x).powi(2) - (py - d.y).powi(2);
                    if start < 0. && end < 0. {
                        continue;
                    }
                    let sa = if start >= 0. {
                        a.z + start.sqrt()
                    } else {
                        -9999.
                    };
                    let sb = if end >= 0. { b.z + end.sqrt() } else { -9999. };
                    if sa > sb {
                        (sa, 0.)
                    } else {
                        (sb, 1.)
                    }
                };
                if z > p.depth {
                    *p = Hit {
                        depth: z,
                        part,
                        u: u0 + (u1 - u0) * t,
                    };
                }
            }
        }
    }
    // Solve the local skull ellipsoid along each camera ray. A profile is
    // shorter than a frontal view, with a continuous contour during a turn.
    fn skull(&mut self, r: &Rig) {
        let center = self.project(r.head);
        let radius = self.unit * r.coat.cranium;
        let bound = radius * 1.075;
        let x0 = (center.x - bound).ceil() as usize;
        let y0 = (center.y - bound).ceil() as usize;
        let x1 = ((center.x + bound + 1.) as usize).min(self.n);
        let y1 = ((center.y + bound + 1.) as usize).min(self.n);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        self.cover(x0, y0, x1, y1);
        let axis = |a: V| {
            let d = r.skull.local(a);
            v(d.x / 1.07, d.y / 0.98, d.z / 0.89)
        };
        let (u, vv, w) = (
            axis(v(1., 0., 0.)),
            axis(v(0., 1., 0.)),
            axis(v(0., 0., 1.)),
        );
        let (a, b, c) = (u.dot(u), u.dot(vv) * 2., vv.dot(vv));
        let (d, e, inv) = (u.dot(w), vv.dot(w), 1. / w.dot(w));
        for y in y0..y1 {
            let dy = y as f32 - center.y;
            let k = radius * radius - c * dy * dy;
            for (ix, hit) in self.data[y * self.n + x0..y * self.n + x1]
                .iter_mut()
                .enumerate()
            {
                let dx = (ix + x0) as f32 - center.x;
                let mid = -(d * dx + e * dy) * inv;
                let h = mid * mid + (k - dx * (dx * a + dy * b)) * inv;
                if h < 0. {
                    continue;
                }
                let z = center.z + mid + h.sqrt();
                if z > hit.depth {
                    *hit = Hit {
                        part: HEAD,
                        depth: z,
                        u: 0.,
                    };
                }
            }
        }
    }
    fn body(&mut self, r: &Rig) {
        let fur = if r.coat.id == 2 {
            1.5
        } else if r.coat.id == 0 {
            0.8
        } else {
            0.
        };
        let waist = r.pelvis.lerp(r.chest, 0.5) + r.body.y * 0.3;
        self.tube(r.pelvis, waist, 14.2 + fur, 12.95 + fur, BODY, 0., 0.5);
        self.tube(waist, r.chest, 12.95 + fur, 13.95 + fur, BODY, 0.5, 1.);
        self.tube(r.chest, r.neck, 14.5 + fur, 13.3 + fur, BODY, 1., 1.4);
        self.tube(r.neck, r.head, 13.3 + fur, 13.8 + fur, BODY, 1.4, 2.);
        for (j, leg) in r.legs.iter().enumerate() {
            let part = LEGS + j as u8;
            let front = j < 2;
            let h = if front { 8.1 } else { 10.4 };
            let radius = if front { 6.85 } else { 8.0 };
            let fat = fur * 0.28;
            let knee = leg[1].lerp(leg[0].lerp(leg[2], 0.48), if front { 0.42 } else { 0.30 });
            self.tube(leg[0], knee, h + fat, radius + fat, part, 0., 0.43);
            self.tube(knee, leg[2], radius + fat, 5.53 + fat, part, 0.43, 0.81);
            self.tube(leg[2], leg[3], 5.53 + fat, 5.16 + fat, part, 0.81, 1.);
        }
        let thickness = |t: f32| {
            if r.coat.id == 2 {
                4.95 + 1.75 * (std::f32::consts::PI * t).sin() - t * 1.48
            } else {
                (4.75 - 3.13 * t.powf(0.83)) * r.coat.tail
            }
        };
        for (i, line) in r.tail.windows(2).enumerate() {
            let start = i as f32 / (TAIL_N - 1) as f32;
            let end = (i + 1) as f32 / (TAIL_N - 1) as f32;
            self.tube(
                line[0],
                line[1],
                thickness(start),
                thickness(end),
                TAIL,
                start,
                end,
            );
        }
    }
    fn face(&mut self, r: &Rig) {
        self.skull(r);
        for (i, ear) in r.ears.iter().enumerate() {
            let part = EARS + i as u8;
            self.tube(ear[0], ear[1], 8.65, 5.9, part, 0., 0.46);
            self.tube(ear[1], ear[2], 5.9, 1.28, part, 0.46, 1.);
        }
        if r.coat.id == 2 {
            for side in [-1., 1.] {
                let a = r.head + r.skull.world(v(13.2 * side, -3., 3.));
                self.tube(
                    a,
                    r.head + r.skull.world(v(20.6 * side, -7.4, 2.)),
                    7.8,
                    1.98,
                    HEAD,
                    0.,
                    0.,
                );
            }
        }
    }
    fn color(&self, x: usize, y: usize, r: &Rig) -> C {
        let k = y * self.n + x;
        let hit = self.data[k];
        let c = r.coat;
        let p = v(
            (x as f32 + 0.5 - self.origin_x) / self.unit,
            (y as f32 + 0.5 - self.origin_y) / self.unit,
            hit.depth / self.unit,
        );
        let mut ink = match hit.part {
            HEAD => head::face(r, r.skull.local(p - r.head), self.unit),
            TAIL => match c.id {
                1 => {
                    if hit.u > 0.9 || (hit.u * 5.8 + 0.05).fract() < 0.37 {
                        c.dark
                    } else {
                        c.base
                    }
                }
                2 => {
                    if hit.u > 0.78 {
                        c.accent
                    } else {
                        c.dark
                    }
                }
                3 => {
                    if hit.u > 0.84 {
                        c.base
                    } else {
                        c.dark
                    }
                }
                _ => c.base,
            },
            BODY => head::body(r, r.body.local(p - r.pelvis)),
            EARS..=9 => head::ear(r, hit.u, hit.part - EARS, r.skull.local(p - r.head)),
            _ => {
                let j = (hit.part - LEGS) as usize;
                let colour = match c.id {
                    1 if (0.27..0.38).contains(&hit.u) || (0.5..0.59).contains(&hit.u) => {
                        blend(c.base, c.dark, 0.85)
                    }
                    2 if hit.u > 0.59 => 0xfffbf4,
                    3 if (j == 0 || j == 3) && hit.u > 0.62 => c.dark,
                    _ => c.base,
                };
                let behind = (r.pelvis.z.max(r.chest.z) - p.z).max(0.);
                blend(colour, 0x332939, ease(0., 24., behind) * 0.18)
            }
        };
        // Only a thin seam where one part really occludes a more distant one.
        if x > 1 && y > 1 && x + 2 < self.n && y + 2 < self.n {
            let off = (self.unit * 0.42).round().max(1.) as usize;
            if x >= off && y >= off && x + off < self.n && y + off < self.n {
                let mut edge: f32 = 0.;
                for i in [k - off, k + off, k - off * self.n, k + off * self.n] {
                    let h = self.data[i];
                    if h.part != 0 && h.part != hit.part && h.part < EARS && hit.part < EARS {
                        let d = (hit.depth - h.depth) / self.unit;
                        edge = edge.max(ease(4.6, 15., d));
                    }
                }
                if edge > 0. {
                    ink = blend(ink, 0x302B40, edge * 0.43);
                }
            }
        }
        ink
    }
    fn resolve(&self, pic: &mut Pixmap, r: &Rig, ss: usize) {
        let samples = (ss * ss) as u32;
        let n = pic.width() as usize;
        let [l, t, rgt, b] = self.box_px;
        let (x0, y0, x1, y1) = (l / ss, t / ss, rgt.div_ceil(ss), b.div_ceil(ss));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for row in y0..y1 {
            let line = &mut pic.data_mut()[4 * (row * n + x0)..4 * (row * n + x1)];
            for (col, pix) in line.chunks_exact_mut(4).enumerate() {
                let (x, y) = ((x0 + col) * ss, row * ss);
                let mut rgb = [0u32; 3];
                let mut count = 0;
                for yy in y..y + ss {
                    for xx in x..x + ss {
                        if self.data[yy * self.n + xx].part == 0 {
                            continue;
                        }
                        let c = self.color(xx, yy, r);
                        rgb[0] += c >> 16;
                        rgb[1] += (c >> 8) & 255;
                        rgb[2] += c & 255;
                        count += 1;
                    }
                }
                if count != 0 {
                    for (v, c) in pix[..3].iter_mut().zip(rgb) {
                        *v = ((c + samples / 2) / samples) as u8;
                    }
                    pix[3] = ((255 * count + samples / 2) / samples) as u8;
                }
            }
        }
        super::skin::contour(pic, [x0, y0, x1, y1]);
    }
}
/// Called immediately after the matching skeleton has been painted. Only
/// touch the small intersection with the ball, retaining premultiplied alpha.
pub(super) fn occlude(pic: &mut Pixmap, ball: Sphere) {
    let n = pic.width() as usize;
    let scale = n as f32 / 256.;
    let cx = (128. + ball.center.x) * scale;
    let cy = (128. + ball.center.y) * scale;
    let radius = ball.radius * scale;
    let rx = radius * (1. - ball.squash);
    let ry = radius * (1. + ball.squash);
    let x0 = ((cx - rx - 1.) as usize).min(n);
    let x1 = ((cx + rx + 1.).ceil() as usize).min(n);
    let y0 = ((cy - ry - 1.) as usize).min(n);
    let y1 = ((cy + ry + 1.).ceil() as usize).min(n);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    BUFFER.with(|buf| {
        let volume = buf.borrow();
        let ss = volume.n / n;
        let smoothing = (1.4 * scale).max(0.75);
        for row in y0..y1 {
            let dy = (row as f32 + 0.5 - cy) / ry;
            let start = row * n + x0;
            let pixels = &mut pic.data_mut()[start * 4..(row * n + x1) * 4];
            for (col, pixel) in pixels.chunks_exact_mut(4).enumerate() {
                if pixel[3] == 0 {
                    continue;
                }
                let x = x0 + col;
                let dx = (x as f32 + 0.5 - cx) / rx;
                let z2 = 1. - dx * dx - dy * dy;
                let coverage = (0.5 + 0.5 * radius * z2).clamp(0., 1.);
                if coverage <= 0. {
                    continue;
                }
                let h = volume.surface_at(x * ss + ss / 2, row * ss + ss / 2);
                let striking = match ball.swat {
                    Some(Clip::Left) => h.part == LEGS,
                    Some(Clip::Right) => h.part == LEGS + 1,
                    Some(Clip::Both) => h.part == LEGS || h.part == LEGS + 1,
                    _ => false,
                };
                if striking && h.u > 0.32 {
                    continue;
                }
                let sphere = ball.depth * scale + radius * z2.max(0.).sqrt();
                let diff = sphere - h.depth / (ss as f32);
                let retain = 1. - coverage * ease(-smoothing, smoothing, diff);
                if retain >= 1. {
                    continue;
                }
                for value in pixel {
                    *value = (*value as f32 * retain + 0.5) as u8;
                }
            }
        }
    });
}
pub fn paint(pic: &mut Pixmap, r: &Rig, portrait: bool) {
    let side = pic.width() as usize;
    let ss = if side <= 110 {
        3
    } else if side <= 320 {
        2
    } else {
        1
    };
    let n = side * ss;
    let scale = n as f32 / 256.;
    BUFFER.with(|buf| {
        let mut volume = buf.borrow_mut();
        let unit = scale * if portrait { 3.81 } else { UNIT };
        let origin = if portrait {
            v(128., 161., 0.) * scale - r.head * unit
        } else {
            v(128., FLOOR, 0.) * scale
        };
        volume.clear(n, origin, unit);
        if !portrait {
            volume.body(r);
        }
        volume.face(r);
        volume.resolve(pic, r, ss);
    });
}
