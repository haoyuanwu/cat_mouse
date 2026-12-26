//! Deterministic host-free playback. Screen coordinates are physical pixels.
use mewstep_core::{
    art,
    motion::*,
    stage::{Prefs, Stage},
};
use std::f32::consts::TAU;
use std::fmt::Write;
use tiny_skia::Pixmap;

const STEP: f32 = 0.016;
const SPAN: u32 = 188;
fn make() -> Stage {
    let zero = pt(0., 0.);
    let mut s = Stage::new(Prefs::default(), zero);
    s.bounds = Bounds {
        left: -8192.,
        right: 8192.,
        top: -8192.,
        bottom: 8192.,
    };
    s.size = SPAN as f32;
    s.align(zero);
    s
}
fn moment(s: &Stage, p: Point, pic: &mut Pixmap) -> (Point, Point) {
    let n = pic.width() as usize;
    art::draw(pic, s.pet.frame(), false);
    let mut sum = pt(0., 0.);
    let mut count = 0.;
    let mut lo = pt(n as f32, n as f32);
    let mut hi = pt(0., 0.);
    for (i, c) in pic.pixels().iter().enumerate() {
        if c.alpha() < 200 || c.red() > 180 {
            continue;
        }
        let (x, y) = ((i % n) as f32, (i / n) as f32);
        sum = sum + pt(x, y);
        count += 1.;
        lo = pt(lo.x.min(x), lo.y.min(y));
        hi = pt(hi.x.max(x), hi.y.max(y));
    }
    assert!(count > 0.);
    (
        s.pet.pos - p + sum * (1. / count) - pt(0.5, 0.5) * (n - 1) as f32,
        hi - lo + pt(1., 1.),
    )
}
fn dir(i: usize) -> Point {
    let angle = i as f32 * TAU / 8.;
    pt(angle.sin(), angle.cos())
}
pub fn audit() {
    let mut pic = Pixmap::new(SPAN, SPAN).unwrap();
    let mut data = String::from("speed_px_s,clip,period_ms,centroid_x,width,run_weight\n");
    for v in [
        43.75, 93.75, 125., 156.25, 187.5, 225., 250., 281.25, 312.5, 356.25, 393.75, 468.75, 625.,
        750., 937.5,
    ] {
        let mut s = make();
        let mut p = pt(0., 0.);
        let mut cycles = 0.;
        let (mut dx, mut w) = (0., 0.);
        for i in 0..200 {
            p.x += if i < 34 { 8. } else { v * STEP };
            let old = s.pet.locomotion_phase();
            s.step(STEP, p, false);
            if i >= 80 {
                cycles += (s.pet.locomotion_phase() - old).rem_euclid(1.);
                if i % 4 == 0 {
                    let (c, sz) = moment(&s, p, &mut pic);
                    dx += c.x;
                    w += sz.x;
                }
            }
        }
        writeln!(
            data,
            "{v:.1},{:?},{:.1},{:.1},{:.1},{:.3}",
            s.pet.clip,
            STEP * 120000. / cycles,
            dx / 30.,
            w / 30.,
            s.pet.run_weight()
        )
        .unwrap();
    }
    std::fs::write("target/proofs/pace.csv", &data).unwrap();
    print!("{data}");
    let mut data = String::from(
        "direction,azimuth_deg,center_x,center_y,width,height,paw_L,paw_R,paw_both,return_deg\n",
    );
    let mut row = vec![];
    for i in 0..8 {
        let mut s = make();
        let mut p = pt(0., 0.);
        let d = dir(i);
        for _ in 0..26 {
            p = p + d * 10.;
            s.step(STEP, p, false);
        }
        row.push(s.pet.frame());
        for _ in 0..26 {
            s.step(STEP, p, false);
        }
        row.push(s.pet.frame());
        let (m, sz) = moment(&s, p, &mut pic);
        write!(
            data,
            "{i},{:.1},{:.1},{:.1},{:.1},{:.1}",
            s.pet.gaze().to_degrees(),
            m.x,
            m.y,
            sz.x,
            sz.y
        )
        .unwrap();
        for btn in [0, 2, 1] {
            s.press_btn(btn, p);
            s.lift_btn(p);
            for j in 0..6 {
                s.step(STEP, p, false);
                if j == 5 {
                    row.push(s.pet.frame());
                }
            }
            s.step(s.pet.clip.duration() * 0.4 - STEP * 6., p, false);
            row.push(s.pet.frame());
            let offset = art::contact_offset(s.pet.frame(), s.size) + s.pet.pos - p;
            write!(data, ",{:.2}", offset.len()).unwrap();
            for _ in 0..23 {
                s.step(STEP, p, false);
            }
        }
        for _ in 0..50 {
            p = p - d * (STEP * 56.);
            s.step(STEP, p, false);
        }
        writeln!(data, ",{:.1}", s.pet.gaze().to_degrees()).unwrap();
    }
    art::sheet("target/proofs/track.png", 8, &row, 160, false);
    std::fs::write("target/proofs/angles.csv", &data).unwrap();
    print!("{data}");
}
