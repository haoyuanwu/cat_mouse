//! Repeatable input tracks at physical-pixel scale, including mixed-DPI desktops.
use super::*;
use crate::poses;
use std::f32::consts::{PI, TAU};

fn rig(scale: f32) -> (Stage, Point) {
    let p = pt(-1024., 214.);
    let mut s = Stage::new(Prefs::default(), p);
    s.bounds = Bounds {
        left: -20000.,
        right: 20000.,
        top: -20000.,
        bottom: 20000.,
    };
    s.size = 188. * scale;
    s.scale = scale;
    s.align(p);
    (s, p)
}
fn diff(a: f32, b: f32) -> f32 {
    ((a - b + PI).rem_euclid(TAU) - PI).abs()
}
fn ground_angle(d: Point) -> f32 {
    d.x.atan2(d.y / art::SIN_E)
}
fn ray(i: usize, count: usize) -> Point {
    let (x, y) = (i as f32 * TAU / count as f32).sin_cos();
    pt(x, y)
}
fn play(s: &mut Stage, p: &mut Point, v: Point, seconds: f32, hz: u32, drag: bool) {
    let dt = 1. / hz as f32;
    for _ in 0..(seconds / dt).round() as u32 {
        *p = *p + v * (s.scale * dt);
        s.step(dt, *p, drag);
    }
}

#[test]
fn pace_matches_travel_across_frame_rates_and_dpi() {
    for scale in [1., 1.25, 2.] {
        for hz in [30, 60, 120] {
            for (speed, clip, period) in [
                (125., Clip::Walk, 0.416),
                (187.5, Clip::Walk, 0.326),
                (225., Clip::Run, 0.512),
                (312.5, Clip::Run, 0.368),
                (625., Clip::Run, 0.246),
                (937.5, Clip::Run, 0.201),
            ] {
                let (mut s, mut p) = rig(scale);
                let v = pt(speed, 0.);
                play(&mut s, &mut p, v, 1.2, hz, false);
                let mut total = 0.;
                for _ in 0..hz {
                    let before = s.pet.locomotion_phase();
                    p = p + v * (scale / hz as f32);
                    s.step(1. / hz as f32, p, false);
                    assert_eq!(s.pet.clip, clip, "speed {speed}, scale {scale}, hz {hz}");
                    total += (s.pet.locomotion_phase() - before).rem_euclid(1.);
                }
                assert!(
                    (1. / total - period).abs() < 0.021,
                    "{speed} {scale} {hz} {}",
                    1. / total
                );
            }
        }
    }
}

#[test]
fn walk_run_change_carries_the_same_stride() {
    let (mut s, mut p) = rig(1.);
    let mut last: Option<(Clip, f32, f32)> = None;
    let mut changes = Vec::new();
    for v in (80..450).chain((80..450).rev()) {
        p.x += v as f32 / 120.;
        s.step(1. / 120., p, false);
        let pet = &s.pet;
        if let Some((clip, phase, run)) = last {
            if pet.clip.locomotion() && matches!(clip, Clip::Walk | Clip::Run) {
                let increment = (pet.locomotion_phase() - phase).rem_euclid(1.);
                assert!(increment <= 5.021 / 120.);
                assert!((pet.run_weight() - run).abs() < 0.15);
                if pet.clip != clip && v > 150 {
                    changes.push(pet.clip);
                }
            }
        }
        last = Some((pet.clip, pet.locomotion_phase(), pet.run_weight()));
    }
    assert_eq!(changes, [Clip::Run, Clip::Walk]);
}

#[test]
fn all_paws_contact_the_cursor_without_resetting_the_heading() {
    for scale in [1., 1.25, 2.] {
        for i in 0..32 {
            let d = ray(i, 32);
            for (button, clip) in [(0, Clip::Left), (1, Clip::Both), (2, Clip::Right)] {
                let (mut s, mut p) = rig(scale);
                play(&mut s, &mut p, d * 625., 0.52, 60, false);
                play(&mut s, &mut p, Point::default(), 0.39, 60, false);
                assert!(diff(s.pet.gaze(), ground_angle(d)) < 0.035);
                let yaw = s.pet.gaze();
                s.press_btn(button, p);
                assert_eq!(s.pet.clip, clip);
                s.lift_btn(p);
                for _ in 0..12 {
                    s.step(clip.duration() * poses::HIT_T / 12., p, false);
                }
                let e = (s.pet.pos + art::contact_offset(s.pet.frame(), s.size) - p).len() / scale;
                assert!(e < 0.40, "{clip:?} {i} error {e} at DPI factor {scale}");
                assert!(diff(yaw, s.pet.gaze()) < 0.015);
            }
        }
    }
}

#[test]
fn slow_reversal_never_settles_walking_backwards() {
    for hz in [30, 60, 120] {
        for i in 0..16 {
            let d = ray(i, 16);
            let (mut s, mut p) = rig(1.);
            play(&mut s, &mut p, d * 310., 0.65, hz, false);
            play(&mut s, &mut p, Point::default(), 0.32, hz, false);
            for _ in 0..hz {
                let prev = s.pet.gaze();
                p = p - d * (56. / hz as f32);
                s.step(1. / hz as f32, p, false);
                assert!(diff(prev, s.pet.gaze()) < 16.51 / hz as f32);
            }
            assert!(
                diff(s.pet.gaze(), ground_angle(d) + PI) < 0.19,
                "direction {i} at {hz} Hz, angle {}",
                s.pet.gaze().to_degrees()
            );
            assert_eq!(s.pet.clip, Clip::Walk);
        }
    }
}

#[test]
fn drag_follows_each_heading_above_the_icon_and_release_does_not_tap_again() {
    for i in 0..8 {
        let (mut s, mut p) = rig(1.25);
        let d = ray(i, 8);
        s.press_btn(0, p);
        play(&mut s, &mut p, d * 440., 0.55, 60, true);
        assert_eq!(s.pet.clip, Clip::Drag);
        assert!(diff(ground_angle(d), s.pet.gaze()) < 0.035);
        assert!(s.pet.pos.y <= p.y - s.size * 0.29);
        assert!(s.pet.run_weight() > 0.95);
        play(&mut s, &mut p, Point::default(), 0.82, 60, true);
        assert!(diff(ground_angle(d), s.pet.gaze()) < 0.035);
        let before = s.pet.pos;
        let pose = s.pet.frame().pose();
        assert!((pose.leg_fl.z - poses::REACH_Z).abs() < 0.01);
        if d.y < -0.4 {
            assert!(pose.leg_fl.y > 2.);
        } else {
            assert!(pose.leg_fl.y < 0.01);
        }
        play(&mut s, &mut p, Point::default(), 0.18, 60, true);
        assert!((s.pet.pos - before).len() < 0.5);
        s.lift_btn(p);
        play(&mut s, &mut p, Point::default(), 0.38, 60, false);
        assert_eq!(s.pet.clip, Clip::Idle);
        assert_eq!(s.pet.take_sound(), None);
    }
}

#[test]
fn roll_follows_only_pointer_travel_and_reverses_with_no_jump() {
    for i in 0..8 {
        let (mut s, mut p) = rig(1.);
        play(&mut s, &mut p, ray(i, 8) * 376., 0.65, 60, false);
        play(&mut s, &mut p, Point::default(), 0.36, 60, false);
        let mut prev = 0.;
        let pinned = s.pet.pos;
        let origin = p;
        for j in 0..300 {
            if j % 3 == 0 {
                let old = s.pet.frame().pose();
                if j < 140 {
                    s.scroll(120.);
                } else {
                    s.scroll2(120., 0.);
                }
                let now = s.pet.frame().pose();
                assert!(diff(old.root.pitch, now.root.pitch) < 0.001);
            }
            if (72..175).contains(&j) {
                p = p + ray(i + 2, 8) * 4.;
            }
            s.step(1. / 60., p, false);
            let pose = s.pet.frame().pose();
            assert_eq!(s.pet.clip, Clip::Roll);
            if j > 7 {
                assert!((pose.root.pivot_y - 22.).abs() < 0.01);
                let change = diff(prev, pose.root.pitch);
                let expected = if j % 3 == 0 { PI / 2. } else { 0. };
                assert!((change - expected).abs() < 0.001, "phase jumped {change}");
            }
            assert!((s.pet.pos - (pinned + (p - origin))).len() < 0.01);
            prev = pose.root.pitch;
        }
        // Angular inertia must not carry the cat past the pointer.
        let mut ticks = 0;
        let mut coast = 0.;
        while s.pet.clip == Clip::Roll && ticks < 61 {
            if ticks < 12 {
                p = p + ray(i, 8) * 3.;
            }
            s.step(1. / 60., p, false);
            let pitch = s.pet.frame().pose().root.pitch;
            coast += diff(prev, pitch);
            prev = pitch;
            assert!((s.pet.pos - (pinned + (p - origin))).len() < 0.01);
            ticks += 1;
        }
        assert!((18..=60).contains(&ticks));
        assert!(coast > PI / 2.);
        play(&mut s, &mut p, Point::default(), 0.48, 60, false);
        assert_eq!(s.pet.clip, Clip::Idle, "dir {i}");
        assert!((s.pet.ground() + s.pet.reach() - p).len() < 1.);
    }
}

#[test]
fn rest_turn_lower_sleep_and_wake_are_continuous() {
    for i in 0..8 {
        let (mut s, mut p) = rig(1.);
        play(&mut s, &mut p, ray(i, 8) * 390., 0.63, 60, false);
        let mut lay_down = false;
        for j in 0..250 {
            let a = s.pet.gaze();
            let pos = s.pet.pos;
            s.step(1. / 60., p, false);
            if j > 24 {
                assert!(diff(a, s.pet.gaze()) < 0.108, "turn {i} at {j}");
                assert!((s.pet.pos - pos).len() < 6.);
            }
            lay_down |= s.pet.clip == Clip::Lie;
        }
        assert!(lay_down);
        assert_eq!(s.pet.clip, Clip::Sleep);
        let old = s.pet.frame().pose();
        p.x += 2.;
        s.step(1. / 60., p, false);
        assert_eq!(s.pet.clip, Clip::Wake);
        assert!((old.head.y - s.pet.frame().pose().head.y).abs() < 1.);
        p.x += 90.;
        s.step(1. / 60., p, false);
        assert!(s.pet.clip.locomotion());
    }
}

#[test]
fn primary_hold_blocks_strike_scroll_and_secondary_click_until_release() {
    for hz in [30, 60, 120, 240] {
        let (mut s, p) = rig(2.);
        s.scroll(-120.);
        s.step(1. / 60., p, false);
        s.press_btn(0, p);
        for frame in 0..hz * 4 {
            if frame % 6 == 0 {
                s.scroll(120.);
                s.press_btn(1, p);
                s.press_btn(2, p);
            }
            let jitter = if frame % 2 == 0 {
                pt(2., 2.)
            } else {
                pt(-1., 0.)
            };
            s.step(1. / hz as f32, p + jitter, true);
            assert!(s.pet.take_sound().is_none());
            let q = s.pet.frame().pose();
            assert_eq!(q.fx.impact_l + q.fx.impact_r, 0.);
            if frame > hz / 3 {
                assert_eq!(s.pet.clip, Clip::Stretch);
            }
        }
        s.lift_btn(p);
        for _ in 0..hz {
            s.step(1. / hz as f32, p, false);
            assert!(!s.pet.clip.strike());
            assert_eq!(s.pet.take_sound(), None);
        }
    }
}
#[test]
fn single_taps_always_give_one_impact_and_no_grip() {
    for ms in [0, 17, 54, 100, 125, 150, 185, 224] {
        let (mut s, p) = rig(1.25);
        s.press_btn(0, p);
        for _ in 0..ms {
            s.step(0.001, p, true);
            assert_eq!(s.pet.take_sound(), None);
        }
        s.lift_btn(p);
        let mut hits = 0;
        for _ in 0..60 {
            s.step(1. / 60., p, false);
            assert!(!matches!(s.pet.clip, Clip::Stretch | Clip::Drag));
            if s.pet.take_sound() == Some(Sound::Pat) {
                hits += 1;
            }
        }
        assert_eq!(hits, 1, "duration {ms} ms");
    }
}

#[test]
fn direct_drag_and_drag_after_a_hold_have_same_priority() {
    for ms in [0, 90, 147, 245, 350, 800] {
        let (mut s, mut p) = rig(1.25);
        s.press_btn(0, p);
        for _ in 0..ms {
            s.step(0.001, p, true);
        }
        p.x += 5.25;
        s.step(1. / 60., p, true);
        assert_eq!(s.pet.clip, Clip::Drag);
        for i in 0..100 {
            p.x += if i < 52 { -11. } else { 9. };
            p.y -= 1.;
            s.scroll2(50., 0.);
            s.press_btn(2, p);
            s.pet.cue(Clip::Fall);
            s.step(1. / 60., p, true);
            assert_eq!(s.pet.clip, Clip::Drag);
            if i > 8 {
                let pose = s.pet.frame().pose();
                assert!((pose.leg_fl.z - poses::REACH_Z).abs() < 0.01);
                assert!((pose.leg_fr.z - poses::REACH_Z).abs() < 0.01);
            }
            assert_eq!(s.pet.take_sound(), None);
        }
        s.lift_btn(p);
        play(&mut s, &mut p, Point::default(), 0.55, 60, false);
        assert_eq!(s.pet.clip, Clip::Idle);
        assert_eq!(s.pet.take_sound(), None);
    }
}
#[test]
fn drag_consumes_unplayed_taps_and_coalesced_release_never_slaps() {
    let (mut s, mut p) = rig(1.);
    for _ in 0..3 {
        s.press_btn(0, p);
        s.lift_btn(p);
        s.step(0.025, p, false);
    }
    s.press_btn(0, p);
    p.x += 7.;
    s.step(0.016, p, true);
    assert_eq!(s.pet.clip, Clip::Drag);
    play(&mut s, &mut p, pt(450., 0.), 0.6, 60, true);
    s.lift_btn(p);
    play(&mut s, &mut p, Point::default(), 0.5, 60, false);
    assert_eq!(s.pet.take_sound(), None);
    s.press_btn(0, p);
    p.x += 8.;
    s.lift_btn(p);
    play(&mut s, &mut p, Point::default(), 0.5, 60, false);
    assert!(!s.pet.clip.strike());
    assert_eq!(s.pet.take_sound(), None);
}
#[test]
fn a_flick_after_a_short_click_does_not_drag_the_impact() {
    for i in 0..8 {
        let (mut s, mut p) = rig(1.);
        play(&mut s, &mut p, ray(i, 8) * 580., 0.65, 60, false);
        let hit = p;
        s.press_btn(0, p);
        s.step(0.045, p, true);
        s.lift_btn(p);
        for _ in 0..10 {
            p = p + ray((i + 2) % 8, 8) * 10.;
            s.step(
                (Clip::Left.duration() * poses::HIT_T - 0.045) / 10.,
                p,
                false,
            );
        }
        assert_eq!(s.pet.clip, Clip::Left);
        let e = (s.pet.pos + art::contact_offset(s.pet.frame(), s.size) - hit).len();
        assert!(e < 0.5, "dir {i} error {e}");
        play(&mut s, &mut p, Point::default(), 0.6, 60, false);
        assert!((s.pet.ground() + s.pet.reach() - p).len() < 0.4);
    }
}

#[test]
fn releasing_a_lifted_file_does_not_start_a_run() {
    let (mut s, mut p) = rig(1.);
    s.press_btn(0, p);
    play(&mut s, &mut p, pt(60., -340.), 0.75, 60, true);
    assert!(s.pet.frame().pose().leg_fl.y > 2.);
    s.lift_btn(p);
    for _ in 0..30 {
        s.step(1. / 60., p, false);
        assert_eq!(s.pet.clip, Clip::Idle);
    }
    p.x += 45.;
    s.step(1. / 60., p, false);
    assert!(s.pet.clip.locomotion());
}

#[test]
fn a_settled_sleep_cycle_reuses_all_images_without_evicting_on_a_run() {
    let (mut s, mut p) = rig(1.);
    let mut cache = Cache::new(96);
    play(&mut s, &mut p, Point::default(), 4.2, 60, false);
    for _ in 0..2 {
        for _ in 0..128 {
            s.step(Clip::Sleep.duration() / 128., p, false);
            let _ = cache.get(s.pet.frame(), 96);
        }
    }
    assert_eq!(cache.misses, 32);
    let bytes = cache.bytes();
    for _ in 0..45 {
        p.x += 10.;
        s.step(1. / 60., p, false);
        let _ = cache.get(s.pet.frame(), 96);
    }
    assert_eq!(cache.bytes(), bytes);
}
#[test]
fn vigorous_shakes_work_after_a_slow_approach_on_any_axis() {
    for hz in [30, 60, 120] {
        for scale in [1., 1.25, 2.] {
            for axis in 0..8 {
                let (mut s, mut p) = rig(scale);
                // The first long stroke is unrelated to the shake.
                play(&mut s, &mut p, pt(75., 45.), 1.05, hz, false);
                let center = p;
                let d = ray(axis, 16);
                let normal = pt(-d.y, d.x);
                let mut triggered = false;
                for frame in 1..hz {
                    let t = frame as f32 / hz as f32;
                    let q = TAU * t * 4.65;
                    p = center
                        + d * (66. * scale * q.sin())
                        + normal * (9. * scale * (q * 0.81).cos());
                    s.step(1. / hz as f32, p, false);
                    if s.pet.clip == Clip::Fall {
                        assert!(t > 0.25 && t < 0.93);
                        triggered = true;
                        break;
                    }
                }
                assert!(triggered, "axis {axis}, scale {scale}, {hz} Hz");
            }
        }
    }
}
#[test]
fn shake_excludes_typical_desktop_motion_and_pressed_drag() {
    for mode in 0..7 {
        let (mut s, mut p) = rig(1.25);
        if mode == 3 {
            s.press_btn(0, p);
        }
        if mode == 4 {
            s.command(DIZZY, p);
        }
        if mode == 5 {
            s.command(CALM, p);
        }
        let start = p;
        for i in 0..240 {
            let t = i as f32 / 60.;
            let u = TAU * t;
            let offset = match mode {
                0 => pt(210. * (u * 0.8).sin(), 34. * u.cos()),
                1 => pt(125. * (u * 2.4).sin(), 125. * (u * 2.4).cos()),
                2 => pt(15. * (u * 7.).sin(), 5. * (u * 5.).cos()),
                6 => {
                    if i < 30 {
                        pt(420. * (u * 1.9).sin(), 0.)
                    } else {
                        pt(-130., 0.)
                    }
                }
                _ => pt(111. * (u * 5.6).sin(), 0.),
            };
            p = start + offset * s.scale;
            s.step(1. / 60., p, mode == 3);
            assert_ne!(s.pet.clip, Clip::Fall, "case {mode} at {i}");
        }
    }
}
#[test]
fn disabled_reactions_do_not_capture_drag_or_wheel() {
    let (mut s, mut p) = rig(1.);
    s.command(CLICK_REACTIONS, p);
    s.press_btn(0, p);
    s.scroll(240.);
    play(&mut s, &mut p, pt(605., 20.), 0.56, 60, true);
    assert_eq!(s.pet.clip, Clip::Run);
    assert!(s.pet.take_sound().is_none());
}
