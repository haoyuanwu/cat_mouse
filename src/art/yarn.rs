//! A small rolling skein. Only the thread coordinates turn with the ball.
//! Lighting, contact shadow and the free end of the thread live in screen space.
use super::ink::*;
use crate::motion::YarnFrame;
use tiny_skia::{Color, Pixmap};

const RIM: u32 = 0x51253F;
const R: f32 = 71.5;
type Vec3 = [f32; 3];

fn inverse_basis([x, y, z, w]: [f32; 4]) -> [Vec3; 3] {
    [
        [
            1. - 2. * (y * y + z * z),
            2. * (x * y + z * w),
            2. * (x * z - y * w),
        ],
        [
            2. * (x * y - z * w),
            1. - 2. * (x * x + z * z),
            2. * (y * z + x * w),
        ],
        [
            2. * (x * z + y * w),
            2. * (y * z - x * w),
            1. - 2. * (x * x + y * y),
        ],
    ]
}
fn color(x: f32, y: f32, basis: &[Vec3; 3]) -> Vec3 {
    let depth = 1. - x * x - y * y;
    if depth <= 0. {
        return [81., 37., 63.];
    }
    let z = depth.sqrt();
    let [u, v, w] = basis.map(|a| a[0] * x + a[1] * y + a[2] * z);
    // Small circles on a sphere produce curved, foreshortened stitches even
    // as the winding moves over the silhouette. Each pass overlaps the last.
    let a = 0.53 * u + 0.79 * v - 0.31 * w + 0.035 * u * v;
    let b = -0.91 * u + 0.34 * v + 0.23 * w - 0.035 * v * w;
    let c = 0.15 * u + 0.84 * v + 0.52 * w + 0.035 * w * u;
    let (strand, dye, depth_shadow) = if a.abs() < 0.42 {
        (a / 0.21, 1., 0.)
    } else {
        let sa = (1. - (a.abs() - 0.42) * 14.).max(0.);
        if b.abs() < 0.4 {
            (b / 0.20, 0.86, sa)
        } else {
            let sb = (1. - (b.abs() - 0.4) * 14.).max(0.);
            if c.abs() < 0.36 {
                (c / 0.18, 0.96, sa.max(sb))
            } else {
                let sc = (1. - (c.abs() - 0.36) * 14.).max(0.);
                (
                    (0.84 * u - 0.31 * v + 0.44 * w) / 0.19,
                    0.82,
                    sa.max(sb).max(sc),
                )
            }
        }
    };
    let thread = (strand - strand.floor()) * 2. - 1.;
    let round = 1. - thread * thread;
    let glint = (1. - 9. * (thread + 0.34).powi(2)).max(0.).powi(2);
    let light = (-0.42 * x - 0.56 * y + 0.715 * z).max(0.);
    let tuft = (-0.36 * x - 0.53 * y + 0.77 * z).max(0.).powi(12);
    let ambient = 0.37 + 0.52 * light + 0.11 * z;
    let tone = (0.10 + 0.92 * round) * (1. - 0.42 * depth_shadow);
    let lit = ambient * dye;
    let sheen = (glint * (0.38 + 0.62 * light) + 0.58 * tuft) * tone;
    [
        111. + 53. * lit + tone * (65. + 48. * lit) + 20. * sheen,
        30. + 17. * lit + tone * (12. + 66. * lit) + 63. * sheen,
        64. + 14. * lit + tone * (8. + 18. * lit) + 33. * sheen,
    ]
}

fn sphere(pix: &mut Pixmap, q: YarnFrame) {
    let basis = inverse_basis(q.rotation);
    let n = pix.width() as usize;
    let mid = n as f32 * 0.5;
    let radius = n as f32 * R / 256.;
    let rx = radius * (1. - q.squash);
    let ry = radius * (1. + q.squash);
    let left = (mid - rx).floor() as usize;
    let right = (mid + rx).ceil() as usize;
    // Four subpixel samples keep individual plies readable on a 46 DIP ball.
    for (i, row) in pix.data_mut().chunks_exact_mut(n * 4).enumerate() {
        let dy = i as f32 + 0.5 - mid;
        if dy.abs() > ry + 0.5 {
            continue;
        }
        for j in left..right {
            let dx = j as f32 + 0.5 - mid;
            if (dx / rx).powi(2) + (dy / ry).powi(2) > 1. {
                continue;
            }
            let mut rgb = [0.; 3];
            for (ox, oy) in [(-0.32, -0.12), (0.12, -0.32), (-0.12, 0.32), (0.32, 0.12)] {
                let sample = color((dx + ox) / rx, (dy + oy) / ry, &basis);
                for k in 0..3 {
                    rgb[k] += sample[k];
                }
            }
            for k in 0..3 {
                row[4 * j + k] = (rgb[k] * 0.25 + 0.5) as u8;
            }
            row[4 * j + 3] = 255;
        }
    }
}

pub fn yarn(pix: &mut Pixmap, frame: YarnFrame) {
    pix.fill(Color::TRANSPARENT);
    let mut b = Board::new(pix);
    let base = b.t.pre_translate(128., 128.);
    // The loose end is attached under the last bundle. Its curl trails the
    // velocity independently of the ball's spin and remains readable at rest.
    let length = 1. - 0.07 * frame.lift;
    b.t = base
        .pre_rotate(-frame.tail.to_degrees())
        .pre_scale(1., length);
    let thread = pen(-18., 45.)
        .c(-23., 87., 18., 81., 15., 99.)
        .c(13., 113., -12., 92., -16., 115.)
        .end();
    b.line(&thread, PAPER, 18.);
    b.line(&thread, RIM, 11.);
    b.line(&thread, 0xF97570, 6.5);
    b.fade_line(&thread, 0xFFD7AD, 2.4, 195);
    b.t = base.pre_scale(1. - frame.squash, 1. + frame.squash);
    b.dot(0., 0., 80., PAPER);
    b.dot(0., 0., 76., RIM);
    b.t = base;
    b.shadow(
        2.,
        76. + frame.lift * 12.,
        75. - frame.lift * 14.,
        12.,
        1. - 0.55 * frame.lift,
    );
    sphere(b.pix, frame);
    let strength = frame.hit.len();
    if strength > 0.01 {
        let alpha = (255. * strength.sqrt()) as u8;
        let reach = 89. + (1. - strength) * 17.;
        for angle in [-24., 0., 24.] {
            b.t = base.pre_rotate(-frame.hit.angle().to_degrees() + angle);
            let length = if angle == 0. { 17. } else { 10. };
            let ray = pen(0., reach).l(0., reach + length * strength.sqrt()).end();
            b.fade_line(&ray, PAPER, 12., alpha);
            b.fade_line(&ray, 0xF39132, 6., alpha);
        }
    }
}
