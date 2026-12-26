#[cfg(feature = "studio")]
#[path = "studio/metrics.rs"]
mod metrics;
#[cfg(feature = "studio")]
#[path = "studio/reel.rs"]
mod reel;
#[cfg(feature = "studio")]
mod production {
    use mewstep_core::{art, motion::*, stage::Cache};
    use std::time::Instant;
    use tiny_skia::Pixmap;
    fn icons() {
        let sizes = [16, 32, 48, 64, 128, 256, 512, 1024];
        let mut ico = vec![0u8, 0, 1, 0, 6, 0];
        let mut body = vec![];
        let mut mac = b"icns\x00\x00\x00\x00".to_vec();
        for (i, n) in sizes.into_iter().enumerate() {
            let mut p = Pixmap::new(n, n).unwrap();
            art::portrait(&mut p, 0);
            let png = p.encode_png().unwrap();
            if n <= 256 {
                ico.extend_from_slice(&[n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
                ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
                ico.extend_from_slice(&(102 + body.len() as u32).to_le_bytes());
                body.extend_from_slice(&png);
            }
            if n != 48 {
                mac.extend_from_slice(
                    [
                        b"icp4", b"icp5", b"skip", b"icp6", b"ic07", b"ic08", b"ic09", b"ic10",
                    ][i],
                );
                mac.extend_from_slice(&(8 + png.len() as u32).to_be_bytes());
                mac.extend_from_slice(&png);
            }
            if n == 64 {
                std::fs::write("assets/tray.png", &png).unwrap();
            }
        }
        ico.extend(body);
        let len = mac.len() as u32;
        mac[4..8].copy_from_slice(&len.to_be_bytes());
        std::fs::write("assets/mewstep.ico", ico).unwrap();
        std::fs::write("assets/mewstep.icns", mac).unwrap();
    }
    fn proofs() {
        let mut items = vec![];
        for cat in 0..4 {
            for (clip, picks, dir) in [
                (Clip::Left, [0, 3, 5, 7, 8, 10, 12, 15], 0),
                (Clip::Roll, [0, 5, 9, 16, 25, 34, 42, 48], 0),
                (Clip::Drag, [0, 3, 5, 7, 9, 12, 15, 18], 48),
            ] {
                for i in picks {
                    items.push(Frame::new(cat, clip, dir, i));
                }
            }
        }
        art::sheet("target/proofs/input.png", 8, &items, 124, false);
        items.clear();
        for i in 0..Clip::Roll.frames() {
            items.push(Frame::new(0, Clip::Roll, 0, i));
        }
        art::sheet("target/proofs/tumble.png", 9, &items, 123, false);
        items.clear();
        for n in [32, 48, 64, 256] {
            let mut p = Pixmap::new(n, n).unwrap();
            art::yarn_cursor(&mut p);
            p.save_png(format!("target/proofs/cursor-{n}.png")).unwrap();
        }
        for clip in [Clip::Idle, Clip::Walk, Clip::Both, Clip::Sleep] {
            for cat in 0..4 {
                items.push(Frame::new(
                    cat,
                    clip,
                    if clip == Clip::Walk { 8 } else { 0 },
                    if clip == Clip::Idle {
                        2
                    } else {
                        clip.frames() / 3
                    },
                ));
            }
        }
        art::sheet("target/proofs/family.png", 4, &items, 260, false);
        let mut lineup = vec![];
        for (i, c) in [Clip::Sit, Clip::Walk, Clip::Both, Clip::Sleep]
            .into_iter()
            .enumerate()
        {
            lineup.push(Frame::new(
                i as u8,
                c,
                if i == 1 {
                    8
                } else if i == 3 {
                    56
                } else {
                    0
                },
                if i == 1 { 5 } else { c.frames() / 3 },
            ));
        }
        art::sheet("dist/cats.png", 4, &lineup, 270, false);
        items.clear();
        for cat in 0..4 {
            let mut p = Pixmap::new(256, 256).unwrap();
            art::portrait(&mut p, cat);
            p.save_png(format!("target/proofs/portrait{cat}.png"))
                .unwrap();
            for d in 0..8 {
                items.push(Frame::new(cat, Clip::Walk, d * 8, 4));
            }
        }
        art::sheet("target/proofs/facing.png", 8, &items, 166, false);
        items.clear();
        for c in CLIPS {
            for i in 0..7 {
                items.push(Frame::new(
                    0,
                    c,
                    if c.locomotion() { 16 } else { 0 },
                    ((c.frames() as u16 - 1) * i / 6) as u8,
                ));
            }
        }
        art::sheet("target/proofs/clips.png", 7, &items, 142, false);
        let mut joints = Vec::new();
        for (clip, t) in [
            (Clip::Idle, 0.),
            (Clip::Walk, 0.26),
            (Clip::Run, 0.45),
            (Clip::Left, 0.42),
        ] {
            let mut view = Frame::new(0, clip, 16, 0);
            view.live = Some(mewstep_core::poses::pose_at(clip, t));
            joints.push(view);
        }
        art::sheet("target/proofs/joints.png", 2, &joints, 498, true);
    }
    fn benchmark() {
        let mut stats =
            String::from("size,cold_frames,mean_us,p95_us,replay_mean_us,hits,cache_bytes\n");
        for px in [84, 112, 144, 156, 195, 224, 244, 312, 336, 392, 488, 620] {
            let mut cache = Cache::new(px);
            let mut samples = vec![];
            let mut f = vec![];
            for clip in [Clip::Walk, Clip::Run, Clip::Sleep] {
                for i in 0..clip.frames() {
                    f.push(Frame::new(1, clip, 8, i));
                }
            }
            let mut check = 0;
            for &frame in &f {
                let start = Instant::now();
                let data = cache.get(frame, px);
                check += data[data.len() / 2 + px as usize * 2] as u64;
                samples.push(start.elapsed().as_secs_f64() * 1e6);
            }
            let start = Instant::now();
            let repeats = if px > 336 { 3 } else { 50 };
            for _ in 0..repeats {
                for &frame in &f[..20] {
                    let data = cache.get(frame, px);
                    check += data[data.len() / 2 + px as usize * 2] as u64;
                    std::hint::black_box(data);
                }
            }
            let replay = start.elapsed().as_secs_f64() * 1e6 / (20 * repeats) as f64;
            std::hint::black_box(check);
            samples.sort_by(f64::total_cmp);
            let n = samples.len();
            let mean = samples.iter().sum::<f64>() / n as f64;
            let p95 = samples[n * 95 / 100];
            stats += &format!(
                "{px},{n},{mean:0.2},{p95:0.2},{replay:0.3},{},{}\n",
                cache.hits,
                cache.bytes()
            );
        }
        print!("{stats}");
        std::fs::write("target/proofs/benchmark.csv", stats).unwrap();
    }
    fn sweep(exhaustive: bool) {
        let size = 96;
        let mut p = Pixmap::new(size, size).unwrap();
        let mut count = 0;
        let mut cut = vec![];
        let mut frames = vec![];
        for cat in 0..4 {
            for c in CLIPS {
                let headings = if exhaustive { 64 } else { 8 };
                for dir in 0..headings {
                    let reversals = if exhaustive && c == Clip::Roll { 1 } else { 0 };
                    for sign in 0..=reversals {
                        for index in 0..c.frames() {
                            let mut f = Frame::new(cat, c, dir * (64 / headings), index);
                            f.reverse = sign == 1;
                            art::draw(&mut p, f, false);
                            let n = size as usize;
                            let pix = p.pixels();
                            assert!(pix.iter().any(|p| p.alpha() > 200), "{f:?}");
                            let clipped = (0..n).any(|i| {
                                [i, i * n, i * n + n - 1, n * n - 1 - i]
                                    .iter()
                                    .any(|&j| pix[j].alpha() > 72)
                            });
                            if clipped {
                                cut.push(format!("{cat},{c:?},{dir},{index},{sign}"));
                                if frames.len() < 64 {
                                    frames.push(f);
                                }
                            }
                            count += 1;
                        }
                    }
                }
            }
        }
        let note = format!("frames {count}, touching canvas edge {}", cut.len());
        println!("{note}");
        std::fs::write("target/proofs/canvas.txt", note).unwrap();
        if !frames.is_empty() {
            art::sheet("target/proofs/clipping.png", 8, &frames, 144, false);
        }
        std::fs::write("target/proofs/clipping.csv", cut.join("\n")).unwrap();
    }
    pub fn run() {
        std::fs::create_dir_all("target/proofs").unwrap();
        std::fs::create_dir_all("dist").unwrap();
        match std::env::args().nth(1).as_deref() {
            Some("audit") => super::metrics::audit(),
            Some("sweep") => sweep(false),
            Some("sweep-full") => sweep(true),
            Some("benchmark") => benchmark(),
            Some("reel") => super::reel::export(
                &std::env::args_os()
                    .nth(2)
                    .unwrap_or_else(|| "ffmpeg".into()),
            ),
            _ => {
                proofs();
                icons();
            }
        }
    }
}
#[cfg(feature = "studio")]
fn main() {
    production::run();
}
#[cfg(not(feature = "studio"))]
fn main() {
    eprintln!("Run with --features studio");
}
