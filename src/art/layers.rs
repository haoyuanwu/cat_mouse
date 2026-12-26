//! Resolve stacking in the same 22-degree camera as the skeleton. Keep the
//! actual yarn window intact and clickable, even behind a click-through cat.
use super::{COS_E, FLOOR, SIN_E};
use crate::motion::{Clip, Pet, Point, Yarn};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CatLayer {
    #[default]
    Behind,
    InFront,
    Dragging,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sphere {
    pub center: Point,
    pub radius: f32,
    pub depth: f32,
    pub squash: f32,
    pub swat: Option<Clip>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Composition {
    pub layer: CatLayer,
    pub(super) overlap: Option<Sphere>,
}

impl Composition {
    pub fn new(pet: &Pet, toy: &Yarn, radius: f32) -> Self {
        if pet.dragging() {
            return Self {
                layer: CatLayer::Dragging,
                overlap: None,
            };
        }
        if !toy.visible {
            return Self::default();
        }
        // Express the sphere in the cat's 256-unit canvas. A ball of radius r
        // sits r above the ground, so h = depth*sin(E) - y*cos(E).
        let scale = 256. / pet.span.max(1.);
        let center = (toy.pos - pet.pos) * scale;
        let r = radius * scale;
        let height = r * (1. + toy.frame.squash + 0.12 * toy.frame.lift);
        let depth = (height + (center.y + 128. - FLOOR) * COS_E) / SIN_E;
        let swat = (pet.clip.strike() && (0.24..0.65).contains(&(pet.age / pet.clip.duration())))
            .then_some(pet.clip);
        let near = center.x.abs() < 128. + r * 1.16 && center.y.abs() < 128. + r * 1.16;
        if !near || (depth >= 130. && swat.is_none()) {
            return Self::default();
        }
        // Far behind the cat a simple ordering suffices. Only intersecting
        // sprites need a per-pixel depth comparison.
        let overlap = (depth + r > -135.).then_some(Sphere {
            center,
            radius: r,
            depth,
            squash: toy.frame.squash,
            swat,
        });
        Self {
            layer: CatLayer::InFront,
            overlap,
        }
    }

    pub fn overlapping(self) -> bool {
        self.overlap.is_some()
    }
}
