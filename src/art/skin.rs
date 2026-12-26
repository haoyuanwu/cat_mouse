//! Smooth the union of the moving anatomical parts before drawing the slim paper rim.
//! A separable, sliding box kernel keeps work proportional to the small sprite area.
use std::cell::RefCell;
use tiny_skia::Pixmap;
thread_local! {
    static SCRATCH:RefCell<(Vec<u8>,Vec<u8>)>=const{RefCell::new((Vec::new(),Vec::new()))};
}

fn pass(src: &[u8], out: &mut [u8], w: usize, h: usize, r: usize) {
    let count = (2 * r + 1) as u32;
    let inv = 65536 / count;
    for (y, row) in src.chunks_exact(w * 4).enumerate() {
        let mut sums = [0u32; 4];
        for rgba in row[..r * 4].chunks_exact(4) {
            for c in 0..4 {
                sums[c] += u32::from(rgba[c]);
            }
        }
        for x in 0..w {
            if x + r < w {
                let p = (x + r) * 4;
                for c in 0..4 {
                    sums[c] += u32::from(row[p + c]);
                }
            }
            if x > r {
                let p = (x - r - 1) * 4;
                for c in 0..4 {
                    sums[c] -= u32::from(row[p + c]);
                }
            }
            let j = (x * h + y) * 4;
            for c in 0..4 {
                out[j + c] = ((sums[c] * inv + 32768) >> 16) as u8;
            }
        }
    }
}
pub fn contour(pix: &mut Pixmap, bounds: [usize; 4]) {
    let n = pix.width() as usize;
    if n < 16 || n != pix.height() as usize {
        return;
    }
    let r = (n as f32 * 0.015).round().max(1.) as usize;
    // Three filter passes have support 3r. Cropping to this exact support
    // preserves every pixel and avoids processing the transparent canvas.
    let [l, t, right, bottom] = bounds;
    let pad = 3 * r;
    let (x, y) = (l.saturating_sub(pad), t.saturating_sub(pad));
    let w = (right + pad).min(n) - x;
    let h = (bottom + pad).min(n) - y;
    let data = pix.data_mut();
    SCRATCH.with(|scratch| {
        let mut buffers = scratch.borrow_mut();
        let (a, b) = &mut *buffers;
        a.resize(w * h * 4, 0);
        b.resize(w * h * 4, 0);
        for (j, row) in a.chunks_exact_mut(w * 4).enumerate() {
            let i = ((j + y) * n + x) * 4;
            row.copy_from_slice(&data[i..i + w * 4]);
        }
        for _ in 0..3 {
            pass(a, b, w, h, r);
            pass(b, a, h, w, r);
        }
        for (j, row) in a.chunks_exact(w * 4).enumerate() {
            let i = ((j + y) * n + x) * 4;
            resolve(&mut data[i..i + w * 4], row, r);
        }
    });
}
fn resolve(data: &mut [u8], a: &[u8], r: usize) {
    let inner = (104. / (r as f32 + 0.5)).max(2.) as i32;
    let outer = (39. / (r as f32 + 0.5)).max(1.) as i32;
    for (p, s) in data.chunks_exact_mut(4).zip(a.chunks_exact(4)) {
        let den = s[3] as i32;
        if den == 255 && p[3] == 255 {
            continue;
        }
        if den < 3 {
            p.fill(0);
            continue;
        }
        let fur = ((den - 112) * 255 / inner + 128).clamp(0, 255);
        let rim = ((den - 23) * 255 / outer + 128).clamp(0, 255);
        let alpha = p[3] as i32;
        for (i, m) in [255, 254, 249].iter().enumerate() {
            let orig = if alpha >= 250 {
                p[i] as i32
            } else {
                (p[i] as i32 + (s[i] as i32 * (255 - alpha) + den / 2) / den).min(255)
            };
            p[i] = ((orig * fur + m * (rim - fur) + 127) / 255) as u8;
        }
        p[3] = rim as u8;
    }
}
