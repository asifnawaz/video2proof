//! Turns glTF, GLB and video files into a film. See docs/DESIGN.md, section 8.
pub mod container;
pub mod gltf;
pub mod picture;
mod sound;
pub mod video;

use film_core::model::Line;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct Options {
    pub fps: Option<f64>,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub size: Option<[f64; 2]>,
    pub camera: Option<String>,
    /// the one animation of a glTF to play: its name, or # and its number from 1. All play together when absent
    pub animation: Option<String>,
}

/// File name endings record() takes.
pub const KINDS: [&str; 6] = ["gltf", "glb", "mp4", "mov", "webm", "mkv"];

/// by extension: gltf, glb, mp4, mov, webm, mkv. The error text says what to do next.
pub fn record(path: &Path, o: &Options) -> Result<Vec<Line>, String> {
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).unwrap_or_default();
    match ext.as_str() {
        "gltf" | "glb" => gltf::record(path, o),
        "mp4" | "mov" | "webm" | "mkv" => video::record(path, o),
        _ => Err(format!("record takes {}", KINDS.join(", "))),
    }
}
