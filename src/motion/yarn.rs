//! A tabletop toy. The floor is the monitor, in its own coordinate system.
use super::{delta_angle, pt, Bounds, Clip, Pet, Point, DRAG_DISTANCE, HOLD_SECONDS};
use crate::{art, poses};
use std::f32::consts::TAU;

pub const YARN_RADIUS: f32 = 23.;
// Leave room for the end of the thread, the white keyline and a soft shadow.
pub const YARN_CANVAS: f32 = 3.2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YarnFrame {
    // Quaternion from the local winding to the screen. Positive Z faces the viewer.
    pub rotation: [f32; 4],
    pub tail: f32,
    pub squash: f32,
    pub lift: f32,
    /// Direction toward the striking paw, with length tracking the flash.
    pub hit: Point,
}
impl Default for YarnFrame {
    fn default() -> Self {
        Self {
            rotation: [0., 0., 0., 1.],
            tail: 1.03,
            squash: 0.,
            lift: 0.,
            hit: Point::default(),
        }
    }
}
impl YarnFrame {
    /// A translation by one circumference makes one complete turn. Compose
    /// world-space rotations so diagonals and changing directions roll naturally.
    fn roll(&mut self, delta: Point, radius: f32) {
        let d = delta.len();
        if d < 0.0001 {
            return;
        }
        let (s, c) = (0.5 * d / radius).sin_cos();
        let (u, v) = (-delta.y * s / d, delta.x * s / d);
        let [x, y, z, w] = self.rotation;
        let q = [
            c * x + u * w + v * z,
            c * y + v * w - u * z,
            c * z + u * y - v * x,
            c * w - u * x - v * y,
        ];
        let inv = q.iter().map(|n| n * n).sum::<f32>().sqrt().recip();
        self.rotation = q.map(|a| a * inv);
    }
}

#[derive(Debug, Clone, Copy)]
struct Pads {
    clip: Clip,
    phase: f32,
    at: [Point; 2],
}

struct Swipe {
    pads: Pads,
    velocity: [Point; 2],
    radius: f32,
    first: f32,
    last: f32,
}
impl Swipe {
    /// First time at which a moving pad touches a moving ball. The search is
    /// restricted to the downward strike, even across a long rendering frame.
    fn contact(&self, at: Point, vel: Point, now: f32, duration: f32) -> Option<(f32, Point)> {
        let begin = (self.first - now).max(0.);
        let end = duration.min(self.last - now);
        if begin > end {
            return None;
        }
        let mut nearest = None;
        for i in 0..2 {
            if matches!((self.pads.clip, i), (Clip::Left, 1) | (Clip::Right, 0)) {
                continue;
            }
            let v = vel - self.velocity[i];
            let d = at - (self.pads.at[i] + self.velocity[i] * now) + v * begin;
            let c = d.dot(d) - self.radius * self.radius;
            let t = if c <= 0. {
                0.
            } else {
                let a = v.dot(v);
                let b = d.dot(v);
                let disc = b * b - a * c;
                if a < 0.001 || b >= 0. || disc < 0. {
                    continue;
                }
                c / (-b + disc.sqrt())
            };
            let time = t + begin;
            if time <= end && nearest.is_none_or(|(old, _)| time < old) {
                nearest = Some((time, d + v * t));
            }
        }
        nearest
    }
}

#[derive(Debug, Default)]
pub struct Yarn {
    pub visible: bool,
    pub held: bool,
    pub pos: Point,
    pub vel: Point,
    pub frame: YarnFrame,
    origin: Point,
    offset: Point,
    contact: Point,
    incoming: Point,
    pressing: f32,
    drag_distance: f32,
    dragging: bool,
    squeeze_speed: f32,
    settling: bool,
    last_pads: Option<Pads>,
    previous_center: Option<Point>,
}
fn limit(v: Point, max: f32) -> Point {
    v * (max / v.len().max(max))
}
impl Yarn {
    pub fn place(&mut self, p: Point) {
        *self = Self {
            visible: true,
            pos: p,
            ..Default::default()
        };
    }
    pub fn hide(&mut self) {
        // Reopening restores the resting position and winding, never a stale
        // grab, a half-compressed collision pose or stored momentum.
        let mut frame = YarnFrame::default();
        frame.rotation = self.frame.rotation;
        if self.frame.tail.sin() < 0. {
            frame.tail = -frame.tail;
        }
        *self = Self {
            pos: self.pos,
            frame,
            ..Default::default()
        };
    }
    pub fn active(&self) -> bool {
        self.visible && (self.held || self.vel != Point::default() || self.settling)
    }
    pub fn dragging(&self) -> bool {
        self.held && self.dragging
    }
    pub fn resize(&mut self, factor: f32) {
        self.previous_center = None;
        self.last_pads = None;
        // Keep the same spot on the winding under the pointer. A resize
        // itself must not be sampled as a flick or a moving paw.
        if self.held {
            self.pos = self.pos + self.offset * (factor - 1.);
        }
        self.offset = self.offset * factor;
        self.contact = self.contact * factor;
        self.vel = self.vel * factor;
        self.incoming = self.incoming * factor;
    }
    pub(crate) fn fit(&mut self, bounds: Bounds, old_radius: f32, radius: f32) {
        if radius != old_radius {
            self.resize(radius / old_radius);
        }
        self.pos = bounds.clamp(self.pos, radius, radius);
    }
    pub fn grab(&mut self, p: Point) {
        self.grab_at(p, self.pos, 1.);
    }
    /// The compositor may still be showing the preceding frame when the
    /// mouse-down arrives. Only allow a short, one-frame correction.
    pub fn hit_center(&self, p: Point, r: f32) -> Option<Point> {
        if !self.visible || self.held {
            return None;
        }
        let delta = self.pos - p;
        let d = pt(
            delta.x / (1. - self.frame.squash),
            delta.y / (1. + self.frame.squash),
        );
        if d.len() <= r {
            return Some(self.pos);
        }
        self.previous_center.filter(|c| (*c - p).len() <= r)
    }
    pub(crate) fn grab_at(&mut self, p: Point, center: Point, input_scale: f32) {
        if self.held || !self.visible {
            return;
        }
        self.held = true;
        self.dragging = false;
        self.origin = p;
        // The cat and toy must agree on when a tap becomes a drag, including
        // at the smallest and largest appearance settings.
        self.drag_distance = DRAG_DISTANCE * input_scale;
        self.offset = center - p;
        self.contact = center - p;
        self.previous_center = None;
        self.last_pads = None;
        self.pressing = 0.;
        self.incoming = std::mem::take(&mut self.vel);
    }
    /// Losing capture, pausing and switching the toy off never count as a tap.
    pub fn cancel(&mut self) {
        if self.held {
            self.held = false;
            self.dragging = false;
            self.vel = Point::default();
            self.settling = true;
        }
    }

    fn hold(&mut self, p: Point, dt: f32, bounds: Bounds, r: f32) {
        let scale = r / YARN_RADIUS;
        self.dragging |= (p - self.origin).len() >= self.drag_distance;
        if !self.dragging {
            // A quick tap keeps the winding in motion. Ease a rolling ball
            // into a longer grip within half a radius of the initial touch.
            if self.incoming.len() > 0. && self.pressing > 0. && self.pressing < HOLD_SECONDS {
                let rate = (self.incoming.len() / (r * 0.46)).max(33.);
                let before = (self.pressing - dt).max(0.);
                let drift = ((-rate * before).exp() - (-rate * self.pressing).exp()) / rate;
                let to = bounds.clamp(self.pos + self.incoming * drift, r, r);
                self.frame.roll(to - self.pos, r);
                self.offset = self.offset + (to - self.pos);
                self.pos = to;
            }
            return;
        }
        let next = bounds.clamp(p + self.offset, r, r);
        let travel = next - self.pos;
        self.pos = next;
        // A short velocity window keeps a fast flick strong while allowing a
        // deliberate pause before letting go to stop the ball.
        let sample = limit(travel * (1. / dt), 2600. * scale);
        let response = if travel.len() < 0.1 * scale { 42. } else { 32. };
        self.vel = self.vel.lerp(sample, 1. - (-response * dt).exp());
        self.frame.roll(travel, r);
    }
    fn kick(&mut self, away: Point, bounds: Bounds, r: f32) {
        let scale = r / YARN_RADIUS;
        let direction = if away.len() > r * 0.14 {
            away * away.len().recip()
        } else if self.vel.len() > 60. * scale {
            self.vel * self.vel.len().recip()
        } else {
            let x = if self.pos.x < (bounds.left + bounds.right) * 0.5 {
                0.866
            } else {
                -0.866
            };
            let y = if self.pos.y < (bounds.top + bounds.bottom) * 0.5 {
                0.5
            } else {
                -0.5
            };
            pt(x, y)
        };
        // A head-on tap returns the ball. An off-center tap retains its
        // tangential momentum. Tapping from behind adds speed.
        let punch = (1070. + 220. * (away.len() / r).min(1.)) * scale;
        let incoming = self.vel.dot(direction).min(0.);
        self.vel = limit(
            self.vel + direction * (punch - 1.42 * incoming),
            2150. * scale,
        );
        self.impact(direction.x.abs() >= direction.y.abs(), 0.82);
        self.frame.hit = direction * -1.;
    }
    /// A tap adds an impulse. A drag releases the filtered velocity of the hand.
    /// A long stationary press catches the ball and sets it down.
    pub fn release_at(&mut self, p: Point, elapsed: f32, bounds: Bounds, r: f32) -> bool {
        if !self.held {
            return false;
        }
        // The OS may coalesce all motion between press and release in one frame.
        if (p - self.origin).len() >= self.drag_distance && !self.dragging
            || self.dragging && (bounds.clamp(p + self.offset, r, r) - self.pos).len() > 0.01
        {
            self.hold(p, elapsed.clamp(1. / 180., 0.05), bounds, r);
        }
        let tapped = !self.dragging && self.pressing < HOLD_SECONDS;
        self.held = false;
        self.dragging = false;
        if tapped {
            self.vel = self.incoming * (-1.4 * self.pressing).exp();
            self.kick(self.contact, bounds, r);
        } else {
            let scale = r / YARN_RADIUS;
            if self.vel.len() < 72. * scale {
                self.vel = Point::default();
            }
            self.vel = limit(self.vel, 2000. * scale);
        }
        self.settling = true;
        tapped
    }

    fn impact(&mut self, horizontal: bool, strength: f32) {
        let sign = if horizontal { 1. } else { -1. };
        self.frame.squash = sign * 0.135 * strength.min(1.);
        self.squeeze_speed = 0.;
        self.settling = true;
    }

    fn travel(&mut self, dt: f32, now: f32, bounds: Bounds, r: f32, swipe: &mut Option<Swipe>) {
        let speed = self.vel.len();
        if speed == 0. && swipe.is_none() {
            return;
        }
        let scale = r / YARN_RADIUS;
        // A little viscous drag at speed plus rolling friction to reach a
        // complete stop without a long tail of subpixel motion.
        let next = ((speed - 178. * scale * dt) * (-0.65 * dt).exp()).max(0.);
        if speed > 0. {
            self.vel = self.vel * (next / speed);
        }
        let mut remaining = dt;
        let lo = bounds.clamp(pt(bounds.left, bounds.top), r, r);
        let hi = bounds.clamp(pt(bounds.right, bounds.bottom), r, r);
        // Consume the remainder of the step after a hit. This keeps the turn
        // angle correct at the wall and lets both normals fire at a corner.
        for _ in 0..4 {
            let contact = |p: f32, v: f32, low: f32, high: f32| {
                if v > 0. {
                    (high - p) / v
                } else if v < 0. {
                    (low - p) / v
                } else {
                    f32::INFINITY
                }
            };
            let tx = contact(self.pos.x, self.vel.x, lo.x, hi.x);
            let ty = contact(self.pos.y, self.vel.y, lo.y, hi.y);
            let wall = remaining.min(tx).min(ty).max(0.);
            let hit = swipe
                .as_ref()
                .and_then(|s| s.contact(self.pos, self.vel, now + dt - remaining, wall));
            let t = hit.map_or(wall, |(time, _)| time);
            let travel = self.vel * t;
            self.pos = bounds.clamp(self.pos + travel, r, r);
            self.frame.roll(travel, r);
            remaining -= t;
            if let Some((_, normal)) = hit {
                self.kick(normal, bounds, r);
                *swipe = None;
                continue;
            }
            if tx <= t {
                self.impact(true, self.vel.x.abs() / (920. * scale));
                self.vel.x *= -0.78;
                self.vel.y *= 0.965;
            }
            if ty <= t {
                self.impact(false, self.vel.y.abs() / (920. * scale));
                self.vel.y *= -0.78;
                self.vel.x *= 0.965;
            }
            if remaining <= 0.00001 {
                break;
            }
        }
    }

    fn animate(&mut self, dt: f32, r: f32) {
        let q = &mut self.frame;
        let hit = q.hit.len();
        if hit > 0. {
            q.hit = q.hit * ((hit - dt / 0.135).max(0.) / hit);
        }
        let lift = if self.dragging && self.held { 1. } else { 0. };
        q.lift += (lift - q.lift) * (1. - (-20. * dt).exp());
        if (q.lift - lift).abs() < 0.004 {
            q.lift = lift;
        }
        let press = if self.held && !self.dragging {
            -0.075
        } else {
            0.
        };
        self.squeeze_speed += (1350. * (press - q.squash) - 38. * self.squeeze_speed) * dt;
        q.squash += self.squeeze_speed * dt;
        if (q.squash - press).abs() < 0.001 && self.squeeze_speed.abs() < 0.04 {
            q.squash = press;
            self.squeeze_speed = 0.;
        }
        // The loose thread drifts behind the ball and settles on the floor.
        let moving = self.vel.len() > r * 2.2;
        let goal = if moving {
            (self.vel * -1.).angle()
        } else if q.tail.sin() < 0. {
            -1.03
        } else {
            1.03
        };
        let lag = delta_angle(q.tail, goal);
        if lag.abs() < 0.003 {
            q.tail = goal;
        } else {
            let rate = if moving { 14. } else { 10. };
            q.tail = (q.tail + lag * (1. - (-rate * dt).exp())).rem_euclid(TAU);
        }
        self.settling = q.hit != Point::default()
            || q.tail != goal
            || q.squash != press
            || q.lift != lift
            || self.squeeze_speed != 0.;
    }
    pub fn tick(&mut self, elapsed: f32, p: Point, bounds: Bounds, r: f32) {
        self.last_pads = None;
        self.advance(elapsed, p, bounds, r, None);
    }
    /// Free motion is evaluated after pose selection so a strike can intercept
    /// the ball even if the button was pressed ahead of its trajectory.
    pub(crate) fn roll_past(&mut self, pet: &mut Pet, elapsed: f32, bounds: Bounds, r: f32) {
        if !self.visible || self.held {
            return;
        }
        let dt = elapsed.clamp(0.0001, 0.16);
        let phase = pet.age / pet.clip.duration();
        let previous = self.last_pads.take();
        let mut swipe = None;
        if pet.clip.strike() && !pet.hit_yarn && (0.18..=0.62).contains(&phase) {
            let current = Pads {
                clip: pet.clip,
                phase,
                at: art::front_pads(pet.frame(), pet.span).map(|p| p + pet.pos),
            };
            let start = previous
                .filter(|old| old.clip == pet.clip && old.phase < phase)
                .unwrap_or(Pads {
                    phase: (phase - dt / pet.clip.duration()).max(0.),
                    ..current
                });
            let t0 = poses::HIT_T - 0.068;
            let t1 = poses::HIT_T + 0.125;
            if phase >= t0 && start.phase <= t1 {
                let seconds = dt / (phase - start.phase).max(0.00001);
                swipe = Some(Swipe {
                    pads: start,
                    velocity: std::array::from_fn(|i| (current.at[i] - start.at[i]) * dt.recip()),
                    radius: r + 5.55 * pet.unit(),
                    first: ((t0 - start.phase) * seconds).clamp(0., dt),
                    last: ((t1 - start.phase) * seconds).clamp(0., dt),
                });
            }
            self.last_pads = Some(current);
        }
        if self.advance(dt, pet.pointer, bounds, r, swipe) {
            pet.hit_yarn = true;
        }
    }
    fn advance(
        &mut self,
        elapsed: f32,
        p: Point,
        bounds: Bounds,
        r: f32,
        mut swipe: Option<Swipe>,
    ) -> bool {
        if !self.visible {
            return false;
        }
        self.pos = bounds.clamp(self.pos, r, r);
        let initial = self.pos;
        self.previous_center = None;
        let armed = swipe.is_some();
        if !self.active() && !armed {
            return false;
        }
        let dt = elapsed.clamp(0.0001, 0.16);
        if self.held {
            self.pressing += dt;
            self.hold(p, dt, bounds, r);
        }
        let count = (dt * 120.).ceil() as u32;
        let sub = dt / count as f32;
        for i in 0..count {
            if !self.held {
                self.travel(sub, sub * i as f32, bounds, r, &mut swipe);
            }
            self.animate(sub, r);
        }
        if !self.held && dt <= 0.034 && self.vel.len() > 2. * r {
            self.previous_center = Some(self.pos + limit(initial - self.pos, 1.35 * r));
        }
        armed && swipe.is_none()
    }
}
