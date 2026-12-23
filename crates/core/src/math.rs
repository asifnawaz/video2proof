//! Vectors, matrices, rotations, poses in time, and projection.
//! Conventions as in docs/FORMAT.md: right-handed, column vectors, matrices column by column, camera along -Z.
use crate::model::{Camera, ClipZ, Mat4, V3};

pub const IDENTITY: Mat4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

// ---------- vectors ----------
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, k: f64) -> V3 {
    a.map(|x| x * k)
}
/// entry by entry
pub fn hadamard(a: V3, b: V3) -> V3 {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f64 {
    dot(a, a).sqrt()
}
pub fn unit(a: V3) -> Option<V3> {
    let l = len(a);
    (l > 1e-300 && l.is_finite()).then(|| scale(a, 1.0 / l))
}
pub fn lerp(a: V3, b: V3, u: f64) -> V3 {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * u)
}
pub fn max_abs(a: &[f64]) -> f64 {
    a.iter().fold(0.0, |m, x| m.max(x.abs()))
}
/// The rounding allowance of docs/DESIGN.md, section 3, for a largest coordinate c.
pub fn noise(c: f64) -> f64 {
    (1e-9 * c.abs()).max(1e-12)
}

// ---------- matrices ----------
pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut o = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    o
}
pub fn mul4(m: &Mat4, v: [f64; 4]) -> [f64; 4] {
    [0, 1, 2, 3].map(|r| (0..4).map(|c| m[c * 4 + r] * v[c]).sum())
}
/// A point through an affine matrix (4th row 0 0 0 1).
pub fn point(m: &Mat4, p: V3) -> V3 {
    [0, 1, 2].map(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
}
/// A direction: the translation is left out.
pub fn dir(m: &Mat4, p: V3) -> V3 {
    [0, 1, 2].map(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2])
}
pub fn origin(m: &Mat4) -> V3 {
    [m[12], m[13], m[14]]
}
pub fn column(m: &Mat4, i: usize) -> V3 {
    [m[i * 4], m[i * 4 + 1], m[i * 4 + 2]]
}
pub fn from_columns(x: V3, y: V3, z: V3, t: V3) -> Mat4 {
    [x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, t[0], t[1], t[2], 1.0]
}
pub fn translation(t: V3) -> Mat4 {
    from_columns([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], t)
}
/// Determinant of the upper left 3 by 3 part.
pub fn det3(m: &Mat4) -> f64 {
    dot(column(m, 0), cross(column(m, 1), column(m, 2)))
}
/// Inverse of an affine matrix. None when it flattens space.
pub fn inverse(m: &Mat4) -> Option<Mat4> {
    let (x, y, z) = (column(m, 0), column(m, 1), column(m, 2));
    let d = det3(m);
    let size = len(x) * len(y) * len(z);
    if !d.is_finite() || size == 0.0 || d.abs() <= 1e-14 * size {
        return None;
    }
    let (a, b, c) = (scale(cross(y, z), 1.0 / d), scale(cross(z, x), 1.0 / d), scale(cross(x, y), 1.0 / d));
    let t = origin(m);
    Some([a[0], b[0], c[0], 0.0, a[1], b[1], c[1], 0.0, a[2], b[2], c[2], 0.0, -dot(a, t), -dot(b, t), -dot(c, t), 1.0])
}
/// The eight corners of local bounds, in the world.
pub fn corners(m: &Mat4, b: &[V3; 2]) -> [V3; 8] {
    [0, 1, 2, 3, 4, 5, 6, 7usize].map(|i| point(m, [b[i & 1][0], b[(i >> 1) & 1][1], b[(i >> 2) & 1][2]]))
}

// ---------- rotations: unit quaternions x, y, z, w ----------
pub type Quat = [f64; 4];

pub fn quat_mul(a: Quat, b: Quat) -> Quat {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
pub fn quat_inv(q: Quat) -> Quat {
    [-q[0], -q[1], -q[2], q[3]]
}
pub fn quat_unit(q: Quat) -> Quat {
    let l = q.iter().map(|x| x * x).sum::<f64>().sqrt();
    q.map(|x| x / l)
}
pub fn quat_axis(axis: V3, radians: f64) -> Quat {
    let a = unit(axis).unwrap_or([0.0; 3]);
    let (s, c) = (radians / 2.0).sin_cos();
    [a[0] * s, a[1] * s, a[2] * s, c]
}
pub fn rotate(q: Quat, p: V3) -> V3 {
    let v = [q[0], q[1], q[2]];
    let t = scale(cross(v, p), 2.0);
    add(add(p, scale(t, q[3])), cross(v, t))
}
/// Quaternion of three orthonormal, right-handed columns.
pub fn quat_from(x: V3, y: V3, z: V3) -> Quat {
    let t = x[0] + y[1] + z[2];
    let q = if t > 0.0 {
        let s = (t + 1.0).sqrt() * 2.0;
        [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, s / 4.0]
    } else if x[0] > y[1] && x[0] > z[2] {
        let s = (1.0 + x[0] - y[1] - z[2]).sqrt() * 2.0;
        [s / 4.0, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
    } else if y[1] > z[2] {
        let s = (1.0 + y[1] - x[0] - z[2]).sqrt() * 2.0;
        [(y[0] + x[1]) / s, s / 4.0, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
    } else {
        let s = (1.0 + z[2] - x[0] - y[1]).sqrt() * 2.0;
        [(z[0] + x[2]) / s, (z[1] + y[2]) / s, s / 4.0, (x[1] - y[0]) / s]
    };
    quat_unit(q)
}
/// The turn that leads from a to b on the shorter arc: unit axis (0 when there is no turn) and angle in 0..=pi.
pub fn turn(a: Quat, b: Quat) -> (V3, f64) {
    let mut d = quat_mul(quat_inv(a), b);
    if d[3] < 0.0 {
        d = d.map(|x| -x)
    }
    let s = len([d[0], d[1], d[2]]);
    (unit([d[0], d[1], d[2]]).unwrap_or([0.0; 3]), 2.0 * s.atan2(d[3]))
}

// ---------- poses in time ----------
/// Translation, rotation, scale. One scale is negative when the matrix mirrors.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub t: V3,
    pub q: Quat,
    pub s: V3,
}

impl Pose {
    /// None when the matrix has shear (columns off square by more than 1e-5) or flattens an axis:
    /// no rotation and scale describe it then.
    pub fn split(m: &Mat4) -> Option<Pose> {
        let c = [column(m, 0), column(m, 1), column(m, 2)];
        let mut s = c.map(len);
        let mut u = [unit(c[0])?, unit(c[1])?, unit(c[2])?];
        if dot(u[0], u[1]).abs().max(dot(u[1], u[2]).abs()).max(dot(u[2], u[0]).abs()) > 1e-5 {
            return None;
        }
        if det3(m) < 0.0 {
            s[0] = -s[0];
            u[0] = scale(u[0], -1.0);
        }
        Some(Pose { t: origin(m), q: quat_from(u[0], u[1], u[2]), s })
    }
    /// Where the camera is and how it is turned: the inverse of its view matrix.
    pub fn of_camera(c: &Camera) -> Option<Pose> {
        Pose::split(&inverse(&c.view)?).map(|p| Pose { s: [1.0; 3], ..p })
    }
    pub fn matrix(&self) -> Mat4 {
        let c = |v: V3, s: f64| scale(rotate(self.q, v), s);
        from_columns(
            c([1.0, 0.0, 0.0], self.s[0]),
            c([0.0, 1.0, 0.0], self.s[1]),
            c([0.0, 0.0, 1.0], self.s[2]),
            self.t,
        )
    }
    pub fn apply(&self, p: V3) -> V3 {
        add(self.t, rotate(self.q, hadamard(self.s, p)))
    }
}

/// The path that is assumed between two samples (docs/DESIGN.md, section 3), over h seconds.
#[derive(Debug, Clone, Copy)]
pub struct Path {
    a: Pose,
    b: Pose,
    axis: V3,
    angle: f64,
    h: f64,
}

impl Path {
    pub fn new(a: Pose, b: Pose, h: f64) -> Path {
        let (axis, angle) = turn(a.q, b.q);
        Path { a, b, axis, angle, h }
    }
    /// u from 0 to 1
    pub fn at(&self, u: f64) -> Pose {
        Pose {
            t: lerp(self.a.t, self.b.t, u),
            q: quat_mul(self.a.q, quat_axis(self.axis, self.angle * u)),
            s: lerp(self.a.s, self.b.s, u),
        }
    }
    /// speed of the origin, units a second
    pub fn v(&self) -> f64 {
        len(sub(self.b.t, self.a.t)) / self.h
    }
    /// rotation speed, radians a second
    pub fn w(&self) -> f64 {
        self.angle / self.h
    }
    /// largest speed of a scale entry, per second
    pub fn e(&self) -> f64 {
        max_abs(&sub(self.b.s, self.a.s)) / self.h
    }
    /// largest scale on the path
    pub fn s_max(&self) -> f64 {
        max_abs(&self.a.s).max(max_abs(&self.b.s))
    }
    /// A proven bound on the speed of any local point within r of the origin: v + w s r + e r.
    pub fn point_speed(&self, r: f64) -> f64 {
        self.v() + self.w() * self.s_max() * r + self.e() * r
    }
}

/// Signed distance from p to the box |x| <= half, centred at 0: under 0 inside. Its slope is 1.
pub fn box_distance(p: V3, half: V3) -> f64 {
    let q = [0, 1, 2].map(|i| p[i].abs() - half[i]);
    len(q.map(|x| x.max(0.0))) + q[0].max(q[1]).max(q[2]).min(0.0)
}

// ---------- projection ----------
/// n . p + d >= 0 is the inner side; n has length 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub n: V3,
    pub d: f64,
}
impl Plane {
    pub fn distance(&self, p: V3) -> f64 {
        dot(self.n, p) + self.d
    }
}

pub fn row(m: &Mat4, r: usize) -> [f64; 4] {
    [m[r], m[4 + r], m[8 + r], m[12 + r]]
}

/// Projects world points through one camera onto a frame of size pixels.
#[derive(Debug, Clone, Copy)]
pub struct Projector {
    /// world to clip space
    pub world_to_clip: Mat4,
    pub clip_z: ClipZ,
    pub size: [f64; 2],
}

impl Projector {
    pub fn new(c: &Camera, clip_z: ClipZ, size: [f64; 2]) -> Projector {
        Projector { world_to_clip: mul(&c.proj, &c.view), clip_z, size }
    }
    pub fn clip(&self, p: V3) -> [f64; 4] {
        mul4(&self.world_to_clip, [p[0], p[1], p[2], 1.0])
    }
    /// Pixel position, y down. None when the point is not in front of the camera (w not above 0).
    /// It may lie outside the frame, and before the near plane: test planes() for that.
    pub fn pixel(&self, p: V3) -> Option<[f64; 2]> {
        let c = self.clip(p);
        (c[3] > 0.0)
            .then(|| [(c[0] / c[3] + 1.0) / 2.0 * self.size[0], (1.0 - c[1] / c[3]) / 2.0 * self.size[1]])
            .filter(|q| q[0].is_finite() && q[1].is_finite())
    }
    /// The six sides of what the camera sees, in the world: left, right, bottom, top, near, far.
    /// With a projection that has no far end, the last one is always met.
    pub fn planes(&self) -> [Plane; 6] {
        clip_planes(&self.world_to_clip, self.clip_z)
    }
}

/// The planes -w <= x <= w, -w <= y <= w and the depth range, pulled back through m.
pub fn clip_planes(m: &Mat4, clip_z: ClipZ) -> [Plane; 6] {
    let (x, y, z, w) = (row(m, 0), row(m, 1), row(m, 2), row(m, 3));
    let mix = |a: [f64; 4], k: f64| [0, 1, 2, 3].map(|i| w[i] + k * a[i]);
    let (near, far) = match clip_z {
        ClipZ::NegOneOne => (mix(z, 1.0), mix(z, -1.0)),
        ClipZ::ZeroOne => (z, mix(z, -1.0)),
        ClipZ::Reversed => (mix(z, -1.0), z),
    };
    let size = max_abs(&w[..3]).max(max_abs(&z[..3]));
    [mix(x, 1.0), mix(x, -1.0), mix(y, 1.0), mix(y, -1.0), near, far].map(|p| {
        let n = [p[0], p[1], p[2]];
        let l = len(n);
        if l <= 1e-12 * size {
            return Plane { n: [0.0; 3], d: 1.0 };
        }
        Plane { n: scale(n, 1.0 / l), d: p[3] / l }
    })
}

/// Distance from the camera to the near plane inside a projection matrix.
pub fn near_of(proj: &Mat4, clip_z: ClipZ) -> f64 {
    // on the axis x = y = 0: clip z = a z + b, clip w = c z + d
    let (a, b, c, d) = (proj[10], proj[14], proj[11], proj[15]);
    match clip_z {
        ClipZ::NegOneOne => (b + d) / (a + c),
        ClipZ::ZeroOne => b / a,
        ClipZ::Reversed => (b - d) / (a - c),
    }
}

/// A perspective matrix, for recorders and tests. aspect is width over height.
pub fn perspective(fov_y_deg: f64, aspect: f64, near: f64, far: f64, clip_z: ClipZ) -> Mat4 {
    let f = 1.0 / (fov_y_deg.to_radians() / 2.0).tan();
    let (a, b) = match clip_z {
        ClipZ::NegOneOne => ((far + near) / (near - far), 2.0 * far * near / (near - far)),
        ClipZ::ZeroOne => (far / (near - far), far * near / (near - far)),
        ClipZ::Reversed => (near / (far - near), far * near / (far - near)),
    };
    [f / aspect, 0.0, 0.0, 0.0, 0.0, f, 0.0, 0.0, 0.0, 0.0, a, -1.0, 0.0, 0.0, b, 0.0]
}

/// World to camera, for a camera at eye that looks at target. None when it looks straight along up.
pub fn look_at(eye: V3, target: V3, up: V3) -> Option<Mat4> {
    let z = unit(sub(eye, target))?;
    let x = cross(unit(up)?, z);
    if len(x) < 1e-9 {
        return None;
    }
    let x = unit(x)?;
    inverse(&from_columns(x, cross(z, x), z, eye))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::Rng;

    fn v(r: &mut Rng, k: f64) -> V3 {
        [0; 3].map(|_| r.range(-k, k))
    }
    fn pose(r: &mut Rng) -> Pose {
        let q = quat_axis(v(r, 1.0), r.range(0.0, 6.0));
        let mut s = [0; 3].map(|_| r.range(0.2, 3.0));
        if r.below(3) == 0 {
            s[0] = -s[0]
        }
        Pose { t: v(r, 10.0), q, s }
    }
    fn near(a: &[f64], b: &[f64], e: f64) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() <= e)
    }

    #[test]
    fn matrices_agree_with_their_parts() {
        let mut r = Rng(1);
        for _ in 0..2000 {
            let p = pose(&mut r);
            let m = p.matrix();
            let x = v(&mut r, 5.0);
            assert!(near(&p.apply(x), &point(&m, x), 1e-9));
            let back = Pose::split(&m).unwrap();
            assert!(near(&back.matrix(), &m, 1e-9), "split and join");
            let i = inverse(&m).unwrap();
            assert!(near(&mul(&i, &m), &IDENTITY, 1e-9));
            assert!(near(&point(&i, point(&m, x)), &x, 1e-8));
            let n = pose(&mut r).matrix();
            assert!(near(&point(&mul(&m, &n), x), &point(&m, point(&n, x)), 1e-8));
        }
    }

    #[test]
    fn shear_and_flat_have_no_pose() {
        let mut m = IDENTITY;
        m[4] = 0.3;
        assert!(Pose::split(&m).is_none());
        let mut m = IDENTITY;
        m[0] = 0.0;
        assert!(Pose::split(&m).is_none() && inverse(&m).is_none());
    }

    #[test]
    fn path_ends_where_it_should_and_keeps_its_speed_bound() {
        let mut r = Rng(2);
        for _ in 0..400 {
            let (a, b, h) = (pose(&mut r), pose(&mut r), r.range(0.01, 2.0));
            let path = Path::new(a, b, h);
            assert!(near(&path.at(0.0).matrix(), &a.matrix(), 1e-9));
            assert!(near(&path.at(1.0).matrix(), &b.matrix(), 1e-9));
            let p = v(&mut r, 2.0);
            let bound = path.point_speed(len(p));
            let mut last = a.apply(p);
            for k in 1..=500 {
                let q = path.at(k as f64 / 500.0).apply(p);
                assert!(len(sub(q, last)) <= bound * h / 500.0 * (1.0 + 1e-9) + 1e-12, "faster than its bound");
                last = q;
            }
        }
    }

    #[test]
    fn box_distance_is_the_distance() {
        let mut r = Rng(3);
        for _ in 0..3000 {
            let (h, p, q) = ([0; 3].map(|_| r.range(0.1, 3.0)), v(&mut r, 5.0), v(&mut r, 5.0));
            let d = box_distance(p, h);
            assert_eq!(d < 0.0, (0..3).all(|i| p[i].abs() < h[i]));
            if d > 0.0 {
                let closest = [0, 1, 2].map(|i| p[i].clamp(-h[i], h[i]));
                assert!((d - len(sub(p, closest))).abs() < 1e-12);
            }
            assert!((d - box_distance(q, h)).abs() <= len(sub(p, q)) + 1e-12, "slope over 1");
        }
    }

    #[test]
    fn planes_and_near_agree_with_the_projection() {
        let mut r = Rng(4);
        for i in 0..600 {
            let clip_z = [ClipZ::NegOneOne, ClipZ::ZeroOne, ClipZ::Reversed][i % 3];
            let n = r.range(0.01, 1.0);
            let proj = perspective(r.range(20.0, 90.0), r.range(0.5, 2.0), n, n + r.range(5.0, 500.0), clip_z);
            assert!((near_of(&proj, clip_z) - n).abs() < 1e-6 * n.max(1.0), "{clip_z:?}");
            let view = look_at(v(&mut r, 5.0), v(&mut r, 5.0), [0.0, 1.0, 0.0]).unwrap();
            let cam = Camera { id: "c".into(), view, proj, near: n, far: 1.0, lens: None };
            let pr = Projector::new(&cam, clip_z, [1080.0, 1920.0]);
            let planes = pr.planes();
            for _ in 0..50 {
                let p = v(&mut r, 20.0);
                let c = pr.clip(p);
                let (lo, hi) = if clip_z == ClipZ::NegOneOne { (-c[3], c[3]) } else { (0.0, c[3]) };
                let mut want = [c[3] + c[0], c[3] - c[0], c[3] + c[1], c[3] - c[1], c[2] - lo, hi - c[2]];
                if clip_z == ClipZ::Reversed {
                    want.swap(4, 5)
                }
                for (k, w) in want.iter().enumerate() {
                    if w.abs() > 1e-6 {
                        assert_eq!(*w > 0.0, planes[k].distance(p) > 0.0, "plane {k} {clip_z:?}");
                    }
                }
                if let Some(q) = pr.pixel(p) {
                    let inside = want[..4].iter().all(|w| *w > 1e-6);
                    if inside {
                        assert!(q[0] > 0.0 && q[0] < 1080.0 && q[1] > 0.0 && q[1] < 1920.0);
                    }
                }
            }
        }
    }

    #[test]
    fn a_camera_sees_its_target_in_the_middle_and_up_is_up() {
        let view = look_at([3.0, 2.0, 5.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0]).unwrap();
        let proj = perspective(50.0, 16.0 / 9.0, 0.1, 100.0, ClipZ::NegOneOne);
        let cam = Camera { id: "c".into(), view, proj, near: 0.1, far: 100.0, lens: None };
        let pr = Projector::new(&cam, ClipZ::NegOneOne, [1920.0, 1080.0]);
        let q = pr.pixel([0.0, 1.0, 0.0]).unwrap();
        assert!((q[0] - 960.0).abs() < 1e-9 && (q[1] - 540.0).abs() < 1e-9);
        assert!(pr.pixel([0.0, 1.5, 0.0]).unwrap()[1] < 540.0);
        assert!(pr.pixel([6.0, 3.0, 10.0]).is_none(), "behind the camera");
        assert!(near(&Pose::of_camera(&cam).unwrap().t, &[3.0, 2.0, 5.0], 1e-12));
    }
}
