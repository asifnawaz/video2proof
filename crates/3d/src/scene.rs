//! Small scenes for the tests of this crate.
use film_core::{config::Config, contract::*, film::Film, math, model::*, report::CheckReport, testkit::*};

pub fn go(check: impl Check + 'static, film: &Film) -> CheckReport {
    one(Box::new(check), film, &Config::default())
}
pub fn with(check: impl Check + 'static, film: &Film, toml: &str) -> CheckReport {
    one(Box::new(check), film, &Config::parse(toml).unwrap())
}
pub fn paint(id: &str) -> Material {
    Material {
        id: id.into(),
        lit: true,
        // each its own
        color: Some([id.len() as f64, id.bytes().map(|b| b as f64).sum::<f64>() % 255.0, id.as_bytes()[0] as f64, 1.0]),
        emissive: false,
        transparent: false,
        double_sided: false,
        depth_offset: false,
        depth_test: true,
        depth_write: true,
        holes: false,
        own_light: false,
        inexact: false,
        textures: vec![],
        ext: None,
    }
}
/// A box as a true mesh with a material of its own.
pub fn body(m: &mut Make, id: &str, b: [V3; 2]) {
    m.def(Line::Mesh(cube(id, b)));
    m.def(Line::Material(paint(id)));
    m.def(Line::Node(NodeDef { mesh: Some(id.into()), material: Some(id.into()), ..node(id) }));
}
pub fn half(k: f64) -> [V3; 2] {
    [[-k; 3], [k; 3]]
}
pub fn at_place(x: f64, y: f64, z: f64) -> NodeState {
    placed(math::translation([x, y, z]))
}
pub fn promise(m: &mut Make, list: Vec<Subject>) {
    m.def(Line::Intent(Intent { subjects: list, ..Default::default() }));
}
/// A turned pose with one scale for all axes.
pub fn turned(r: &mut Rng, far: f64) -> math::Pose {
    let k = r.range(0.5, 1.5);
    math::Pose { t: r.point(far), q: math::quat_axis(r.point(1.0), r.range(0.0, 6.0)), s: [k; 3] }
}
/// Right, up and forward of a camera, and where it is: the tests project with dot products and not with matrices.
pub struct Axes {
    pub eye: V3,
    pub right: V3,
    pub up: V3,
    pub ahead: V3,
    /// half height and half width of the picture at distance 1
    pub tall: f64,
    pub wide: f64,
}
pub fn axes(eye: V3, target: V3, fov: f64, aspect: f64) -> Axes {
    let ahead = math::unit(math::sub(target, eye)).unwrap();
    let right = math::unit(math::cross(ahead, [0.0, 1.0, 0.0])).unwrap();
    let tall = (fov.to_radians() / 2.0).tan();
    Axes { eye, right, up: math::cross(right, ahead), ahead, tall, wide: tall * aspect }
}
impl Axes {
    /// across and up as shares from -1 to 1, and the distance along the axis
    pub fn see(&self, p: V3) -> [f64; 3] {
        let v = math::sub(p, self.eye);
        let d = math::dot(v, self.ahead);
        [math::dot(v, self.right) / d / self.wide, math::dot(v, self.up) / d / self.tall, d]
    }
    /// direction of the ray through a place of the picture; its length along the axis is 1
    pub fn ray(&self, x: f64, y: f64) -> V3 {
        [0, 1, 2].map(|i| self.ahead[i] + self.right[i] * x * self.wide + self.up[i] * y * self.tall)
    }
}
/// Where a ray enters a box, in lengths of the ray, by the three slabs. None when it misses.
pub fn enter(from: V3, ray: V3, world: &Mat4, b: &[V3; 2]) -> Option<f64> {
    let inv = math::inverse(world)?;
    let (o, d) = (math::point(&inv, from), math::dir(&inv, ray));
    let (mut a, mut z) = (f64::MIN, f64::MAX);
    for i in 0..3 {
        let (p, q) = ((b[0][i] - o[i]) / d[i], (b[1][i] - o[i]) / d[i]);
        a = a.max(p.min(q));
        z = z.min(p.max(q));
    }
    (a <= z && a > 0.0).then_some(a)
}
