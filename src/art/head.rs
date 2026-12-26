//! Markings live on the model, so they travel with the skull even during a roll.
use super::{
    ink::{blend, C},
    rig::*,
};

fn spot(x: f32, y: f32, cx: f32, cy: f32, w: f32, h: f32) -> bool {
    ((x - cx) / w).powi(2) + ((y - cy) / h).powi(2) < 1.
}
fn fur(r: &Rig, p: V) -> C {
    let c = r.coat;
    let x = p.x;
    let y = p.y;
    let z = p.z;
    let u = x.abs();
    match c.id {
        1 => {
            if y > 4. {
                let k = if u < 4. { u } else { (u - 7.).abs() + 0.9 };
                if k < (y - 3.8) * 0.23 {
                    return c.dark;
                }
            }
            if u > 12.8 && (y + 0.28 * (u - 12.)).abs() < 1.4
                || u > 13.3 && (y + 5. - 0.23 * (u - 12.)).abs() < 1.2
            {
                return c.dark;
            }
            if y < -10. && z > 9. && u < 9. {
                c.accent
            } else {
                c.base
            }
        }
        2 => {
            if z < 0.0 {
                return c.base;
            }
            let mask = spot(u, y, 11., 2.1, 9.2, 14.3);
            if mask && u > 1.8 + (-y * 0.62).max(0.) {
                blend(c.dark, c.accent, ease(-4., 14., y))
            } else if y < -4. && u < 7.2 - y * 0.25 {
                0xfffaf2
            } else {
                c.base
            }
        }
        3 => {
            if z < 0. {
                if spot(x, y, 6., 2., 11., 10.) {
                    c.dark
                } else {
                    c.base
                }
            } else if spot(x, y, -12., 8., 11.2, 15.6)
                || spot(x, y, 15., 17., 11., 10.)
                || spot(x, y, 12., -9., 1.9, 1.65)
            {
                c.dark
            } else {
                c.base
            }
        }
        _ => {
            if z > 0. && spot(x, y, -5., 12.5, 6., 0.7) {
                blend(c.base, c.accent, 0.48)
            } else {
                c.base
            }
        }
    }
}
pub fn ear(r: &Rig, t: f32, i: u8, p: V) -> C {
    let c = r.coat;
    let base = match c.id {
        1 if t > 0.39 => c.dark,
        2 => blend(c.dark, c.accent, (0.76 - t).clamp(0., 1.)),
        3 if i == 1 || t > 0.5 => c.dark,
        _ => c.base,
    };
    let depth = (p.x.abs() - 11.5 - (t * 1.5)).abs();
    if p.z > 1. && depth < (3.45 - t * 3.1) && t > 0.085 && t < 0.73 {
        blend(base, if c.id == 2 { 0xE9B8AF } else { c.dark }, 0.35)
    } else {
        base
    }
}
pub fn body(r: &Rig, p: V) -> C {
    let c = r.coat;
    match c.id {
        1 => {
            let stride = (p.z + 4.).rem_euclid(9.2);
            if stride < (p.y + 5.).clamp(0., 18.) * 0.22 && p.z < 30. {
                c.dark
            } else if p.y < -8. && p.z > 10. {
                c.accent
            } else {
                c.base
            }
        }
        2 => {
            if p.y < -4. && p.z > 22. {
                0xfffbf0
            } else {
                c.base
            }
        }
        3 => {
            if spot(p.z, p.y, 3., 9., 12., 19.)
                || spot(p.z, p.y, 26., 14., 10., 11.)
                || spot(p.z, p.y, 18., -5., 5., 6.) && p.x < 0.
            {
                c.dark
            } else {
                c.base
            }
        }
        _ => c.base,
    }
}
pub fn face(r: &Rig, p: V, scale: f32) -> C {
    let c = r.coat;
    let eyes = r.pose.eyes;
    let mut color = fur(r, p);
    if p.z < 5. {
        return color;
    }
    let rad = c.cranium;
    let eye_x = rad * 0.394;
    let x = p.x - eyes.look_x * 1.65;
    let dx = (x.abs() - eye_x) * 1.07;
    let dy = p.y - rad * 0.12 - eyes.look_y * 1.35;
    let pupil = if c.id == 0 { 0x203049 } else { 0x26202D };
    let rim = if c.id == 3 && p.x > 0. {
        0x282634
    } else {
        c.eye
    };
    let feather = (0.45 / scale).max(0.13);
    if dx.abs() < 6.9 && dy.abs() < 7.8 {
        if eyes.dizzy > 0.18 {
            let dist = dx.hypot(dy);
            let line = (dist * 1.71 - dy.atan2(dx) + eyes.phase).sin();
            if dist < 5.75 && (line > 0.23 || dist < 0.82) {
                color = c.eye;
            } else if dist < 5.96 {
                color = pupil;
            }
        } else if eyes.open < 0.24 || eyes.happy > 0.42 {
            let curve = if eyes.happy > 0.42 { 1.46 } else { -1.36 };
            let ax = dx.clamp(-3.9, 3.9);
            let y = curve * (1. - (ax * 0.254).powi(2));
            let d = (dx - ax).hypot(dy - y);
            if c.id == 2 {
                color = blend(color, c.dark, 1. - ease(1.1, 1.6, d));
            }
            color = blend(color, rim, 1. - ease(0.72 - feather, 0.72 + feather, d));
        } else {
            let blink = (eyes.open * (1. - eyes.happy * 0.47)).clamp(0.24, 1.);
            let dist = dx.hypot(dy / blink);
            if c.id == 2 || c.id == 3 {
                color = blend(
                    color,
                    pupil,
                    1. - ease(5.22 - feather, 5.22 + feather, dist),
                );
            }
            color = blend(
                color,
                c.eye,
                1. - ease(4.83 - feather, 4.83 + feather, dist),
            );
            color = blend(
                color,
                pupil,
                1. - ease(3.37 - feather, 3.37 + feather, dist),
            );
        }
    }
    let open = r.pose.mouth.open;
    if open > 0.05 && spot(p.x, p.y, 0., -6.3, 2.1 + open * 0.2, 0.5 + open * 3.2) {
        color = if p.y < -6.3 - open * 0.6 {
            0xF58192
        } else {
            0x302536
        };
    }
    color
}
