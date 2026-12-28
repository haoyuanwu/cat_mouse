//! Behavior is driven by elapsed seconds and screen-space distances, never by the mouse polling rate.
use crate::{
    art,
    poses::{self, Pose},
};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}
pub const fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}
impl Add for Point {
    type Output = Self;
    fn add(self, p: Self) -> Self {
        pt(self.x + p.x, self.y + p.y)
    }
}
impl Sub for Point {
    type Output = Self;
    fn sub(self, p: Self) -> Self {
        pt(self.x - p.x, self.y - p.y)
    }
}
impl Mul<f32> for Point {
    type Output = Self;
    fn mul(self, k: f32) -> Self {
        pt(self.x * k, self.y * k)
    }
}
impl Point {
    pub fn len(self) -> f32 {
        self.x.hypot(self.y)
    }
    pub fn lerp(self, to: Self, f: f32) -> Self {
        self + (to - self) * f
    }
    pub fn dot(self, p: Self) -> f32 {
        self.x * p.x + self.y * p.y
    }
    pub fn angle(self) -> f32 {
        self.x.atan2(self.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}
impl Bounds {
    pub fn clamp(&self, p: Point, x: f32, y: f32) -> Point {
        let x = x.min(0.49 * (self.right - self.left).max(0.));
        let y = y.min(0.49 * (self.bottom - self.top).max(0.));
        pt(
            p.x.max(self.left + x).min(self.right - x),
            p.y.max(self.top + y).min(self.bottom - y),
        )
    }
    pub fn width(self) -> f32 {
        self.right - self.left
    }
    pub fn height(self) -> f32 {
        self.bottom - self.top
    }
}

pub const CAT_NAMES: [&str; 4] = ["蓝猫", "狸花", "布偶", "奶牛猫"];
pub const CLIP_NAMES: [&str; 17] = [
    "待机",
    "散步",
    "奔跑",
    "坐下",
    "加载",
    "趴下",
    "睡觉",
    "醒来",
    "左爪拍地",
    "右爪拍地",
    "双爪拍地",
    "转晕摔倒",
    "呼噜转圈",
    "伸懒腰",
    "喵喵叫",
    "翻滚",
    "拖图标",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum Clip {
    #[default]
    Idle,
    Walk,
    Run,
    Sit,
    Loading,
    Lie,
    Sleep,
    Wake,
    Left,
    Right,
    Both,
    Fall,
    Purr,
    Stretch,
    Meow,
    Roll,
    Drag,
}
use Clip::*;
pub const CLIPS: [Clip; 17] = [
    Idle, Walk, Run, Sit, Loading, Lie, Sleep, Wake, Left, Right, Both, Fall, Purr, Stretch, Meow,
    Roll, Drag,
];
impl Clip {
    pub fn from_id(n: u8) -> Self {
        CLIPS.get(n as usize).copied().unwrap_or_default()
    }
    pub fn name(self) -> &'static str {
        CLIP_NAMES[self as usize]
    }
    pub fn duration(self) -> f32 {
        // Timing matches the reference clip table exactly.
        [
            4.0, 0.72, 0.44, 4.0, 3.2, 2.1, 3.6, 2.8, 0.42, 0.42, 0.52, 3.6, 2.6, 2.8, 1.1, 0.72,
            0.68,
        ][self as usize]
    }
    pub fn frames(self) -> u8 {
        [
            32,
            16,
            12,
            32,
            32,
            32,
            32,
            42,
            16,
            16,
            20,
            48,
            40,
            24,
            28,
            ROLL_TUCK + ROLL_LOOP + ROLL_RISE,
            20,
        ][self as usize]
    }
    pub fn strike(self) -> bool {
        matches!(self, Left | Right | Both)
    }
    pub fn resting(self) -> bool {
        matches!(self, Sit | Lie | Sleep)
    }
    pub fn locomotion(self) -> bool {
        matches!(self, Walk | Run)
    }
    pub fn one_shot(self) -> bool {
        matches!(
            self,
            Lie | Wake | Left | Right | Both | Fall | Purr | Stretch | Meow | Roll
        )
    }
    pub fn frame_at(self, time: f32) -> u8 {
        ((time / self.duration()).rem_euclid(1.) * self.frames() as f32)
            .floor()
            .min((self.frames() - 1) as f32) as u8
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Frame {
    pub cat: u8,
    pub clip: Clip,
    pub dir: u8,
    pub index: u8,
    pub reverse: bool,
    pub aim: u8,
    pub lift: u8,
    pub live: Option<crate::poses::Pose>,
    pub sub_yaw: i8,
}
impl Frame {
    pub fn new(cat: u8, clip: Clip, dir: u8, index: u8) -> Self {
        Self {
            cat: cat.min(3),
            clip,
            dir: dir % 64,
            index: index % clip.frames(),
            reverse: false,
            aim: 1,
            lift: 0,
            live: None,
            sub_yaw: 0,
        }
    }
    pub fn pose(&self) -> crate::poses::Pose {
        if let Some(p) = self.live {
            return p;
        }
        match self.clip {
            Roll => crate::poses::roll_pose(self.index, self.reverse),
            Drag => crate::poses::drag_reach(self.phase(), self.lift as f32 / 3., 1.),
            Stretch if self.lift > 0 => {
                crate::poses::stretch_reach(self.phase(), 34. * self.lift as f32 / 3.)
            }
            _ => crate::poses::pose_at(self.clip, self.phase()),
        }
    }
    pub fn heading(&self) -> f32 {
        (self.dir as f32 + self.sub_yaw as f32 / 8.) * (TAU / 64.)
    }
    pub fn phase(&self) -> f32 {
        self.index as f32 / (self.clip.frames() - u8::from(self.clip.one_shot())) as f32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Sound {
    Meow = 1,
    Chirp = 2,
    Pat = 3,
    Purr = 4,
}
impl Sound {
    pub fn data(self) -> &'static [u8] {
        match self {
            Self::Meow => include_bytes!("../assets/audio/meow.wav"),
            Self::Chirp => include_bytes!("../assets/audio/chirp.wav"),
            Self::Pat => include_bytes!("../assets/audio/pat.wav"),
            Self::Purr => include_bytes!("../assets/audio/purr.wav"),
        }
    }
}

/// An entry, a cyclic turn, and an exit. There is no standing frame in the cyclic section.
pub const ROLL_TUCK: u8 = 7;
pub const ROLL_LOOP: u8 = 36;
pub const ROLL_RISE: u8 = 9;

/// Native hosts normalize one wheel detent to 120 units, retaining fractional input.
pub const WHEEL_NOTCH: f32 = 120.;
const WHEEL_TURN: f32 = 4. * WHEEL_NOTCH;
// Keep the tuck aligned with the first 60 degrees, including fractional input.
const WHEEL_TUCK_DISTANCE: f32 = WHEEL_TURN / 6.;
// A mechanical wheel has no release event. Allow a short gap between detents
// before coasting, counted inside the total time from the last input.
const WHEEL_GAP: f32 = 0.05;
const WHEEL_SPEED_WINDOW: f32 = 0.125;
const WHEEL_SLOW: f32 = WHEEL_NOTCH / WHEEL_TURN / WHEEL_SPEED_WINDOW;
const WHEEL_FAST: f32 = 8.; // turns per second
const WHEEL_COAST_MIN: f32 = 0.30;
const WHEEL_COAST_MAX: f32 = 1.;

#[derive(Debug)]
struct WheelSpin {
    // Track the gesture from the current pose. Wheel ticks only affect the
    // phase, so reversing the wheel cannot reset the mouse offset.
    center: Point,
    cursor: Point,
    // Keep the signed distance in wheel units so four detents wrap exactly.
    distance: f32,
    pending: f32,
    direction: f32,
    speed: f32,
    quiet: f32,
    released: bool,
    curl: f32,
    side: f32,
}
impl WheelSpin {
    fn new(delta: f32, yaw: f32, center: Point, cursor: Point, pitch: f32) -> Self {
        let side = if yaw.sin() < -0.01 { -1. } else { 1. };
        Self {
            center,
            cursor,
            distance: pitch * side / TAU * WHEEL_TURN,
            pending: -delta,
            direction: -delta.signum(),
            speed: 0.,
            quiet: 0.,
            released: false,
            curl: 0.,
            side,
        }
    }
    fn target(&self, cursor: Point) -> Point {
        self.center + (cursor - self.cursor)
    }
    fn push(&mut self, delta: f32) {
        if self.direction != -delta.signum() {
            self.speed = 0.;
        }
        self.direction = -delta.signum();
        self.pending -= delta;
        self.released = false;
    }
    fn phase(&self) -> f32 {
        self.distance / WHEEL_TURN
    }
    fn pose(&self) -> (u8, bool) {
        let left = self.direction < 0.;
        let index = if self.curl < 1. {
            (self.curl * f32::from(ROLL_TUCK)).round() as u8
        } else {
            let k = (self.phase() * self.direction).rem_euclid(1.);
            ROLL_TUCK + ((k * f32::from(ROLL_LOOP)).round() as u8) % ROLL_LOOP
        };
        (index, left)
    }
    fn rotate(&mut self, delta: f32) {
        self.distance = (self.distance + delta) % WHEEL_TURN;
        self.curl = (self.curl + delta.abs() / WHEEL_TUCK_DISTANCE).min(1.);
    }
    fn advance(&mut self, dt: f32) -> bool {
        let delta = std::mem::take(&mut self.pending);
        if delta != 0. {
            // Only real input contributes to release speed. Weight recent motion
            // by elapsed time, so a lone detent feels the same at any frame rate.
            let recent = self.speed * (-(self.quiet + dt) / WHEEL_SPEED_WINDOW).exp();
            self.speed = (recent + delta.abs() / WHEEL_TURN / WHEEL_SPEED_WINDOW).min(WHEEL_FAST);
            self.direction = delta.signum();
            self.quiet = 0.;
            self.rotate(delta);
            return true;
        }
        if self.speed == 0. {
            return false;
        }
        let intensity = ((self.speed - WHEEL_SLOW) / (WHEEL_FAST - WHEEL_SLOW)).clamp(0., 1.);
        let duration = WHEEL_COAST_MIN + (WHEEL_COAST_MAX - WHEEL_COAST_MIN) * intensity;
        let gap = if self.released { 0. } else { WHEEL_GAP };
        let coast = duration - gap;
        // Carry half the measured speed into the glide, then brake quadratically.
        // Integrate over this frame so the final angle is independent of the timer.
        let remaining = |t: f32| ((duration - t) / coast).clamp(0., 1.).powi(3);
        let step = remaining(self.quiet) - remaining(self.quiet + dt);
        self.quiet += dt;
        self.rotate(self.direction * WHEEL_TURN * self.speed * 0.5 * coast / 3. * step);
        // Rounding 60 or 120 frame intervals can leave a fraction of a
        // microsecond. Don't hold a motionless pose for an extra frame.
        duration - self.quiet > 0.00001
    }
}

/// The four most recent *completed* strokes. Peak times avoid counting a
/// pause before the first move or the distance needed to notice a reversal.
#[derive(Default, Debug, Copy, Clone)]
struct Stroke {
    distance: f32,
    seconds: f32,
    direction: Point,
}
#[derive(Default, Debug)]
struct Shake {
    anchor: Point,
    peak: Point,
    last: Point,
    anchor_time: f32,
    peak_time: f32,
    last_time: f32,
    strokes: [Stroke; 4],
    ready: bool,
}
const DIZZY_COOLDOWN: f32 = 10.;
impl Shake {
    fn reset(&mut self, p: Point, now: f32) {
        *self = Self {
            anchor: p,
            peak: p,
            last: p,
            anchor_time: now,
            peak_time: now,
            last_time: now,
            ready: true,
            ..Default::default()
        };
    }
    fn classify(&self) -> Option<Clip> {
        let strokes = &self.strokes;
        // Ordinary pointing, even across a large monitor, does not retrace the
        // same path quickly several times. Accept deliberate shakes on any axis.
        for count in [3, 4] {
            let span = &strokes[4 - count..];
            if span.iter().any(|s| {
                s.seconds <= 0.
                    || s.seconds > 0.29
                    || s.distance < 46.
                    || s.distance / s.seconds < 390.
            }) {
                continue;
            }
            if span
                .windows(2)
                .any(|pair| pair[0].direction.dot(pair[1].direction) > -0.74)
            {
                continue;
            }
            let seconds: f32 = span.iter().map(|s| s.seconds).sum();
            let path: f32 = span.iter().map(|s| s.distance).sum();
            let velocity = path / seconds;
            let wide = count == 3 && path >= 465. && velocity >= 1100.;
            let regular = count == 4 && path >= 352. && velocity >= 620.;
            let short = count == 4 && path >= 224. && velocity >= 940.;
            if (wide || regular || short) && (0.105..=0.90).contains(&seconds) {
                return Some(Fall);
            }
        }
        let duration: f32 = strokes.iter().map(|s| s.seconds).sum();
        if (0.38..=1.36).contains(&duration)
            && strokes.iter().all(|s| (10.0..=48.).contains(&s.distance))
            && strokes
                .windows(2)
                .all(|s| s[0].direction.dot(s[1].direction) < -0.72)
        {
            return Some(Purr);
        }
        None
    }
    fn sample(&mut self, p: Point, now: f32, scale: f32) -> Option<Clip> {
        if !self.ready || now - self.last_time > 0.32 || (p - self.last).len() > 1100. * scale {
            self.reset(p, now);
            return None;
        }
        self.last_time = now;
        self.last = p;
        let leg = self.peak - self.anchor;
        let len = leg.len();
        if len < 7. * scale {
            self.peak = p;
            self.peak_time = now;
            return None;
        }
        let axis = leg * (1. / len);
        let back = p - self.peak;
        let turn = -back.dot(axis);
        if turn <= 0. {
            self.peak = p;
            self.peak_time = now;
            return None;
        }
        let deadzone = (len * 0.055).clamp(4. * scale, 13. * scale);
        if turn < deadzone && back.len() < 18. * scale {
            return None;
        }
        if turn < back.len() * 0.56 {
            // A corner on a circle or a change of windows is not a reversal.
            let pivot = self.peak;
            let stamp = self.peak_time;
            self.reset(p, now);
            self.anchor = pivot;
            self.anchor_time = stamp;
            return None;
        }
        self.strokes.rotate_left(1);
        self.strokes[3] = Stroke {
            distance: len / scale,
            seconds: self.peak_time - self.anchor_time,
            direction: axis,
        };
        self.anchor = self.peak;
        self.anchor_time = self.peak_time;
        self.peak = p;
        self.peak_time = now;
        let result = self.classify();
        if result.is_some() {
            self.reset(p, now);
        }
        result
    }
}

/// A left-button gesture owns the front paws until the matching release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PrimaryMode {
    Windup,
    Waiting,
    Hold,
    Drag,
}
#[derive(Clone, Copy, Debug)]
struct Primary {
    mode: PrimaryMode,
    origin: Point,
    trail: Point,
    elapsed: f32,
}
impl Primary {
    fn new(mode: PrimaryMode, origin: Point) -> Self {
        Self {
            mode,
            origin,
            trail: origin,
            elapsed: 0.,
        }
    }

    // Keep a short section of the actual path. This filters pixel stair-steps
    // on diagonals and keeps the last bearing when the hand stops or trembles.
    fn drag_heading(&mut self, p: Point, scale: f32) -> Option<f32> {
        let d = p - self.trail;
        let length = d.len();
        if length < 2. * scale {
            return None;
        }
        if length > 6. * scale {
            self.trail = p - d * (6. * scale / length);
        }
        Some(plane(d).angle())
    }
}
// Leave a full quarter-second for an ordinary click. Movement still wins
// immediately and never waits out this interval.
const HOLD_SECONDS: f32 = 0.25;
const DRAG_DISTANCE: f32 = 4.;

#[derive(Debug)]
struct Transition {
    from: Pose,
    start: f32,
    duration: f32,
}
#[derive(Debug)]
struct Strike {
    button: u8,
    mark: Point,
    // A direct hit on the interactive yarn window has already transferred
    // the impulse. Its corresponding paw animation must not hit it twice.
    hit_yarn: bool,
}
#[derive(Debug, Default, Copy, Clone)]
struct Contact {
    anchor: Option<Point>,
    offset: Point,
}
#[derive(Debug)]
struct Gait {
    phase: f32,
    run: f32,
    amplitude: f32,
    feet: [Contact; 4],
    speed: f32,
    turn: f32,
}
impl Default for Gait {
    fn default() -> Self {
        Self {
            phase: 0.,
            run: 0.,
            amplitude: 1.,
            feet: [Contact::default(); 4],
            speed: 0.,
            turn: 0.,
        }
    }
}
fn delta_angle(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}
fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn smooth(current: f32, target: f32, response: f32, dt: f32) -> f32 {
    target + (current - target) * (-response * dt).exp()
}
fn heading(a: f32) -> Point {
    pt(a.sin(), a.cos())
}
fn project(d: Point) -> Point {
    pt(d.x, d.y * art::SIN_E)
}
fn plane(d: Point) -> Point {
    pt(d.x, d.y / art::SIN_E)
}
fn quant(n: f32, bins: f32) -> f32 {
    (n * bins).round() / bins
}

#[derive(Debug)]
pub struct Pet {
    pub cat: u8,
    pub pos: Point,
    pub clip: Clip,
    pub age: f32,
    pub face: u8,
    pub reduced: bool,
    pub speed_factor: f32,
    pub idle_for: f32,
    pub rest_delay: f32,
    pub scale: f32,
    pub pointer: Point,
    pub allow_dizzy: bool,
    pub span: f32,
    pub hold_up: f32,
    pub hold_active: bool,
    spin: Option<WheelSpin>,
    dizzy_until: f32,
    time: f32,
    speed: f32,
    yaw: f32,
    shake: Shake,
    cooldown: f32,
    sound: Option<Sound>,
    muted_until: f32,
    manual: bool,
    primary: Option<Primary>,
    queue: VecDeque<Strike>,
    hit_yarn: bool,
    aim: i8,
    pending: Option<u8>,
    impact_at: Option<Point>,
    released_at: Option<Point>,
    gait: Gait,
    transition: Option<Transition>,
    tracked: bool,
    last_sample: Point,
    velocity: Point,
    turning: f32,
    rest_yaw: f32,
    wake_origin: Point,
    hold_mix: f32,
    tail_lag: f32,
    heading_goal: f32,
    settle_from: Option<f32>,
}
impl Pet {
    pub fn new(p: Point) -> Self {
        Self {
            cat: 0,
            pos: p,
            clip: Idle,
            age: 0.,
            face: 0,
            reduced: false,
            speed_factor: 1.,
            idle_for: 0.,
            rest_delay: 1.8,
            scale: 1.,
            pointer: p,
            spin: None,
            allow_dizzy: true,
            dizzy_until: 0.,
            time: 0.,
            speed: 0.,
            yaw: 0.,
            shake: Shake::default(),
            cooldown: 0.,
            sound: None,
            muted_until: -1.,
            manual: false,
            primary: None,
            queue: VecDeque::new(),
            hit_yarn: false,
            aim: 0,
            pending: None,
            impact_at: None,
            released_at: None,
            span: 160.,
            hold_up: 0.,
            hold_active: false,
            gait: Gait::default(),
            transition: None,
            tracked: false,
            last_sample: p,
            velocity: pt(0., 0.),
            turning: 0.,
            rest_yaw: 0.,
            wake_origin: p,
            hold_mix: 0.,
            tail_lag: 0.,
            heading_goal: 0.,
            settle_from: None,
        }
    }
    pub fn unit(&self) -> f32 {
        (self.span * art::UNIT / 256.).max(0.1)
    }
    pub fn ground_shift(&self) -> Point {
        pt(0., self.span * (art::FLOOR - 128.) / 256.)
    }
    pub fn ground(&self) -> Point {
        self.pos + self.ground_shift()
    }
    pub fn reach(&self) -> Point {
        project(heading(self.yaw)) * (art::REACH * self.unit())
    }
    pub fn gaze(&self) -> f32 {
        self.yaw
    }
    pub fn locomotion_phase(&self) -> f32 {
        self.gait.phase
    }
    pub fn run_weight(&self) -> f32 {
        self.gait.run
    }
    pub fn moving_speed(&self) -> f32 {
        self.speed
    }
    fn gait_pose(&self) -> Pose {
        let mut q = poses::gait(self.gait.phase, self.gait.run, self.gait.amplitude);
        for (leg, contact) in [&mut q.leg_fl, &mut q.leg_fr, &mut q.leg_bl, &mut q.leg_br]
            .into_iter()
            .zip(self.gait.feet)
        {
            leg.x += contact.offset.x;
            leg.z += contact.offset.y;
        }
        q
    }
    pub fn dragging(&self) -> bool {
        self.primary.is_some_and(|p| p.mode == PrimaryMode::Drag)
    }
    fn holding(&self) -> bool {
        self.primary.is_some_and(|p| p.mode == PrimaryMode::Hold)
    }
    pub fn primary_down(&self) -> bool {
        self.primary.is_some()
    }
    pub(crate) fn rolling(&self) -> bool {
        self.spin.is_some()
    }
    pub fn drag_height(&self, p: Point) -> f32 {
        self.primary.map_or(0., |press| {
            ((press.origin.y - p.y) / (1.5 * self.span)).clamp(0., 0.13)
        })
    }
    fn evaluate(&self) -> Pose {
        let clip = self.clip;
        let t = if clip.strike() && self.age == clip.duration() * poses::HIT_T {
            poses::HIT_T
        } else {
            self.age / clip.duration()
        };
        let mut pose = if let Some(spin) = &self.spin {
            let mut q = poses::roll_cycle(spin.phase() * spin.side, 1.);
            q.root.yaw += delta_angle(self.yaw, spin.side * PI * 0.5);
            q
        } else if clip.locomotion() && !self.manual {
            self.gait_pose()
        } else if clip == Drag {
            if self.dragging() {
                // Both front pads stay with the file at all speeds. Only the
                // hindquarters take steps, following the distance-based gait.
                let mut carry = poses::stretch_reach(
                    (self.age / Stretch.duration()).fract(),
                    34. * self.hold_mix,
                );
                let moving = ease(plane(self.velocity).len() / (self.unit() * 85.));
                if moving > 0.001 {
                    let stride = self.gait_pose();
                    for (back, step) in [
                        (&mut carry.leg_bl, stride.leg_bl),
                        (&mut carry.leg_br, stride.leg_br),
                    ] {
                        back.z += (step.z + 17. - self.gait.run) * moving;
                        back.y = step.y * moving;
                        back.curl = step.curl * moving;
                        back.x += (step.x - back.x) * moving;
                    }
                    carry.pelvis.y += (stride.pelvis.y - 28.) * 0.62 * moving;
                    carry.pelvis.roll = stride.pelvis.roll * moving;
                    carry.pelvis.x = stride.pelvis.x * moving;
                    carry.tail.side += stride.tail.side * moving;
                }
                carry
            } else {
                poses::drag_reach(t.fract(), self.hold_mix, 1.)
            }
        } else if clip == Stretch && (self.hold_active || self.holding()) {
            poses::stretch_reach(quant(t.fract(), 72.), 34. * quant(self.hold_mix, 32.))
        } else if clip == Roll {
            poses::roll_pose(clip.frame_at(self.age), false)
        } else {
            // Source clips are continuous. The gallery keeps its original frame counts,
            // while live playback samples fast gestures at display cadence.
            let phase = match clip {
                Idle | Sit => quant(t.fract(), 60.),
                Sleep => quant(t.fract(), 32.),
                _ => t,
            };
            poses::pose_at(clip, phase)
        };
        if self.spin.is_none() && matches!(clip, Idle | Walk | Run | Drag | Stretch) {
            let turn = quant(self.gait.turn, 48.);
            let lag = quant(self.tail_lag, 48.);
            pose.head.yaw += turn * 0.31;
            pose.head.roll -= turn * 0.08;
            pose.chest.roll -= turn * 0.052;
            pose.tail.side += lag * 0.34;
            pose.tail.curl_side += lag * 0.38;
        }
        if clip.strike() {
            // The impact point is defined by the paw, in the same plane as the cursor.
            let k = ease((t - 0.26) / 0.14) * (1. - ease((t - 0.55) / 0.23));
            if clip == Left {
                pose.leg_fl.x *= 1. - k;
            }
            if clip == Right {
                pose.leg_fr.x *= 1. - k;
            }
        }
        if let Some(blend) = &self.transition {
            if let Some(spin) = &self.spin {
                // Blend the tuck while preserving the exact wheel angle.
                let pitch = pose.root.pitch;
                pose = blend.from.blend(pose, ease(spin.curl));
                pose.root.pitch = pitch;
            } else {
                pose = blend
                    .from
                    .blend(pose, ease((self.time - blend.start) / blend.duration));
            }
        }
        pose
    }
    pub fn frame(&self) -> Frame {
        let mut f = Frame::new(self.cat, self.clip, self.face, self.clip.frame_at(self.age));
        f.sub_yaw = (delta_angle(f.heading(), self.yaw) * 512. / TAU)
            .round()
            .clamp(-8., 8.) as i8;
        if let Some(spin) = &self.spin {
            (f.index, f.reverse) = spin.pose();
        }
        f.aim = (self.aim + 1) as u8;
        f.lift = (self.hold_mix * 3.).round().clamp(0., 3.) as u8;
        // Match the sleep clip's 32 native samples once fully settled. The
        // next cycle can reuse all poses in the cache without a second time key.
        if self.clip != Sleep || self.transition.is_some() {
            f.live = Some(self.evaluate());
        }
        f
    }
    pub fn take_sound(&mut self) -> Option<Sound> {
        self.sound.take()
    }
    pub fn sound(&mut self, s: Sound) {
        if self.time >= self.muted_until || s != Sound::Pat {
            self.sound = Some(s);
            self.muted_until = self.time
                + if s == Sound::Pat {
                    0.14
                } else if s == Sound::Purr {
                    1.8
                } else {
                    0.55
                };
        }
    }
    pub fn change_cat(&mut self, cat: u8) {
        self.cat = cat.min(3);
        self.cue(Meow);
        self.sound = Some(Sound::Chirp);
    }
    fn start(&mut self, c: Clip) {
        if c.strike() {
            self.hit_yarn = false;
        }
        let prev = self.clip;
        let ongoing = prev.locomotion() && c.locomotion() && !self.manual;
        if !ongoing {
            let duration = if c.strike() {
                0.062
            } else if prev.strike() && c == Drag {
                0.082
            } else if prev.resting() || prev == Wake {
                0.138
            } else if c == Roll {
                0.06
            } else if c == Sleep {
                0.055
            } else if c.locomotion() {
                0.088
            } else if c == Idle {
                0.124
            } else {
                0.105
            };
            self.transition = Some(Transition {
                from: self.evaluate(),
                start: self.time,
                duration,
            });
            self.gait.feet = [Contact::default(); 4];
        }
        if !c.locomotion() {
            self.gait.run = 0.;
        }
        if c != Idle {
            self.released_at = None;
        }
        if !c.strike() && self.pending.is_none() {
            self.impact_at = None;
        }
        if !matches!(c, Lie | Sleep | Sit | Walk | Run | Idle) {
            self.settle_from = None;
        }
        if c == Wake {
            self.wake_origin = self.pointer;
        }
        self.age = if ongoing {
            self.gait.phase * c.duration()
        } else {
            0.
        };
        self.spin = None;
        self.clip = c;
        self.manual = false;
    }
    pub fn cue(&mut self, c: Clip) {
        if self.primary.is_some() {
            return;
        }
        self.idle_for = 0.;
        self.queue.clear();
        self.pending = None;
        self.start(c);
        self.manual = true;
        self.impact_at = None;
        self.released_at = None;
        self.shake.ready = false;
        self.cooldown = self.time + 0.45;
        match c {
            Meow => self.sound(Sound::Meow),
            Purr => self.sound(Sound::Purr),
            Fall => self.sound(Sound::Chirp),
            _ => {}
        }
    }
    fn strike_for(button: u8) -> Clip {
        match button {
            0 => Left,
            2 => Right,
            _ => Both,
        }
    }
    pub fn press_at(&mut self, button: u8, p: Point) {
        if self.primary.is_some() {
            return;
        }
        self.pointer = p;
        if button != 0 {
            self.press(button);
            return;
        }
        self.shake.ready = false;
        self.idle_for = 0.;
        let busy = self.clip.strike() && self.age < self.clip.duration() * poses::HIT_T;
        let far = (p - self.ground()).len() > 0.83 * self.span;
        let mode = if busy || far {
            if far && !busy {
                self.start(Run);
            }
            PrimaryMode::Waiting
        } else {
            self.aim_now();
            self.cue(Left);
            self.impact_at = Some(p);
            PrimaryMode::Windup
        };
        self.primary = Some(Primary::new(mode, p));
    }
    fn engage(&mut self, mode: PrimaryMode) {
        let mut press = self.primary.expect("engage requires a left-button press");
        self.start(if mode == PrimaryMode::Drag {
            Drag
        } else {
            Stretch
        });
        self.manual = true;
        self.queue.clear();
        self.pending = None;
        self.impact_at = None;
        self.released_at = None;
        self.sound = None;
        self.idle_for = 0.;
        self.shake.ready = false;
        press.mode = mode;
        self.primary = Some(press);
    }
    /// Classify by displacement even when the host coalesces a very short drag
    /// into just a down and an up. Cancellation never synthesizes a click.
    pub fn release_at(&mut self, p: Point, cancelled: bool) {
        self.finish_press(p, cancelled, false);
    }
    pub(crate) fn release_on_yarn(&mut self, p: Point, tapped: bool) {
        self.finish_press(p, !tapped, tapped);
    }
    fn finish_press(&mut self, p: Point, cancelled: bool, hit_yarn: bool) {
        let Some(press) = self.primary else {
            return;
        };
        self.pointer = p;
        let tapped = !cancelled
            && (p - press.origin).len() < DRAG_DISTANCE * self.scale
            && press.elapsed < HOLD_SECONDS;
        if matches!(press.mode, PrimaryMode::Hold | PrimaryMode::Drag)
            || (press.mode == PrimaryMode::Windup && !tapped)
        {
            self.start(Idle);
            self.idle_for = 0.;
            self.cooldown = self.time + 0.35;
            self.released_at = Some(p);
        }
        self.primary = None;
        if tapped {
            if press.mode == PrimaryMode::Windup && self.clip == Left {
                // Commit this very windup, never enqueue a second swing on up.
                self.manual = true;
                self.age = self.age.clamp(0.026, Left.duration() * 0.24);
                self.impact_at = Some(p);
                self.hit_yarn = hit_yarn;
                self.idle_for = 0.;
            } else if matches!(press.mode, PrimaryMode::Waiting | PrimaryMode::Windup) {
                self.strike(0, hit_yarn);
            }
        }
    }
    /// A complete discrete tap, also used by touch gestures and programmatic actions.
    pub fn press(&mut self, button: u8) {
        self.strike(button, false);
    }
    fn strike(&mut self, button: u8, hit_yarn: bool) {
        if self.primary.is_some() {
            return;
        }
        if self.clip.strike() {
            let swing = Strike {
                button,
                mark: self.pointer,
                hit_yarn,
            };
            if self.queue.len() < 3 {
                self.queue.push_back(swing);
            } else if let Some(back) = self.queue.back_mut() {
                *back = swing;
            }
            return;
        }
        if (self.pointer - self.ground()).len() > 0.83 * self.span {
            self.pending = Some(button);
            self.hit_yarn = hit_yarn;
            self.impact_at = Some(self.pointer);
            self.idle_for = 0.;
            if !self.clip.locomotion() {
                self.start(Run);
            }
            return;
        }
        self.aim_now();
        self.cue(Self::strike_for(button));
        self.hit_yarn = hit_yarn;
        self.impact_at = Some(self.pointer);
    }
    fn aim_now(&mut self) {
        let dx = self.pointer.x - self.pos.x;
        self.aim = if dx < -0.22 * self.scale {
            -1
        } else if dx > 0.22 * self.scale {
            1
        } else {
            0
        };
    }
    fn turn(&mut self, dt: f32, goal: f32, rate: f32) {
        let mut diff = delta_angle(self.yaw, goal);
        if diff.abs() > 2.87 && self.turning.abs() > 0.02 && diff.signum() != self.turning.signum()
        {
            diff = self.turning.signum() * (TAU - diff.abs());
        }
        let max_turn = if self.reduced { 8.5 } else { 16.5 };
        let step = (diff * (1. - (-rate * dt).exp())).clamp(-dt * max_turn, dt * max_turn);
        self.yaw = (self.yaw + step).rem_euclid(TAU);
        self.turning = step;
        self.face = ((self.yaw * 64. / TAU).round() as i32).rem_euclid(64) as u8;
        self.heading_goal = goal;
        self.gait.turn = smooth(self.gait.turn, (diff * 0.96).clamp(-1., 1.), 23., dt);
        self.tail_lag = smooth(self.tail_lag, self.gait.turn, 11., dt);
    }
    pub fn wheel(&mut self, dx: f32, dy: f32) {
        if self.reduced
            || self.primary.is_some()
            || !dx.is_finite()
            || !dy.is_finite()
            || (dx == 0. && dy == 0.)
        {
            return;
        }
        // Vertical deltas use Windows' convention (up is positive).
        let dominant = if dy.abs() >= dx.abs() { dy } else { -dx };
        if let Some(spin) = &mut self.spin {
            spin.push(dominant);
        } else {
            self.cue(Roll);
            // A new gesture can interrupt the rise. Resume at the visible angle.
            let pitch = self.transition.as_ref().map_or(0., |t| t.from.root.pitch);
            self.spin = Some(WheelSpin::new(
                dominant,
                self.yaw,
                self.pos,
                self.pointer,
                pitch,
            ));
        }
    }
    /// Finger lift skips the wheel gap, even when batched with the last delta.
    /// Repeated native end events must not restart the glide.
    pub fn end_wheel(&mut self) {
        if let Some(spin) = &mut self.spin {
            spin.released = true;
        }
    }
    /// Preserve the in-progress turn or wheel phase across a monitor boundary.
    /// The cursor is in virtual desktop coordinates; only the local pose scales.
    pub(crate) fn move_gesture_to_screen(&mut self, p: Point, span: f32) {
        let ratio = span / self.span.max(1.);
        self.pos = p + (self.pos - self.pointer) * ratio;
        self.span = span;
        self.gait.feet = [Contact::default(); 4];
        if let Some(spin) = &mut self.spin {
            spin.center = self.pos;
            spin.cursor = p;
        }
    }
    pub fn reset(&mut self, p: Point) {
        self.pos = p;
        self.pointer = p;
        self.last_sample = p;
        self.shake.ready = false;
        self.speed = 0.;
        self.primary = None;
        self.spin = None;
        self.sound = None;
        self.velocity = pt(0., 0.);
        self.pending = None;
        self.impact_at = None;
        self.released_at = None;
        self.queue.clear();
        self.hold_active = false;
        self.hold_mix = 0.;
        self.hold_up = 0.;
        self.idle_for = 0.;
        self.yaw = 0.;
        self.face = 0;
        self.age = 0.;
        self.clip = Idle;
        self.manual = false;
        self.gait = Gait::default();
        self.transition = None;
        self.tracked = false;
        self.heading_goal = 0.;
        self.turning = 0.;
        self.tail_lag = 0.;
        self.settle_from = None;
    }
    pub fn drag_dir(&self) -> f32 {
        if self.yaw.sin() < -0.01 {
            -1.
        } else {
            1.
        }
    }
    pub fn sample(&mut self, p: Point, dragging: bool) {
        if dragging {
            let origin = self
                .primary
                .get_or_insert(Primary::new(PrimaryMode::Waiting, self.pointer))
                .origin;
            if !self.dragging() && (p - origin).len() >= DRAG_DISTANCE * self.scale {
                self.engage(PrimaryMode::Drag);
                self.last_sample = origin;
                self.velocity = Point::default();
            }
            if let Some(press) = self
                .primary
                .as_mut()
                .filter(|p| p.mode == PrimaryMode::Drag)
            {
                if let Some(goal) = press.drag_heading(p, self.scale) {
                    self.heading_goal = goal;
                }
                if self.time == 0. {
                    self.yaw = self.heading_goal.rem_euclid(TAU);
                    self.face = ((self.yaw * 64. / TAU).round() as i32).rem_euclid(64) as u8;
                }
            }
            self.idle_for = 0.;
            self.pointer = p;
            self.shake.ready = false;
            return;
        }
        if self.primary.is_some() {
            self.release_at(p, false);
        }
        let dist = (p - self.pointer).len();
        if dist < 0.45 * self.scale {
            return;
        }
        self.pointer = p;
        self.idle_for = 0.;
        if self.clip.strike() {
            self.aim_now();
        }
        if self.clip.resting() {
            if dist > 0.74 * self.span || self.clip == Sit {
                self.start(Walk);
            } else {
                self.start(Wake);
            }
        }
        if self.clip == Wake && (p - self.wake_origin).len() > 0.16 * self.span {
            self.start(Walk);
        }
        if self.manual && matches!(self.clip, Walk | Run | Idle) {
            self.manual = false;
        }
        if self.reduced
            || dragging
            || self.time < self.cooldown
            || self.pending.is_some()
            || !matches!(self.clip, Walk | Run | Idle | Wake)
        {
            self.shake.ready = false;
        } else if let Some(c) = self.shake.sample(p, self.time, self.scale) {
            if c == Fall {
                if !self.allow_dizzy || self.time < self.dizzy_until {
                    return;
                }
                self.dizzy_until = self.time + DIZZY_COOLDOWN;
            }
            self.cue(c);
            self.cooldown = self.time + c.duration() + 0.8;
        }
    }
    /// Convert the pointer from the screen plane to the plane of the paws. This
    /// is also the inverse transform used by the renderer at paw contact.
    pub fn follow_point(&mut self, elapsed: f32, target: Point) -> Point {
        let dt = elapsed.clamp(0., 0.16);
        self.tracked = true;
        let delta = self.pointer - self.last_sample;
        self.last_sample = self.pointer;
        if dt > 0. {
            self.velocity = self
                .velocity
                .lerp(delta * (1. / dt), 1. - (-28. * dt).exp());
        }
        if let Some(spin) = &self.spin {
            self.turning = 0.;
            return spin.target(self.pointer);
        }
        if self.dragging() {
            self.turn(dt, self.heading_goal, 25.);
            // Pivot around the front paws, but keep the hindquarters above
            // the file even when the cat is moving away from the viewer.
            let reach = self.reach();
            return target - self.ground_shift() - pt(reach.x, reach.y.max(0.) + 0.055 * self.span);
        }
        // A confirmed strike belongs to the clicked pixel. Moving the pointer
        // afterwards should not drag the whole cat across the floor mid-slap.
        let target = self.impact_at.unwrap_or(target);
        let height = self.hold_mix * 34. * self.unit() * art::COS_E;
        let raw = target + pt(0., height) - self.ground();
        let ground = plane(raw);
        let distance = ground.len();
        let stride = art::REACH * self.unit();
        // The resting turn starts before the hindquarters lower. Move the body
        // around the paw target on the same arc, including the first part of Lie.
        let prelude = (self.rest_delay * 0.55).min(0.72);
        let start = self.rest_delay - prelude;
        let settling = self.idle_for >= start
            && self.pending.is_none()
            && !self.manual
            && !self.dragging()
            && !self.hold_active
            && (self.pointer - target).len() < 0.1
            && matches!(self.clip, Idle | Walk | Run | Lie | Sit | Sleep);
        if settling {
            if self.settle_from.is_none() {
                self.settle_from = Some(self.yaw);
                self.rest_yaw = if self.yaw.sin() > 0.2 { -0.80 } else { 0.80 };
            }
            let initial = self.settle_from.unwrap_or(self.yaw);
            let k = ease((self.idle_for - start) / (prelude + 0.38));
            let desired = initial + k * delta_angle(initial, self.rest_yaw);
            self.turn(dt, desired, 32.);
            return target - self.ground_shift() - self.reach();
        }
        self.settle_from = None;
        if self.clip == Wake
            && !self.manual
            && (self.pointer - self.wake_origin).len() < 0.16 * self.span
        {
            self.turn(dt, self.heading_goal, 12.);
            return self.pos;
        }
        let mut goal = self.heading_goal;
        let mut extension = 1.;
        if !matches!(self.clip, Purr | Fall | Loading) {
            let motion = plane(self.velocity);
            let speed = motion.len() / self.unit();
            let moving = delta.len() > 0.01;
            let locked = self.pending.is_some() || self.clip.strike() || self.holding();
            let toy = (target - self.pointer).len() > 0.1;
            if locked || toy || self.hold_active {
                if distance > 1.5 * self.unit() {
                    goal = ground.angle();
                }
            } else if moving && speed > 8. {
                let tangent = motion * (1. / motion.len());
                let forward = heading(self.yaw);
                let backwards = tangent.dot(forward) < -0.53;
                // Crossing the front paws shortens the reach before the pivot.
                // Chasing a fixed offset here makes a slow reversal walk backwards.
                if backwards
                    && distance < stride
                    && distance > stride * 0.70
                    && tangent.dot(heading(self.heading_goal)) < -0.53
                {
                    extension = distance / stride;
                    goal = ground.angle();
                } else {
                    let local = (distance / stride).min(1.);
                    if backwards {
                        extension = local;
                    }
                    let bias = if backwards {
                        1.
                    } else {
                        0.37 + 0.47 * ease((speed - 15.) / 210.)
                    };
                    let toward = ground.lerp(tangent * stride, bias);
                    if toward.len() > 1.5 * self.unit() {
                        goal = toward.angle();
                    }
                }
            } else if (moving || distance > stride * 1.30) && distance > 1.5 * self.unit() {
                goal = ground.angle();
            }
        }
        let response = if self.clip.strike() { 38. } else { 19. };
        self.turn(dt, goal, response);
        target - self.ground_shift() - self.reach() * extension + pt(0., height)
    }
    fn advance_gait(&mut self, dt: f32, travel: Point) {
        let unit = self.unit();
        let dir = heading(self.yaw);
        let distance = plane(travel).len() / unit;
        let stride = plane(travel).dot(dir).abs() / unit;
        let change = self.turning.abs();
        let measured = (stride.max(distance * 0.65) + change.min(0.25) * 12.).min(40.);
        let gait = &mut self.gait;
        if dt > 0. {
            gait.speed = smooth(gait.speed, measured / dt, 23., dt);
        }
        // Blend the whole rig through the threshold. Keep one distance clock; changing
        // the gait cannot reset the stride or the swing of a paw in the air.
        let x = gait.speed;
        let target = ease((x - 165.) / 31.);
        gait.run = smooth(
            gait.run,
            target,
            if target > gait.run { 16.5 } else { 19. },
            dt,
        );
        if (gait.run - target).abs() < 0.006 {
            gait.run = target;
        }
        let span = 40. + gait.run * 60.;
        let extension_walk = 0.32 * ease((gait.speed - 95.) / 43.);
        let extension_run = 0.33 * ease((gait.speed - 273.) / 138.);
        let amp = (gait.speed / (span * 0.93)).clamp(0.24, 1.03)
            + extension_walk * (1. - gait.run)
            + extension_run * gait.run;
        gait.amplitude = smooth(gait.amplitude, amp, 21., dt);
        let cycle = measured / (span * gait.amplitude);
        let ceiling = dt * (3.28 + 1.74 * gait.run);
        gait.phase = (gait.phase + cycle.min(ceiling)).fract();
        if self.clip != Drag {
            self.age = gait.phase * self.clip.duration();
        }

        let q = poses::gait(gait.phase, gait.run, gait.amplitude);
        let across = pt(dir.y, -dir.x);
        let root = plane(self.pos) * (1. / unit);
        for (lock, leg) in gait
            .feet
            .iter_mut()
            .zip([q.leg_fl, q.leg_fr, q.leg_bl, q.leg_br])
        {
            let nominal = root + dir * leg.z + across * leg.x;
            if leg.y < 0.48 && leg.curl < 0.14 {
                let goal = *lock.anchor.get_or_insert(nominal);
                let error = goal - nominal;
                // Cap the correction in a flick or a tight turn. Over-extending a
                // leg to keep an impossible anchor looks worse than letting it go.
                let max = 7.5 + gait.run * 3.5;
                let clipped = error * (max / error.len().max(max));
                lock.offset = pt(clipped.dot(across), clipped.dot(dir));
            } else {
                lock.anchor = None;
                lock.offset = lock.offset * (-45. * dt).exp();
            }
        }
    }
    pub fn tick(&mut self, elapsed: f32, dest: Point) {
        let dt = elapsed.clamp(0., 0.16);
        self.time += dt;
        self.idle_for += dt;
        if self.transition.as_ref().is_some_and(|b| {
            self.spin
                .as_ref()
                .map_or(self.time >= b.start + b.duration, |s| s.curl >= 1.)
        }) {
            self.transition = None;
        }
        let tracked = std::mem::take(&mut self.tracked);
        let dest = match &self.spin {
            Some(spin) if !tracked => spin.target(self.pointer),
            _ => dest,
        };
        let delta = dest - self.pos;
        let unit = self.unit();
        let length = delta.len() / unit;
        let start = self.pos;
        if !tracked {
            let d = if self.dragging() {
                heading(self.heading_goal)
            } else if length > 1.0 && self.idle_for < 0.45 {
                delta
            } else if self.idle_for > 0.42 {
                self.pointer - self.pos
            } else {
                pt(0., 0.)
            };
            let a = if d.len() > 0.45 && self.spin.is_none() {
                d.angle()
            } else {
                self.yaw
            };
            self.turn(dt, a, 19.);
        }
        let far = length > 170.;
        let chase = if self.dragging() || self.hold_active {
            43.
        } else if self.clip.strike() {
            42.
        } else if self.reduced {
            45.
        } else if far {
            self.speed_factor * 32.
        } else {
            self.speed_factor * 29.
        };
        // Limit the initial burst on a long jump. Coordinate changes between monitors
        // use reset() instead of fabricating a huge stride.
        let frozen = matches!(self.clip, Fall | Purr) && length < 165.;
        let blend = if frozen {
            0.
        } else if self.rolling() || length < 0.20 {
            // A roll has no translational momentum. Match the pointer's
            // displacement exactly, including the first frame it stops.
            1.
        } else {
            let b = 1. - (-chase * dt).exp();
            let cap = if length > 580. {
                (length * 6.5).max(2100.)
            } else {
                2100.
            };
            b.min(cap * dt / length)
        };
        self.pos = self.pos.lerp(dest, blend);
        if tracked && self.dragging() {
            // Bound the lag on fast flicks relative to the clamped goal. The
            // screen edge can leave too little room to fit above the icon.
            self.pos.y = self.pos.y.clamp(
                dest.y - 0.095 * self.span,
                dest.y.max(self.pointer.y - 0.29 * self.span),
            );
            self.pos.x = self
                .pos
                .x
                .clamp(dest.x - 0.08 * self.span, dest.x + 0.08 * self.span);
        }
        let moved = self.pos - start;
        let instantaneous = if dt > 0. { moved.len() / dt } else { 0. };
        self.speed = smooth(
            self.speed,
            instantaneous,
            if instantaneous > self.speed { 23. } else { 28. },
            dt,
        );
        let lift = if self.dragging() || self.hold_active || self.holding() {
            self.hold_up
        } else {
            0.
        };
        self.hold_mix = smooth(self.hold_mix, lift.clamp(0., 1.), 15., dt);
        if let Some(press) = &mut self.primary {
            self.idle_for = 0.;
            press.elapsed += dt;
            if matches!(press.mode, PrimaryMode::Windup | PrimaryMode::Waiting) {
                if press.elapsed >= HOLD_SECONDS {
                    self.engage(PrimaryMode::Hold);
                } else if press.mode == PrimaryMode::Windup {
                    // Show anticipation immediately, without allowing an impact
                    // or sound before a short tap is confirmed on release.
                    self.age = (self.age + dt).min(Left.duration() * 0.24);
                    return;
                }
            }
        }
        if let Some(side) = self.pending {
            if self.primary.is_none() && (dest - self.pos).len() < 0.23 * self.span {
                let mark = self.impact_at;
                let hit_yarn = self.hit_yarn;
                self.pending = None;
                self.aim_now();
                self.cue(Self::strike_for(side));
                self.hit_yarn = hit_yarn;
                self.impact_at = mark;
            }
        }
        let last_age = self.age;
        if self.dragging() {
            self.advance_gait(dt, moved);
            self.age = (self.age + dt).rem_euclid(Stretch.duration());
            return;
        }
        if !self.clip.locomotion() || self.manual {
            self.age += dt;
        }
        if self.clip.strike() {
            let contact = self.clip.duration() * poses::HIT_T;
            if last_age < contact && self.age >= contact {
                // Always display the exact ground contact on the first hit frame,
                // even if a late native tick would have skipped past it.
                self.age = contact;
                self.sound(Sound::Pat);
            }
            if self.age >= self.clip.duration() * 0.55 {
                if let Some(next) = self.queue.pop_front() {
                    self.aim_now();
                    self.start(Self::strike_for(next.button));
                    self.impact_at = Some(next.mark);
                    self.hit_yarn = next.hit_yarn;
                    self.manual = true;
                    return;
                }
                if self
                    .impact_at
                    .is_some_and(|mark| (self.pointer - mark).len() > 0.075 * self.span)
                {
                    self.start(Idle);
                    self.idle_for = 0.;
                    self.heading_goal = plane(self.pointer - self.ground()).angle();
                }
            }
        }
        if let Some(spin) = &mut self.spin {
            self.idle_for = 0.;
            if !self.reduced && spin.advance(dt) {
                return;
            }
            self.start(Idle);
            let home = plane(self.pointer - self.ground());
            if home.len() > unit {
                self.heading_goal = home.angle();
            }
            self.cooldown = self.time + 0.5;
            return;
        }
        if self.clip == Loading && self.age >= Loading.duration() {
            self.start(Idle);
            self.idle_for = 0.;
        }
        if self.clip == Lie && self.age >= Lie.duration() {
            self.start(Sleep);
        }
        if (self.hold_active || self.holding()) && self.clip == Stretch {
            self.age = self.age.rem_euclid(Stretch.duration());
            return;
        }
        if self.clip.one_shot() && self.age >= self.clip.duration() {
            self.start(Idle);
            self.idle_for = 0.;
        }
        if self.manual
            && !self.clip.one_shot()
            && self.clip != Loading
            && self.age >= self.clip.duration()
        {
            self.manual = false;
            if self.clip.resting() {
                self.idle_for = self.rest_delay + 3.;
            }
        }
        if self.manual || self.clip.one_shot() || self.clip == Loading || self.clip == Sleep {
            return;
        }
        // Lie already includes the complete sit, lower head, fold and settle sequence.
        if self.idle_for >= self.rest_delay
            && (length < 1. || self.settle_from.is_some())
            && self.pending.is_none()
        {
            let seated = self.clip == Sit;
            self.start(Lie);
            if seated {
                self.age = Lie.duration() * 0.26;
            }
            return;
        }
        if let Some(up) = self.released_at {
            if self.age < 0.32 && (self.pointer - up).len() < 2. * self.scale {
                // Lowering raised paws changes the sprite origin but should not
                // trigger a spurious run after the file has already been dropped.
                self.gait.speed = 0.;
                self.speed = 0.;
                return;
            }
            self.released_at = None;
        }
        let active = self.speed / unit > if self.clip.locomotion() { 6. } else { 10. };
        let speed = self.speed / unit;
        let next = if active && (length > 0.46 || self.idle_for < 0.07) {
            let level = if self.gait.speed > 0. {
                self.gait.speed
            } else {
                speed
            };
            if level > if self.clip == Run { 171. } else { 186. } {
                Run
            } else {
                Walk
            }
        } else {
            Idle
        };
        if next != self.clip {
            self.start(next);
        }
        if self.clip.locomotion() {
            self.advance_gait(dt, moved);
        } else {
            self.gait.speed = 0.;
            self.gait.run = 0.;
            self.gait.amplitude = 1.;
        }
    }
    pub fn update_ms(&self) -> u32 {
        if self.primary.is_some_and(|p| p.elapsed < HOLD_SECONDS)
            || self.transition.is_some()
            || self.speed > 4. * self.scale
            || self.clip.locomotion()
            || self.clip.strike()
            || matches!(self.clip, Roll | Wake | Lie | Purr | Fall | Meow)
            || self.turning.abs() > 0.002
        {
            16
        } else if self.dragging() {
            32
        } else if self.clip == Sleep {
            112
        } else if matches!(self.clip, Idle | Sit) {
            64
        } else {
            32
        }
    }
}

mod yarn;
pub use yarn::{Yarn, YarnFrame, YARN_CANVAS, YARN_RADIUS};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settle_and_wake() {
        let mut p = Pet::new(pt(5., 4.));
        for _ in 0..500 {
            p.tick(0.016, p.pos);
        }
        assert_eq!(p.clip, Sleep);
        p.sample(pt(63., 52.), false);
        assert_eq!(p.clip, Wake);
        for _ in 0..100 {
            p.tick(0.016, p.pointer);
        }
        assert!((p.pos - p.pointer).len() < 0.4);
    }
    #[test]
    fn all_clips_return() {
        for c in CLIPS {
            let mut p = Pet::new(pt(0., 0.));
            p.cue(c);
            for _ in 0..220 {
                p.tick(0.05, p.pos);
            }
            assert_eq!(p.clip, Sleep, "{c:?}");
        }
    }
    #[test]
    fn paw_and_roll() {
        let mut p = Pet::new(pt(0., 0.));
        p.press(2);
        assert_eq!(p.clip, Right);
        assert_eq!(p.take_sound(), None);
        p.tick(0.12, p.pos);
        p.tick(0.075, p.pos);
        assert_eq!(p.take_sound(), Some(Sound::Pat));
        p.wheel(0., 10.);
        assert!(p.frame().reverse);
        p.tick(0.15, p.pos);
        p.wheel(0., -30.);
        assert_eq!(p.clip, Roll);
        assert!(!p.frame().reverse);
        for _ in 0..8 {
            p.tick(0.05, p.pos);
        }
        assert_eq!(p.clip, Idle);
    }
    #[test]
    fn drag_requires_distance_and_releases_at_rest() {
        let mut p = Pet::new(pt(100., 100.));
        p.scale = 2.;
        p.press(0);
        p.sample(pt(102., 103.), true);
        assert_eq!(p.clip, Left);
        p.sample(pt(90., 103.), true);
        assert_eq!(p.clip, Drag);
        assert_eq!(p.drag_dir(), -1.);
        for _ in 0..160 {
            p.tick(0.05, p.pos);
        }
        assert_eq!(p.clip, Drag);
        assert_eq!(p.take_sound(), None);
        p.sample(p.pointer, false);
        assert_eq!(p.clip, Idle);
    }
    #[test]
    fn wheel_keeps_quarter_turns_between_close_detents_and_reverses_in_place() {
        for hz in [30, 60, 120, 240] {
            let dt = 1. / hz as f32;
            let mut p = Pet::new(pt(0., 0.));
            let mut pitch = 0.;
            for sign in [-1., 1.] {
                let mut turn = 0.;
                for _ in 0..4 {
                    p.wheel(0., sign * WHEEL_NOTCH);
                    assert_eq!(p.frame().reverse, sign > 0.);
                    p.tick(dt, p.pos);
                    let first = p.frame();
                    let rotation = delta_angle(pitch, first.pose().root.pitch);
                    assert!((rotation + sign * PI / 2.).abs() < 0.0001);
                    assert_eq!(first.pose().root.pivot_y, 22.);
                    turn += rotation;
                    pitch = first.pose().root.pitch;
                    for _ in 0..hz / 20 {
                        p.tick(dt, p.pos);
                        assert_eq!(p.frame(), first, "drift between detents at {hz} Hz");
                    }
                }
                assert!((turn + sign * TAU).abs() < 0.001);
            }
            assert_eq!(p.pos, pt(0., 0.));
        }
    }

    #[test]
    fn wheel_speed_tracks_distance_and_event_frequency() {
        let run = |units: f32, interval: usize, parts: usize| {
            let mut pet = Pet::new(Point::default());
            let mut angle = 0.;
            let mut prev = 0.;
            for frame in 0..120 {
                if frame % interval == 0 {
                    for _ in 0..parts {
                        pet.wheel(units / parts as f32, 0.);
                    }
                }
                pet.tick(1. / 120., pet.pos);
                let pitch = pet.frame().pose().root.pitch;
                angle += delta_angle(prev, pitch);
                prev = pitch;
            }
            angle
        };
        let slow = run(12., 4, 1);
        assert!((slow - 3. * PI / 2.).abs() < 0.001);
        assert!((run(24., 4, 1) - slow * 2.).abs() < 0.001);
        assert!((run(12., 1, 1) - slow * 4.).abs() < 0.001);
        assert!((run(12., 4, 8) - slow).abs() < 0.001);
    }

    // Measure actual pose changes, including the last fraction of the turn
    // captured by the transition to idle. Unwrap each frame across full turns.
    fn measure_glide(p: &mut Pet, hz: usize) -> (f32, f32) {
        let dt = 1. / hz as f32;
        let direction = if p.frame().reverse { -1. } else { 1. };
        let mut ticks = 0;
        let mut angle = 0.;
        let mut last = PI;
        while p.clip == Roll {
            assert!(ticks < hz, "roll did not finish at {hz} Hz");
            let before = p.frame().pose().root.pitch;
            p.tick(dt, p.pos);
            let step = delta_angle(before, p.frame().pose().root.pitch) * direction;
            assert!(step >= -0.00001, "glide reversed at {hz} Hz");
            if ticks as f32 * dt >= WHEEL_GAP + dt {
                assert!(step <= last + 0.00001, "glide accelerated at {hz} Hz");
            }
            last = step;
            angle += step;
            ticks += 1;
        }
        assert_eq!(p.clip, Idle);
        (ticks as f32 * dt, angle)
    }

    #[test]
    fn wheel_coasts_for_a_bounded_time_independent_of_frame_rate() {
        for hz in [30, 60, 120, 240] {
            for sign in [-1., 1.] {
                let roll = |notches: f32| {
                    let mut p = Pet::new(Point::default());
                    p.wheel(0., sign * notches * WHEEL_NOTCH);
                    p.tick(1. / hz as f32, p.pos);
                    measure_glide(&mut p, hz)
                };
                let (slow, small) = roll(1.);
                let (fast, large) = roll(4.);
                assert!((slow - 0.30).abs() < 0.00001);
                assert!((fast - 1.).abs() < 0.00001);
                assert!((small.to_degrees() - 30.).abs() < 0.01);
                assert!((large.to_degrees() - 456.).abs() < 0.01);
                assert_eq!(roll(40.), (fast, large));
            }
        }
    }

    #[test]
    fn wheel_glide_tracks_recent_input_and_yields_to_reversal() {
        let dt = 1. / 120.;
        let burst = |interval: usize, parts: usize| {
            let mut p = Pet::new(Point::default());
            for i in 0..8 {
                if i > 0 {
                    for _ in 1..interval {
                        p.tick(dt, p.pos);
                    }
                }
                for _ in 0..parts {
                    p.wheel(0., -WHEEL_NOTCH / parts as f32);
                }
                p.tick(dt, p.pos);
            }
            p
        };
        let slow = measure_glide(&mut burst(6, 1), 120);
        let fast = measure_glide(&mut burst(1, 1), 120);
        assert!(slow.0 < fast.0 && slow.1 < fast.1);
        assert_eq!(slow, measure_glide(&mut burst(6, 8), 120));

        let mut braking = burst(1, 1);
        for _ in 0..40 {
            braking.wheel(0., -1.);
            braking.tick(dt, braking.pos);
        }
        let (time, angle) = measure_glide(&mut braking, 120);
        assert!(time < 0.31 && angle < PI / 6.);

        let mut p = burst(1, 1);
        p.tick(0.12, p.pos);
        let mid = p.frame().pose().root.pitch;
        p.wheel(0., WHEEL_NOTCH);
        p.tick(dt, p.pos);
        assert!((delta_angle(mid, p.frame().pose().root.pitch) + PI / 2.).abs() < 0.001);
        let (time, angle) = measure_glide(&mut p, 120);
        assert!(time < 0.31 && (angle - PI / 6.).abs() < 0.001);
    }

    #[test]
    fn wheel_rises_by_the_shortest_path_after_coasting() {
        for notches in [0.05, 0.5, 1., 1.9, 2., 2.1, 3., 4., -1., -3.] {
            let mut p = Pet::new(Point::default());
            p.wheel(0., -notches * WHEEL_NOTCH);
            p.tick(1. / 60., p.pos);
            assert!(measure_glide(&mut p, 60).1 > 0.);
            let mut last = delta_angle(0., p.frame().pose().root.pitch).abs();
            for _ in 0..10 {
                p.tick(1. / 60., p.pos);
                let angle = delta_angle(0., p.frame().pose().root.pitch).abs();
                assert!(angle <= last + 0.0001 && last - angle < 0.7);
                last = angle;
            }
            assert!(last < 0.001);
            assert_eq!(p.clip, Idle);
        }
    }

    #[test]
    fn gesture_end_keeps_the_last_delta_and_allows_reentry_during_rise() {
        let mut p = Pet::new(Point::default());
        p.wheel(0., -WHEEL_NOTCH);
        p.end_wheel();
        p.tick(1. / 60., p.pos);
        assert_eq!(p.clip, Roll);
        assert!((p.frame().pose().root.pitch - PI / 2.).abs() < 0.001);
        p.tick(1. / 60., p.pos);
        assert!(p.frame().pose().root.pitch > PI / 2.);
        p.end_wheel();
        let (remaining, _) = measure_glide(&mut p, 60);
        assert!(remaining <= 0.30);
        let end = p.frame().pose().root.pitch;
        p.tick(0.05, p.pos);
        let mid = p.frame().pose().root.pitch;
        assert!(mid > 0. && mid < end);
        p.wheel(0., WHEEL_NOTCH / 2.);
        assert!((p.frame().pose().root.pitch - mid).abs() < 0.001);
        p.tick(1. / 60., p.pos);
        assert!((p.frame().pose().root.pitch - mid + PI / 4.).abs() < 0.001);
    }

    #[test]
    fn shake_intensity() {
        for (dist, y, expect) in [
            (19., 1., Some(Purr)),
            (84., 0., None),
            (152., 0., Some(Fall)),
            (180., 95., Some(Fall)),
            (0., 155., Some(Fall)),
        ] {
            let mut s = Shake::default();
            let mut got = None;
            for i in 0..8 {
                let r = s.sample(
                    if i % 2 == 0 { pt(0., 0.) } else { pt(dist, y) },
                    0.12 * i as f32,
                    1.,
                );
                got = got.or(r);
            }
            assert_eq!(got, expect);
        }
    }
    #[test]
    fn dizzy_is_optional_with_long_cooldown() {
        let mut p = Pet::new(pt(0., 0.));
        let wave = |p: &mut Pet, count| {
            for i in 0..count {
                p.tick(0.12, p.pos);
                p.sample(pt(if i % 2 == 0 { 5. } else { 175. }, 0.), false);
            }
        };
        wave(&mut p, 4);
        assert_ne!(p.clip, Fall);
        p.shake.ready = false;
        wave(&mut p, 8);
        assert_eq!(p.clip, Fall);
        for _ in 0..60 {
            p.tick(0.10, p.pos);
        }
        wave(&mut p, 8);
        assert_ne!(p.clip, Fall);
        for _ in 0..160 {
            p.tick(0.10, p.pos);
        }
        p.allow_dizzy = false;
        wave(&mut p, 8);
        assert_ne!(p.clip, Fall);
        p.allow_dizzy = true;
        p.shake.ready = false;
        wave(&mut p, 8);
        assert_eq!(p.clip, Fall);
    }
    #[test]
    fn yarn_bounces() {
        let b = Bounds {
            left: -1800.,
            top: -600.,
            right: 0.,
            bottom: 1000.,
        };
        let mut y = Yarn::default();
        y.place(pt(-30., 90.));
        y.vel = pt(700., 0.);
        y.tick(0.05, y.pos, b, 20.);
        assert!(y.vel.x < 0.);
        assert!(y.pos.x <= -20.);
        for _ in 0..160 {
            y.tick(0.05, y.pos, b, 20.)
        }
        assert!(!y.active());
    }
    #[test]
    fn paw_burst_chains_and_caps() {
        let mut p = Pet::new(pt(0., 0.));
        p.press(0);
        assert_eq!(p.clip, Left);
        p.press(2);
        p.press(1);
        p.press(2);
        p.press(0);
        assert_eq!(p.queue.len(), 3);
        let mut seen = vec![];
        for _ in 0..200 {
            p.tick(0.04, p.pos);
            if p.clip.strike() && seen.last() != Some(&p.clip) {
                seen.push(p.clip);
            }
            if seen.len() >= 4 {
                break;
            }
        }
        assert_eq!(seen, vec![Left, Right, Both, Left]);
    }
    #[test]
    fn wake_grading() {
        let mut p = Pet::new(pt(0., 0.));
        for _ in 0..400 {
            p.tick(0.016, p.pos);
        }
        assert_eq!(p.clip, Sleep);
        p.sample(pt(210., 0.), false);
        assert_eq!(p.clip, Walk, "a flick jumps straight up");
        let mut q = Pet::new(pt(0., 0.));
        for _ in 0..400 {
            q.tick(0.016, q.pos);
        }
        q.sample(pt(30., 0.), false);
        assert_eq!(q.clip, Wake, "a nudge yawns awake");
    }
    #[test]
    fn idle_faces_pointer() {
        let mut p = Pet::new(pt(0., 0.));
        for _ in 0..10 {
            p.tick(0.05, pt(0., 0.));
        }
        assert_eq!(p.clip, Idle);
        p.sample(pt(-90., 0.), false);
        for _ in 0..20 {
            p.tick(0.05, pt(0., 0.));
        }
        assert_eq!(p.face, 48);
    }
    #[test]
    fn yarn_throw_decides_speed() {
        let mut y = Yarn::default();
        let b = Bounds {
            left: -1200.,
            top: -1000.,
            right: 1200.,
            bottom: 1000.,
        };
        y.place(pt(0., 0.));
        y.grab(y.pos);
        y.tick(0.016, pt(60., 0.), b, YARN_RADIUS);
        y.tick(0.15, y.pos, b, YARN_RADIUS);
        y.release_at(y.pos, 0.016, b, YARN_RADIUS);
        assert_eq!(y.vel, pt(0., 0.));
        y.grab(y.pos);
        y.tick(0.05, pt(450., 0.), b, YARN_RADIUS);
        y.release_at(y.pos, 0.016, b, YARN_RADIUS);
        assert!((y.vel.len() - 2000.).abs() < 1.);
    }
    #[test]
    fn far_click_strikes_on_arrival() {
        let mut p = Pet::new(pt(0., 0.));
        p.span = 100.;
        p.sample(pt(600., 0.), false);
        p.press(0);
        assert_eq!(p.pending, Some(0));
        assert_ne!(p.clip, Left);
        let mut struck = false;
        for _ in 0..30 {
            p.tick(0.03, pt(600., 0.));
            if p.clip == Left {
                struck = true;
            }
        }
        assert_eq!(p.pending, None);
        assert!(struck, "the paw fires only at the pointer");
        assert!((p.pos - pt(600., 0.)).len() < 220.);
    }
}
