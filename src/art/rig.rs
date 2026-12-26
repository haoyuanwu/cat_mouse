//! Model coordinates are in the units used by poses.rs. X is the cat's left,
//! Y points up, Z is the direction of travel. Camera Y points down.
use super::ink::C;
use crate::{
    motion::{Clip, Frame},
    poses::{self, Pose},
};
use std::ops::{Add, Mul, Neg, Sub};

pub fn ease(a: f32, b: f32, p: f32) -> f32 {
    let u = ((p - a) / (b - a)).clamp(0., 1.);
    u * u * (3. - 2. * u)
}
pub const SIN_E: f32 = 0.374_606_58;
pub const COS_E: f32 = 0.927_183_87;
pub const UNIT: f32 = 1.54;
pub const FLOOR: f32 = 190.;
// The cursor lies on the pad, between the ankle joint and the end of the toe.
pub const REACH: f32 = poses::REACH_Z + 4.;
pub const TAIL_N: usize = 16;
#[derive(Clone, Copy)]
pub struct Coat {
    pub id: u8,
    pub base: C,
    pub dark: C,
    pub accent: C,
    pub eye: C,
    pub cranium: f32,
    pub ear_height: f32,
    pub tail: f32,
}
impl Coat {
    pub fn get(id: u8) -> Self {
        let (base, dark, accent, eye, cranium, ear_height, tail) = match id {
            1 => (0xA68769, 0x483934, 0xE2C6A0, 0xF4DC63, 18.7, 38.5, 1.0),
            2 => (0xF1E5D2, 0x564D60, 0x91818A, 0x83DDF7, 19.8, 36.0, 1.68),
            3 => (0xF8F5ED, 0x23242D, 0x434350, 0xD9EA68, 19.1, 37.0, 1.02),
            _ => (0x5F7698, 0x415574, 0x869FBB, 0xFFD056, 19.8, 35.5, 1.19),
        };
        Self {
            id,
            base,
            dark,
            accent,
            eye,
            cranium,
            ear_height,
            tail,
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct V {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}
pub const fn v(x: f32, y: f32, z: f32) -> V {
    V { x, y, z }
}
impl Add for V {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        v(self.x + b.x, self.y + b.y, self.z + b.z)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        v(self.x - b.x, self.y - b.y, self.z - b.z)
    }
}
impl Neg for V {
    type Output = Self;
    fn neg(self) -> Self {
        self * (-1.)
    }
}
impl Mul<f32> for V {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        v(self.x * k, self.y * k, self.z * k)
    }
}
impl V {
    pub fn lerp(self, b: V, t: f32) -> V {
        self + (b - self) * t
    }
    pub fn dot(self, b: V) -> f32 {
        self.x * b.x + self.y * b.y + self.z * b.z
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn roll(self, angle: f32) -> V {
        let (s, c) = angle.sin_cos();
        v(c * self.x - s * self.y, s * self.x + c * self.y, self.z)
    }
    fn pitch(self, angle: f32) -> V {
        let (s, c) = angle.sin_cos();
        v(self.x, c * self.y - s * self.z, s * self.y + c * self.z)
    }
    fn yaw(self, angle: f32) -> V {
        let (s, c) = angle.sin_cos();
        v(c * self.x + s * self.z, self.y, c * self.z - s * self.x)
    }
    fn camera(self) -> V {
        v(
            self.x,
            self.z * SIN_E - self.y * COS_E,
            self.z * COS_E + self.y * SIN_E,
        )
    }
    pub fn screen(self) -> (f32, f32) {
        (self.x * UNIT + 128., self.y * UNIT + FLOOR)
    }
    pub fn ground(self) -> V {
        let forward = self.z * COS_E + self.y * SIN_E;
        v(self.x, forward * SIN_E, forward * COS_E)
    }
    pub fn height(self) -> f32 {
        self.z * SIN_E - self.y * COS_E
    }
}
#[derive(Clone, Copy)]
pub struct Axes {
    pub x: V,
    pub y: V,
    pub z: V,
}
impl Axes {
    fn new(f: impl Fn(V) -> V) -> Self {
        Self {
            x: f(v(1., 0., 0.)),
            y: f(v(0., 1., 0.)),
            z: f(v(0., 0., 1.)),
        }
    }
    pub fn world(&self, p: V) -> V {
        self.x * p.x + self.y * p.y + self.z * p.z
    }
    pub fn local(&self, p: V) -> V {
        v(self.x.dot(p), self.y.dot(p), self.z.dot(p))
    }
}

pub struct Rig {
    pub coat: Coat,
    pub pose: Pose,
    pub head: V,
    pub skull: Axes,
    pub body: Axes,
    pub ears: [[V; 3]; 2],
    pub pelvis: V,
    pub chest: V,
    pub neck: V,
    pub legs: [[V; 4]; 4],
    pub tail: [V; TAIL_N],
    pub contact: V,
    pub floor: V,
}
impl Rig {
    pub fn new(frame: Frame) -> Self {
        let q = frame.pose();
        let c = Coat::get(frame.cat);
        let yaw = frame.heading();
        let r = q.root;
        let body = Axes::new(|p| p.roll(r.roll).pitch(r.pitch).yaw(yaw + r.yaw).camera());
        let pivot = v(0., r.pivot_y, 0.);
        let base = (v(r.x, r.y, r.z).yaw(yaw) + pivot).camera() - body.world(pivot);
        let model = |p: V| base + body.world(v(p.x, p.y * r.squash, p.z));
        let b = q.pelvis;
        let a = q.chest;
        let h = q.head;
        let hip = v(b.x, b.y, b.z);
        let thorax = v(a.x, a.y, a.z);
        let pelvis = model(hip);
        let chest = model(thorax);
        // The head channel drives the top of the neck. Its visible joint sits
        // slightly towards the shoulders, offset by the round skull.
        let head = model(thorax.lerp(v(h.x, h.y, h.z), 0.89));
        let neck = chest.lerp(head, 0.49) + body.world(v(0., -0.7, 2.8));
        let skull = Axes::new(|p| body.world(p.roll(h.roll).pitch(h.pitch).yaw(h.yaw)));
        let ears = std::array::from_fn(|i| {
            let (e, s) = if i == 0 {
                (q.ear_l, 1.)
            } else {
                (q.ear_r, -1.)
            };
            let root = v(s * 10.6, 11.7, -1.0);
            let len = c.ear_height - 13.5;
            let arm = v(1.4 * s, len, -0.9).roll(-s * e.splay).pitch(-e.pitch);
            [
                head + skull.world(root),
                head + skull.world(root + arm * 0.46 + v(0.82 * s, 0.6, 0.1)),
                head + skull.world(root + arm),
            ]
        });
        let legs = std::array::from_fn(|i| {
            let fore = i < 2;
            let s = if i % 2 == 0 { 1. } else { -1. };
            let leg = [q.leg_fl, q.leg_fr, q.leg_bl, q.leg_br][i];
            let curl = leg.curl.clamp(0., 1.);
            let start = if fore {
                thorax + v(s * 8.1, -0.7, 0.).roll(a.roll)
            } else {
                hip + v(s * 8.9, -0.2, 0.).roll(b.roll)
            };
            let reach = if fore {
                ease(21., 40., leg.z).max(ease(12., 33., leg.y))
            } else {
                0.
            };
            let palm = v(leg.x, leg.y + 4.25, leg.z);
            let toe = palm
                + v(
                    s * 0.16,
                    -0.35 + 0.5 * reach,
                    8.3 - 0.3 * reach - 5.0 * curl,
                );
            let stretch = ((palm - start).len() / 32.).clamp(0., 1.);
            let fold = 1. - ease(0.44, 1., stretch);
            let ankle = palm + v(-s * 0.16, 0.6 + curl * 3.6, -curl * 3.);
            // The elbow folds back on a foreleg, while the hock follows the
            // opposite bend. Both converge as the limb reaches full extension.
            let bend = if fore {
                -(1.25 + fold * 6. + 4.0 * curl)
            } else {
                2.9 + fold * 6.8 + curl * 3.
            };
            let knee = start.lerp(ankle, if fore { 0.53 } else { 0.55 })
                + v(
                    s * (0.36 + fold * 1.6),
                    -0.93 - fold * 1.8,
                    bend * (1. - 0.83 * reach),
                );
            [model(start), model(knee), model(ankle), model(toe)]
        });
        let t = q.tail;
        let mut tail = [V::default(); TAIL_N];
        let sit = ease(23., 12., hip.y);
        let mut bone = hip + v(0., 2.0 - 6. * sit, -12. + 4. * sit);
        tail[0] = model(bone);
        let tuck = 1. - t.ground.clamp(0., 1.);
        let length = (48.9 - 2.2 * sit) * (1. - 0.16 * tuck);
        for (i, node) in tail.iter_mut().enumerate().skip(1) {
            let u = (i as f32 - 0.5) / (TAIL_N - 1) as f32;
            let side =
                t.side + t.curl_side * u + t.wave * (std::f32::consts::TAU * u + t.phase).sin();
            let tilt = t.lift + t.curl_up * (u + 0.045);
            let (sz, cz) = tilt.sin_cos();
            let (sx, cx) = side.sin_cos();
            bone = bone + v(sx * cz, sz, -cx * cz) * (length / (TAIL_N - 1) as f32);
            if t.ground > 0.01 {
                if sit > 0. {
                    bone.y += (4.7 - bone.y) * sit * 0.24;
                }
                bone.y = bone.y.max(3.2);
            }
            let u = i as f32 / (TAIL_N - 1) as f32;
            let anchor = hip.lerp(thorax, u);
            // The free tail folds against the spine while rolling. Blend in model
            // space before the root pitches so the tip cannot sweep through the floor.
            let tuck_point = anchor
                + v(
                    8. * (u * 3.).sin(),
                    -7. * (u * std::f32::consts::PI).sin(),
                    -9. + 20. * u,
                );
            *node = model(bone.lerp(tuck_point, ease(0., 0.74, tuck)));
        }
        let pad = |i: usize| legs[i][2].lerp(legs[i][3], 0.5);
        let contact = match frame.clip {
            Clip::Left => pad(0),
            Clip::Right => pad(1),
            _ => pad(0).lerp(pad(1), 0.5),
        };
        let mut out = Self {
            coat: c,
            pose: q,
            head,
            skull,
            body,
            ears,
            pelvis,
            chest,
            neck,
            legs,
            tail,
            contact: contact.ground(),
            floor: model(v(0., 0., 0.)).ground(),
        };
        if matches!(frame.clip, Clip::Fall | Clip::Roll)
            || r.roll.abs() > 0.38
            || r.pitch.abs() > 0.08
        {
            out.support();
        }
        out
    }
    fn support(&mut self) {
        let mut min_y = (self.head.height() - self.coat.cranium)
            .min(self.pelvis.height() - 15.)
            .min(self.chest.height() - 15.);
        for ear in self.ears {
            min_y = min_y.min(ear[2].height() - 1.4);
        }
        for leg in self.legs {
            min_y = min_y.min(leg[3].height() - 5.);
        }
        let raise = (-min_y - 2.).max(0.);
        if raise < 0.01 {
            return;
        }
        let shift = v(0., raise, 0.).camera();
        for bone in [
            &mut self.pelvis,
            &mut self.chest,
            &mut self.neck,
            &mut self.head,
        ]
        .into_iter()
        .chain(self.ears.iter_mut().flatten())
        .chain(self.legs.iter_mut().flatten())
        .chain(&mut self.tail)
        {
            *bone = *bone + shift;
        }
    }
}
