//! Checks on a 3D scene over time. See docs/DESIGN.md, section 5.
//! To add a check, write it in one of the files below and list it in that file's checks().
//! Poses, paths, planes and projection are in film_core::math.
use film_core::contract::Check;

pub mod camera;
pub mod geom;
pub mod human;
pub mod raster;
pub mod rig;
#[cfg(test)]
mod scene;
pub mod surface;
pub mod touch;
pub mod view;

pub fn checks() -> Vec<Box<dyn Check>> {
    [camera::checks(), view::checks(), touch::checks(), rig::checks(), human::checks(), surface::checks()]
        .into_iter()
        .flatten()
        .collect()
}
