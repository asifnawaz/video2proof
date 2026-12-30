//! Checks on 2D operations, on decoded pixels and on sound. See docs/DESIGN.md, section 5.
//! To add a check, write it in one of the files below and list it in that file's checks().
use film_core::contract::Check;

pub mod boxes;
pub mod calm;
pub mod frame;
pub mod geom;
pub mod ground;
pub mod held;
pub mod legible;
pub mod page;
pub mod pixels;
#[cfg(test)]
mod rig;
pub mod seam;
pub mod shape;
pub mod shown;
pub mod sound;
pub mod sweep;
pub mod text;
pub mod track;

pub fn checks() -> Vec<Box<dyn Check>> {
    [
        text::checks(),
        legible::checks(),
        page::checks(),
        boxes::checks(),
        frame::checks(),
        seam::checks(),
        pixels::checks(),
        calm::checks(),
        held::checks(),
        sound::checks(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
