//! The same orthographic rig and joint evaluation drive the desktop and the offline inspector.
mod body;
mod head;
mod ink;
mod rig;
mod skin;
use crate::motion::{Clip, Frame};
use ink::*;
use rig::*;
pub use rig::{COS_E, FLOOR, REACH, SIN_E, UNIT};

/// Ground contact in cursor-relative pixels, computed with the same joint transforms as the paint pass.
#[cfg(any(test, feature = "studio"))]
pub fn contact_offset(frame: Frame, span: f32) -> crate::motion::Point {
    let p = Rig::new(frame).contact;
    crate::motion::pt(p.x * UNIT, p.y * UNIT + FLOOR - 128.) * (span / 256.)
}
use std::f32::consts::{PI, TAU};
use tiny_skia::Pixmap;

fn spark(b: &mut Board, t: T, x: f32, y: f32, k: f32, col: C) {
    if k < 0.035 {
        return;
    }
    b.t = t.pre_translate(x, y).pre_scale(k, k);
    let path = pen(0., -9.)
        .q(1., -2., 8., 0.)
        .q(1., 2., 0., 9.)
        .q(-1., 2., -8., 0.)
        .q(-1., -2., 0., -9.)
        .z();
    b.part(&path, col, 1.9);
}
fn effects(b: &mut Board, r: &Rig, root: T) {
    let fx = r.pose.fx;
    let impact = fx.impact_l.max(fx.impact_r);
    let (hx, hy) = r.head.screen();
    let lift = r.skull.y;
    if impact > 0.001 {
        let q = 1. - impact;
        let (x, y) = r.contact.screen();
        let alpha = (255. * impact.sqrt()) as u8;
        b.t = root.pre_translate(x, y);
        let k = 1. - (1. - q).powi(2);
        let ring = oval(0., 0., 13. + 23. * k, 4. + 7. * k);
        b.fade_line(&ring, PAPER, 2.8, (alpha as f32 * 0.65) as u8);
        for j in 0..10 {
            let a = TAU * (j as f32 + 0.5) / 10.;
            let len = (8. + 6. * (3. * a).cos().abs()) * (1. - q * 0.6);
            let (sn, cs) = a.sin_cos();
            let d = 14. + 13. * k;
            let line = pen(cs * d, sn * d * SIN_E)
                .l(cs * (d + len), sn * (d + len) * SIN_E)
                .end();
            b.fade_line(&line, PAPER, 6.1, alpha);
            b.fade_line(&line, 0x3A3444, 3.25, alpha);
        }
    }
    if r.pose.spinner.alpha > 0.05 {
        let t = root.pre_translate(hx + 7. * lift.x, hy + 6. * lift.y);
        for i in 0..8 {
            b.t = t.pre_rotate((r.pose.spinner.phase * 360.) + i as f32 * 45.);
            let stroke = pen(0., -6.).l(0., -11.).end();
            b.line(&stroke, 0x372E4C, 5.);
            b.line(&stroke, blend(0x968CBF, 0xFFE8A1, i as f32 / 7.), 3.);
        }
    }
    if fx.stars > 0.02 {
        let x = hx.clamp(52., 204.);
        let y = (hy - 47.).max(26.);
        for i in 0..4 {
            let a = fx.phase * TAU + i as f32 * TAU / 4.;
            spark(
                b,
                root,
                x + a.cos() * 34.,
                y + a.sin() * 13.,
                fx.stars * (1. + 0.16 * a.sin()),
                0xFFCD4A,
            );
        }
    }
    if fx.hearts > 0.02 {
        for i in 0..4 {
            let q = (fx.phase + i as f32 / 4.).fract();
            let k = (q * PI).sin() * fx.hearts;
            if k < 0.04 {
                continue;
            }
            let x = if i % 2 == 0 { 67. } else { -67. };
            b.t = root
                .pre_translate(128. + x + 8. * (6. * q).cos(), 104. - 65. * q)
                .pre_scale(k, k)
                .pre_rotate(x * 0.16);
            let h = pen(0., 10.)
                .c(-23., -4., -8., -18., 0., -7.)
                .c(9., -18., 23., -4., 0., 10.)
                .z();
            b.part(&h, 0xFC7787, 2.35);
        }
    }
    if fx.meow > 0.01 {
        let k = fx.meow.sqrt();
        let x = if hx > 140. { hx - 65. } else { hx + 65. };
        b.t = root
            .pre_translate(x.clamp(45., 210.), (hy - 39.).max(42.))
            .pre_scale(k, k)
            .pre_rotate(8.);
        let bubble = pen(-15., 14.)
            .l(-24., 22.)
            .l(-23., 10.)
            .c(-45., -14., -12., -25., 10., -20.)
            .c(50., -14., 33., 25., -15., 14.)
            .z();
        b.part(&bubble, PAPER, 2.8);
        for (i, len) in [5., 10., 7., 4., 8.].iter().enumerate() {
            let x = (i as f32 - 2.) * 7.;
            let y = len * (0.84 + 0.3 * (fx.boil * 1.8 + i as f32).cos());
            b.line(&pen(x, -2. - y).l(x, -2. + y).end(), 0xEF6173, 3.8);
        }
    }
    if fx.zzz > 0.02 {
        for i in 0..3 {
            let q = (fx.phase + i as f32 / 3.).fract();
            let k = (q * PI).sin() * (0.7 + q * 0.56) * fx.zzz;
            if k < 0.06 {
                continue;
            }
            let z = pen(-6., -6.).l(6., -6.).l(-6., 6.).l(7., 6.).end();
            b.t = root
                .pre_translate(
                    (hx + 26. + q * 29. + (q * 7.).sin() * 6.).min(230.),
                    (hy - 47. - 60. * q).max(20.),
                )
                .pre_rotate(-9. + 12. * q)
                .pre_scale(k, k);
            b.line(&z, PAPER, 7.);
            b.line(&z, 0x524A7C, 4.);
        }
    }
}
fn shadow(b: &mut Board, r: &Rig) {
    let a = r.pose.shadow.alpha.clamp(0., 1.);
    let (x, y) = r.floor.screen();
    let w = (28. + r.body.z.x.abs() * 12.) * r.pose.shadow.scale;
    b.shadow(x, y + 2., w.max(1.), 8., 0.55 * a);
    for limb in r.legs {
        let toe = limb[2].lerp(limb[3], 0.5);
        let (x, y) = toe.ground().screen();
        let strength = 1. - ease(4., 24., toe.height());
        if strength > 0.01 {
            b.shadow(x, y + 2., 15., 5.2, 0.49 * a * strength);
        }
    }
}
fn skeleton(b: &mut Board, r: &Rig) {
    let mut line = |a: V, z: V, c: C| {
        let (x, y) = a.screen();
        let (w, h) = z.screen();
        let path = pen(x, y).l(w, h).end();
        b.line(&path, 0x39354B, 2.35);
        b.line(&path, c, 1.58);
        for (i, j) in [(x, y), (w, h)] {
            b.dot(i, j, 2., c);
            b.dot(i, j, 1.28, PAPER);
        }
    };
    for pair in [r.pelvis, r.chest, r.neck, r.head].windows(2) {
        line(pair[0], pair[1], 0xFFBC35);
    }
    for (i, leg) in r.legs.iter().enumerate() {
        let col = if i % 2 == 0 { 0x42C9FA } else { 0xFD5966 };
        line(if i < 2 { r.chest } else { r.pelvis }, leg[0], col);
        for pair in leg.windows(2) {
            line(pair[0], pair[1], col);
        }
    }
    for ear in r.ears {
        line(r.head, ear[0], 0x52E7B6);
        for pair in ear.windows(2) {
            line(pair[0], pair[1], 0x52E7B6);
        }
    }
    line(r.pelvis, r.tail[0], 0xAB7FFF);
    for pair in r.tail.windows(2) {
        line(pair[0], pair[1], 0xAB7FFF);
    }
}
pub fn draw(pix: &mut Pixmap, f: Frame, bones: bool) {
    pix.fill(tiny_skia::Color::TRANSPARENT);
    let r = Rig::new(f);
    body::paint(pix, &r, false);
    let mut b = Board::new(pix);
    let base = b.t;
    effects(&mut b, &r, base);
    b.finish_edges();
    b.t = base;
    shadow(&mut b, &r);
    if bones {
        skeleton(&mut b, &r);
    }
}
pub fn portrait(pix: &mut Pixmap, cat: u8) {
    pix.fill(tiny_skia::Color::TRANSPARENT);
    let r = Rig::new(Frame::new(cat, Clip::Idle, 0, 0));
    body::paint(pix, &r, true);
}
/// A 32-DIP cursor with a 17-DIP winding. The center mark is the native hit point.
pub fn yarn_cursor(pix: &mut Pixmap) {
    pix.fill(tiny_skia::Color::TRANSPARENT);
    let mut b = Board::new(pix);
    b.t = b.t.pre_translate(128., 128.);
    let thread = pen(39., 42.)
        .c(71., 91., 77., 43., 98., 70.)
        .q(106., 79., 116., 76.)
        .end();
    let edge = 0x54283E;
    b.line(&thread, PAPER, 27.);
    b.line(&thread, edge, 14.);
    b.line(&thread, 0xFF846E, 7.);
    let ball = oval(0., 0., 65., 65.);
    b.line(&ball, PAPER, 26.);
    b.shade(&ball, 0xFF9981, 0xED4859);
    b.mask(&ball);
    for x in [-63., -39., -15., 9., 33., 57.] {
        let p = pen(x - 34., -83.).q(x + 42., -7., x + 1., 80.).end();
        b.line(&p, 0xAB354D, 10.);
        b.line(&p, 0xFFC79B, 3.);
    }
    let winding = pen(-78., -6.)
        .q(-17., -13., 35., -81.)
        .l(88., -27.)
        .q(50., 31., -48., 64.)
        .z();
    b.fill(&winding, 0xFF766C);
    for y in [-10., 12., 34., 56., 78.] {
        let p = pen(-79., y).q(12., y - 22., 78., y - 124.).end();
        b.line(&p, 0xB63852, 10.);
        b.line(&p, 0xFFD098, 3.5);
    }
    b.unmask();
    b.line(&ball, edge, 10.);
    b.dot(0., 0., 14., edge);
    b.dot(0., 0., 7.8, PAPER);
}
pub fn yarn(pix: &mut Pixmap, angle: f32) {
    pix.fill(tiny_skia::Color::TRANSPARENT);
    let mut b = Board::new(pix);
    let base = b.t;
    b.t = base.pre_translate(113., 126.);
    let end = pen(27., 45.).c(103., 99., 62., 33., 118., 62.).end();
    b.line(&end, INK, 12.);
    b.line(&end, 0xF37265, 7.5);
    b.outline(&end, 12.);
    b.t = b.t.pre_rotate(angle.to_degrees());
    let ball = oval(0., 0., 80., 80.);
    b.shade(&ball, 0xFF9384, 0xDF545E);
    b.mask(&ball);
    for a in [-78., -58., -38., -18., 2., 22., 42., 62.] {
        let p = pen(a - 32., -96.).q(a + 48., -5., a + 7., 99.).end();
        b.line(&p, 0xC94758, 8.);
        b.line(&p, 0xFFB394, 3.);
    }
    let w = pen(-91., -6.)
        .q(-36., -8., 35., -101.)
        .l(101., -74.)
        .q(89., 13., -77., 67.)
        .z();
    b.fill(&w, 0xFA7869);
    for a in [-27., -8., 11., 30., 49., 68.] {
        let p = pen(-87., a).q(29., a - 30., 68., a - 131.).end();
        b.line(&p, 0xD44756, 8.);
        b.line(&p, 0xFFBA93, 3.);
    }
    b.unmask();
    b.line(&ball, INK, 8.);
    b.outline(&ball, 12.);
    b.finish_edges();
    b.t = base;
    b.shadow(118., 208., 88., 15., 1.);
}
#[cfg(feature = "studio")]
pub fn sheet(file: &str, cols: usize, items: &[Frame], px: u32, bones: bool) {
    let mut output = Pixmap::new(px * cols as u32, px * items.len().div_ceil(cols) as u32).unwrap();
    output.fill(tiny_skia::Color::from_rgba8(233, 230, 252, 255));
    let mut pic = Pixmap::new(px, px).unwrap();
    for (i, item) in items.iter().enumerate() {
        draw(&mut pic, *item, bones);
        output.draw_pixmap(
            (i % cols) as i32 * px as i32,
            (i / cols) as i32 * px as i32,
            pic.as_ref(),
            &Default::default(),
            T::identity(),
            None,
        );
    }
    output.save_png(file).unwrap();
}
