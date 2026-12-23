//! glTF 2.0 and GLB to a film. See docs/DESIGN.md, section 8.
//!
//! Reads the scene graph, animation (step, linear, cubic spline), cameras, skins, morph weights, punctual lights,
//! materials and textures. Buffers come from the GLB chunk, a data URI, or a file inside the folder of the glTF.
//! No other file or address is opened. Compressed geometry (Draco, meshopt) is not decoded: the node keeps the bounds
//! from the accessor and has no mesh.
use crate::Options;
use film_core::math::{self, Quat};
use film_core::model::*;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;

/// A mesh with more vertices than this is recorded by its bounds only.
pub const VERTEX_BUDGET: usize = 20_000;
/// Skinned meshes up to this many vertices get exact bounds in every pose; bigger ones get the bone hull.
const EXACT_SKIN_VERTICES: usize = 100_000;
const MAX_FRAMES: usize = 200_000;
const MAX_FILE: u64 = 2 << 30;

// ---------- reading the container ----------
pub struct Doc {
    pub json: Value,
    dir: PathBuf,
    buffers: Vec<Vec<u8>>,
}

fn rd_u32(b: &[u8], at: usize) -> R<u32> {
    b.get(at..at + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .ok_or_else(|| "the file ends inside a header".to_string())
}

/// Splits a GLB into its JSON text and optional binary chunk.
pub fn split_glb(b: &[u8]) -> R<(&[u8], Option<&[u8]>)> {
    if rd_u32(b, 0)? != 0x4654_6C67 {
        return Err("not a GLB: the first four bytes are not 'glTF'".into());
    }
    let version = rd_u32(b, 4)?;
    if version != 2 {
        return Err(format!("GLB version {version} is not supported, only version 2"));
    }
    let total = rd_u32(b, 8)? as usize;
    if total > b.len() {
        return Err(format!("the GLB header says {total} bytes but the file has {}: it is cut off", b.len()));
    }
    let (mut at, mut json, mut bin) = (12usize, None, None);
    while at + 8 <= total {
        let len = rd_u32(b, at)? as usize;
        let kind = rd_u32(b, at + 4)?;
        let start = at + 8;
        let end = start.checked_add(len).filter(|e| *e <= total).ok_or("a GLB chunk is longer than the file")?;
        match kind {
            0x4E4F_534A if json.is_none() => json = Some(&b[start..end]),
            0x004E_4942 if bin.is_none() => bin = Some(&b[start..end]),
            _ => {}
        }
        at = end.checked_add(3).ok_or("bad chunk size")? & !3;
    }
    Ok((json.ok_or("the GLB has no JSON chunk")?, bin))
}

fn b64(s: &str) -> R<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return Err(format!("a data URI holds a character that is not base64: {:?}", c as char)),
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

fn pct_decode(s: &str) -> R<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .ok_or_else(|| format!("bad %-escape in the uri {s:?}"))?;
            out.push(h);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| format!("the uri {s:?} is not UTF-8 after decoding"))
}

/// A uri that points to a file beside the glTF: relative, no scheme, no "..", no absolute path.
fn side_file(dir: &Path, uri: &str) -> R<PathBuf> {
    let clean = uri.split(['?', '#']).next().unwrap_or("");
    let p = pct_decode(clean)?;
    let rel = Path::new(&p);
    let bad = p.contains(':')
        || p.starts_with('/')
        || p.starts_with('\\')
        || rel.components().any(|c| !matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
    if bad {
        return Err(format!("the uri {uri:?} leaves the folder of the glTF (or names an address). Only files below that folder are opened"));
    }
    Ok(dir.join(rel))
}

fn file_inside(dir: &Path, f: &Path) -> bool {
    match (std::fs::canonicalize(f), std::fs::canonicalize(dir)) {
        (Ok(a), Ok(d)) => a.starts_with(d),
        _ => false,
    }
}

impl Doc {
    pub fn open(path: &Path) -> R<Doc> {
        let meta = std::fs::metadata(path).map_err(|e| format!("cannot open the file: {e}"))?;
        if meta.len() > MAX_FILE {
            return Err("the file is larger than 2 GiB".into());
        }
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read the file: {e}"))?;
        let dir = path
            .parent()
            .map(Path::to_path_buf)
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| PathBuf::from("."));
        let (text, glb): (&[u8], Option<&[u8]>) =
            if bytes.starts_with(b"glTF") { split_glb(&bytes)? } else { (&bytes[..], None) };
        let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(text);
        let json: Value = serde_json::from_slice(text).map_err(|e| format!("the glTF JSON is not valid: {e}"))?;
        Doc::from_parts(json, dir, glb)
    }

    pub fn from_parts(json: Value, dir: PathBuf, glb: Option<&[u8]>) -> R<Doc> {
        let v = json.pointer("/asset/version").and_then(Value::as_str).unwrap_or("");
        if !v.starts_with("2.") {
            return Err(format!("asset.version is {v:?}: only glTF 2.x is read"));
        }
        let mut buffers = Vec::new();
        for (i, b) in json.get("buffers").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let want =
                b.get("byteLength").and_then(Value::as_u64).ok_or_else(|| format!("buffers[{i}] has no byteLength"))?
                    as usize;
            let data = match b.get("uri").and_then(Value::as_str) {
                None if i == 0 => {
                    glb.ok_or("buffers[0] has no uri and the file is not a GLB with a binary chunk")?.to_vec()
                }
                None => return Err(format!("buffers[{i}] has no uri")),
                Some(u) if u.starts_with("data:") => {
                    let comma = u.find(',').ok_or_else(|| format!("buffers[{i}]: the data URI has no comma"))?;
                    if !u[..comma].ends_with(";base64") {
                        return Err(format!("buffers[{i}]: only base64 data URIs are read"));
                    }
                    b64(&u[comma + 1..])?
                }
                Some(u) => {
                    let f = side_file(&dir, u).map_err(|m| format!("buffers[{i}]: {m}"))?;
                    if !file_inside(&dir, &f) {
                        return Err(format!(
                            "buffers[{i}]: the file {u:?} is missing, or a link that leaves the folder"
                        ));
                    }
                    std::fs::read(&f).map_err(|e| format!("buffers[{i}]: cannot read {u:?}: {e}"))?
                }
            };
            if data.len() < want {
                return Err(format!("buffers[{i}] has {} bytes but byteLength says {want}", data.len()));
            }
            buffers.push(data);
        }
        Ok(Doc { json, dir, buffers })
    }

    fn arr(&self, k: &str) -> &[Value] {
        self.json.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
    }
}

// ---------- accessors ----------
#[derive(Clone)]
pub struct Acc {
    pub count: usize,
    pub n: usize,
    pub data: Vec<f64>,
}

fn comp_size(t: u64) -> R<usize> {
    Ok(match t {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return Err(format!("componentType {t} is not valid")),
    })
}
fn comp_read(t: u64, b: &[u8], norm: bool) -> f64 {
    match t {
        5120 => {
            let v = b[0] as i8 as f64;
            if norm {
                (v / 127.0).max(-1.0)
            } else {
                v
            }
        }
        5121 => {
            let v = b[0] as f64;
            if norm {
                v / 255.0
            } else {
                v
            }
        }
        5122 => {
            let v = i16::from_le_bytes([b[0], b[1]]) as f64;
            if norm {
                (v / 32767.0).max(-1.0)
            } else {
                v
            }
        }
        5123 => {
            let v = u16::from_le_bytes([b[0], b[1]]) as f64;
            if norm {
                v / 65535.0
            } else {
                v
            }
        }
        5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
        _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
    }
}
fn type_n(t: &str) -> R<usize> {
    Ok(match t {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        "MAT4" => 16,
        _ => {
            return Err(format!(
                "accessor type {t:?} is not read (MAT2 and MAT3 are not used by any data that is needed)"
            ))
        }
    })
}
fn ju(v: &Value, k: &str) -> Option<usize> {
    v.get(k).and_then(Value::as_u64).map(|x| x as usize)
}

/// An offset or a length: 0 when it is left out, an error when it is there and is no whole number from 0 up.
fn from0(v: &Value, k: &str, what: &str) -> R<usize> {
    match v.get(k) {
        None => Ok(0),
        Some(x) => x
            .as_u64()
            .map(|x| x as usize)
            .ok_or_else(|| format!("{what}: {k} is {x}, and must be a whole number from 0 up. The file is damaged")),
    }
}

impl Doc {
    fn view_bytes(&self, bv: usize, extra_off: usize, elem: usize, count: usize, what: &str) -> R<(&[u8], usize)> {
        let v = self.arr("bufferViews").get(bv).ok_or_else(|| format!("{what}: bufferView {bv} does not exist"))?;
        let buf = ju(v, "buffer").ok_or_else(|| format!("bufferViews[{bv}] has no buffer"))?;
        let data = self.buffers.get(buf).ok_or_else(|| format!("bufferViews[{bv}]: buffer {buf} does not exist"))?;
        let stride = ju(v, "byteStride").unwrap_or(elem);
        if stride < elem {
            return Err(format!("{what}: byteStride {stride} is smaller than one element ({elem} bytes)"));
        }
        let start = from0(v, "byteOffset", what)?;
        let off = start.checked_add(extra_off).ok_or("offset overflow")?;
        let len = from0(v, "byteLength", what)?;
        if count > 0 {
            let last = (count - 1).checked_mul(stride).and_then(|x| x.checked_add(elem)).ok_or("size overflow")?;
            let end = off.checked_add(last).ok_or("size overflow")?;
            if end > data.len() || (len > 0 && end > start.saturating_add(len)) {
                return Err(format!("{what}: {count} elements do not fit in bufferView {bv}. The file is damaged"));
            }
        }
        Ok((data.get(off..).unwrap_or(&[]), stride))
    }

    /// An error when an accessor cannot lie in its buffer: said also for a mesh that is too big to be read.
    pub fn fits(&self, i: usize) -> R<()> {
        let a = self.arr("accessors").get(i).ok_or_else(|| format!("accessor {i} does not exist"))?;
        let (what, count) = (format!("accessors[{i}]"), ju(a, "count").unwrap_or(0));
        let n = type_n(a.get("type").and_then(Value::as_str).ok_or_else(|| format!("{what} has no type"))?)?;
        let ct = a.get("componentType").and_then(Value::as_u64);
        let size = comp_size(ct.ok_or_else(|| format!("{what} has no componentType"))?)?;
        if let Some(bv) = ju(a, "bufferView") {
            self.view_bytes(bv, from0(a, "byteOffset", &what)?, n * size, count, &what)?;
        }
        Ok(())
    }

    pub fn accessor(&self, i: usize) -> R<Acc> {
        let a = self.arr("accessors").get(i).ok_or_else(|| format!("accessor {i} does not exist"))?;
        let what = format!("accessors[{i}]");
        let ct =
            a.get("componentType").and_then(Value::as_u64).ok_or_else(|| format!("{what} has no componentType"))?;
        let n = type_n(a.get("type").and_then(Value::as_str).ok_or_else(|| format!("{what} has no type"))?)?;
        let count = ju(a, "count").ok_or_else(|| format!("{what} has no count"))?;
        let norm = a.get("normalized").and_then(Value::as_bool).unwrap_or(false);
        let cs = comp_size(ct)?;
        let elem = n * cs;
        let mut data =
            vec![
                0.0;
                count.checked_mul(n).filter(|x| *x <= 100_000_000).ok_or_else(|| format!("{what} is too large"))?
            ];
        if let Some(bv) = ju(a, "bufferView") {
            let (bytes, stride) = self.view_bytes(bv, from0(a, "byteOffset", &what)?, elem, count, &what)?;
            for k in 0..count {
                for c in 0..n {
                    let at = k * stride + c * cs;
                    data[k * n + c] = comp_read(ct, &bytes[at..at + cs], norm);
                }
            }
        }
        if let Some(sp) = a.get("sparse") {
            let sc = ju(sp, "count").ok_or("sparse has no count")?;
            let ind = sp.get("indices").ok_or("sparse has no indices")?;
            let val = sp.get("values").ok_or("sparse has no values")?;
            let ict = ind.get("componentType").and_then(Value::as_u64).ok_or("sparse indices have no componentType")?;
            let isz = comp_size(ict)?;
            let (ib, istr) = self.view_bytes(
                ju(ind, "bufferView").ok_or("sparse indices have no bufferView")?,
                from0(ind, "byteOffset", &what)?,
                isz,
                sc,
                &what,
            )?;
            let (vb, vstr) = self.view_bytes(
                ju(val, "bufferView").ok_or("sparse values have no bufferView")?,
                from0(val, "byteOffset", &what)?,
                elem,
                sc,
                &what,
            )?;
            for s in 0..sc {
                let idx = comp_read(ict, &ib[s * istr..s * istr + isz], false) as usize;
                if idx >= count {
                    return Err(format!("{what}: a sparse index {idx} is outside the {count} elements"));
                }
                for c in 0..n {
                    data[idx * n + c] = comp_read(ct, &vb[s * vstr + c * cs..s * vstr + (c + 1) * cs], norm);
                }
            }
        }
        if data.iter().any(|v| !v.is_finite()) {
            return Err(format!("{what} holds a number that is not finite"));
        }
        Ok(Acc { count, n, data })
    }

    fn acc_box(&self, i: usize) -> Option<[V3; 2]> {
        let a = self.arr("accessors").get(i)?;
        let g = |k: &str| -> Option<V3> {
            let v = a.get(k)?.as_array()?;
            (v.len() == 3)
                .then(|| {
                    [
                        v[0].as_f64().unwrap_or(f64::NAN),
                        v[1].as_f64().unwrap_or(f64::NAN),
                        v[2].as_f64().unwrap_or(f64::NAN),
                    ]
                })
                .filter(|p| p.iter().all(|x| x.is_finite()))
        };
        Some([g("min")?, g("max")?])
    }
}

// ---------- the scene ----------
struct N {
    name: Option<String>,
    children: Vec<usize>,
    parent: Option<usize>,
    mesh: Option<usize>,
    skin: Option<usize>,
    camera: Option<usize>,
    light: Option<usize>,
    t: V3,
    r: Quat,
    s: V3,
    matrix: Option<Mat4>,
    weights: Vec<f64>,
}

fn nums<const K: usize>(v: Option<&Value>, def: [f64; K]) -> R<[f64; K]> {
    match v {
        None => Ok(def),
        Some(a) => {
            let a = a.as_array().ok_or("a number list is not a list")?;
            if a.len() != K {
                return Err(format!("expected {K} numbers, found {}", a.len()));
            }
            let mut o = [0.0; K];
            for (i, x) in a.iter().enumerate() {
                o[i] = x.as_f64().filter(|x| x.is_finite()).ok_or("a number is not finite")?;
            }
            Ok(o)
        }
    }
}

fn nodes_of(d: &Doc) -> R<Vec<N>> {
    let mut out = Vec::new();
    for (i, n) in d.arr("nodes").iter().enumerate() {
        let e = |m: String| format!("nodes[{i}]: {m}");
        let weights = match n.get("weights") {
            Some(w) => w
                .as_array()
                .ok_or_else(|| e("weights is not a list".into()))?
                .iter()
                .map(|x| x.as_f64().unwrap_or(0.0))
                .collect(),
            None => vec![],
        };
        out.push(N {
            name: n.get("name").and_then(Value::as_str).map(str::to_string),
            children: n
                .get("children")
                .and_then(Value::as_array)
                .map(|c| c.iter().filter_map(Value::as_u64).map(|x| x as usize).collect())
                .unwrap_or_default(),
            parent: None,
            mesh: ju(n, "mesh"),
            skin: ju(n, "skin"),
            camera: ju(n, "camera"),
            light: n.pointer("/extensions/KHR_lights_punctual/light").and_then(Value::as_u64).map(|x| x as usize),
            t: nums(n.get("translation"), [0.0; 3]).map_err(e)?,
            r: nums(n.get("rotation"), [0.0, 0.0, 0.0, 1.0]).map_err(|m| format!("nodes[{i}]: {m}"))?,
            s: nums(n.get("scale"), [1.0; 3]).map_err(|m| format!("nodes[{i}]: {m}"))?,
            matrix: match n.get("matrix") {
                Some(_) => Some(nums::<16>(n.get("matrix"), math::IDENTITY).map_err(|m| format!("nodes[{i}]: {m}"))?),
                None => None,
            },
            weights,
        });
    }
    let kids: Vec<(usize, Vec<usize>)> = out.iter().enumerate().map(|(i, n)| (i, n.children.clone())).collect();
    for (p, ks) in kids {
        for k in ks {
            let slot = out.get_mut(k).ok_or_else(|| format!("nodes[{p}] has a child {k} that does not exist"))?;
            if slot.parent.is_some() {
                return Err(format!("node {k} has two parents"));
            }
            slot.parent = Some(p);
        }
    }
    // a loop of parents never reaches a root
    for i in 0..out.len() {
        let (mut at, mut steps) = (i, 0);
        while let Some(p) = out[at].parent {
            at = p;
            steps += 1;
            if steps > out.len() {
                return Err(format!("the nodes form a loop through node {i}"));
            }
        }
    }
    Ok(out)
}

fn compose(t: V3, r: Quat, s: V3) -> Mat4 {
    let [x, y, z, w] = math::quat_unit(r);
    let (xx, yy, zz, xy, xz, yz, wx, wy, wz) = (x * x, y * y, z * z, x * y, x * z, y * z, w * x, w * y, w * z);
    [
        (1.0 - 2.0 * (yy + zz)) * s[0],
        2.0 * (xy + wz) * s[0],
        2.0 * (xz - wy) * s[0],
        0.0,
        2.0 * (xy - wz) * s[1],
        (1.0 - 2.0 * (xx + zz)) * s[1],
        2.0 * (yz + wx) * s[1],
        0.0,
        2.0 * (xz + wy) * s[2],
        2.0 * (yz - wx) * s[2],
        (1.0 - 2.0 * (xx + yy)) * s[2],
        0.0,
        t[0],
        t[1],
        t[2],
        1.0,
    ]
}

// ---------- animation ----------
#[derive(Clone, Copy, PartialEq)]
enum Interp {
    Step,
    Linear,
    Cubic,
}
#[derive(Clone, Copy, PartialEq)]
enum Path_ {
    T,
    R,
    S,
    W,
}
struct Sampler {
    times: Vec<f64>,
    vals: Vec<f64>,
    n: usize,
    interp: Interp,
}
struct Channel {
    node: usize,
    path: Path_,
    sampler: usize,
}

fn slerp(a: Quat, mut b: Quat, u: f64) -> Quat {
    let mut d: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    if d < 0.0 {
        d = -d;
        b = [-b[0], -b[1], -b[2], -b[3]];
    }
    if d > 0.9995 {
        return math::quat_unit([
            a[0] + (b[0] - a[0]) * u,
            a[1] + (b[1] - a[1]) * u,
            a[2] + (b[2] - a[2]) * u,
            a[3] + (b[3] - a[3]) * u,
        ]);
    }
    let th = d.clamp(-1.0, 1.0).acos();
    let (sa, sb) = (((1.0 - u) * th).sin() / th.sin(), (u * th).sin() / th.sin());
    [a[0] * sa + b[0] * sb, a[1] * sa + b[1] * sb, a[2] * sa + b[2] * sb, a[3] * sa + b[3] * sb]
}

impl Sampler {
    fn stride(&self) -> usize {
        if self.interp == Interp::Cubic {
            3 * self.n
        } else {
            self.n
        }
    }
    /// The value of key k (for a cubic spline: the middle of the three numbers it holds per component).
    fn value(&self, k: usize) -> &[f64] {
        let o = k * self.stride() + if self.interp == Interp::Cubic { self.n } else { 0 };
        &self.vals[o..o + self.n]
    }
    fn in_tangent(&self, k: usize) -> &[f64] {
        let o = k * self.stride();
        &self.vals[o..o + self.n]
    }
    fn out_tangent(&self, k: usize) -> &[f64] {
        let o = k * self.stride() + 2 * self.n;
        &self.vals[o..o + self.n]
    }

    /// The value at time t. Outside the keys the first or last value is held.
    fn eval(&self, t: f64, rot: bool) -> Vec<f64> {
        let n = self.n;
        let last = self.times.len() - 1;
        if t <= self.times[0] {
            return self.value(0).to_vec();
        }
        if t >= self.times[last] {
            return self.value(last).to_vec();
        }
        let i = self.times.partition_point(|x| *x <= t) - 1;
        let (t0, t1) = (self.times[i], self.times[i + 1]);
        let dt = t1 - t0;
        let u = (t - t0) / dt;
        match self.interp {
            Interp::Step => self.value(i).to_vec(),
            Interp::Linear => {
                let (a, b) = (self.value(i), self.value(i + 1));
                if rot {
                    slerp([a[0], a[1], a[2], a[3]], [b[0], b[1], b[2], b[3]], u).to_vec()
                } else {
                    a.iter().zip(b).map(|(x, y)| x + (y - x) * u).collect()
                }
            }
            Interp::Cubic => {
                let (u2, u3) = (u * u, u * u * u);
                let (h00, h10, h01, h11) =
                    (2.0 * u3 - 3.0 * u2 + 1.0, u3 - 2.0 * u2 + u, -2.0 * u3 + 3.0 * u2, u3 - u2);
                let (a, b, m0, m1) = (self.value(i), self.value(i + 1), self.out_tangent(i), self.in_tangent(i + 1));
                let v: Vec<f64> =
                    (0..n).map(|c| h00 * a[c] + h10 * dt * m0[c] + h01 * b[c] + h11 * dt * m1[c]).collect();
                if rot {
                    math::quat_unit([v[0], v[1], v[2], v[3]]).to_vec()
                } else {
                    v
                }
            }
        }
    }
}

/// "Walk", or #2 for the second animation when it has no name.
fn clip_name(d: &Doc, k: usize) -> String {
    let name = d.arr("animations").get(k).and_then(|a| a.get("name")).and_then(Value::as_str).filter(|n| !n.is_empty());
    name.map_or(format!("#{}", k + 1), |n| n.to_string())
}
fn listed(d: &Doc, which: &[usize]) -> String {
    which.iter().map(|k| format!("{:?}", clip_name(d, *k))).collect::<Vec<_>>().join(", ")
}
/// The animations to play: all of them, or those that are asked for.
fn clips(d: &Doc, want: Option<&str>) -> R<Vec<usize>> {
    let all: Vec<usize> = (0..d.arr("animations").len()).collect();
    let Some(w) = want else { return Ok(all) };
    let by_number = |k: &usize| w.strip_prefix('#').and_then(|n| n.parse().ok()) == Some(k + 1);
    let mut some: Vec<usize> = all.iter().copied().filter(|k| clip_name(d, *k) == w).collect();
    if some.is_empty() {
        some = all.iter().copied().filter(by_number).collect();
    }
    match (some.is_empty(), all.is_empty()) {
        (false, _) => Ok(some),
        (_, true) => Err(format!("there is no animation {w:?}: the file has none")),
        _ => Err(format!("there is no animation {w:?}. The file has {}", listed(d, &all))),
    }
}

/// What a sampler gives when it is the same at all times.
fn constant(s: &Sampler) -> Option<&[f64]> {
    let still = |k: usize| s.value(k) == s.value(0);
    let flat = |v: &[f64]| s.interp != Interp::Cubic || v.iter().all(|x| *x == 0.0);
    (0..s.times.len())
        .all(|k| still(k) && flat(s.in_tangent(k)) && (s.interp != Interp::Cubic || flat(s.out_tangent(k))))
        .then(|| s.value(0))
}
/// Animations play together when no two of them move one thing in two ways. Exporters often write each move of a figure as
/// an animation of its own, and then only one of them can be meant.
fn agree(d: &Doc, nodes: &[N], samplers: &[Sampler], channels: &[Channel], of: &[usize], play: &[usize]) -> R<()> {
    let mut first: HashMap<(usize, u8), usize> = HashMap::new();
    for (k, c) in channels.iter().enumerate() {
        let (part, word) = match c.path {
            Path_::T => (0, "place"),
            Path_::R => (1, "rotation"),
            Path_::S => (2, "scale"),
            Path_::W => (3, "shape weights"),
        };
        let j = *first.entry((c.node, part)).or_insert(k);
        if of[j] == of[k] {
            continue;
        }
        let (a, b) = (samplers.get(channels[j].sampler), samplers.get(c.sampler));
        let (a, b) = (a.and_then(constant), b.and_then(constant));
        if a.is_none() || a != b {
            let thing = nodes[c.node].name.clone().unwrap_or(format!("node {}", c.node));
            return Err(format!(
                "the animations {:?} and {:?} both set the {word} of {thing:?}, so they cannot play together. Pick one with --animation NAME. The file has {}",
                clip_name(d, of[j]),
                clip_name(d, of[k]),
                listed(d, play)
            ));
        }
    }
    Ok(())
}

/// Samplers, channels, the end of the longest animation, and how many channels move something that is not read.
type Moves = (Vec<Sampler>, Vec<Channel>, f64, usize);

fn animations(d: &Doc, nodes: &[N], play: &[usize]) -> R<Moves> {
    let (mut samplers, mut channels, mut end) = (Vec::new(), Vec::new(), 0.0f64);
    // the animation of each channel
    let (mut of, mut unread) = (Vec::new(), 0);
    for &ai in play {
        let a = &d.arr("animations")[ai];
        let base = samplers.len();
        let tag = |m: String| format!("animations[{ai}]: {m}");
        let chans = a.get("channels").and_then(Value::as_array).cloned().unwrap_or_default();
        let sams = a.get("samplers").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut paths: HashMap<usize, Path_> = HashMap::new();
        for c in &chans {
            let tgt = c.get("target").ok_or_else(|| tag("a channel has no target".into()))?;
            let Some(node) = ju(tgt, "node") else {
                unread += 1;
                continue;
            };
            let path = match tgt.get("path").and_then(Value::as_str) {
                Some("translation") => Path_::T,
                Some("rotation") => Path_::R,
                Some("scale") => Path_::S,
                Some("weights") => Path_::W,
                // a pointer to a colour, a lens or a light, or something newer
                _ => {
                    unread += 1;
                    continue;
                }
            };
            if node >= nodes.len() {
                return Err(tag(format!("a channel targets node {node}, which does not exist")));
            }
            let s = ju(c, "sampler").ok_or_else(|| tag("a channel has no sampler".into()))?;
            paths.insert(s, path);
            channels.push(Channel { node, path, sampler: base + s });
            of.push(ai);
        }
        for (si, s) in sams.iter().enumerate() {
            let interp = match s.get("interpolation").and_then(Value::as_str).unwrap_or("LINEAR") {
                "STEP" => Interp::Step,
                "CUBICSPLINE" => Interp::Cubic,
                _ => Interp::Linear,
            };
            let times_acc = d.accessor(ju(s, "input").ok_or_else(|| tag(format!("sampler {si} has no input")))?)?;
            let out_acc = d.accessor(ju(s, "output").ok_or_else(|| tag(format!("sampler {si} has no output")))?)?;
            let times = times_acc.data;
            if times.is_empty() || times.windows(2).any(|w| w[1] <= w[0]) {
                return Err(tag(format!("sampler {si}: the key times are empty or do not rise")));
            }
            let per = if interp == Interp::Cubic { 3 } else { 1 };
            let n = match paths.get(&si) {
                Some(Path_::T) | Some(Path_::S) => 3,
                Some(Path_::R) => 4,
                Some(Path_::W) => out_acc.data.len() / (times.len() * per).max(1),
                None => out_acc.n, // not used by a channel we read
            };
            if n == 0 || out_acc.data.len() != times.len() * per * n {
                if paths.contains_key(&si) {
                    return Err(tag(format!(
                        "sampler {si}: {} output numbers do not fit {} keys",
                        out_acc.data.len(),
                        times.len()
                    )));
                }
                samplers.push(Sampler { times: vec![0.0], vals: vec![0.0], n: 1, interp: Interp::Step });
                continue;
            }
            if interp == Interp::Cubic && times.len() < 2 {
                return Err(tag(format!("sampler {si}: cubic spline needs two keys")));
            }
            end = end.max(*times.last().unwrap_or(&0.0));
            samplers.push(Sampler { times, vals: out_acc.data, n, interp });
        }
    }
    agree(d, nodes, &samplers, &channels, &of, play)?;
    Ok((samplers, channels, end, unread))
}

// ---------- the recording ----------
fn unique(used: &mut HashSet<String>, base: &str) -> String {
    let mut id = base.to_string();
    let mut k = 2;
    while !used.insert(id.clone()) {
        id = format!("{base}#{k}");
        k += 1;
    }
    id
}

fn srgb_byte(l: f64) -> f64 {
    let l = l.clamp(0.0, 1.0);
    (255.0 * if l <= 0.003_130_8 { 12.92 * l } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }).round()
}

fn box_union(a: Option<[V3; 2]>, b: [V3; 2]) -> [V3; 2] {
    match a {
        None => b,
        Some(a) => [
            [a[0][0].min(b[0][0]), a[0][1].min(b[0][1]), a[0][2].min(b[0][2])],
            [a[1][0].max(b[1][0]), a[1][1].max(b[1][1]), a[1][2].max(b[1][2])],
        ],
    }
}
fn box_of(m: &Mat4, b: &[V3; 2]) -> [V3; 2] {
    let c = math::corners(m, b);
    let mut o = [c[0], c[0]];
    for p in c.iter() {
        for k in 0..3 {
            o[0][k] = o[0][k].min(p[k]);
            o[1][k] = o[1][k].max(p[k]);
        }
    }
    o
}

/// Bind positions, and for each vertex its (joint slot in the skin, weight) pairs.
type SkinVertices = (Vec<V3>, Vec<Vec<(usize, f64)>>);

/// Everything one skinned mesh needs to bound its vertices in a pose.
struct SkinMesh {
    skin: usize,
    /// bind-pose positions and (joint slot in the skin, weight) pairs, when readable
    exact: Option<SkinVertices>,
    bind_box: [V3; 2],
}
struct MorphBox {
    deltas: Vec<V3>,
}

struct Prim<'a> {
    v: &'a Value,
}
impl Prim<'_> {
    fn attr(&self, name: &str) -> Option<usize> {
        self.v.get("attributes")?.get(name).and_then(Value::as_u64).map(|x| x as usize)
    }
    fn mode(&self) -> u64 {
        self.v.get("mode").and_then(Value::as_u64).unwrap_or(4)
    }
}

struct Rec<'a> {
    d: &'a Doc,
    nodes: Vec<N>,
    used: HashSet<String>,
    notes: BTreeMap<String, usize>,
    lines_defs: Vec<Line>,
    mat_ids: HashMap<Vec<usize>, Option<String>>,
    mesh_ids: HashMap<usize, Option<String>>,
}

impl<'a> Rec<'a> {
    fn note(&mut self, t: &str) {
        *self.notes.entry(t.to_string()).or_insert(0) += 1;
    }

    fn prims(&self, mesh: usize) -> Vec<Prim<'a>> {
        let d: &'a Doc = self.d;
        d.arr("meshes")
            .get(mesh)
            .and_then(|m| m.get("primitives"))
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|v| Prim { v }).collect())
            .unwrap_or_default()
    }

    /// Bounds of a primitive: from its positions when they can be read, else from the accessor min and max.
    fn prim_box(&mut self, p: &Prim, positions: Option<&Acc>) -> Option<[V3; 2]> {
        let pa = p.attr("POSITION")?;
        if let Some(a) = positions {
            return pos_box(a);
        }
        if p.v.pointer("/extensions/KHR_draco_mesh_compression").is_some()
            || p.v.pointer("/extensions/EXT_meshopt_compression").is_some()
        {
            self.note("compressed geometry is not decoded: bounds come from the accessor");
            return self.d.acc_box(pa);
        }
        match self.d.accessor(pa) {
            Ok(a) => pos_box(&a),
            Err(_) => self.d.acc_box(pa),
        }
    }

    fn material(&mut self, prims: &[Prim]) -> R<Option<String>> {
        let mut idxs: Vec<usize> = prims.iter().filter_map(|p| ju(p.v, "material")).collect();
        idxs.dedup();
        if idxs.is_empty() {
            return Ok(None);
        }
        if let Some(r) = self.mat_ids.get(&idxs) {
            return Ok(r.clone());
        }
        let mut name = vec![];
        let (mut lit, mut emissive, mut transparent, mut double, mut color) = (true, false, false, false, None);
        let mut textures: Vec<Texture> = vec![];
        let mut holes = false;
        for (n, &mi) in idxs.iter().enumerate() {
            let m = self.d.arr("materials").get(mi).ok_or_else(|| format!("material {mi} does not exist"))?;
            name.push(
                m.get("name").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("material{mi}")),
            );
            let unlit = m.pointer("/extensions/KHR_materials_unlit").is_some();
            lit = if n == 0 { !unlit } else { lit || !unlit };
            let pbr = m.get("pbrMetallicRoughness");
            let strength = m
                .pointer("/extensions/KHR_materials_emissive_strength/emissiveStrength")
                .and_then(Value::as_f64)
                .unwrap_or(1.0);
            let ef = nums::<3>(m.get("emissiveFactor"), [0.0; 3]).unwrap_or([0.0; 3]);
            if (ef.iter().any(|v| *v > 0.0) && strength > 0.0) || m.get("emissiveTexture").is_some() {
                emissive = true;
            }
            let blend = m.get("alphaMode").and_then(Value::as_str) == Some("BLEND");
            holes |= m.get("alphaMode").and_then(Value::as_str) == Some("MASK");
            let through = m
                .pointer("/extensions/KHR_materials_transmission/transmissionFactor")
                .and_then(Value::as_f64)
                .is_some_and(|x| x > 0.0);
            transparent |= blend || through;
            double |= m.get("doubleSided").and_then(Value::as_bool).unwrap_or(false);
            if color.is_none() {
                let bc = nums::<4>(pbr.and_then(|p| p.get("baseColorFactor")), [1.0; 4]).unwrap_or([1.0; 4]);
                color = Some([
                    srgb_byte(bc[0]),
                    srgb_byte(bc[1]),
                    srgb_byte(bc[2]),
                    if blend { bc[3].clamp(0.0, 1.0) } else { 1.0 },
                ]);
            }
            let slots = [
                ("baseColorTexture", pbr.and_then(|p| p.get("baseColorTexture"))),
                ("metallicRoughnessTexture", pbr.and_then(|p| p.get("metallicRoughnessTexture"))),
                ("normalTexture", m.get("normalTexture")),
                ("occlusionTexture", m.get("occlusionTexture")),
                ("emissiveTexture", m.get("emissiveTexture")),
            ];
            for (slot, t) in slots {
                if let Some(ti) = t.and_then(|t| ju(t, "index")) {
                    textures.push(self.texture(slot, ti));
                }
            }
        }
        let id = unique(&mut self.used, &name.join("+"));
        self.lines_defs.push(Line::Material(Material {
            id: id.clone(),
            lit,
            color,
            emissive,
            transparent,
            double_sided: double,
            depth_offset: false,
            depth_test: true,
            depth_write: true,
            holes,
            own_light: false,
            inexact: false,
            textures,
            ext: None,
        }));
        self.mat_ids.insert(idxs, Some(id.clone()));
        Ok(Some(id))
    }

    fn texture(&self, slot: &str, ti: usize) -> Texture {
        let t = self.d.arr("textures").get(ti);
        let src = t.and_then(|t| {
            ju(t, "source").or_else(|| {
                t.get("extensions").and_then(Value::as_object).and_then(|e| e.values().find_map(|x| ju(x, "source")))
            })
        });
        let Some(si) = src else { return Texture { slot: slot.into(), name: format!("texture{ti}"), loaded: false } };
        let img = self.d.arr("images").get(si);
        let Some(img) = img else { return Texture { slot: slot.into(), name: format!("image{si}"), loaded: false } };
        let uri = img.get("uri").and_then(Value::as_str);
        let name = img
            .get("name")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                uri.filter(|u| !u.starts_with("data:"))
                    .and_then(|u| pct_decode(u.split(['?', '#']).next().unwrap_or("")).ok())
                    .and_then(|u| u.rsplit(['/', '\\']).next().map(str::to_string))
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| format!("image{si}"));
        let loaded = match uri {
            None => img.get("bufferView").is_some(),
            Some(u) if u.starts_with("data:") => true,
            Some(u) => side_file(&self.d.dir, u).map(|f| file_inside(&self.d.dir, &f)).unwrap_or(false),
        };
        Texture { slot: slot.into(), name, loaded }
    }

    /// A merged mesh of the triangle primitives, or None for skinned, morphed, compressed or big meshes.
    fn mesh_line(&mut self, mi: usize, base: &str, prims: &[Prim]) -> R<Option<String>> {
        if let Some(r) = self.mesh_ids.get(&mi) {
            return Ok(r.clone());
        }
        let mut total = 0usize;
        for p in prims {
            if p.v.pointer("/extensions/KHR_draco_mesh_compression").is_some()
                || p.v.pointer("/extensions/EXT_meshopt_compression").is_some()
                || p.v.get("targets").is_some()
            {
                self.mesh_ids.insert(mi, None);
                return Ok(None);
            }
            if let Some(a) = p.attr("POSITION") {
                self.d.fits(a)?;
                total = total.saturating_add(acc_count(self.d, a));
            }
        }
        if total == 0 || total > VERTEX_BUDGET {
            if total > VERTEX_BUDGET {
                self.note("a mesh over the vertex budget is recorded by its bounds only");
            }
            self.mesh_ids.insert(mi, None);
            return Ok(None);
        }
        let (mut positions, mut triangles): (Vec<V3>, Vec<[u32; 3]>) = (vec![], vec![]);
        for p in prims {
            let Some(pa) = p.attr("POSITION") else { continue };
            let pos = self.d.accessor(pa)?;
            if pos.n != 3 {
                continue;
            }
            let offset = positions.len() as u32;
            let idx: Vec<u32> = match ju(p.v, "indices") {
                Some(i) => self.d.accessor(i)?.data.iter().map(|x| *x as u32).collect(),
                None => (0..pos.count as u32).collect(),
            };
            if idx.iter().any(|i| *i as usize >= pos.count) {
                return Err(format!(
                    "meshes[{mi}]: an index points past the {} vertices. The file is damaged",
                    pos.count
                ));
            }
            let tri: Vec<[u32; 3]> =
                match p.mode() {
                    4 => idx.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect(),
                    5 => (0..idx.len().saturating_sub(2))
                        .map(|i| {
                            if i % 2 == 0 {
                                [idx[i], idx[i + 1], idx[i + 2]]
                            } else {
                                [idx[i + 1], idx[i], idx[i + 2]]
                            }
                        })
                        .collect(),
                    6 => (1..idx.len().saturating_sub(1)).map(|i| [idx[0], idx[i], idx[i + 1]]).collect(),
                    _ => vec![], // points and lines have no triangles; their bounds still count
                };
            positions.extend(pos.data.chunks_exact(3).map(|c| [c[0], c[1], c[2]]));
            triangles.extend(tri.into_iter().map(|t| [t[0] + offset, t[1] + offset, t[2] + offset]));
        }
        if positions.is_empty() {
            self.mesh_ids.insert(mi, None);
            return Ok(None);
        }
        let id = unique(&mut self.used, &format!("mesh:{base}"));
        self.lines_defs.push(Line::Mesh(Mesh { id: id.clone(), positions, triangles, error: 0.0, ext: None }));
        self.mesh_ids.insert(mi, Some(id.clone()));
        Ok(Some(id))
    }
}

fn acc_count(d: &Doc, a: usize) -> usize {
    d.arr("accessors").get(a).and_then(|x| ju(x, "count")).unwrap_or(0)
}

fn pos_box(a: &Acc) -> Option<[V3; 2]> {
    if a.n != 3 || a.count == 0 {
        return None;
    }
    let mut b = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for p in a.data.chunks_exact(3) {
        for k in 0..3 {
            b[0][k] = b[0][k].min(p[k]);
            b[1][k] = b[1][k].max(p[k]);
        }
    }
    Some(b)
}

/// World to camera from a camera-to-world matrix with its scale taken out.
fn rigid_view(w: &Mat4) -> Option<Mat4> {
    let ax = |i: usize| -> Option<V3> { math::unit([w[i * 4], w[i * 4 + 1], w[i * 4 + 2]]) };
    let (x, y, z) = (ax(0)?, ax(1)?, ax(2)?);
    let t = [w[12], w[13], w[14]];
    Some([
        x[0],
        y[0],
        z[0],
        0.0,
        x[1],
        y[1],
        z[1],
        0.0,
        x[2],
        y[2],
        z[2],
        0.0,
        -math::dot(x, t),
        -math::dot(y, t),
        -math::dot(z, t),
        1.0,
    ])
}

struct LightDef {
    node: usize,
    id: String,
    kind: LightKind,
    intensity: f64,
    color: [f64; 3],
    range: Option<f64>,
}

pub fn record(path: &Path, o: &Options) -> R<Vec<Line>> {
    let doc = Doc::open(path)?;
    run(&doc, path.file_name().and_then(|f| f.to_str()).unwrap_or("scene"), o)
}

pub fn run(d: &Doc, source: &str, o: &Options) -> R<Vec<Line>> {
    let fps = o.fps.unwrap_or(30.0);
    if !(fps > 0.0 && fps <= 1000.0) {
        return Err(format!("--fps {fps} is not between 0 and 1000"));
    }
    let nodes = nodes_of(d)?;
    let play = clips(d, o.animation.as_deref())?;
    let (samplers, channels, anim_end, unread) = animations(d, &nodes, &play)?;
    let mut rec = Rec {
        d,
        nodes,
        used: HashSet::new(),
        notes: BTreeMap::new(),
        lines_defs: vec![],
        mat_ids: HashMap::new(),
        mesh_ids: HashMap::new(),
    };

    let left: Vec<usize> = (0..d.arr("animations").len()).filter(|k| !play.contains(k)).collect();
    if !left.is_empty() {
        rec.note(&format!("only the animation {} is in this film. Left out: {}", listed(d, &play), listed(d, &left)));
    } else if play.len() > 1 {
        rec.note(&format!("{} animations play together: {}", play.len(), listed(d, &play)));
    }
    if unread > 0 {
        rec.note(&format!("{unread} channels of an animation move a colour, a lens, a light or something else that is not read: it stands still in this film"));
    }

    // scene roots
    let scene_i = ju(&d.json, "scene").unwrap_or(0);
    let roots: Vec<usize> = match d.arr("scenes").get(scene_i) {
        Some(s) => s
            .get("nodes")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_u64).map(|x| x as usize).collect())
            .unwrap_or_default(),
        None if d.arr("scenes").is_empty() => (0..rec.nodes.len()).filter(|i| rec.nodes[*i].parent.is_none()).collect(),
        None => return Err(format!("scene {scene_i} does not exist")),
    };
    if let Some(bad) = roots.iter().find(|r| **r >= rec.nodes.len()) {
        return Err(format!("the scene lists node {bad}, which does not exist"));
    }
    let mut order = vec![]; // depth first, parents before children
    let mut stack: Vec<usize> = roots.iter().rev().copied().collect();
    while let Some(n) = stack.pop() {
        order.push(n);
        stack.extend(rec.nodes[n].children.iter().rev());
    }

    // time
    let t0 = o.from.unwrap_or(0.0).max(0.0);
    let t1 = o.to.unwrap_or(anim_end);
    if let Some(to) = o.to {
        if to <= t0 {
            return Err(format!("--to {to} must be above --from {t0}"));
        }
    }
    let span = if t1 - t0 > 1e-9 { t1 - t0 } else { 1.0 / fps };
    let nframes = ((span * fps) - 1e-9).ceil().max(1.0) as usize;
    if nframes > MAX_FRAMES {
        return Err(format!(
            "{nframes} frames at {fps} fps is more than the limit of {MAX_FRAMES}. Use --from, --to or a smaller --fps"
        ));
    }

    // camera
    let want = o.camera.as_deref();
    let cam_node = order.iter().copied().find(|&i| {
        rec.nodes[i].camera.is_some()
            && match want {
                None => true,
                Some(w) => {
                    rec.nodes[i].name.as_deref() == Some(w)
                        || rec.nodes[i]
                            .camera
                            .and_then(|c| d.arr("cameras").get(c))
                            .and_then(|c| c.get("name"))
                            .and_then(Value::as_str)
                            == Some(w)
                }
            }
    });
    if let (Some(w), None) = (want, cam_node) {
        return Err(format!("no camera named {w:?} in the scene"));
    }
    let cam_def = cam_node.and_then(|i| rec.nodes[i].camera).and_then(|c| d.arr("cameras").get(c));
    let aspect_hint = cam_def.and_then(|c| match c.get("type").and_then(Value::as_str) {
        Some("orthographic") => {
            let o = c.get("orthographic")?;
            Some(o.get("xmag")?.as_f64()? / o.get("ymag")?.as_f64()?)
        }
        _ => c.pointer("/perspective/aspectRatio").and_then(Value::as_f64),
    });
    let size = match o.size {
        Some(s) => s,
        None => match aspect_hint.filter(|a: &f64| a.is_finite() && *a > 0.0) {
            Some(a) => [(1080.0 * a).round().max(1.0), 1080.0],
            None => [1920.0, 1080.0],
        },
    };
    let aspect = size[0] / size[1];
    let (cam_id, proj, znear, zfar) = match (cam_node, cam_def) {
        (Some(i), Some(c)) => {
            let id = unique(
                &mut rec.used,
                &rec.nodes[i]
                    .name
                    .clone()
                    .or_else(|| c.get("name").and_then(Value::as_str).map(str::to_string))
                    .unwrap_or_else(|| "camera".into()),
            );
            if c.get("type").and_then(Value::as_str) == Some("orthographic") {
                let og = c.get("orthographic").ok_or("the orthographic camera has no orthographic block")?;
                let g = |k: &str| {
                    og.get(k)
                        .and_then(Value::as_f64)
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| format!("the orthographic camera has no {k}"))
                };
                let (xm, ym, n, f) = (g("xmag")?, g("ymag")?, g("znear")?, g("zfar")?);
                if xm == 0.0 || ym == 0.0 || f <= n {
                    return Err("the orthographic camera has a zero size or zfar not above znear".into());
                }
                (
                    Some(id),
                    Some([
                        1.0 / xm,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        1.0 / ym,
                        0.0,
                        0.0,
                        0.0,
                        0.0,
                        2.0 / (n - f),
                        0.0,
                        0.0,
                        0.0,
                        (f + n) / (n - f),
                        1.0,
                    ]),
                    n,
                    f,
                )
            } else {
                let pg = c.get("perspective").ok_or("the perspective camera has no perspective block")?;
                let yfov = pg
                    .get("yfov")
                    .and_then(Value::as_f64)
                    .filter(|v| *v > 0.0 && *v < std::f64::consts::PI)
                    .ok_or("the perspective camera needs yfov between 0 and pi")?;
                let near = pg
                    .get("znear")
                    .and_then(Value::as_f64)
                    .filter(|v| *v > 0.0)
                    .ok_or("the perspective camera needs znear above 0")?;
                let far = match pg.get("zfar").and_then(Value::as_f64) {
                    Some(f) if f > near => f,
                    Some(_) => return Err("zfar must be above znear".into()),
                    None => {
                        rec.note("the camera has no zfar (infinite): far is written as 1e6");
                        1e6
                    }
                };
                (Some(id), Some(math::perspective(yfov.to_degrees(), aspect, near, far, ClipZ::NegOneOne)), near, far)
            }
        }
        _ => (None, None, 0.1, 100.0),
    };

    // definitions, in the order of the scene
    let mut node_ids: HashMap<usize, String> = HashMap::new();
    let mut want_node: HashSet<usize> = HashSet::new();
    for &i in &order {
        if rec.nodes[i].mesh.is_some() {
            let mut at = Some(i);
            while let Some(a) = at {
                want_node.insert(a);
                at = rec.nodes[a].parent;
            }
        }
    }
    let mut dyn_morph: HashMap<usize, MorphBox> = HashMap::new();
    let mut dyn_skin: HashMap<usize, SkinMesh> = HashMap::new();
    let mut skin_rigs: HashMap<usize, (String, Vec<usize>)> = HashMap::new(); // skin -> rig id, joints in rig order (slots)
    let mut node_defs: Vec<Line> = vec![];
    let mut base_bounds: HashMap<usize, [V3; 2]> = HashMap::new();
    let mut rig_defs: Vec<Line> = vec![];
    let mut ibms: HashMap<usize, Vec<Mat4>> = HashMap::new();
    for &i in &order {
        if !want_node.contains(&i) {
            continue;
        }
        let base = rec.nodes[i].name.clone().unwrap_or_else(|| format!("node{i}"));
        let id = unique(&mut rec.used, &base);
        node_ids.insert(i, id.clone());
        let mut parent = rec.nodes[i].parent;
        while let Some(p) = parent {
            if node_ids.contains_key(&p) {
                break;
            }
            parent = rec.nodes[p].parent;
        }
        let mut def = NodeDef {
            id: id.clone(),
            parent: parent.and_then(|p| node_ids.get(&p).cloned()),
            bounds: None,
            mesh: None,
            material: None,
            solid: Solid::No,
            ext: None,
        };
        if let Some(mi) = rec.nodes[i].mesh {
            let prims = rec.prims(mi);
            let skin = rec.nodes[i].skin;
            let morph = prims.iter().any(|p| p.v.get("targets").is_some());
            let mut bb: Option<[V3; 2]> = None;
            for p in &prims {
                if let Some(b) = rec.prim_box(p, None) {
                    bb = Some(box_union(bb, b));
                }
            }
            def.bounds = bb;
            if let Some(b) = bb {
                base_bounds.insert(i, b);
            }
            if bb.is_none() {
                rec.note("a mesh has no readable positions: its node has no bounds");
            }
            def.material = rec.material(&prims)?;
            if skin.is_none() && !morph {
                let mname = d
                    .arr("meshes")
                    .get(mi)
                    .and_then(|m| m.get("name"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("mesh{mi}"));
                def.mesh = rec.mesh_line(mi, &mname, &prims)?;
            }
            if morph {
                let mut deltas: Vec<V3> = vec![];
                for p in &prims {
                    for (ti, t) in p.v.get("targets").and_then(Value::as_array).into_iter().flatten().enumerate() {
                        let m = match t.get("POSITION").and_then(Value::as_u64).map(|a| d.accessor(a as usize)) {
                            Some(Ok(a)) if a.n == 3 => a.data.chunks_exact(3).fold([0.0f64; 3], |m, c| {
                                [m[0].max(c[0].abs()), m[1].max(c[1].abs()), m[2].max(c[2].abs())]
                            }),
                            _ => {
                                rec.note("a morph target without readable positions counts as no movement");
                                [0.0; 3]
                            }
                        };
                        if deltas.len() <= ti {
                            deltas.push(m);
                        } else {
                            for k in 0..3 {
                                deltas[ti][k] = deltas[ti][k].max(m[k]);
                            }
                        }
                    }
                }
                dyn_morph.insert(i, MorphBox { deltas });
            }
            if let Some(si) = skin {
                let skin_v =
                    d.arr("skins").get(si).ok_or_else(|| format!("nodes[{i}] uses skin {si}, which does not exist"))?;
                if let Some(bb) = bb {
                    let mut exact = None;
                    let total: usize = prims.iter().map(|p| p.attr("POSITION").map_or(0, |a| acc_count(d, a))).sum();
                    if total <= EXACT_SKIN_VERTICES {
                        exact = read_skin_vertices(d, &prims);
                    }
                    if exact.is_none() {
                        rec.note("skinned bounds come from the bone hull (looser than the true bounds)");
                    }
                    dyn_skin.insert(i, SkinMesh { skin: si, exact, bind_box: bb });
                }
                if let std::collections::hash_map::Entry::Vacant(slot) = skin_rigs.entry(si) {
                    let joints: Vec<usize> = skin_v
                        .get("joints")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(Value::as_u64).map(|x| x as usize).collect())
                        .unwrap_or_default();
                    if joints.is_empty() || joints.iter().any(|j| *j >= rec.nodes.len()) {
                        return Err(format!("skins[{si}] has no joints, or a joint that is not a node"));
                    }
                    let ibm: Vec<Mat4> = match ju(skin_v, "inverseBindMatrices") {
                        Some(a) => {
                            let acc = d.accessor(a)?;
                            if acc.n != 16 || acc.count < joints.len() {
                                return Err(format!(
                                    "skins[{si}]: inverseBindMatrices does not hold {} matrices",
                                    joints.len()
                                ));
                            }
                            acc.data
                                .chunks_exact(16)
                                .take(joints.len())
                                .map(|c| <[f64; 16]>::try_from(c).unwrap_or(math::IDENTITY))
                                .collect()
                        }
                        None => vec![math::IDENTITY; joints.len()],
                    };
                    let (rid, rig, slots) = rig_of(&mut rec, si, skin_v, &joints, &ibm, &node_ids)?;
                    rig_defs.push(rig);
                    slot.insert((rid, slots));
                    ibms.insert(si, ibm);
                }
            }
        }
        node_defs.push(Line::Node(def));
    }

    // lights
    let mut lights: Vec<LightDef> = vec![];
    for &i in &order {
        if let Some(li) = rec.nodes[i].light {
            if let Some(l) = d
                .json
                .pointer("/extensions/KHR_lights_punctual/lights")
                .and_then(Value::as_array)
                .and_then(|a| a.get(li))
            {
                let kind = match l.get("type").and_then(Value::as_str) {
                    Some("directional") => LightKind::Directional,
                    Some("spot") => LightKind::Spot,
                    _ => LightKind::Point,
                };
                let base = l
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .or_else(|| rec.nodes[i].name.clone())
                    .unwrap_or_else(|| format!("light{li}"));
                let id = unique(&mut rec.used, &base);
                let c = nums::<3>(l.get("color"), [1.0; 3]).unwrap_or([1.0; 3]);
                lights.push(LightDef {
                    node: i,
                    id,
                    kind,
                    intensity: l.get("intensity").and_then(Value::as_f64).unwrap_or(1.0),
                    color: [srgb_byte(c[0]) / 255.0, srgb_byte(c[1]) / 255.0, srgb_byte(c[2]) / 255.0],
                    range: l.get("range").and_then(Value::as_f64).filter(|r| *r > 0.0),
                });
            }
        }
    }

    // samples
    let mut samples: Vec<Line> = vec![];
    let mut last_node: HashMap<usize, (Mat4, Option<[V3; 2]>)> = HashMap::new();
    let mut last_rig: HashMap<usize, Vec<Mat4>> = HashMap::new();
    let mut last_lights: Option<Vec<(Mat4, f64)>> = None;
    for k in 0..nframes {
        let t = k as f64 / fps;
        let at = t0 + t;
        // local pose
        let mut tr: Vec<(V3, Quat, V3, Vec<f64>)> =
            rec.nodes.iter().map(|n| (n.t, n.r, n.s, n.weights.clone())).collect();
        let mut animated: HashSet<usize> = HashSet::new();
        for c in &channels {
            let v = samplers[c.sampler].eval(at, c.path == Path_::R);
            animated.insert(c.node);
            match c.path {
                Path_::T => tr[c.node].0 = [v[0], v[1], v[2]],
                Path_::R => tr[c.node].1 = [v[0], v[1], v[2], v[3]],
                Path_::S => tr[c.node].2 = [v[0], v[1], v[2]],
                Path_::W => tr[c.node].3 = v,
            }
        }
        let mut world: Vec<Mat4> = vec![math::IDENTITY; rec.nodes.len()];
        for &i in &order {
            let n = &rec.nodes[i];
            let local = match (&n.matrix, animated.contains(&i)) {
                (Some(m), false) => *m,
                _ => compose(tr[i].0, tr[i].1, tr[i].2),
            };
            world[i] = match n.parent {
                Some(p) => math::mul(&world[p], &local),
                None => local,
            };
        }
        let mut st =
            Sample { t, ops: None, camera: None, nodes: None, rigs: None, lights: None, pixels: None, ext: None };
        if let (Some(i), Some(id), Some(proj)) = (cam_node, &cam_id, proj) {
            let view = rigid_view(&world[i]).ok_or("the camera has a zero scale in its world matrix")?;
            st.camera = Some(Camera { id: id.clone(), view, proj, near: znear, far: zfar, lens: None });
        }
        // skin matrices
        let mut jm: HashMap<usize, Vec<Mat4>> = HashMap::new();
        for (si, ibm) in &ibms {
            let joints: Vec<usize> = d.arr("skins")[*si]
                .get("joints")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_u64).map(|x| x as usize).collect())
                .unwrap_or_default();
            jm.insert(*si, joints.iter().zip(ibm).map(|(j, b)| math::mul(&world[*j], b)).collect());
        }
        let mut changed: BTreeMap<String, NodeState> = BTreeMap::new();
        for &i in &order {
            let Some(id) = node_ids.get(&i) else { continue };
            let mut w = world[i];
            let mut bounds = None;
            let mut deformed = false;
            if let Some(sm) = dyn_skin.get(&i) {
                let m = &jm[&sm.skin];
                let mut b = match &sm.exact {
                    Some((pos, infl)) => {
                        let mut acc: Option<[V3; 2]> = None;
                        for (p, ws) in pos.iter().zip(infl) {
                            let mut q = [0.0; 3];
                            for (slot, wt) in ws {
                                let v = math::point(&m[*slot], *p);
                                for c in 0..3 {
                                    q[c] += wt * v[c];
                                }
                            }
                            acc = Some(box_union(acc, [q, q]));
                        }
                        acc.unwrap_or(sm.bind_box)
                    }
                    None => m
                        .iter()
                        .fold(None::<[V3; 2]>, |a, jmat| Some(box_union(a, box_of(jmat, &sm.bind_box))))
                        .unwrap_or(sm.bind_box),
                };
                if let Some(mb) = dyn_morph.get(&i) {
                    b = grow(b, &mb.deltas, &tr[i].3);
                }
                w = math::IDENTITY; // a skinned mesh is placed by its joints, not by its own node
                bounds = Some(b);
                deformed = true;
            } else if let Some(mb) = dyn_morph.get(&i) {
                if let Some(base) = base_bounds.get(&i) {
                    bounds = Some(grow(*base, &mb.deltas, &tr[i].3));
                    deformed = true;
                }
            }
            let key = (w, bounds);
            if last_node.get(&i) != Some(&key) {
                last_node.insert(i, key);
                changed.insert(id.clone(), NodeState { world: w, visible: true, opacity: 1.0, bounds, deformed });
            }
        }
        if !changed.is_empty() {
            st.nodes = Some(changed);
        }
        let mut rigs = BTreeMap::new();
        for (si, (rid, slots)) in &skin_rigs {
            let joints: Vec<usize> = d.arr("skins")[*si]
                .get("joints")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_u64).map(|x| x as usize).collect())
                .unwrap_or_default();
            let ws: Vec<Mat4> = slots.iter().map(|s| world[joints[*s]]).collect();
            if last_rig.get(si) != Some(&ws) {
                last_rig.insert(*si, ws.clone());
                rigs.insert(rid.clone(), ws);
            }
        }
        if !rigs.is_empty() {
            st.rigs = Some(rigs);
        }
        if !lights.is_empty() {
            let key: Vec<(Mat4, f64)> = lights.iter().map(|l| (world[l.node], l.intensity)).collect();
            if last_lights.as_ref() != Some(&key) {
                last_lights = Some(key);
                st.lights = Some(
                    lights
                        .iter()
                        .map(|l| Light {
                            id: l.id.clone(),
                            kind: l.kind,
                            intensity: l.intensity,
                            color: Some(l.color),
                            world: Some(world[l.node]),
                            range: l.range,
                        })
                        .collect(),
                );
            }
        }
        samples.push(Line::Sample(st));
    }

    let mut header = Header {
        format: 1,
        size,
        fps,
        duration: nframes as f64 / fps,
        sampling: Sampling::Frames,
        delta: true,
        cuts: vec![],
        safe: BTreeMap::new(),
        fonts: vec![],
        background: None,
        metres_per_unit: 1.0,
        up: [0.0, 1.0, 0.0],
        clip_z: proj.map(|_| ClipZ::NegOneOne),
        depth_bits: None,
        recorder: Some(concat!(film_core::name!(), " gltf").into()),
        source: Some(source.to_string()),
        ext: None,
    };
    if !rec.notes.is_empty() {
        header.ext = Some(
            serde_json::json!({ "recorder_notes": rec.notes.iter().map(|(t, n)| format!("{t} ({n} times)")).collect::<Vec<_>>() }),
        );
    }
    let mut out = vec![Line::Header(header)];
    out.append(&mut rec.lines_defs);
    out.append(&mut rig_defs);
    out.append(&mut node_defs);
    let n = samples.len();
    out.append(&mut samples);
    out.push(Line::End(End { samples: n }));
    Ok(out)
}

fn grow(b: [V3; 2], deltas: &[V3], weights: &[f64]) -> [V3; 2] {
    let mut g = [0.0; 3];
    for (i, m) in deltas.iter().enumerate() {
        let w = weights.get(i).copied().unwrap_or(0.0).abs();
        for k in 0..3 {
            g[k] += w * m[k];
        }
    }
    [[b[0][0] - g[0], b[0][1] - g[1], b[0][2] - g[2]], [b[1][0] + g[0], b[1][1] + g[1], b[1][2] + g[2]]]
}

/// Bind positions and the four-or-more (joint slot, weight) pairs of each vertex, for every primitive of a skinned mesh.
fn read_skin_vertices(d: &Doc, prims: &[Prim]) -> Option<SkinVertices> {
    let (mut pos, mut infl) = (vec![], vec![]);
    for p in prims {
        let pa = d.accessor(p.attr("POSITION")?).ok()?;
        if pa.n != 3 {
            return None;
        }
        let mut sets = vec![];
        for s in 0..4 {
            match (p.attr(&format!("JOINTS_{s}")), p.attr(&format!("WEIGHTS_{s}"))) {
                (Some(j), Some(w)) => sets.push((d.accessor(j).ok()?, d.accessor(w).ok()?)),
                _ => break,
            }
        }
        if sets.is_empty()
            || sets.iter().any(|(j, w)| j.count != pa.count || w.count != pa.count || j.n != 4 || w.n != 4)
        {
            return None;
        }
        for v in 0..pa.count {
            pos.push([pa.data[v * 3], pa.data[v * 3 + 1], pa.data[v * 3 + 2]]);
            let mut e = vec![];
            for (j, w) in &sets {
                for c in 0..4 {
                    let wt = w.data[v * 4 + c];
                    if wt > 0.0 {
                        e.push((j.data[v * 4 + c] as usize, wt));
                    }
                }
            }
            infl.push(e);
        }
    }
    Some((pos, infl))
}

/// The rig line of a skin, and the joint slots in rig order (parents before children).
fn rig_of(
    rec: &mut Rec,
    si: usize,
    skin: &Value,
    joints: &[usize],
    ibm: &[Mat4],
    node_ids: &HashMap<usize, String>,
) -> R<(String, Line, Vec<usize>)> {
    let _ = node_ids;
    let slot_of: HashMap<usize, usize> = joints.iter().enumerate().map(|(s, n)| (*n, s)).collect();
    let parent_slot = |n: usize, nodes: &[N]| -> Option<usize> {
        let mut at = nodes[n].parent;
        while let Some(p) = at {
            if let Some(s) = slot_of.get(&p) {
                return Some(*s);
            }
            at = nodes[p].parent;
        }
        None
    };
    let mut order: Vec<usize> = vec![];
    let mut placed = vec![false; joints.len()];
    fn place(
        s: usize,
        joints: &[usize],
        nodes: &[N],
        placed: &mut Vec<bool>,
        order: &mut Vec<usize>,
        pf: &dyn Fn(usize, &[N]) -> Option<usize>,
    ) {
        if placed[s] {
            return;
        }
        placed[s] = true; // set first: a loop cannot recurse forever (loops are refused when the nodes are read)
        if let Some(p) = pf(joints[s], nodes) {
            place(p, joints, nodes, placed, order, pf);
        }
        order.push(s);
    }
    for s in 0..joints.len() {
        place(s, joints, &rec.nodes, &mut placed, &mut order, &parent_slot);
    }
    let pos_in_rig: HashMap<usize, usize> = order.iter().enumerate().map(|(i, s)| (*s, i)).collect();
    let bind = |s: usize| math::inverse(&ibm[s]).unwrap_or(math::IDENTITY);
    let mut names: HashSet<String> = HashSet::new();
    let mut out = vec![];
    for &s in &order {
        let node = joints[s];
        let base = rec.nodes[node].name.clone().unwrap_or_else(|| format!("joint{s}"));
        let name = unique(&mut names, &base);
        let (parent, rest) = match parent_slot(node, &rec.nodes) {
            Some(p) => (Some(pos_in_rig[&p]), math::mul(&bind_inv(&ibm[p]), &bind(s))),
            None => (None, bind(s)),
        };
        out.push(Joint { name, parent, rest, limit: None });
    }
    let base = skin.get("name").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("skin{si}"));
    let rid = unique(&mut rec.used, &base);
    Ok((rid.clone(), Line::Rig(Rig { id: rid, rigid: false, joints: out, ext: None }), order))
}
fn bind_inv(m: &Mat4) -> Mat4 {
    math::inverse(m).unwrap_or(math::IDENTITY)
}
