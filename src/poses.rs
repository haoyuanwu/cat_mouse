//! Skeletal pose curves, ported field-for-field from the reference CatPose/CatClips engine.
//! Angles are radians; reference degree literals are written as `*DEG`. Clip time `t` is a
//! 0..1 phase. See `pose_at` for the wrap/clamp rules.
use crate::motion::Clip;
use crate::motion::Clip::*;
use std::f32::consts::{PI, TAU};

pub const DEG: f32 = PI / 180.0;

#[inline]
fn clamp(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}
#[inline]
fn mix(a: f32, b: f32, f: f32) -> f32 {
    a + (b - a) * f
}
#[inline]
fn ss(a: f32, b: f32, x: f32) -> f32 {
    let u = clamp((x - a) / (b - a), 0., 1.);
    u * u * (3. - 2. * u)
}
#[inline]
fn frac(x: f32) -> f32 {
    x - x.floor()
}
/// Cosine bump, peak 1 at `at`, zero at ±`width`.
#[inline]
fn bump(x: f32, at: f32, width: f32) -> f32 {
    let a = ((x - at) / width).abs();
    if a >= 1. {
        0.
    } else {
        (1. + (a * PI).cos()) / 2.
    }
}
/// Window rising over `[a,a+fade]` and falling over `[b-fade,b]`.
#[inline]
fn win(x: f32, a: f32, b: f32, fade: f32) -> f32 {
    ss(a, a + fade, x) * (1. - ss(b - fade, b, x))
}
#[inline]
fn s(x: f32) -> f32 {
    (TAU * x).sin()
}
#[inline]
fn c(x: f32) -> f32 {
    (TAU * x).cos()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Root {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub pivot_y: f32,
    pub squash: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub roll: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Head {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ear {
    pub pitch: f32,
    pub splay: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Leg {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub curl: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tail {
    pub lift: f32,
    pub side: f32,
    pub curl_up: f32,
    pub curl_side: f32,
    pub wave: f32,
    pub phase: f32,
    pub ground: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eyes {
    pub open: f32,
    pub look_x: f32,
    pub look_y: f32,
    pub happy: f32,
    pub dizzy: f32,
    pub phase: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mouth {
    pub open: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spinner {
    pub alpha: f32,
    pub phase: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shadow {
    pub alpha: f32,
    pub scale: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fx {
    pub zzz: f32,
    pub hearts: f32,
    pub stars: f32,
    pub impact_l: f32,
    pub impact_r: f32,
    pub purr: f32,
    pub meow: f32,
    pub loud: f32,
    pub boil: f32,
    pub phase: f32,
}

/// The complete CatPose channel set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub root: Root,
    pub pelvis: Body,
    pub chest: Body,
    pub head: Head,
    pub ear_l: Ear,
    pub ear_r: Ear,
    pub leg_fl: Leg,
    pub leg_fr: Leg,
    pub leg_bl: Leg,
    pub leg_br: Leg,
    pub tail: Tail,
    pub eyes: Eyes,
    pub mouth: Mouth,
    pub spinner: Spinner,
    pub shadow: Shadow,
    pub fx: Fx,
}

const NF: usize = 70;

impl Pose {
    /// The reference CatPose rest pose.
    pub fn rest() -> Self {
        Self {
            root: Root {
                x: 0.,
                y: 0.,
                z: 0.,
                yaw: 0.,
                pitch: 0.,
                roll: 0.,
                pivot_y: 0.,
                squash: 1.,
            },
            pelvis: Body {
                x: 0.,
                y: 25.,
                z: -15.,
                roll: 0.,
            },
            chest: Body {
                x: 0.,
                y: 27.,
                z: 13.,
                roll: 0.,
            },
            head: Head {
                x: 0.,
                y: 50.,
                z: 22.,
                yaw: 0.,
                pitch: 0.,
                roll: 0.,
            },
            ear_l: Ear::default(),
            ear_r: Ear::default(),
            leg_fl: Leg {
                x: 10.,
                y: 0.,
                z: 17.,
                curl: 0.,
            },
            leg_fr: Leg {
                x: -10.,
                y: 0.,
                z: 17.,
                curl: 0.,
            },
            leg_bl: Leg {
                x: 10.,
                y: 0.,
                z: -17.,
                curl: 0.,
            },
            leg_br: Leg {
                x: -10.,
                y: 0.,
                z: -17.,
                curl: 0.,
            },
            tail: Tail {
                lift: 35. * DEG,
                side: 0.,
                curl_up: 40. * DEG,
                curl_side: 0.,
                wave: 0.,
                phase: 0.,
                ground: 1.,
            },
            eyes: Eyes {
                open: 1.,
                look_x: 0.,
                look_y: 0.,
                happy: 0.,
                dizzy: 0.,
                phase: 0.,
            },
            mouth: Mouth { open: 0. },
            spinner: Spinner {
                alpha: 0.,
                phase: 0.,
            },
            shadow: Shadow {
                alpha: 1.,
                scale: 1.,
            },
            fx: Fx {
                zzz: 0.,
                hearts: 0.,
                stars: 0.,
                impact_l: 0.,
                impact_r: 0.,
                purr: 0.,
                meow: 0.,
                loud: 1.,
                boil: 0.,
                phase: 0.,
            },
        }
    }
    /// Interpolate joints before projection. Angular channels take the shortest path
    /// when an action interrupts a turn. The unwrapped angle within a clip is preserved.
    pub fn blend(self, to: Self, fraction: f32) -> Self {
        let t = fraction.clamp(0., 1.);
        if t == 0. {
            return self;
        }
        if t == 1. {
            return to;
        }
        let a = self.pack();
        let b = to.pack();
        let mut out = [0.; NF];
        for (i, v) in out.iter_mut().enumerate() {
            let mut d = b[i] - a[i];
            if matches!(i,3|4|5|11|15|19..=25|42..=45|47|54) {
                d = (d + PI).rem_euclid(TAU) - PI;
            }
            *v = a[i] + d * t;
        }
        Self::unpack(out)
    }
    fn pack(&self) -> [f32; NF] {
        let mut v = [0.; NF];
        let (a, b) = (&self.root, &self.pelvis);
        v[0] = a.x;
        v[1] = a.y;
        v[2] = a.z;
        v[3] = a.yaw;
        v[4] = a.pitch;
        v[5] = a.roll;
        v[6] = a.pivot_y;
        v[7] = a.squash;
        v[8] = b.x;
        v[9] = b.y;
        v[10] = b.z;
        v[11] = b.roll;
        let b = &self.chest;
        v[12] = b.x;
        v[13] = b.y;
        v[14] = b.z;
        v[15] = b.roll;
        let b = &self.head;
        v[16] = b.x;
        v[17] = b.y;
        v[18] = b.z;
        v[19] = b.yaw;
        v[20] = b.pitch;
        v[21] = b.roll;
        let b = &self.ear_l;
        v[22] = b.pitch;
        v[23] = b.splay;
        let b = &self.ear_r;
        v[24] = b.pitch;
        v[25] = b.splay;
        let b = &self.leg_fl;
        v[26] = b.x;
        v[27] = b.y;
        v[28] = b.z;
        v[29] = b.curl;
        let b = &self.leg_fr;
        v[30] = b.x;
        v[31] = b.y;
        v[32] = b.z;
        v[33] = b.curl;
        let b = &self.leg_bl;
        v[34] = b.x;
        v[35] = b.y;
        v[36] = b.z;
        v[37] = b.curl;
        let b = &self.leg_br;
        v[38] = b.x;
        v[39] = b.y;
        v[40] = b.z;
        v[41] = b.curl;
        let b = &self.tail;
        v[42] = b.lift;
        v[43] = b.side;
        v[44] = b.curl_up;
        v[45] = b.curl_side;
        v[46] = b.wave;
        v[47] = b.phase;
        v[48] = b.ground;
        let b = &self.eyes;
        v[49] = b.open;
        v[50] = b.look_x;
        v[51] = b.look_y;
        v[52] = b.happy;
        v[53] = b.dizzy;
        v[54] = b.phase;
        v[55] = self.mouth.open;
        v[56] = self.spinner.alpha;
        v[57] = self.spinner.phase;
        v[58] = self.shadow.alpha;
        v[59] = self.shadow.scale;
        let b = &self.fx;
        v[60] = b.zzz;
        v[61] = b.hearts;
        v[62] = b.stars;
        v[63] = b.impact_l;
        v[64] = b.impact_r;
        v[65] = b.purr;
        v[66] = b.meow;
        v[67] = b.loud;
        v[68] = b.boil;
        v[69] = b.phase;
        v
    }
    fn unpack(v: [f32; NF]) -> Self {
        let mut p = Self {
            root: Root {
                x: v[0],
                y: v[1],
                z: v[2],
                yaw: v[3],
                pitch: v[4],
                roll: v[5],
                pivot_y: v[6],
                squash: v[7],
            },
            pelvis: Body {
                x: v[8],
                y: v[9],
                z: v[10],
                roll: v[11],
            },
            chest: Body {
                x: v[12],
                y: v[13],
                z: v[14],
                roll: v[15],
            },
            head: Head {
                x: v[16],
                y: v[17],
                z: v[18],
                yaw: v[19],
                pitch: v[20],
                roll: v[21],
            },
            ear_l: Ear {
                pitch: v[22],
                splay: v[23],
            },
            ear_r: Ear {
                pitch: v[24],
                splay: v[25],
            },
            leg_fl: Leg {
                x: v[26],
                y: v[27],
                z: v[28],
                curl: v[29],
            },
            leg_fr: Leg {
                x: v[30],
                y: v[31],
                z: v[32],
                curl: v[33],
            },
            leg_bl: Leg {
                x: v[34],
                y: v[35],
                z: v[36],
                curl: v[37],
            },
            leg_br: Leg {
                x: v[38],
                y: v[39],
                z: v[40],
                curl: v[41],
            },
            tail: Tail {
                lift: v[42],
                side: v[43],
                curl_up: v[44],
                curl_side: v[45],
                wave: v[46],
                phase: v[47],
                ground: v[48],
            },
            eyes: Eyes {
                open: v[49],
                look_x: v[50],
                look_y: v[51],
                happy: v[52],
                dizzy: v[53],
                phase: v[54],
            },
            mouth: Mouth { open: v[55] },
            spinner: Spinner {
                alpha: v[56],
                phase: v[57],
            },
            shadow: Shadow {
                alpha: v[58],
                scale: v[59],
            },
            fx: Fx {
                zzz: v[60],
                hearts: v[61],
                stars: v[62],
                impact_l: v[63],
                impact_r: v[64],
                purr: v[65],
                meow: v[66],
                loud: v[67],
                boil: v[68],
                phase: v[69],
            },
        };
        p.leg_fl.y += 0.;
        p
    }
}

/// Swap left/right channels and negate the lateral fields (`YV` in the reference).
pub fn mirror(p: Pose) -> Pose {
    let mut v = p;
    v.ear_l = p.ear_r;
    v.ear_r = p.ear_l;
    v.leg_fl = p.leg_fr;
    v.leg_fr = p.leg_fl;
    v.leg_bl = p.leg_br;
    v.leg_br = p.leg_bl;
    v.root.x = -p.root.x;
    v.root.yaw = -p.root.yaw;
    v.root.roll = -p.root.roll;
    v.pelvis.x = -p.pelvis.x;
    v.pelvis.roll = -p.pelvis.roll;
    v.chest.x = -p.chest.x;
    v.chest.roll = -p.chest.roll;
    v.head.x = -p.head.x;
    v.head.yaw = -p.head.yaw;
    v.head.roll = -p.head.roll;
    v.leg_fl.x = -p.leg_fr.x;
    v.leg_fr.x = -p.leg_fl.x;
    v.leg_bl.x = -p.leg_br.x;
    v.leg_br.x = -p.leg_bl.x;
    v.tail.side = -p.tail.side;
    v.tail.curl_side = -p.tail.curl_side;
    v.eyes.look_x = -p.eyes.look_x;
    v.fx.impact_l = p.fx.impact_r;
    v.fx.impact_r = p.fx.impact_l;
    v
}

// ---- keyframe Hermite (reference `Iq`) ----
struct Key {
    t: f32,
    p: Pose,
    hit: bool,
}
#[inline]
fn k(t: f32, p: Pose) -> Key {
    Key { t, p, hit: false }
}
#[inline]
fn kh(t: f32, p: Pose) -> Key {
    Key { t, p, hit: true }
}
#[derive(Clone, Copy)]
struct Delay {
    tail: f32,
    ear_l: f32,
    ear_r: f32,
    head: f32,
}

/// Per-channel delayed time: `t - d·win` so the channel settles at both clip ends.
fn delay_time(t: f32, d: f32) -> f32 {
    if d == 0. {
        t
    } else {
        clamp(
            t - d * ss(0., 3. * d, t) * (1. - ss(1. - 3. * d, 1., t)),
            0.,
            1.,
        )
    }
}

fn spline_field(vals: &[f32; 16], times: &[f32; 16], hits: &[bool; 16], n: usize, t: f32) -> f32 {
    let mut slope = [0f32; 16];
    for i in 0..n - 1 {
        slope[i] = (vals[i + 1] - vals[i]) / (times[i + 1] - times[i]);
    }
    let mut mi = [0f32; 16];
    let mut mo = [0f32; 16];
    for j in 1..n - 1 {
        if hits[j] {
            mi[j] = 2. * slope[j - 1];
            mo[j] = 0.;
            continue;
        }
        if slope[j - 1] * slope[j] > 0. {
            let h1 = times[j] - times[j - 1];
            let h2 = times[j + 1] - times[j];
            let w1 = 2. * h2 + h1;
            let w2 = h2 + 2. * h1;
            let m = (w1 + w2) / (w1 / slope[j - 1] + w2 / slope[j]);
            mi[j] = m;
            mo[j] = m;
        }
    }
    let mut seg = 0;
    while seg < n - 2 && t >= times[seg + 1] {
        seg += 1;
    }
    let dt = times[seg + 1] - times[seg];
    let u = clamp((t - times[seg]) / dt, 0., 1.);
    let u2 = u * u;
    let u3 = u2 * u;
    (2. * u3 - 3. * u2 + 1.) * vals[seg]
        + (u3 - 2. * u2 + u) * dt * mo[seg]
        + (3. * u2 - 2. * u3) * vals[seg + 1]
        + (u3 - u2) * dt * mi[seg + 1]
}

/// Field-wise Hermite over keyframe poses; `hit` keys get the impact tangent rule.
fn seq(keys: &[Key], d: Delay, t: f32) -> Pose {
    let n = keys.len();
    let mut times = [0f32; 16];
    let mut hits = [false; 16];
    let mut packed = [[0f32; NF]; 16];
    for (i, key) in keys.iter().enumerate() {
        times[i] = key.t;
        hits[i] = key.hit;
        packed[i] = key.p.pack();
    }
    let th = delay_time(t, d.head);
    let tel = delay_time(t, d.ear_l);
    let ter = delay_time(t, d.ear_r);
    let tta = delay_time(t, d.tail);
    let mut out = [0f32; NF];
    for f in 0..NF {
        let tt = match f {
            16..=21 => th,
            22..=23 => tel,
            24..=25 => ter,
            42..=48 => tta,
            _ => t,
        };
        let mut vals = [0f32; 16];
        for (i, v) in vals.iter_mut().enumerate().take(n) {
            *v = packed[i][f];
        }
        out[f] = spline_field(&vals, &times, &hits, n, tt);
    }
    Pose::unpack(out)
}

// ---- base poses ----
/// Idle base (`mq` = rest with the stand frame and idle tail).
fn idle_base() -> Pose {
    let mut p = Pose::rest();
    p.pelvis.y = 28.;
    p.pelvis.z = -16.5;
    p.chest.y = 29.5;
    p.chest.z = 14.;
    p.head.y = 53.;
    p.head.z = 23.;
    p.tail.lift = 50. * DEG;
    p.tail.curl_up = 55. * DEG;
    p.tail.side = 0.;
    p.tail.curl_side = 0.;
    p
}
/// Standing base (`QV`), used by walk/run.
fn stand() -> Pose {
    let mut p = Pose::rest();
    p.pelvis.y = 28.;
    p.pelvis.z = -16.5;
    p.chest.y = 29.5;
    p.chest.z = 14.;
    p.head.y = 53.;
    p.head.z = 23.;
    p
}
/// Sitting base (`Bq`).
fn sit_base() -> Pose {
    let mut p = Pose::rest();
    p.pelvis.y = 14.;
    p.pelvis.z = -6.;
    p.chest.y = 33.;
    p.chest.z = 3.5;
    p.head.y = 62.5;
    p.head.z = 12.;
    p.head.yaw = 0.47;
    p.head.roll = 0.15;
    p.head.pitch = -0.04;
    p.leg_fl.x = 7.5;
    p.leg_fl.z = 18.;
    p.leg_fr.x = -7.5;
    p.leg_fr.z = 18.;
    p.leg_bl.x = 16.;
    p.leg_bl.z = 8.;
    p.leg_br.x = -16.;
    p.leg_br.z = 8.;
    p.tail.lift = 0.;
    p.tail.side = 2.35;
    p.tail.curl_up = 0.;
    p.tail.curl_side = -2.1;
    p
}
/// Sprawled base (`pA`), used by sleep and the lie chain.
fn lie_base() -> Pose {
    let mut p = Pose::rest();
    p.pelvis.x = 6.;
    p.pelvis.y = 12.;
    p.pelvis.z = -15.;
    p.chest.x = -2.;
    p.chest.y = 12.;
    p.chest.z = 5.;
    p.head.x = 4.;
    p.head.y = 14.;
    p.head.z = 22.;
    p.head.yaw = 52. * DEG;
    p.head.pitch = 10. * DEG;
    p.head.roll = 14. * DEG;
    p.ear_l.pitch = 8. * DEG;
    p.ear_l.splay = 6. * DEG;
    p.ear_r.pitch = 8. * DEG;
    p.ear_r.splay = 4. * DEG;
    p.leg_fl.x = 13.;
    p.leg_fl.z = 9.;
    p.leg_fl.curl = 1.;
    p.leg_fr.x = -4.;
    p.leg_fr.z = 16.;
    p.leg_fr.curl = 1.;
    p.leg_bl.x = 17.;
    p.leg_bl.z = 1.;
    p.leg_bl.curl = 0.6;
    p.leg_br.x = -9.;
    p.leg_br.z = -10.;
    p.leg_br.curl = 0.6;
    p.tail.lift = -10. * DEG;
    p.tail.side = 84. * DEG;
    p.tail.curl_up = 0.;
    p.tail.curl_side = 140. * DEG;
    p.eyes.open = 0.;
    p.shadow.scale = 1.05;
    p
}
/// Tumble base (`l`), used by roll.
fn roll_base() -> Pose {
    let mut p = Pose::rest();
    p.root.pivot_y = 22.;
    p.pelvis.y = 18.;
    p.pelvis.z = -10.;
    p.chest.y = 26.;
    p.chest.z = 0.;
    p.head.y = 21.;
    p.head.z = 14.;
    p.head.pitch = 32. * DEG;
    p.leg_fl.x = 7.;
    p.leg_fl.y = 3.;
    p.leg_fl.z = 6.;
    p.leg_fl.curl = 1.;
    p.leg_fr.x = -7.;
    p.leg_fr.y = 3.;
    p.leg_fr.z = 6.;
    p.leg_fr.curl = 1.;
    p.leg_bl.x = 9.;
    p.leg_bl.y = 2.;
    p.leg_bl.z = -2.;
    p.leg_bl.curl = 1.;
    p.leg_br.x = -9.;
    p.leg_br.y = 2.;
    p.leg_br.z = -2.;
    p.leg_br.curl = 1.;
    p.tail.lift = -115. * DEG;
    p.tail.curl_up = -120. * DEG;
    p.tail.ground = 0.;
    p
}

// ---- individual clip curves ----
/// Idle (`wV`).
fn clip_idle(t: f32) -> Pose {
    let q = t;
    let mut p = idle_base();
    let br = 0.5 - 0.5 * c(2. * q);
    p.chest.y += 0.9 * br;
    p.pelvis.y += 0.5 * br;
    p.head.y += 1.4 * (0.5 - 0.5 * c(2. * q - 0.08));
    p.head.x += 0.9 * s(q);
    p.head.yaw += 6. * DEG * bump(q, 0.62, 0.2);
    p.head.roll += 4. * DEG * bump(q, 0.62, 0.22);
    p.pelvis.x += 0.7 * s(q);
    p.chest.x += 0.7 * s(q);
    p.tail.side += 14. * DEG * s(q);
    p.tail.curl_side += 30. * DEG * s(q - 0.14);
    p.tail.curl_up += 8. * DEG * s(2. * q - 0.2);
    p.eyes.open = 1. - bump(q, 0.3, 0.035);
    let a = bump(q, 0.545, 0.022) + 0.7 * bump(q, 0.6, 0.022);
    p.ear_l.splay += 24. * DEG * a;
    p.ear_l.pitch += 14. * DEG * a;
    p
}

/// Reference `Jq`: the idle pose at t=0.
fn idle0() -> Pose {
    clip_idle(0.)
}

/// One planted/swinging leg (`OA`): z travel, lift, curl and lateral swing.
fn leg_step(q: f32, stride: f32, duty: f32, lift: f32) -> (f32, f32, f32, f32) {
    let q = frac(q);
    let half = stride * duty / 2.;
    if q < duty {
        return (half - stride * q, 0., 0., 0.);
    }
    let i = (q - duty) / (1. - duty);
    let m0 = -stride * (1. - duty);
    let (i2, i3) = (i * i, i * i * i);
    let z = (2. * i3 - 3. * i2 + 1.) * -half
        + (i3 - 2. * i2 + i) * m0
        + (3. * i2 - 2. * i3) * half
        + (i3 - i2) * m0;
    let y = lift * (PI * i.powf(0.85)).sin().max(0.).powf(1.25);
    let curl = (PI * i.powf(0.7)).sin().powi(2);
    (z, y, curl, (PI * i).sin())
}

/// Walk (`Eq`).
fn clip_walk(t: f32) -> Pose {
    let q = t;
    let mut p = stand();
    let leg = |leg: &mut Leg, phase: f32, lift: f32, side: f32| {
        let (z, y, curl, swing) = leg_step(q - phase, 40., 0.62, lift);
        leg.z += z;
        leg.y = y;
        leg.curl = 0.8 * curl;
        leg.x = side * (8.6 - 1.4 * swing);
    };
    leg(&mut p.leg_bl, 0., 9., 1.);
    leg(&mut p.leg_fl, 0.25, 10.5, 1.);
    leg(&mut p.leg_br, 0.5, 9., -1.);
    leg(&mut p.leg_fr, 0.75, 10.5, -1.);
    p.pelvis.y = 27.4 + 1.3 * c(2. * q - 0.62);
    p.chest.y = 29. + 1.3 * c(2. * q - 0.62 - 0.5);
    p.pelvis.x = 1.6 * c(q - 0.31);
    p.chest.x = 1.4 * c(q - 0.56);
    p.pelvis.roll = 6. * DEG * c(q - 0.31);
    p.chest.roll = 5. * DEG * c(q - 0.56);
    p.head.y = 52. + 1.2 * c(2. * q - 1.28);
    p.head.z = 24.5 + 0.8 * c(2. * q - 0.3);
    p.head.x = 1. * c(q - 0.62);
    p.head.pitch = 3. * DEG + 2.2 * DEG * c(2. * q - 0.2);
    p.head.roll = -2. * DEG * c(q - 0.6);
    p.ear_l.pitch = 5. * DEG + 3. * DEG * c(2. * q - 0.45);
    p.ear_r.pitch = p.ear_l.pitch;
    p.tail.lift = 48. * DEG + 4. * DEG * c(2. * q - 0.8);
    p.tail.curl_up = 62. * DEG + 9. * DEG * c(2. * q - 1.05);
    p.tail.side = 12. * DEG * c(q - 0.45);
    p.tail.curl_side = 30. * DEG * c(q - 0.68);
    p
}

/// Run (`DA`).
fn clip_run(t: f32) -> Pose {
    let q = t;
    let mut p = stand();
    let lean = c(q - 0.36);
    let pump = 0.5 + 0.5 * c(2. * q - 0.74);
    let leg = |leg: &mut Leg, phase: f32, front: bool, side: f32| {
        let (z, y, curl, _) = leg_step(q - phase, 100., 0.27, if front { 13. } else { 12. });
        leg.z = (if front { 22. } else { -16. }) + z;
        leg.y = y;
        leg.curl = 0.9 * curl;
        leg.x = side * if front { 7.5 } else { 9. };
    };
    leg(&mut p.leg_bl, 0., false, 1.);
    leg(&mut p.leg_br, 0.07, false, -1.);
    leg(&mut p.leg_fr, 0.43, true, -1.);
    leg(&mut p.leg_fl, 0.51, true, 1.);
    p.pelvis.y = 26. + 4. * pump + 4.5 * c(q - 0.86);
    p.chest.y = 27. + 4. * pump + 4. * c(q - 0.3);
    p.pelvis.z = -16. - 4.5 * lean;
    p.chest.z = 14. + 5. * lean;
    p.head.y = 47. + 4. * pump + 2.6 * c(q - 0.36);
    p.head.z = 27. + 5. * lean;
    p.head.pitch = 7. * DEG - 6. * DEG * c(q - 0.42);
    p.ear_l.pitch = 18. * DEG + 7. * DEG * c(q - 0.62);
    p.ear_r.pitch = p.ear_l.pitch;
    p.ear_l.splay = 6. * DEG;
    p.ear_r.splay = 6. * DEG;
    p.tail.lift = 20. * DEG + 13. * DEG * c(q - 0.16);
    p.tail.curl_up = 12. * DEG + 28. * DEG * c(q - 0.42);
    p.tail.side = 5. * DEG * s(q);
    p.tail.curl_side = 10. * DEG * s(q - 0.15);
    p.tail.wave = 0.1;
    p.tail.phase = -TAU * q;
    p.shadow.scale = 1. - 0.1 * pump;
    p.shadow.alpha = 1. - 0.15 * pump;
    p
}

/// Sit (`dA`).
fn clip_sit(t: f32) -> Pose {
    let q = t;
    let mut p = sit_base();
    let br = 0.5 - 0.5 * c(2. * q);
    p.chest.y += 0.9 * br;
    p.head.y += 1.3 * (0.5 - 0.5 * c(2. * q - 0.08));
    p.head.x += 0.5 * s(q);
    p.head.roll += 3. * DEG * s(q);
    p.tail.curl_side += 16. * DEG * s(q - 0.1);
    p.tail.side += 4. * DEG * s(q);
    p.tail.curl_up += 14. * DEG * bump(q, 0.55, 0.13);
    p.eyes.open = 1. - bump(q, 0.4, 0.035);
    let a = bump(q, 0.7, 0.025);
    p.ear_r.splay += 22. * DEG * a;
    p.ear_r.pitch += 12. * DEG * a;
    p
}

/// Loading spinner (`yq`).
fn clip_loading(t: f32) -> Pose {
    let q = t;
    let mut p = sit_base();
    let br = 0.5 - 0.5 * c(2. * q);
    p.chest.y += 0.8 * br;
    p.head.y += 1.3 * (0.5 - 0.5 * c(2. * q - 0.08));
    let a = win(q, 0.12, 0.46, 0.09);
    let b = win(q, 0.58, 0.92, 0.09);
    p.head.roll += 9. * DEG * a - 8. * DEG * b;
    p.head.x += 1.6 * a - 1.4 * b;
    p.ear_l.splay += 5. * DEG * a;
    p.ear_r.splay += 5. * DEG * b;
    p.eyes.look_x = 0.;
    p.eyes.open = 1. - bump(q, 0.53, 0.03);
    p.tail.curl_side += 16. * DEG * s(q - 0.1);
    p.tail.side += 4. * DEG * s(q);
    p.spinner.alpha = 1.;
    p.spinner.phase = frac(0.75 + 4. * q);
    p
}

/// Sleep (`Wq`).
fn clip_sleep(t: f32) -> Pose {
    let q = t;
    let mut p = lie_base();
    let br = 0.5 - 0.5 * c(q);
    p.root.squash = 1. + 0.035 * br;
    p.chest.y += 1.3 * br;
    p.pelvis.y += 1. * br;
    p.head.y += 0.7 * (0.5 - 0.5 * c(q - 0.08));
    p.tail.curl_side += 5. * DEG * br;
    let a = bump(q, 0.72, 0.03) + 0.6 * bump(q, 0.79, 0.03);
    p.ear_l.splay += 14. * DEG * a;
    p.fx.zzz = 1.;
    p.fx.phase = q;
    p
}

/// Lie-down keyframes (`Fq`), ending on the sleep pose.
fn lie_seq(t: f32) -> Pose {
    let jq = idle0();
    let ev = clip_sleep(0.);
    let open_sit = {
        let mut p = sit_base();
        p.eyes.open = 1.;
        p.head.pitch = 3. * DEG;
        p
    };
    let lift_head = {
        let mut p = open_sit;
        p.head.y = 61.;
        p
    };
    let crouch = {
        let mut p = sit_base();
        p.pelvis.y = 11.;
        p.pelvis.z = -12.;
        p.chest.y = 12.;
        p.chest.z = 6.;
        p.head.y = 32.;
        p.head.z = 16.;
        p.head.pitch = 6. * DEG;
        p.head.yaw = 8. * DEG;
        p.leg_fl.x = 8.;
        p.leg_fl.z = 24.;
        p.leg_fr.x = -8.;
        p.leg_fr.z = 24.;
        p.leg_bl.x = 13.;
        p.leg_bl.z = -5.;
        p.leg_br.x = -12.;
        p.leg_br.z = -6.;
        p.tail.side = 112. * DEG;
        p.tail.curl_side = 0.;
        p.eyes.open = 0.78;
        p
    };
    let lie_mid = {
        let mut p = lie_base();
        p.pelvis.y = 13.;
        p.head.y = 22.;
        p.head.x = 5.;
        p.head.z = 21.;
        p.head.yaw = 36. * DEG;
        p.head.roll = 5. * DEG;
        p.head.pitch = 2. * DEG;
        p.chest.y = 13.;
        p.leg_fl.z = 19.;
        p.leg_fl.curl = 0.6;
        p.leg_fr.z = 19.;
        p.leg_fr.curl = 0.6;
        p.tail.curl_side = 100. * DEG;
        p.eyes.open = 0.08;
        p
    };
    let almost = {
        let mut p = ev;
        p.root.squash = 0.95;
        p.head.y = 13.2;
        p.fx.zzz = 0.;
        p
    };
    seq(
        &[
            k(0., jq),
            k(0.26, open_sit),
            k(0.36, lift_head),
            k(0.58, crouch),
            k(0.78, lie_mid),
            k(0.9, almost),
            k(1., ev),
        ],
        Delay {
            tail: 0.05,
            ear_l: 0.03,
            ear_r: 0.03,
            head: 0.02,
        },
        t,
    )
}

/// Lie down (`Oq`), a chain that settles into sleep.
fn clip_lie(t: f32) -> Pose {
    let mut p = lie_seq(t);
    p.eyes.open *= 1. - bump(t, 0.33, 0.045);
    p.leg_bl.y += 3.5 * bump(t, 0.12, 0.07);
    p.leg_br.y += 3.5 * bump(t, 0.19, 0.07);
    p.leg_fl.y += 3. * bump(t, 0.43, 0.05);
    p.leg_fr.y += 3. * bump(t, 0.5, 0.05);
    p.fx.zzz = ss(0.92, 1., t);
    p.fx.phase = 0.;
    p
}

/// Wake keyframes (`hV`), from sleep back to idle.
fn wake_seq(t: f32) -> Pose {
    let jq = idle0();
    let ev = clip_sleep(0.);
    let head_lift = {
        let mut p = lie_base();
        p.head.y = 24.;
        p.head.x = 8.;
        p.head.yaw = 26. * DEG;
        p.head.roll = 4. * DEG;
        p.head.pitch = 0.;
        p.eyes.open = 0.55;
        p.fx.zzz = 0.;
        p
    };
    let head_lift2 = {
        let mut p = head_lift;
        p.head.y = 24.6;
        p
    };
    let crouch = {
        let mut p = jq;
        p.pelvis.y = 21.;
        p.pelvis.z = -14.;
        p.chest.y = 19.;
        p.chest.z = 7.;
        p.head.y = 40.;
        p.head.z = 18.;
        p.head.pitch = 4. * DEG;
        p.leg_fl.z = 20.;
        p.leg_fr.z = 20.;
        p.tail.lift = 30. * DEG;
        p.tail.side = 20. * DEG;
        p.tail.curl_side = 30. * DEG;
        p.eyes.open = 0.6;
        p
    };
    let stretch = {
        let mut p = jq;
        p.pelvis.y = 32.;
        p.pelvis.z = -18.;
        p.chest.y = 13.;
        p.chest.z = 7.;
        p.head.y = 27.;
        p.head.z = 21.;
        p.head.pitch = -8. * DEG;
        p.leg_fl.x = 11.;
        p.leg_fl.z = 38.;
        p.leg_fr.x = -11.;
        p.leg_fr.z = 38.;
        p.leg_bl.x = 11.;
        p.leg_bl.z = -18.;
        p.leg_br.x = -11.;
        p.leg_br.z = -18.;
        p.ear_l.pitch = 13. * DEG;
        p.ear_l.splay = 10. * DEG;
        p.ear_r.pitch = 13. * DEG;
        p.ear_r.splay = 10. * DEG;
        p.tail.lift = 88. * DEG;
        p.tail.curl_up = 55. * DEG;
        p.eyes.open = 0.;
        p
    };
    let stretch2 = {
        let mut p = stretch;
        p.pelvis.y = 33.5;
        p.pelvis.z = -19.;
        p.chest.y = 11.5;
        p.head.y = 25.;
        p.head.pitch = -14. * DEG;
        p.leg_fl.z = 40.;
        p.leg_fr.z = 40.;
        p.tail.lift = 96. * DEG;
        p.tail.curl_up = 40. * DEG;
        p
    };
    let rise = {
        let mut p = jq;
        p.pelvis.y = 27.;
        p.chest.y = 31.;
        p.chest.z = 15.;
        p.head.y = 55.;
        p.head.z = 24.;
        p.head.pitch = -3. * DEG;
        p.eyes.open = 0.35;
        p
    };
    seq(
        &[
            k(0., ev),
            k(0.13, head_lift),
            k(0.2, head_lift2),
            k(0.34, crouch),
            k(0.46, stretch),
            k(0.6, stretch2),
            k(0.74, rise),
            k(0.9, jq),
            k(1., jq),
        ],
        Delay {
            tail: 0.035,
            ear_l: 0.025,
            ear_r: 0.025,
            head: 0.,
        },
        t,
    )
}

/// Head shake (`lV`), layered over wake and spinFall.
fn head_shake(p: &mut Pose, t: f32, a: f32, b: f32, cycles: f32) {
    if t <= a || t >= b {
        return;
    }
    let i = (t - a) / (b - a);
    let env = (PI * i).sin().max(0.).powf(1.2);
    let j = s(cycles * i);
    let e = s(cycles * i - 0.16);
    p.head.roll += 15. * DEG * env * j;
    p.head.yaw += 13. * DEG * env * j;
    p.ear_l.splay += 20. * DEG * env * (0.6 - e);
    p.ear_r.splay += 20. * DEG * env * (0.6 + e);
    p.chest.roll += 4. * DEG * env * s(cycles * i - 0.1);
    p.tail.curl_side -= 14. * DEG * env * s(cycles * i - 0.3);
    p.eyes.open *= 1. - 0.95 * ss(0., 0.2, i) * (1. - ss(0.8, 1., i));
}

/// Wake up (`VV`).
fn clip_wake(t: f32) -> Pose {
    let mut p = wake_seq(t);
    p.fx.zzz = 1. - ss(0., 0.09, t);
    p.fx.phase = 0.;
    p.leg_fl.y += 4. * bump(t, 0.27, 0.05) + 3. * bump(t, 0.4, 0.05) + 5. * bump(t, 0.66, 0.05);
    p.leg_fr.y += 4. * bump(t, 0.31, 0.05) + 3. * bump(t, 0.43, 0.05) + 5. * bump(t, 0.7, 0.05);
    let tremble = win(t, 0.44, 0.62, 0.05) * (t * 230.).sin();
    p.tail.curl_side += 8. * DEG * tremble;
    head_shake(&mut p, t, 0.76, 0.93, 3.5);
    p.eyes.open *= 1. - bump(t, 0.17, 0.03);
    p
}

const REACH_X: f32 = 5.;
pub const REACH_Z: f32 = 40.;
pub const HIT_T: f32 = 0.4;
const IMPACT_LEN: f32 = 0.36;

/// Paw strike keyframes (`fA`) on `base`; `variant` selects the raised-paw windup.
fn paw_seq(base: &Pose, variant: bool, t: f32) -> Pose {
    let mut wind = *base;
    if variant {
        wind.root.yaw = 24. * DEG;
        wind.pelvis.x = 0.;
        wind.pelvis.y = 21.;
        wind.pelvis.z = -13.;
        wind.chest.x = -4.;
        wind.chest.y = 36.;
        wind.chest.z = 7.;
        wind.chest.roll = 10. * DEG;
        wind.head.x = -9.;
        wind.head.y = 57.;
        wind.head.z = 14.;
        wind.head.yaw = 2. * DEG;
        wind.head.pitch = 2. * DEG;
        wind.head.roll = -16. * DEG;
        wind.leg_fl.x = 38.;
        wind.leg_fl.y = 55.;
        wind.leg_fl.z = 10.;
        wind.leg_fl.curl = 0.1;
    } else {
        wind.root.yaw = 0.;
        wind.pelvis.x = 0.;
        wind.pelvis.y = 21.;
        wind.pelvis.z = -15.;
        wind.chest.x = -4.;
        wind.chest.y = 36.;
        wind.chest.z = 2.;
        wind.chest.roll = 10. * DEG;
        wind.head.x = -9.;
        wind.head.y = 57.;
        wind.head.z = 6.;
        wind.head.yaw = 4. * DEG;
        wind.head.pitch = 2. * DEG;
        wind.head.roll = -14. * DEG;
        wind.leg_fl.x = 27.;
        wind.leg_fl.y = 47.;
        wind.leg_fl.z = 26.;
        wind.leg_fl.curl = 0.15;
    }
    wind.leg_fr.z = 16.;
    wind.ear_l.pitch = 10. * DEG;
    wind.ear_r.pitch = 10. * DEG;
    wind.tail.side = -10. * DEG;
    wind.tail.curl_side = -24. * DEG;
    let mut impact = *base;
    impact.pelvis.x = 0.;
    impact.pelvis.y = 26.5;
    impact.pelvis.z = -12.;
    impact.chest.x = 2.;
    impact.chest.y = 20.5;
    impact.chest.z = 18.;
    impact.chest.roll = 7. * DEG;
    impact.head.x = 0.;
    impact.head.y = 39.;
    impact.head.z = 25.;
    impact.head.yaw = 6. * DEG;
    impact.head.pitch = 14. * DEG;
    impact.head.roll = 5. * DEG;
    impact.leg_fl.x = REACH_X;
    impact.leg_fl.y = 0.;
    impact.leg_fl.z = REACH_Z;
    impact.leg_fl.curl = 0.;
    impact.leg_fr.z = 16.;
    impact.ear_l.pitch = 24. * DEG;
    impact.ear_l.splay = 6. * DEG;
    impact.ear_r.pitch = 24. * DEG;
    impact.ear_r.splay = 6. * DEG;
    impact.tail.lift = 60. * DEG;
    impact.tail.side = 4. * DEG;
    impact.tail.curl_side = 4. * DEG;
    let follow = {
        let mut p = impact;
        p.chest.y = 19.8;
        p.head.y = 38.;
        p.leg_fl.z = REACH_Z + 0.6;
        p
    };
    let mut recover = *base;
    recover.chest.y = 28.;
    recover.chest.z = 14.5;
    recover.head.y = 50.;
    recover.head.z = 23.5;
    recover.head.pitch = 4. * DEG;
    recover.leg_fl.x = 9.;
    recover.leg_fl.y = 7.;
    recover.leg_fl.z = 25.;
    recover.leg_fl.curl = 0.5;
    seq(
        &[
            k(0., *base),
            k(0.24, wind),
            kh(HIT_T, impact),
            k(0.55, follow),
            k(0.76, recover),
            k(1., *base),
        ],
        Delay {
            tail: 0.07,
            ear_l: 0.03,
            ear_r: 0.03,
            head: 0.,
        },
        t,
    )
}

/// Keep the non-striking feet planted while the body yaws (`IA`).
fn yaw_legs(p: &mut Pose) {
    let (cs, sn) = (p.root.yaw.cos(), p.root.yaw.sin());
    for leg in [&mut p.leg_fr, &mut p.leg_bl, &mut p.leg_br] {
        let (x, z) = (leg.x, leg.z);
        leg.x = x * cs - z * sn;
        leg.z = z * cs + x * sn;
    }
}

fn impact_fx(p: &mut Pose, t: f32) {
    p.fx.impact_l = if t < HIT_T {
        0.
    } else {
        (1. - (t - HIT_T) / IMPACT_LEN).clamp(0., 1.).powf(1.4)
    };
    if t >= HIT_T {
        p.fx.phase = if t < 1. { (t - HIT_T) / IMPACT_LEN } else { 0. };
    }
}

/// Left paw (`mA`): the reference default aim folds the windup blend to 1.
fn clip_paw_left(t: f32) -> Pose {
    let mut p = paw_seq(&idle0(), true, t);
    yaw_legs(&mut p);
    impact_fx(&mut p, t);
    p
}

/// Right paw (`lq`): mirrored strike, impact lands on `impact_r`.
fn clip_paw_right(t: f32) -> Pose {
    let mut p = paw_seq(&mirror(idle0()), false, t);
    yaw_legs(&mut p);
    impact_fx(&mut p, t);
    mirror(p)
}

/// Both-paw strike keyframes (`xq`).
fn paw_both_seq(t: f32) -> Pose {
    let jq = idle0();
    let both = |p: Pose, leg: Leg| -> Pose {
        let mut p = p;
        p.leg_fl = leg;
        p.leg_fr = Leg {
            x: -leg.x,
            y: leg.y,
            z: leg.z,
            curl: leg.curl,
        };
        p
    };
    let wind = {
        let mut p = jq;
        p.pelvis.y = 22.;
        p.pelvis.z = -15.;
        p.chest.y = 25.;
        p.chest.z = 9.;
        p.head.x = 0.;
        p.head.y = 46.;
        p.head.z = 19.;
        p.head.pitch = 6. * DEG;
        p.ear_l.pitch = 8. * DEG;
        p.ear_r.pitch = 8. * DEG;
        both(
            p,
            Leg {
                x: 11.,
                y: 4.,
                z: 19.,
                curl: 0.5,
            },
        )
    };
    let raised = {
        let mut p = jq;
        p.pelvis.x = 0.;
        p.pelvis.y = 21.;
        p.pelvis.z = -13.;
        p.chest.x = 0.;
        p.chest.y = 43.;
        p.chest.z = 0.;
        p.head.x = 0.;
        p.head.y = 65.;
        p.head.z = 6.;
        p.head.yaw = 0.;
        p.head.pitch = -4. * DEG;
        p.head.roll = 0.;
        p.ear_l.pitch = 10. * DEG;
        p.ear_l.splay = 8. * DEG;
        p.ear_r.pitch = 10. * DEG;
        p.ear_r.splay = 8. * DEG;
        p.tail.lift = 25. * DEG;
        p.tail.curl_up = 50. * DEG;
        p.tail.side = 0.;
        p.tail.curl_side = 0.;
        p.eyes.open = 1.12;
        both(
            p,
            Leg {
                x: 39.,
                y: 58.,
                z: 9.,
                curl: 0.1,
            },
        )
    };
    let impact = {
        let mut p = jq;
        p.pelvis.x = 0.;
        p.pelvis.y = 28.;
        p.pelvis.z = -11.;
        p.chest.x = 0.;
        p.chest.y = 19.5;
        p.chest.z = 18.;
        p.head.x = 0.;
        p.head.y = 37.;
        p.head.z = 26.;
        p.head.yaw = 0.;
        p.head.pitch = 16. * DEG;
        p.head.roll = 0.;
        p.ear_l.pitch = 28. * DEG;
        p.ear_l.splay = 10. * DEG;
        p.ear_r.pitch = 28. * DEG;
        p.ear_r.splay = 10. * DEG;
        p.tail.lift = 72. * DEG;
        p.tail.side = 0.;
        p.tail.curl_side = 0.;
        both(
            p,
            Leg {
                x: 7.5,
                y: 0.,
                z: REACH_Z,
                curl: 0.,
            },
        )
    };
    let follow = {
        let mut p = impact;
        p.chest.y = 18.6;
        p.head.y = 35.5;
        p
    };
    let recover = {
        let mut p = jq;
        p.chest.y = 28.;
        p.chest.z = 14.5;
        p.head.x = 0.;
        p.head.y = 50.;
        p.head.z = 23.5;
        p.head.pitch = 4. * DEG;
        both(
            p,
            Leg {
                x: 9.5,
                y: 6.,
                z: 25.,
                curl: 0.5,
            },
        )
    };
    seq(
        &[
            k(0., jq),
            k(0.07, wind),
            k(0.27, raised),
            kh(HIT_T, impact),
            k(0.56, follow),
            k(0.78, recover),
            k(1., jq),
        ],
        Delay {
            tail: 0.07,
            ear_l: 0.03,
            ear_r: 0.03,
            head: 0.,
        },
        t,
    )
}

/// Both paws (`Mq`).
fn clip_paw_both(t: f32) -> Pose {
    let mut p = paw_both_seq(t);
    const AIM: f32 = -45. * DEG;
    let twist = -38. * DEG * AIM.sin() * ss(0.04, 0.24, t) * (1. - ss(0.28, HIT_T, t));
    p.root.yaw += twist;
    for leg in [&mut p.leg_bl, &mut p.leg_br] {
        let (x, z) = (leg.x, leg.z);
        leg.x = x * twist.cos() - z * twist.sin();
        leg.z = z * twist.cos() + x * twist.sin();
    }
    p.fx.impact_l = if t < HIT_T {
        0.
    } else {
        (1. - (t - HIT_T) / IMPACT_LEN).clamp(0., 1.).powf(1.4)
    };
    p.fx.impact_r = p.fx.impact_l;
    if t >= HIT_T {
        p.fx.phase = if t < 1. { (t - HIT_T) / IMPACT_LEN } else { 0. };
    }
    p
}

/// Rotation integral for the spinFall tumble (`GA`).
fn spin_angle(t: f32) -> f32 {
    fn rate(a: f32) -> f32 {
        a.min(1.) * (1. - a).powf(0.75)
    }
    let mut table = [0f32; 201];
    for i in 0..200 {
        table[i + 1] = table[i] + rate((i as f32 + 0.5) / 200.);
    }
    let u = clamp((t - 0.05) / (0.4 - 0.05), 0., 1.) * 200.;
    let i = (u.floor() as usize).min(199);
    3. * TAU * mix(table[i], table[i + 1], u - i as f32) / table[200]
}

/// SpinFall keyframes (`rV`).
fn spin_seq(t: f32) -> Pose {
    let jq = idle0();
    let wide = |p: Pose| -> Pose {
        let mut p = p;
        p.leg_fl.x = 14.;
        p.leg_fl.z = 19.;
        p.leg_fr.x = -14.;
        p.leg_fr.z = 19.;
        p.leg_bl.x = 14.;
        p.leg_bl.z = -19.;
        p.leg_br.x = -14.;
        p.leg_br.z = -19.;
        p
    };
    let start = {
        let mut p = jq;
        p.root.yaw = -26. * DEG;
        p.chest.y = 22.;
        p.pelvis.y = 21.;
        p.head.y = 42.;
        p.head.yaw = -14. * DEG;
        p.tail.side = 20. * DEG;
        p.tail.curl_side = 40. * DEG;
        p.ear_l.pitch = 8. * DEG;
        p.ear_r.pitch = 8. * DEG;
        p
    };
    let stagger = {
        let mut p = wide(jq);
        p.chest.y = 26.;
        p.pelvis.y = 24.;
        p.head.y = 48.;
        p.head.pitch = -2. * DEG;
        p.ear_l.pitch = 8. * DEG;
        p.ear_l.splay = 14. * DEG;
        p.ear_r.pitch = 8. * DEG;
        p.ear_r.splay = 14. * DEG;
        p.tail.lift = 30. * DEG;
        p.tail.curl_up = 10. * DEG;
        p.tail.side = -25. * DEG;
        p.tail.curl_side = -95. * DEG;
        p.eyes.dizzy = 0.7;
        p
    };
    let tilt_a = {
        let mut p = wide(jq);
        p.root.roll = -10. * DEG;
        p.chest.x = 6.;
        p.chest.y = 24.;
        p.pelvis.x = 3.;
        p.pelvis.y = 22.;
        p.head.x = 12.;
        p.head.y = 44.;
        p.head.roll = -18. * DEG;
        p.head.pitch = 4. * DEG;
        p.tail.lift = 45. * DEG;
        p.tail.side = 25. * DEG;
        p.tail.curl_side = 60. * DEG;
        p.eyes.dizzy = 1.;
        p.leg_fr.y = 9.;
        p.leg_fr.x = -14.;
        p.leg_fr.z = 21.;
        p.leg_fr.curl = 0.3;
        p.leg_br.y = 4.;
        p
    };
    let tilt_b = {
        let mut p = wide(jq);
        p.root.roll = 13. * DEG;
        p.root.yaw = -10. * DEG;
        p.chest.x = -6.;
        p.chest.y = 25.;
        p.pelvis.x = -4.;
        p.pelvis.y = 22.;
        p.head.x = -14.;
        p.head.y = 45.;
        p.head.roll = 20. * DEG;
        p.head.pitch = -6. * DEG;
        p.tail.lift = 60. * DEG;
        p.tail.side = -20. * DEG;
        p.tail.curl_side = -50. * DEG;
        p.eyes.dizzy = 1.;
        p.leg_fl.y = 17.;
        p.leg_fl.x = 18.;
        p.leg_fl.z = 22.;
        p.leg_fl.curl = 0.2;
        p.leg_bl.y = 9.;
        p.leg_bl.x = 17.;
        p
    };
    let tumble = {
        let mut p = jq;
        p.root.roll = 90. * DEG;
        p.root.yaw = -30. * DEG;
        p.root.x = 24.;
        p.root.z = 6.;
        p.root.y = 7.;
        p.chest.y = 25.;
        p.chest.z = 11.;
        p.pelvis.y = 25.;
        p.head.x = -2.;
        p.head.y = 38.;
        p.head.z = 27.;
        p.head.yaw = 8. * DEG;
        p.head.pitch = 40. * DEG;
        p.leg_fl.x = 12.;
        p.leg_fl.y = -6.;
        p.leg_fl.z = 18.;
        p.leg_fr.x = -6.;
        p.leg_fr.y = -8.;
        p.leg_fr.z = 23.;
        p.leg_bl.x = 12.;
        p.leg_bl.y = -6.;
        p.leg_bl.z = -18.;
        p.leg_br.x = -6.;
        p.leg_br.y = -8.;
        p.leg_br.z = -23.;
        p.tail.lift = 25. * DEG;
        p.tail.side = -10. * DEG;
        p.tail.curl_up = 25. * DEG;
        p.tail.curl_side = 0.;
        p.eyes.dizzy = 1.;
        p
    };
    let tumble2 = {
        let mut p = tumble;
        p.root.roll = 150. * DEG;
        p.root.yaw = -35. * DEG;
        p.root.x = 12.;
        p.root.z = 9.;
        p.root.y = 9.;
        p.head.y = 34.;
        p.head.yaw = -25. * DEG;
        p.head.pitch = 62. * DEG;
        p.leg_fl.x = 24.;
        p.leg_fl.y = -13.;
        p.leg_fl.z = 13.;
        p.leg_fr.x = -24.;
        p.leg_fr.y = -9.;
        p.leg_fr.z = 12.;
        p.leg_bl.x = 26.;
        p.leg_bl.y = -8.;
        p.leg_bl.z = -22.;
        p.leg_br.x = -18.;
        p.leg_br.y = -13.;
        p.leg_br.z = -22.;
        p.tail.side = 0.;
        p.tail.curl_up = -20. * DEG;
        p.tail.curl_side = -55. * DEG;
        p
    };
    let tumble3 = {
        let mut p = tumble2;
        p.root.roll = 162. * DEG;
        p.root.y = 13.;
        p.head.pitch = 50. * DEG;
        p.leg_fl.x = 28.;
        p.leg_fl.y = -14.;
        p.leg_fl.z = 18.;
        p.leg_bl.x = 30.;
        p.leg_bl.y = -8.;
        p.leg_bl.z = -28.;
        p.leg_fr.x = -23.;
        p.leg_fr.y = -10.;
        p.leg_br.x = -21.;
        p.leg_br.y = -14.;
        p.tail.curl_up = 20. * DEG;
        p
    };
    let land = {
        let mut p = jq;
        p.root.roll = 34. * DEG;
        p.root.yaw = -14. * DEG;
        p.root.x = 8.;
        p.root.y = 3.;
        p.chest.y = 18.;
        p.pelvis.y = 17.;
        p.head.x = 5.;
        p.head.y = 37.;
        p.head.z = 21.;
        p.head.pitch = 14. * DEG;
        p.head.roll = -16. * DEG;
        p.eyes.dizzy = 0.5;
        p.leg_fl.x = 15.;
        p.leg_fl.z = 20.;
        p.leg_fr.x = -6.;
        p.leg_fr.z = 17.;
        p.leg_bl.x = 14.;
        p.leg_br.x = -7.;
        p
    };
    let rise = {
        let mut p = wide(jq);
        p.chest.y = 25.;
        p.pelvis.y = 23.5;
        p.head.y = 46.;
        p.head.pitch = 5. * DEG;
        p
    };
    seq(
        &[
            k(0., jq),
            k(0.05, start),
            k(0.13, stagger),
            k(0.34, stagger),
            k(0.43, tilt_a),
            k(0.51, tilt_b),
            kh(0.57, tumble),
            k(0.61, tumble3),
            k(0.65, tumble2),
            k(0.82, tumble2),
            k(0.885, land),
            k(0.925, rise),
            k(1., jq),
        ],
        Delay {
            tail: 0.02,
            ear_l: 0.012,
            ear_r: 0.012,
            head: 0.,
        },
        t,
    )
}

/// Fold the keyframed root offset into the limbs (`aV`) so the tumble orbits with the spin.
fn bake_root(p: &mut Pose) {
    let vx = p.root.x;
    let vz = p.root.z;
    let (cr, sr) = (p.root.roll.cos(), p.root.roll.sin());
    p.root.x = 0.;
    p.root.z = 0.;
    for node in [&mut p.pelvis, &mut p.chest] {
        node.x += vx * cr;
        node.y -= vx * sr;
        node.z += vz;
    }
    p.head.x += vx * cr;
    p.head.y -= vx * sr;
    p.head.z += vz;
    for leg in [&mut p.leg_fl, &mut p.leg_fr, &mut p.leg_bl, &mut p.leg_br] {
        leg.x += vx * cr;
        leg.y -= vx * sr;
        leg.z += vz;
    }
}

const STEP_PHASES: [f32; 4] = [0., 0.04, 0.5, 0.54]; // legFL, legBR, legFR, legBL

/// Circle-step the feet while the body turns (`vq`); `intensity` gates the motion.
fn circle_step(p: &mut Pose, angle: f32, cycle: f32, duty: f32, lift: f32, intensity: f32) {
    let legs = [&mut p.leg_fl, &mut p.leg_br, &mut p.leg_fr, &mut p.leg_bl];
    for (leg, phase) in legs.into_iter().zip(STEP_PHASES) {
        let e = frac(angle / cycle - phase);
        let (mut rot, up, curl) = if e < duty {
            (cycle * (duty / 2. - e), 0., 0.)
        } else {
            let pr = (e - duty) / (1. - duty);
            let rise = (PI * pr).sin();
            (cycle * duty * (ss(0., 1., pr) - 0.5), rise, rise * rise)
        };
        rot *= intensity;
        let (x, z) = (leg.x, leg.z);
        leg.x = x * rot.cos() + z * rot.sin();
        leg.z = z * rot.cos() - x * rot.sin();
        leg.y += lift * intensity * up;
        leg.curl = leg.curl.max(0.9 * intensity * curl);
    }
}

/// Spin and fall (`mV`): three turns, tumbling roll, dizzy stars, then the shake-out.
fn clip_spin_fall(t: f32) -> Pose {
    let mut p = spin_seq(t);
    bake_root(&mut p);
    let prog = clamp((t - 0.05) / (0.4 - 0.05), 0., 1.);
    let ang = spin_angle(t);
    let gate = win(t, 0.07, 0.43, 0.05);
    p.root.yaw += ang;
    circle_step(&mut p, ang, TAU * 0.42, 0.5, 12., gate);
    p.root.x += 3.5 * gate * s(ang / TAU);
    p.root.z += 3.5 * gate * c(ang / TAU);
    p.root.roll += 6. * DEG * gate * s(prog * 3.);
    p.head.roll += 9. * DEG * gate * s(prog * 3. - 0.12);
    let land = win(t, 0.64, 0.85, 0.05);
    let l = (t - 0.64) / 0.115;
    p.leg_fl.z += 3.5 * land * s(l);
    p.leg_bl.z += 3. * land * s(l - 0.3);
    p.leg_fr.z += 2. * land * s(l - 0.5);
    p.leg_br.y += 2. * land * s(l - 0.2);
    p.head.roll += 7. * DEG * land * s(l * 0.5);
    p.tail.curl_up += 40. * DEG * bump(t, 0.745, 0.05);
    p.eyes.dizzy = ss(0.12, 0.2, t) * (1. - ss(0.885, 0.9, t));
    head_shake(&mut p, t, 0.885, 0.985, 3.);
    p.eyes.phase = if t < 0.92 { 3. * t * TAU } else { 0. };
    p.fx.stars = ss(0.52, 0.6, t) * (1. - ss(0.85, 0.9, t));
    p.fx.phase = if t < 0.95 { frac(3. * t) } else { 0. };
    p
}

/// Purr keyframes (`oq`).
fn purr_seq(t: f32) -> Pose {
    let jq = idle0();
    let nuzzle = {
        let mut p = jq;
        p.chest.y = 27.;
        p.head.y = 49.;
        p.head.pitch = 6. * DEG;
        p.pelvis.y = 26.;
        p.tail.lift = 60. * DEG;
        p
    };
    let rise = {
        let mut p = jq;
        p.chest.y = 32.;
        p.chest.z = 14.;
        p.pelvis.y = 29.5;
        p.head.y = 57.;
        p.head.z = 22.;
        p.head.pitch = -7. * DEG;
        p.tail.lift = 90. * DEG;
        p.tail.curl_up = 6. * DEG;
        p
    };
    let settle = {
        let mut p = jq;
        p.chest.y = 28.5;
        p.head.y = 51.;
        p
    };
    seq(
        &[
            k(0., jq),
            k(0.07, nuzzle),
            k(0.17, rise),
            k(0.84, rise),
            k(0.93, settle),
            k(1., jq),
        ],
        Delay {
            tail: 0.03,
            ear_l: 0.02,
            ear_r: 0.02,
            head: 0.,
        },
        t,
    )
}

/// Purr and turn (`Hq`): one slow full turn with happy eyes and hearts.
fn clip_purr(t: f32) -> Pose {
    let mut p = purr_seq(t);
    let gate = win(t, 0.07, 0.95, 0.1);
    let a = clamp((t - 0.09) / 0.8, 0., 1.);
    let ease = 0.16;
    let ramp = if a < ease {
        a * a / (2. * ease)
    } else if a > 1. - ease {
        1. - ease - (1. - a) * (1. - a) / (2. * ease)
    } else {
        a - ease / 2.
    };
    let yaw = if t >= 0.89 {
        TAU
    } else {
        TAU * ramp / (1. - ease)
    };
    p.root.yaw = yaw;
    let step = yaw / TAU * 6.;
    circle_step(&mut p, yaw, TAU / 6., 0.56, 12., win(t, 0.08, 0.92, 0.07));
    p.chest.y += 1.9 * gate * (0.5 - 0.5 * c(2. * step - 0.05));
    p.pelvis.y += 1.6 * gate * (0.5 - 0.5 * c(2. * step - 0.12));
    p.head.y += 2. * gate * (0.5 - 0.5 * c(2. * step - 0.16));
    p.head.roll += 7. * DEG * gate * s(step - 0.1);
    p.head.yaw += 14. * DEG * gate;
    p.chest.roll += 4. * DEG * gate * s(step);
    p.pelvis.roll -= 4. * DEG * gate * s(step);
    p.tail.wave += 0.1 * gate;
    p.tail.phase = -TAU * 9. * t;
    p.tail.curl_side +=
        9. * DEG * gate * (TAU * 17. * t).sin() - 10. * DEG * gate * win(t, 0.1, 0.9, 0.15);
    p.eyes.happy = ss(0.09, 0.14, t) * (1. - ss(0.9, 0.95, t));
    p.fx.purr = gate;
    p.fx.hearts = win(t, 0.16, 0.97, 0.1);
    p.fx.phase = if t < 1. { frac(2. * t) } else { 0. };
    p
}

/// Stretch with a reach height (`$A`); `reach` lifts the front paws in model units.
pub fn stretch_reach(t: f32, reach: f32) -> Pose {
    let q = t;
    let cv = clamp(reach / 34., 0., 1.);
    let wave = 0.5 - 0.5 * c(q);
    let br = 0.5 - 0.5 * c(2. * q);
    let mut p = idle0();
    p.pelvis.x = 0.;
    p.pelvis.y = 32. - 2. * cv;
    p.pelvis.z = -20. - 1.5 * wave;
    p.chest.x = 0.;
    p.chest.y = 15.5 + 8. * cv + 0.6 * br;
    p.chest.z = 11. - wave;
    p.head.x = 0.;
    p.head.y = 32. + 27. * cv + 0.8 * br;
    p.head.z = 21. - 9. * cv - wave;
    p.head.yaw = 0.;
    p.head.roll = 3. * DEG * s(q);
    p.head.pitch = (4. - 2. * cv) * DEG;
    p.ear_l.pitch = 14. * DEG;
    p.ear_l.splay = 8. * DEG;
    p.ear_r.pitch = 14. * DEG;
    p.ear_r.splay = 8. * DEG;
    p.tail.lift = 74. * DEG;
    p.tail.curl_up = 34. * DEG;
    p.tail.side = 12. * DEG * s(q);
    p.tail.curl_side = 34. * DEG * s(q - 0.14);
    for (leg, side) in [(&mut p.leg_fl, 1.), (&mut p.leg_fr, -1.)] {
        leg.x = side * (6.5 - cv);
        leg.y = reach;
        leg.z = REACH_Z;
        leg.curl = 0.;
    }
    p.leg_bl.z = -22.;
    p.leg_br.z = -22.;
    p.eyes.open = 1. - bump(q, 0.5, 0.05);
    p
}

/// Meow envelope (`rA`).
fn meow_at(t: f32) -> f32 {
    ss(0.03, 0.17, t) * (1. - ss(0.72, 0.95, t)) - 0.16 * bump(t, 0.03, 0.05)
}

/// Meow (`wA`): a scream layer over the idle pose.
fn clip_meow(t: f32) -> Pose {
    let mut p = idle0();
    let amount = meow_at(t);
    let loud = 1.;
    let clock = t * 1.1;
    let scale = amount * (0.6 + 0.4 * loud);
    let open = clamp(amount, 0., 1.);
    let shake = amount.max(0.) * loud;
    p.pelvis.y += -1.5 * scale;
    p.chest.y += 3. * scale;
    p.chest.z += 1.5 * scale;
    p.head.y += 6. * scale;
    p.head.z += 3. * scale;
    p.head.pitch += -19. * DEG * scale;
    p.ear_l.pitch += 20. * DEG * scale;
    p.ear_l.splay += 16. * DEG * scale;
    p.ear_r.pitch += 20. * DEG * scale;
    p.ear_r.splay += 16. * DEG * scale;
    p.tail.lift += 16. * DEG * scale;
    p.tail.curl_up += -22. * DEG * scale;
    p.mouth.open = p
        .mouth
        .open
        .max(open * (0.62 + 0.38 * loud) * (1. + 0.07 * (clock * 41.).sin()));
    p.head.x += 0.5 * shake * (clock * 67.).sin();
    p.head.roll += 1.6 * DEG * shake * (clock * 53.).sin();
    p.eyes.happy = p.eyes.happy.max(ss(0.3, 0.7, amount));
    p.fx.meow = p.fx.meow.max(open);
    p.fx.loud = loud;
    p.fx.boil = (clock * 7.).floor() % 3.;
    p
}

/// Roll (`Y`): `root.pitch` turns exactly one full circle per cycle.
fn clip_roll(t: f32) -> Pose {
    let mut p = roll_base();
    let angle = TAU * t;
    p.root.pitch = angle;
    let tuck = (0.5 + 0.5 * (angle - 130. * DEG).cos()).powf(1.5);
    p.ear_l.pitch = (10. + 85. * tuck) * DEG;
    p.ear_r.pitch = p.ear_l.pitch;
    p.root.y = 2. * tuck;
    p.shadow.scale = 1. - 0.06 * tuck;
    p
}

/// Pose at normalized clip time. Looping clips wrap `t`; one-shots clamp it to 0..1.
/// `Roll` is the exception: its periodic channels wrap naturally, while `root.pitch`
/// keeps accumulating so the tumble stays continuous across cycles.
pub fn pose_at(clip: Clip, t: f32) -> Pose {
    match clip {
        Idle => clip_idle(t - t.floor()),
        Walk => clip_walk(t - t.floor()),
        Run => clip_run(t - t.floor()),
        Sit => clip_sit(t - t.floor()),
        Loading => clip_loading(t - t.floor()),
        Sleep => clip_sleep(t - t.floor()),
        Stretch => stretch_reach(t - t.floor(), 0.),
        Roll => clip_roll(t),
        Lie => clip_lie(t.clamp(0., 1.)),
        Wake => clip_wake(t.clamp(0., 1.)),
        Left => clip_paw_left(t.clamp(0., 1.)),
        Right => clip_paw_right(t.clamp(0., 1.)),
        Both => clip_paw_both(t.clamp(0., 1.)),
        Fall => clip_spin_fall(t.clamp(0., 1.)),
        Purr => clip_purr(t.clamp(0., 1.)),
        Meow => clip_meow(t.clamp(0., 1.)),
        Drag => stretch_reach(frac(t), 0.),
    }
}

/// Continuous locomotion. Feet, shoulders, spine, ears and tail all share one
/// phase. Scale just the excursion about the neutral foot position, keeping stride
/// length and cadence coupled even when the cursor creeps or accelerates.
pub fn gait(t: f32, run: f32, amplitude: f32) -> Pose {
    let r = run.clamp(0., 1.);
    let mut p = if r <= 0. {
        clip_walk(t)
    } else if r >= 1. {
        clip_run(t)
    } else {
        clip_walk(t).blend(clip_run(t), r)
    };
    let k = amplitude.clamp(0.12, 1.38);
    let rise = k.min(1.).sqrt();
    for (leg, neutral) in [
        (&mut p.leg_fl, 17. + 5. * r),
        (&mut p.leg_fr, 17. + 5. * r),
        (&mut p.leg_bl, -17. + r),
        (&mut p.leg_br, -17. + r),
    ] {
        leg.z = neutral + (leg.z - neutral) * k;
        leg.y *= rise;
        leg.curl *= rise;
    }
    if k < 0.95 {
        let b = idle_base();
        p.chest.y = mix(b.chest.y, p.chest.y, rise);
        p.pelvis.y = mix(b.pelvis.y, p.pelvis.y, rise);
        p.head.y = mix(b.head.y, p.head.y, rise);
    }
    p
}
pub fn drag_reach(t: f32, lift: f32, pace: f32) -> Pose {
    let mut p = stretch_reach(frac(t), 34. * lift.clamp(0., 1.));
    let k = pace.clamp(0., 1.);
    for (leg, phase) in [(&mut p.leg_bl, 0.), (&mut p.leg_br, 0.5)] {
        let (z, y, curl, _) = leg_step(t + phase, 28., 0.60, 8.);
        leg.z += z * k;
        leg.y += y * k;
        leg.curl = curl * k;
    }
    p.pelvis.y += k * c(2. * t);
    p.tail.side += k * 0.12 * s(t);
    p
}
pub fn roll_pose(index: u8, reverse: bool) -> Pose {
    use crate::motion::{ROLL_LOOP, ROLL_RISE, ROLL_TUCK};
    let n = index as f32;
    let start = ROLL_TUCK as f32;
    let end = start + ROLL_LOOP as f32;
    let t = ((n - start) / (ROLL_LOOP as f32)).clamp(0., 1.);
    let curl = (n / start).min(1.) * (1. - ((n - end) / (ROLL_RISE - 1) as f32).clamp(0., 1.));
    roll_cycle(if reverse { -t } else { t }, curl)
}

/// The desktop uses the fractional wheel phase, avoiding repeated frames when
/// trackpad deltas arrive between two frames in the static pose sheet.
pub fn roll_cycle(phase: f32, curl: f32) -> Pose {
    let mut pose = clip_roll(phase);
    if curl < 1. {
        // At both ends the orientation is upright. Remove the complete revolution
        // before blending, so opening the tuck never sends the cat back round.
        pose.root.pitch = 0.;
        let k = ss(0., 1., curl);
        let mut a = idle0();
        a.tail.curl_side = 0.;
        pose = a.blend(pose, k);
        pose.root.pivot_y = 22.;
        pose.head.pitch += 0.18 * s(k * 0.5);
        pose.eyes.open = 1. - 0.39 * s(k * 0.5);
    }
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn pack_round_trips_rest() {
        let p = Pose::rest();
        assert_eq!(Pose::unpack(p.pack()), p);
    }

    #[test]
    fn walk_pelvis_curve_anchors() {
        // Reference: pelvis.y = 27.4 + 1.3*cos(TAU*(2t-0.62)).
        let p0 = pose_at(Walk, 0.);
        assert!(
            close(p0.pelvis.y, 26.45234),
            "pelvis.y t=0 = {}",
            p0.pelvis.y
        );
        let p2 = pose_at(Walk, 0.25);
        assert!(
            close(p2.pelvis.y, 28.34766),
            "pelvis.y t=0.25 = {}",
            p2.pelvis.y
        );
        // head.y = 52 + 1.2*cos(TAU*(2t-1.28)).
        assert!(close(p2.head.y, 52.22486), "head.y t=0.25 = {}", p2.head.y);
    }

    #[test]
    fn paw_left_impact_at_hit() {
        let p = pose_at(Left, 0.42);
        // impact = (1-(t-0.4)/0.36)^1.4.
        assert!(close(p.fx.impact_l, 0.923096), "impact = {}", p.fx.impact_l);
        assert_eq!(p.fx.impact_r, 0.);
        let before = pose_at(Left, 0.39);
        assert_eq!(before.fx.impact_l, 0.);
        let hit = pose_at(Left, 0.4);
        assert!(close(hit.fx.impact_l, 1.));
        assert!(close(hit.leg_fl.z, REACH_Z), "paw reaches z=40 at the hit");
    }

    #[test]
    fn sleep_zzz_and_lie_reaches_sleep() {
        for t in [0., 0.37, 0.5, 0.99] {
            assert_eq!(pose_at(Sleep, t).fx.zzz, 1., "zzz at t={t}");
        }
        assert_eq!(
            pose_at(Lie, 1.),
            pose_at(Sleep, 0.),
            "lie chain lands on sleep"
        );
    }

    #[test]
    fn roll_pitch_full_turn_per_cycle() {
        let p0 = pose_at(Roll, 0.);
        let ph = pose_at(Roll, 0.5);
        let p1 = pose_at(Roll, 1.);
        assert!(close(p0.root.pitch, 0.));
        assert!(close(ph.root.pitch, PI), "half cycle is half a turn");
        assert!(close(p1.root.pitch, TAU), "one cycle is one full turn");
        assert!(
            close(pose_at(Roll, 2.).root.pitch, 2. * TAU),
            "turns keep accumulating"
        );
        // The periodic channels wrap.
        let wrap = pose_at(Roll, 1.25);
        let base = pose_at(Roll, 0.25);
        assert!(close(wrap.ear_l.pitch, base.ear_l.pitch));
        assert!(close(wrap.root.y, base.root.y));
    }

    #[test]
    fn mirror_swaps_sides_and_round_trips() {
        let p = pose_at(Left, 0.42);
        let m = mirror(p);
        assert!(close(m.root.x, -p.root.x));
        assert!(close(m.leg_fl.x, -p.leg_fr.x), "legFL mirrors to legFR");
        assert!(close(m.leg_fl.z, p.leg_fr.z));
        assert!(close(m.ear_l.pitch, p.ear_r.pitch));
        assert!(close(m.fx.impact_l, p.fx.impact_r));
        assert_eq!(mirror(m), p, "mirror is an involution");
    }

    #[test]
    fn loop_clips_wrap_and_oneshots_clamp() {
        for clip in [Idle, Walk, Run, Sit, Loading, Sleep, Stretch] {
            assert_eq!(pose_at(clip, 1.25), pose_at(clip, 0.25), "{clip:?} wraps");
        }
        assert_eq!(pose_at(Meow, 3.), pose_at(Meow, 1.), "one-shots clamp");
        assert_eq!(pose_at(Wake, -1.), pose_at(Wake, 0.), "one-shots clamp low");
    }

    #[test]
    fn all_clips_finite() {
        for clip in crate::motion::CLIPS {
            for i in 0..=20 {
                let p = pose_at(clip, i as f32 / 20.);
                for v in p.pack() {
                    assert!(
                        v.is_finite(),
                        "{clip:?} t={} has non-finite field",
                        i as f32 / 20.
                    );
                }
            }
        }
    }

    #[test]
    fn stretch_reach_lifts_front_paws() {
        let down = stretch_reach(0., 0.);
        assert!(close(down.leg_fl.y, 0.));
        assert!(close(down.leg_fl.z, REACH_Z));
        let up = stretch_reach(0.25, 34.);
        assert!(close(up.leg_fl.y, 34.));
        assert!(close(up.head.y, 59.8), "head rises with the reach");
    }

    #[test]
    fn idle_anchor_values() {
        // Jq = idle(0): head.y = 53 + 1.4*(0.5-0.5*cos(TAU*(2t-0.08))).
        let p = pose_at(Idle, 0.);
        assert!(close(p.head.y, 53.08659), "head.y = {}", p.head.y);
        // tail.curl_side = 30°*sin(TAU*(t-0.14)).
        assert!(
            close(p.tail.curl_side / DEG, -23.11540),
            "curl_side deg = {}",
            p.tail.curl_side / DEG
        );
    }
}
