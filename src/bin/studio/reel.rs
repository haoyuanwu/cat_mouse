//! Package a short silent demonstration using the desktop input path.
use mewstep_core::{
    art,
    motion::*,
    stage::{Prefs, Stage, TOY},
};
use std::f32::consts::TAU;
use std::{
    ffi::OsStr,
    io::Write,
    process::{Command, Stdio},
};
use tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};
const W: u32 = 1080;
const H: u32 = 576;
const SPRITE: u32 = 346;
const FPS: u32 = 60;
const SCENES: [(u8, u32, &str); 7] = [
    (2, 354, "拖动毛线球，滚起来再拍一次"),
    (0, 240, "慢走、奔跑和转身"),
    (1, 205, "单击拍地，按住伸爪"),
    (2, 232, "拖动文件，跟着转身"),
    (3, 246, "原地翻滚，移动鼠标跟着滚"),
    (1, 282, "猛摇鼠标"),
    (0, 416, "睡着与醒来"),
];
fn line(c: u32) -> Paint<'static> {
    let mut brush = Paint::default();
    brush.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255);
    brush
}
fn arrow(p: &mut Pixmap, at: Point) {
    let mut b = PathBuilder::new();
    b.move_to(0., 0.);
    for (x, y) in [
        (0., 30.),
        (7., 23.),
        (13., 36.),
        (19., 33.),
        (13., 20.),
        (24., 20.),
    ] {
        b.line_to(x, y);
    }
    b.close();
    let path = b.finish().unwrap();
    let transform = Transform::from_translate(at.x, at.y);
    p.fill_path(&path, &line(0xFFFFFF), FillRule::Winding, transform, None);
    p.stroke_path(
        &path,
        &line(0x342C4E),
        &Stroke {
            width: 2.2,
            ..Default::default()
        },
        transform,
        None,
    );
}
fn paper(p: &mut Pixmap, at: Point) {
    let mut b = PathBuilder::new();
    b.move_to(-32., -40.);
    b.line_to(10., -40.);
    b.line_to(32., -18.);
    b.line_to(32., 41.);
    b.line_to(-32., 41.);
    b.close();
    let path = b.finish().unwrap();
    let t = Transform::from_translate(at.x, at.y);
    p.fill_path(&path, &line(0xFFFFFF), FillRule::Winding, t, None);
    let stroke = Stroke {
        width: 2.,
        line_cap: LineCap::Round,
        ..Default::default()
    };
    p.stroke_path(&path, &line(0x9F99B6), &stroke, t, None);
    let mut b = PathBuilder::new();
    b.move_to(10., -40.);
    b.line_to(10., -18.);
    b.line_to(32., -18.);
    for (y, w) in [(-6., 18.), (5., 18.), (16., 8.)] {
        b.move_to(-17., y);
        b.line_to(w, y);
    }
    p.stroke_path(&b.finish().unwrap(), &line(0xBAB5CC), &stroke, t, None);
}
fn compose(p: &mut Pixmap, image: &Pixmap, center: Point) {
    let n = image.width() as f32 / 2.;
    p.draw_pixmap(
        (center.x - n).round() as i32,
        (center.y - n).round() as i32,
        image.as_ref(),
        &Default::default(),
        Transform::identity(),
        None,
    );
}
fn smooth(t: f32) -> f32 {
    let k = t.clamp(0., 1.);
    k * k * (3. - 2. * k)
}
fn track(scene: usize, i: u32) -> (Point, bool) {
    let t = i as f32 / FPS as f32;
    match scene {
        0 => {
            let out = smooth((t - 0.52) / 0.76);
            let around = smooth((t - 1.15) / 0.69);
            let x = 310. + 328. * out + 88. * around;
            let y = 413. - 112. * out + 96. * around;
            (pt(x, y), (22..126).contains(&i) || (145..151).contains(&i))
        }
        1 => {
            let x = 202. + 279. * t.min(1.25) + 340. * smooth((t - 1.25) / 0.64)
                - 635. * smooth((t - 2.28) / 1.25);
            let y = 390. - 86. * smooth((t - 2.28) / 0.60) + 107. * smooth((t - 2.95) / 0.65);
            (pt(x, y), false)
        }
        2 => (
            pt(540., 393.),
            (18..22).contains(&i) || (78..83).contains(&i) || (127..178).contains(&i),
        ),
        3 => {
            let right = smooth((t - 0.53) / 0.90);
            let up = smooth((t - 1.32) / 0.60);
            let left = smooth((t - 1.84) / 0.76);
            let down_right = smooth((t - 2.52) / 0.66);
            let x = 273. + 518. * right - 361. * left + 178. * down_right;
            let y = 434. - 139. * up + 124. * down_right;
            (pt(x, y), (21..200).contains(&i))
        }
        4 => {
            let outward = smooth((t - 0.83) / 0.93);
            let back = smooth((t - 2.02) / 1.02);
            let x = 412. + 336. * outward - 366. * back;
            let y = 412. - 78. * outward + 84. * back;
            (pt(x, y), false)
        }
        5 => {
            let f = ((t - 0.18) / 0.60).clamp(0., 1.);
            (
                pt(
                    540. + 123. * (f * 3. * TAU).sin(),
                    408. + 12. * (f * 3. * TAU).sin(),
                ),
                false,
            )
        }
        _ => (pt(510. + if i < 239 { 0. } else { 6. }, 396.), false),
    }
}
fn stamp(frame: u32) -> String {
    let n = frame * 100 / FPS;
    format!("0:{:02}:{:02}.{:02}", n / 6000, n / 100 % 60, n % 100)
}
fn captions() {
    let mut s=format!("[Script Info]\nScriptType: v4.00+\nPlayResX: {W}\nPlayResY: {H}\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Breed,Microsoft YaHei UI,31,&H00483432,&H0,&H0,&H0,-1,0,0,0,100,100,0,0,1,0,0,7,51,0,37,1\nStyle: Caption,Microsoft YaHei UI,21,&H00756462,&H0,&H0,&H0,0,0,0,0,100,100,0,0,1,0,0,7,51,0,88,1\nStyle: Mark,Segoe UI,25,&H00BB5A65,&H0,&H0,&H0,-1,0,0,0,100,100,0,0,1,0,0,9,0,51,42,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
    let mut count = 0;
    for (cat, n, name) in SCENES {
        for (style, text) in [
            ("Breed", CAT_NAMES[cat as usize]),
            ("Caption", name),
            ("Mark", "Mewstep"),
        ] {
            s += &format!(
                "Dialogue: 0,{},{},{style},,0,0,0,,{text}\n",
                stamp(count),
                stamp(count + n)
            );
        }
        count += n;
    }
    std::fs::write("target/mewstep-captions.ass", s).unwrap();
}
pub fn export(ffmpeg: &OsStr) {
    captions();
    let mut child = Command::new(ffmpeg)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{W}x{H}"),
            "-r",
            &FPS.to_string(),
            "-i",
            "-",
            "-an",
            "-vf",
            "subtitles=target/mewstep-captions.ass",
            "-movflags",
            "+faststart",
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-pix_fmt",
            "yuv420p",
            "-crf",
            "16",
            "target/mewstep-preview.mp4",
        ])
        .stdin(Stdio::piped())
        .spawn()
        .expect("Start ffmpeg");
    let mut pipe = child.stdin.take().expect("Video pipe");
    let mut screen = Pixmap::new(W, H).unwrap();
    let mut cat = Pixmap::new(SPRITE, SPRITE).unwrap();
    let mut yarn = Pixmap::new(58, 58).unwrap();
    art::yarn_cursor(&mut yarn);
    let mut lineup = Vec::new();
    for (j, (id, frames, _)) in SCENES.into_iter().enumerate() {
        let mut state = Stage::new(
            Prefs {
                cat: id,
                ..Default::default()
            },
            track(j, 0).0,
        );
        state.bounds = Bounds {
            left: 0.,
            right: W as f32,
            top: 0.,
            bottom: H as f32,
        };
        state.scale = 1.84;
        state.size = SPRITE as f32;
        state.align(track(j, 0).0);
        let px = (state.toy_radius() * YARN_CANVAS).round() as u32;
        let mut toy = Pixmap::new(px, px).unwrap();
        if j == 0 {
            state.command(TOY, track(j, 0).0);
            state.toy.place(track(j, 0).0 + pt(26., -3.));
        }
        let mut was_down = false;
        let mut return_point = Point::default();
        for i in 0..frames {
            let (mut p, mut down) = track(j, i);
            if j == 0 && i >= 165 {
                // Reach the leading edge of the returning ball. Hold the
                // click still and let the live impulse determine its path.
                if i <= 187 {
                    return_point = state.toy.pos - pt(0.66, 0.16) * state.toy_radius();
                }
                let reach = smooth((i as f32 - 165.) / 22.);
                let settle = smooth((i as f32 - 204.) / 33.);
                p = p.lerp(return_point, reach).lerp(pt(513., 416.), settle);
                down = (187..191).contains(&i);
            }
            if j == 0 && down != was_down {
                if down {
                    state.grab(p);
                } else {
                    state.release_toy(p, 1. / FPS as f32);
                }
            } else if down && !was_down {
                state.press_btn(0, p);
            } else if !down && was_down {
                state.lift_btn(p);
            }
            if j == 4 && (17..199).contains(&i) && i % 6 == 0 {
                state.scroll(if i < 108 { -120. } else { 120. });
            }
            state.step(1. / FPS as f32, p, down);
            was_down = down;
            screen.fill(Color::from_rgba8(242, 240, 251, 255));
            if j == 3 {
                paper(&mut screen, p + pt(0., 23.));
            }
            let scene = state.composition();
            if state.toy.visible {
                art::yarn(&mut toy, state.toy.frame);
                if scene.layer != art::CatLayer::Behind {
                    compose(&mut screen, &toy, state.toy.pos);
                }
            }
            art::draw_composed(&mut cat, state.pet.frame(), false, scene);
            compose(&mut screen, &cat, state.pet.pos);
            if state.toy.visible {
                if scene.layer == art::CatLayer::Behind {
                    compose(&mut screen, &toy, state.toy.pos);
                }
                arrow(&mut screen, p);
            } else {
                compose(&mut screen, &yarn, p);
            }
            let w = (W - 114) / SCENES.len() as u32;
            for k in 0..SCENES.len() as u32 {
                let x = 50 + k * (w + 3);
                let mut bar = |width: u32, color| {
                    if let Some(rect) = tiny_skia::Rect::from_xywh(x as f32, 530., width as f32, 4.)
                    {
                        screen.fill_rect(rect, &line(color), Transform::identity(), None);
                    }
                };
                bar(w, 0xDFDCEF);
                if k as usize <= j {
                    bar(
                        if k as usize == j {
                            w * (i + 1) / frames
                        } else {
                            w
                        },
                        0x7160CD,
                    );
                }
            }
            pipe.write_all(screen.data()).expect("Encode video");
        }
    }
    drop(pipe);
    if !child.wait().unwrap().success() {
        panic!("Could not export the animation");
    }
    std::fs::copy("target/mewstep-preview.mp4", "dist/mewstep.mp4").unwrap();
    for (i, (c, d, index)) in [
        (Clip::Sit, 60, 2),
        (Clip::Walk, 8, 5),
        (Clip::Both, 0, 5),
        (Clip::Sleep, 56, 4),
    ]
    .into_iter()
    .enumerate()
    {
        lineup.push(Frame::new(i as u8, c, d, index));
    }
    art::sheet("dist/cats.png", 4, &lineup, 270, false);
}
