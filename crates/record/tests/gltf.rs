//! glTF and GLB reader: known-good and known-bad files made in the test, and properties against independent formulas.
use film_core::film::Film;
use film_core::model::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use video2proof_record::{gltf, Options};

// ---------- a tiny GLB maker ----------
#[derive(Default)]
struct Bld {
    bin: Vec<u8>,
    views: Vec<Value>,
    accs: Vec<Value>,
}
impl Bld {
    fn raw(&mut self, bytes: &[u8], stride: Option<usize>) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let off = self.bin.len();
        self.bin.extend_from_slice(bytes);
        let mut v = json!({"buffer": 0, "byteOffset": off, "byteLength": bytes.len()});
        if let Some(s) = stride {
            v["byteStride"] = json!(s);
        }
        self.views.push(v);
        self.views.len() - 1
    }
    fn f32s(&mut self, data: &[f32], ty: &str, n: usize, bounds: bool) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|f| f.to_le_bytes()).collect();
        let bv = self.raw(&bytes, None);
        let mut a = json!({"bufferView": bv, "componentType": 5126, "count": data.len() / n, "type": ty});
        if bounds {
            let mut mn = vec![f32::INFINITY; n];
            let mut mx = vec![f32::NEG_INFINITY; n];
            for c in data.chunks(n) {
                for k in 0..n {
                    mn[k] = mn[k].min(c[k]);
                    mx[k] = mx[k].max(c[k]);
                }
            }
            a["min"] = json!(mn);
            a["max"] = json!(mx);
        }
        self.accs.push(a);
        self.accs.len() - 1
    }
    fn u16s(&mut self, data: &[u16], ty: &str, n: usize) -> usize {
        let bytes: Vec<u8> = data.iter().flat_map(|f| f.to_le_bytes()).collect();
        let bv = self.raw(&bytes, None);
        self.accs.push(json!({"bufferView": bv, "componentType": 5123, "count": data.len() / n, "type": ty}));
        self.accs.len() - 1
    }
    fn finish(mut self, mut doc: Value) -> Vec<u8> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        doc["asset"] = json!({"version": "2.0"});
        doc["buffers"] = json!([{"byteLength": self.bin.len()}]);
        doc["bufferViews"] = json!(self.views);
        doc["accessors"] = json!(self.accs);
        glb(&doc.to_string(), &self.bin)
    }
}
fn glb(json: &str, bin: &[u8]) -> Vec<u8> {
    let mut j = json.as_bytes().to_vec();
    while !j.len().is_multiple_of(4) {
        j.push(b' ');
    }
    let total = 12 + 8 + j.len() + 8 + bin.len();
    let mut o = Vec::new();
    o.extend_from_slice(b"glTF");
    o.extend_from_slice(&2u32.to_le_bytes());
    o.extend_from_slice(&(total as u32).to_le_bytes());
    o.extend_from_slice(&(j.len() as u32).to_le_bytes());
    o.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    o.extend_from_slice(&j);
    o.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    o.extend_from_slice(&0x004E4942u32.to_le_bytes());
    o.extend_from_slice(bin);
    o
}
fn tmpdir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("film-rec-{name}"));
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn write_file(name: &str, bytes: &[u8]) -> PathBuf {
    let p = tmpdir(name).join("scene.glb");
    std::fs::write(&p, bytes).unwrap();
    p
}
fn rec(bytes: &[u8], name: &str, o: &Options) -> Result<Vec<Line>, String> {
    video2proof_record::record(&write_file(name, bytes), o)
}
fn ok(bytes: &[u8], name: &str, o: &Options) -> Vec<Line> {
    let lines = rec(bytes, name, o).unwrap_or_else(|e| panic!("{name}: {e}"));
    Film::from_lines(lines.clone())
        .unwrap_or_else(|e| panic!("{name}: the reader refuses what the recorder wrote: {e:?}"));
    lines
}
fn samples(l: &[Line]) -> Vec<&Sample> {
    l.iter().filter_map(|x| if let Line::Sample(s) = x { Some(s) } else { None }).collect()
}
fn opts(fps: f64) -> Options {
    Options { fps: Some(fps), ..Default::default() }
}
const CUBE_P: [f32; 24] =
    [-1., -1., -1., 1., -1., -1., -1., 1., -1., 1., 1., -1., -1., -1., 1., 1., -1., 1., -1., 1., 1., 1., 1., 1.];
const CUBE_I: [u16; 36] =
    [0, 2, 3, 0, 3, 1, 4, 5, 7, 4, 7, 6, 0, 1, 5, 0, 5, 4, 2, 6, 7, 2, 7, 3, 0, 4, 6, 0, 6, 2, 1, 3, 7, 1, 7, 5];

/// a cube node with an animation of the given path; returns the file bytes
fn cube_with(path: &str, times: &[f32], vals: &[f32], n: usize, interp: &str) -> Vec<u8> {
    let mut b = Bld::default();
    let p = b.f32s(&CUBE_P, "VEC3", 3, true);
    let i = b.u16s(&CUBE_I, "SCALAR", 1);
    let t = b.f32s(times, "SCALAR", 1, false);
    let v = b.f32s(vals, if n == 3 { "VEC3" } else { "VEC4" }, n, false);
    b.finish(json!({
        "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "cube", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": p}, "indices": i, "material": 0}]}],
        "materials": [{"name": "clay", "pbrMetallicRoughness": {"baseColorFactor": [0.8, 0.2, 0.1, 1.0]}}],
        "animations": [{"samplers": [{"input": t, "output": v, "interpolation": interp}], "channels": [{"sampler": 0, "target": {"node": 0, "path": path}}]}]
    }))
}

#[test]
fn good_linear_translation_is_sampled_at_each_frame_and_delta_hides_what_does_not_move() {
    let f = cube_with("translation", &[0.0, 1.0], &[0., 0., 0., 4., 0., 0.], 3, "LINEAR");
    let l = ok(&f, "lin", &opts(10.0));
    let Line::Header(h) = &l[0] else { panic!() };
    assert_eq!((h.fps, h.sampling, h.delta, h.source.as_deref()), (10.0, Sampling::Frames, true, Some("scene.glb")));
    assert!((h.duration - 1.0).abs() < 1e-12);
    let s = samples(&l);
    assert_eq!(s.len(), 10);
    for (k, smp) in s.iter().enumerate() {
        let w = smp.nodes.as_ref().unwrap()["cube"].world;
        assert!((w[12] - 0.4 * k as f64).abs() < 1e-9, "frame {k}: x = {}", w[12]);
    }
    let node = l.iter().find_map(|x| if let Line::Node(n) = x { Some(n) } else { None }).unwrap();
    assert_eq!(node.bounds, Some([[-1.0; 3], [1.0; 3]]));
    assert!(node.mesh.is_some() && node.material.is_some());
    let m = l.iter().find_map(|x| if let Line::Material(m) = x { Some(m) } else { None }).unwrap();
    assert_eq!(m.color.unwrap()[..3], [231.0, 124.0, 89.0]); // linear 0.8, 0.2, 0.1 in sRGB
}

#[test]
fn good_no_animation_is_one_frame_and_a_static_node_is_written_once() {
    let mut b = Bld::default();
    let p = b.f32s(&CUBE_P, "VEC3", 3, true);
    let f = b.finish(json!({"nodes": [{"mesh": 0, "translation": [1, 2, 3]}], "meshes": [{"primitives": [{"attributes": {"POSITION": p}}]}]}));
    let l = ok(&f, "static", &opts(24.0));
    assert_eq!(samples(&l).len(), 1);
    let w = samples(&l)[0].nodes.as_ref().unwrap()["node0"].world;
    assert_eq!(&w[12..15], &[1.0, 2.0, 3.0]);
    // asking for two seconds of a still scene: the second frame onward repeats nothing
    let l2 = ok(&f, "static2", &Options { fps: Some(10.0), to: Some(0.5), ..Default::default() });
    let s = samples(&l2);
    assert_eq!(s.len(), 5);
    assert!(s[0].nodes.is_some() && s[1..].iter().all(|x| x.nodes.is_none()));
}

#[test]
fn good_rotation_slerp_has_constant_angular_speed_property() {
    // rotation about Z from 0 to theta: at u the matrix is a turn of u * theta
    let mut seed = 7u64;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / (1u64 << 31) as f64
    };
    for case in 0..60 {
        let theta = 0.1 + rnd() * 3.0; // below pi: the short way
        let (s, c) = ((theta / 2.0).sin() as f32, (theta / 2.0).cos() as f32);
        let dur = 1.0 + rnd() as f32;
        let f = cube_with("rotation", &[0.0, dur], &[0., 0., 0., 1., 0., 0., s, c], 4, "LINEAR");
        let l = ok(&f, &format!("rot{case}"), &opts(8.0));
        let mut w = [0.0; 16];
        for (k, smp) in samples(&l).iter().enumerate() {
            let t = k as f64 / 8.0;
            let u = (t / dur as f64).min(1.0);
            let a = theta * u;
            // the first sample lists the node; later ones list it only when it changed
            if let Some(n) = &smp.nodes {
                w = n["cube"].world;
            }
            assert!(
                (w[0] - a.cos()).abs() < 2e-6 && (w[1] - a.sin()).abs() < 2e-6,
                "case {case} frame {k}: angle {a}, got {} {}",
                w[0],
                w[1]
            );
        }
    }
}

#[test]
fn good_step_holds_and_cubic_spline_matches_an_independent_hermite_property() {
    let f = cube_with("translation", &[0.0, 0.5, 1.0], &[0., 0., 0., 1., 0., 0., 2., 0., 0.], 3, "STEP");
    let l = ok(&f, "step", &opts(10.0));
    let xs: Vec<Option<f64>> = samples(&l).iter().map(|s| s.nodes.as_ref().map(|n| n["cube"].world[12])).collect();
    assert_eq!(&xs[0..6], &[Some(0.0), None, None, None, None, Some(1.0)], "a held value is not written again");
    // cubic: random keys, tangents and times against the formula written out in the test
    let mut seed = 99u64;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / (1u64 << 31) as f64
    };
    for case in 0..40 {
        let n = 2 + (rnd() * 3.0) as usize;
        let mut times = vec![0f32];
        for _ in 1..n {
            times.push(times.last().unwrap() + 0.3 + rnd() as f32);
        }
        let mut vals = vec![]; // in tangent, value, out tangent, x only
        for _ in 0..n {
            for _ in 0..3 {
                vals.extend([(rnd() * 4.0 - 2.0) as f32, 0.0, 0.0]);
            }
        }
        let f = cube_with("translation", &times, &vals, 3, "CUBICSPLINE");
        let l = ok(&f, &format!("cub{case}"), &opts(20.0));
        for (k, smp) in samples(&l).iter().enumerate() {
            let t = k as f64 / 20.0;
            let ts: Vec<f64> = times.iter().map(|x| *x as f64).collect();
            let got = match &smp.nodes {
                Some(m) => m["cube"].world[12],
                None => continue,
            };
            let want = if t >= *ts.last().unwrap() {
                vals[(n - 1) * 9 + 3] as f64
            } else {
                let i = ts.iter().rposition(|x| *x <= t).unwrap();
                let (t0, t1) = (ts[i], ts[i + 1]);
                let (dt, s) = (t1 - t0, (t - t0) / (t1 - t0));
                let v = |key: usize, part: usize| vals[key * 9 + part * 3] as f64;
                (2.0 * s.powi(3) - 3.0 * s * s + 1.0) * v(i, 1)
                    + (s.powi(3) - 2.0 * s * s + s) * dt * v(i, 2)
                    + (-2.0 * s.powi(3) + 3.0 * s * s) * v(i + 1, 1)
                    + (s.powi(3) - s * s) * dt * v(i + 1, 0)
            };
            assert!((got - want).abs() < 1e-5, "case {case} t {t}: {got} vs {want}");
        }
    }
}

#[test]
fn good_camera_gives_view_proj_near_and_the_header_clip_z() {
    let b = Bld::default();
    let f = b.finish(json!({
        "scene": 0, "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "cam", "camera": 0, "translation": [0, 1, 8], "rotation": [0, 0, 0, 1]}],
        "cameras": [{"type": "perspective", "perspective": {"yfov": 0.8, "znear": 0.1, "zfar": 50, "aspectRatio": 2.0}}]
    }));
    let l = ok(&f, "cam", &opts(10.0));
    let Line::Header(h) = &l[0] else { panic!() };
    assert_eq!(h.size, [2160.0, 1080.0]);
    assert_eq!(h.clip_z, Some(ClipZ::NegOneOne));
    let c = samples(&l)[0].camera.as_ref().unwrap();
    assert_eq!(&c.view[12..15], &[0.0, -1.0, -8.0]);
    assert!((film_core::math::near_of(&c.proj, ClipZ::NegOneOne) - 0.1).abs() < 1e-9);
}

#[test]
fn good_orthographic_camera_and_infinite_far_are_written_without_guessing() {
    let b = Bld::default();
    let f = b.finish(json!({"nodes": [{"name": "ortho", "camera": 0}, {"name": "persp", "camera": 1}], "scenes": [{"nodes": [0, 1]}],
        "cameras": [{"type": "orthographic", "orthographic": {"xmag": 4, "ymag": 2, "znear": 0.5, "zfar": 20}}, {"type": "perspective", "perspective": {"yfov": 1.0, "znear": 0.2}}]}));
    let l = ok(&f, "ortho", &opts(10.0));
    let c = samples(&l)[0].camera.as_ref().unwrap();
    assert!((c.proj[0] - 0.25).abs() < 1e-12 && (c.near - 0.5).abs() < 1e-12);
    let l = ok(&f, "inf", &Options { camera: Some("persp".into()), ..opts(10.0) });
    let c = samples(&l)[0].camera.as_ref().unwrap();
    assert!((c.near - 0.2).abs() < 1e-12 && c.far == 1e6);
    let Line::Header(h) = &l[0] else { panic!() };
    assert!(h.ext.as_ref().unwrap().to_string().contains("no zfar"));
    assert!(rec(&f, "nocam", &Options { camera: Some("nope".into()), ..opts(10.0) })
        .unwrap_err()
        .contains("no camera named"));
}

#[test]
fn good_accessors_decode_every_component_type_stride_normalisation_and_sparse() {
    let mut b = Bld::default();
    // interleaved: [i8 x2 pad2] stride 4, normalized
    let bv = b.raw(&[127, 128, 0, 0, 0, 127, 0, 0], Some(4));
    b.accs.push(json!({"bufferView": bv, "componentType": 5120, "normalized": true, "count": 2, "type": "VEC2"}));
    let bv2 = b.raw(&[255, 255, 0, 0, 1, 0], None);
    b.accs.push(json!({"bufferView": bv2, "componentType": 5123, "normalized": true, "count": 3, "type": "SCALAR"}));
    // sparse over absent bufferView: 4 floats, index 2 set to 9.5
    let ib = b.raw(&[2, 0], None);
    let vb = b.raw(&9.5f32.to_le_bytes(), None);
    b.accs.push(json!({"componentType": 5126, "count": 4, "type": "SCALAR", "sparse": {"count": 1, "indices": {"bufferView": ib, "componentType": 5123}, "values": {"bufferView": vb}}}));
    let ub = b.raw(&70000u32.to_le_bytes(), None);
    b.accs.push(json!({"bufferView": ub, "componentType": 5125, "count": 1, "type": "SCALAR"}));
    let bytes = b.finish(json!({}));
    let p = write_file("acc", &bytes);
    let d = gltf::Doc::open(&p).unwrap();
    assert_eq!(d.accessor(0).unwrap().data, vec![1.0, -1.0, 0.0, 1.0]); // -128 clamps to -1
    assert_eq!(d.accessor(1).unwrap().data, vec![1.0, 0.0, 1.0 / 65535.0]);
    assert_eq!(d.accessor(2).unwrap().data, vec![0.0, 0.0, 9.5, 0.0]);
    assert_eq!(d.accessor(3).unwrap().data, vec![70000.0]);
}

#[test]
fn bad_files_are_refused_with_a_message_that_says_what_is_wrong() {
    let good = cube_with("translation", &[0.0, 1.0], &[0., 0., 0., 1., 0., 0.], 3, "LINEAR");
    let e = rec(&good[..good.len() - 40], "cut", &opts(10.0)).unwrap_err();
    assert!(e.contains("cut off"), "{e}");
    let e = rec(b"glTF\x01\0\0\0\x0c\0\0\0", "ver", &opts(10.0)).unwrap_err();
    assert!(e.contains("version 1"), "{e}");
    let e = rec(b"{ not json", "json", &opts(10.0)).unwrap_err();
    assert!(e.contains("not valid"), "{e}");
    let e = rec(br#"{"asset":{"version":"1.0"}}"#, "v1", &opts(10.0)).unwrap_err();
    assert!(e.contains("2.x"), "{e}");
    // key times that do not rise
    let f = cube_with("translation", &[0.0, 0.0], &[0., 0., 0., 1., 0., 0.], 3, "LINEAR");
    assert!(rec(&f, "times", &opts(10.0)).unwrap_err().contains("do not rise"));
    // an index past the vertices
    let mut b = Bld::default();
    let p = b.f32s(&CUBE_P, "VEC3", 3, true);
    let i = b.u16s(&[0, 1, 99], "SCALAR", 1);
    let f = b.finish(
        json!({"nodes": [{"mesh": 0}], "meshes": [{"primitives": [{"attributes": {"POSITION": p}, "indices": i}]}]}),
    );
    assert!(rec(&f, "idx", &opts(10.0)).unwrap_err().contains("past the"));
    // an accessor that does not fit its view
    let mut b = Bld::default();
    let bv = b.raw(&[0; 8], None);
    b.accs.push(json!({"bufferView": bv, "componentType": 5126, "count": 100, "type": "VEC3"}));
    let f = b.finish(json!({"nodes": [{"mesh": 0}], "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}]}));
    assert!(rec(&f, "fit", &opts(10.0)).unwrap_err().contains("do not fit"));
    // an offset below 0, and more elements than any file holds
    for (name, acc, view, say) in [
        ("neg", json!({"byteOffset": -4, "count": 1}), json!({}), "from 0 up"),
        ("negview", json!({"count": 1}), json!({"byteOffset": -8}), "from 0 up"),
        ("huge", json!({"count": 4_000_000_000u64}), json!({}), "do not fit"),
    ] {
        let mut a = json!({"bufferView": 0, "componentType": 5126, "type": "VEC3"});
        let mut v = json!({"buffer": 0, "byteLength": 16});
        a.as_object_mut().unwrap().extend(acc.as_object().unwrap().clone());
        v.as_object_mut().unwrap().extend(view.as_object().unwrap().clone());
        let doc = json!({"asset": {"version": "2.0"}, "nodes": [{"mesh": 0}], "accessors": [a], "bufferViews": [v],
            "buffers": [{"uri": "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAA==", "byteLength": 16}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}]});
        let e = rec(doc.to_string().as_bytes(), name, &opts(10.0)).expect_err(name);
        assert!(e.contains(say), "{name}: {e}");
    }
    // a loop of parents and two parents
    let e = rec(br#"{"asset":{"version":"2.0"},"nodes":[{"children":[1]},{"children":[0]}]}"#, "loop", &opts(10.0))
        .unwrap_err();
    assert!(e.contains("loop"), "{e}");
}

#[test]
fn bad_buffer_uris_that_leave_the_folder_or_name_an_address_are_never_opened() {
    for (case, uri) in [
        "../secret.bin",
        "/etc/passwd",
        "http://example.com/a.bin",
        "file:///etc/passwd",
        "a/../../b.bin",
        "%2e%2e/x.bin",
        "C:\\x.bin",
    ]
    .iter()
    .enumerate()
    {
        let text = json!({"asset": {"version": "2.0"}, "buffers": [{"uri": uri, "byteLength": 4}]}).to_string();
        let d = tmpdir(&format!("uri{case}"));
        let p = d.join("a.gltf");
        std::fs::write(&p, text).unwrap();
        let e = video2proof_record::record(&p, &opts(10.0)).unwrap_err();
        assert!(e.contains("leaves the folder"), "{uri}: {e}");
    }
    // a link inside the folder that points outside is refused too
    let d = tmpdir("link");
    let outside = tmpdir("link-outside");
    std::fs::write(outside.join("x.bin"), [0u8; 4]).unwrap();
    #[cfg(unix)]
    {
        let _ = std::os::unix::fs::symlink(outside.join("x.bin"), d.join("x.bin"));
        let p = d.join("a.gltf");
        std::fs::write(
            &p,
            json!({"asset": {"version": "2.0"}, "buffers": [{"uri": "x.bin", "byteLength": 4}]}).to_string(),
        )
        .unwrap();
        assert!(video2proof_record::record(&p, &opts(10.0)).unwrap_err().contains("leaves the folder"));
    }
}

#[test]
fn good_masked_and_glassy_materials_are_not_written_as_plain_ones() {
    for (extra, holes, through) in [
        (json!({}), false, false),
        (json!({"alphaMode": "MASK", "alphaCutoff": 0.5}), true, false),
        (json!({"extensions": {"KHR_materials_transmission": {"transmissionFactor": 0.9}}}), false, true),
    ] {
        let mut b = Bld::default();
        let p = b.f32s(&CUBE_P, "VEC3", 3, true);
        let f = b.finish(json!({"nodes": [{"mesh": 0}], "materials": [extra],
            "meshes": [{"primitives": [{"attributes": {"POSITION": p}, "material": 0}]}]}));
        let l = ok(&f, "mask", &opts(10.0));
        let m = l.iter().find_map(|x| if let Line::Material(m) = x { Some(m) } else { None }).unwrap();
        assert_eq!((m.holes, m.transparent), (holes, through));
    }
}

#[test]
fn good_side_buffer_and_data_uri_are_read_and_a_missing_texture_file_is_said() {
    let dir = tmpdir("side");
    let mut bin = vec![];
    for f in CUBE_P {
        bin.extend(f.to_le_bytes());
    }
    std::fs::write(dir.join("geo.bin"), &bin).unwrap();
    std::fs::write(dir.join("here.png"), [1u8, 2, 3]).unwrap();
    let doc = json!({
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}],
        "buffers": [{"uri": "geo.bin", "byteLength": bin.len()}],
        "bufferViews": [{"buffer": 0, "byteLength": bin.len()}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 8, "type": "VEC3", "min": [-1, -1, -1], "max": [1, 1, 1]}],
        "nodes": [{"name": "box", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "material": 0}]}],
        "materials": [{"name": "m", "emissiveFactor": [1, 0, 0], "alphaMode": "BLEND", "extensions": {"KHR_materials_unlit": {}},
            "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}, "metallicRoughnessTexture": {"index": 1}}}],
        "textures": [{"source": 0}, {"source": 1}],
        "images": [{"uri": "here.png"}, {"uri": "missing%20one.png?v=2"}]
    });
    let p = dir.join("a.gltf");
    std::fs::write(&p, doc.to_string()).unwrap();
    let l = video2proof_record::record(&p, &opts(10.0)).unwrap();
    Film::from_lines(l.clone()).unwrap();
    let m = l.iter().find_map(|x| if let Line::Material(m) = x { Some(m) } else { None }).unwrap();
    assert!(!m.lit && m.emissive && m.transparent);
    assert_eq!(
        m.textures,
        vec![
            Texture { slot: "baseColorTexture".into(), name: "here.png".into(), loaded: true },
            Texture { slot: "metallicRoughnessTexture".into(), name: "missing one.png".into(), loaded: false }
        ]
    );
    // the same buffer as a data URI
    let b64: String = {
        const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for c in bin.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for k in 0..4 {
                if k <= c.len() {
                    s.push(T[((n >> (18 - 6 * k)) & 63) as usize] as char)
                } else {
                    s.push('=')
                }
            }
        }
        s
    };
    let mut doc2 = doc.clone();
    doc2["buffers"] = json!([{"uri": format!("data:application/octet-stream;base64,{b64}"), "byteLength": bin.len()}]);
    let p2 = dir.join("b.gltf");
    std::fs::write(&p2, doc2.to_string()).unwrap();
    let l2 = video2proof_record::record(&p2, &opts(10.0)).unwrap();
    let mesh = |l: &[Line]| l.iter().find_map(|x| if let Line::Mesh(m) = x { Some(m.positions.clone()) } else { None });
    assert_eq!(mesh(&l), mesh(&l2));
    assert_eq!(mesh(&l).unwrap().len(), 8);
}

#[test]
fn good_skin_bounds_follow_the_pose_exactly_and_the_rig_lists_parents_first() {
    // two joints: j0 at the origin, j1 a child at y = 1. Four vertices: two on j0, two on j1. j1 turns about z.
    let mut b = Bld::default();
    let pos: [f32; 12] = [-0.5, 0., 0., 0.5, 0., 0., -0.5, 1., 0., 0.5, 1., 0.];
    let p = b.f32s(&pos, "VEC3", 3, true);
    // vertices 0 and 1 follow the hip (slot 1 of the skin), vertices 2 and 3 the head (slot 0)
    let joints = b.u16s(&[1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], "VEC4", 4);
    let weights = b.f32s(&[1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.], "VEC4", 4, false);
    let ibm = b.f32s(
        &[
            1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., -1., 0., 1., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0.,
            1., 0., 0., 0., 0., 1.,
        ],
        "MAT4",
        16,
        false,
    );
    let t = b.f32s(&[0.0, 1.0], "SCALAR", 1, false);
    let theta = std::f64::consts::FRAC_PI_2;
    let r = b.f32s(&[0., 0., 0., 1., 0., 0., (theta / 2.0).sin() as f32, (theta / 2.0).cos() as f32], "VEC4", 4, false);
    let f = b.finish(json!({
        "scene": 0, "scenes": [{"nodes": [0, 2]}],
        "nodes": [{"name": "hip", "children": [1]}, {"name": "head", "translation": [0, 1, 0]}, {"name": "worm", "mesh": 0, "skin": 0}],
        "skins": [{"name": "body", "joints": [1, 0], "inverseBindMatrices": ibm}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": p, "JOINTS_0": joints, "WEIGHTS_0": weights}}]}],
        "animations": [{"samplers": [{"input": t, "output": r, "interpolation": "LINEAR"}], "channels": [{"sampler": 0, "target": {"node": 1, "path": "rotation"}}]}]
    }));
    // note: the joints are listed [1, 0] so that the child comes first in the skin
    let l = ok(&f, "skin", &opts(4.0));
    let rig = l.iter().find_map(|x| if let Line::Rig(r) = x { Some(r) } else { None }).unwrap();
    assert_eq!(rig.id, "body");
    assert_eq!(rig.joints.iter().map(|j| j.name.as_str()).collect::<Vec<_>>(), ["hip", "head"], "parents first");
    assert_eq!(rig.joints[1].parent, Some(0));
    assert!((rig.joints[1].rest[13] - 1.0).abs() < 1e-9, "head rests one unit above the hip");
    // the mesh of a skinned node is not written as a fixed mesh
    let node = l
        .iter()
        .find_map(|x| {
            if let Line::Node(n) = x {
                if n.id == "worm" {
                    Some(n)
                } else {
                    None
                }
            } else {
                None
            }
        })
        .unwrap();
    assert!(node.mesh.is_none());
    let s = samples(&l);
    for (k, smp) in s.iter().enumerate() {
        let a = theta * (k as f64 / 4.0).min(1.0);
        let st = &smp.nodes.as_ref().unwrap()["worm"];
        assert!(st.deformed);
        assert_eq!(st.world, film_core::math::IDENTITY);
        // brute force: the two head vertices turn about the head joint at (0, 1, 0)
        let rot = |x: f64| [x * a.cos(), 1.0 + x * a.sin()]; // (x, 0) relative to the head joint turned by a
        let pts = [[-0.5, 0.0], [0.5, 0.0], rot(-0.5), rot(0.5)];
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in pts {
            for c in 0..2 {
                lo[c] = lo[c].min(p[c]);
                hi[c] = hi[c].max(p[c]);
            }
        }
        let b = st.bounds.unwrap();
        for c in 0..2 {
            assert!(
                (b[0][c] - lo[c]).abs() < 1e-5 && (b[1][c] - hi[c]).abs() < 1e-5,
                "frame {k} axis {c}: {:?} vs {lo:?} {hi:?}",
                b
            );
        }
    }
    // the joint worlds are written in rig order: the head after the hip, turned by the animation
    let r1 = &s[2].rigs.as_ref().unwrap()["body"];
    let a = theta * 0.5;
    assert!(
        r1.len() == 2
            && r1[1][12].abs() < 1e-9
            && (r1[1][13] - 1.0).abs() < 1e-9
            && (r1[1][0] - a.cos()).abs() < 1e-5
            && (r1[1][1] - a.sin()).abs() < 1e-5,
        "{:?}",
        r1[1]
    );
}

#[test]
fn good_morph_weights_widen_the_bounds_by_the_sum_of_abs_weight_times_the_largest_offset() {
    let mut b = Bld::default();
    let p = b.f32s(&CUBE_P, "VEC3", 3, true);
    let mut d1 = [0f32; 24];
    d1[0] = 0.5;
    d1[4] = -0.25;
    let mut d2 = [0f32; 24];
    d2[2] = 2.0;
    let t1 = b.f32s(&d1, "VEC3", 3, false);
    let t2 = b.f32s(&d2, "VEC3", 3, false);
    let t = b.f32s(&[0.0, 1.0], "SCALAR", 1, false);
    let w = b.f32s(&[0., 0., 1., -0.5], "SCALAR", 1, false);
    let f = b.finish(json!({
        "nodes": [{"name": "blob", "mesh": 0}], "scenes": [{"nodes": [0]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": p}, "targets": [{"POSITION": t1}, {"POSITION": t2}]}], "weights": [0, 0]}],
        "animations": [{"samplers": [{"input": t, "output": w, "interpolation": "LINEAR"}], "channels": [{"sampler": 0, "target": {"node": 0, "path": "weights"}}]}]
    }));
    let l = ok(&f, "morph", &opts(2.0));
    let s = samples(&l);
    let b1 = s[1].nodes.as_ref().unwrap()["blob"].bounds.unwrap();
    // at t = 0.5 the weights are 0.5 and -0.25
    assert!(
        (b1[1][0] - (1.0 + 0.5 * 0.5)).abs() < 1e-6
            && (b1[1][2] - (1.0 + 0.25 * 2.0)).abs() < 1e-6
            && (b1[0][1] - (-1.0 - 0.5 * 0.25)).abs() < 1e-6,
        "{b1:?}"
    );
    assert!(s[1].nodes.as_ref().unwrap()["blob"].deformed);
    let node = l.iter().find_map(|x| if let Line::Node(n) = x { Some(n) } else { None }).unwrap();
    assert!(node.mesh.is_none(), "a morphing mesh is not a fixed mesh");
}

#[test]
fn good_lights_and_a_big_mesh_budget() {
    let mut b = Bld::default();
    let big: Vec<f32> = (0..(gltf::VERTEX_BUDGET + 3) * 3).map(|i| (i % 7) as f32).collect();
    let p = b.f32s(&big, "VEC3", 3, true);
    let f = b.finish(json!({
        "nodes": [{"name": "big", "mesh": 0}, {"name": "sun", "extensions": {"KHR_lights_punctual": {"light": 0}}, "rotation": [0, 0, 0, 1]}], "scenes": [{"nodes": [0, 1]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": p}}]}],
        "extensions": {"KHR_lights_punctual": {"lights": [{"type": "directional", "intensity": 3.5, "color": [1, 1, 1]}]}}
    }));
    let l = ok(&f, "light", &opts(10.0));
    assert!(!l.iter().any(|x| matches!(x, Line::Mesh(_))), "a big mesh is bounds only");
    let lights = samples(&l)[0].lights.as_ref().unwrap();
    assert_eq!((lights[0].kind, lights[0].intensity, lights[0].id.as_str()), (LightKind::Directional, 3.5, "sun"));
    let Line::Header(h) = &l[0] else { panic!() };
    assert!(h.ext.as_ref().unwrap().to_string().contains("vertex budget"));
}

/// Two cubes and animations given as (name, node, path, values of two keys at 0 and at the end, end).
fn clips(list: &[(&str, usize, &str, [f32; 6], f32)]) -> Vec<u8> {
    let mut b = Bld::default();
    let p = b.f32s(&CUBE_P, "VEC3", 3, true);
    let mut all = Vec::new();
    for (name, node, path, v, end) in list {
        let (t, o) = (b.f32s(&[0.0, *end], "SCALAR", 1, false), b.f32s(v, "VEC3", 3, false));
        let mut a = json!({"samplers": [{"input": t, "output": o}], "channels": [{"sampler": 0, "target": {"node": node, "path": path}}]});
        if !name.is_empty() {
            a["name"] = json!(name);
        }
        all.push(a);
    }
    b.finish(json!({
        "nodes": [{"name": "cup", "mesh": 0}, {"name": "screen", "mesh": 0}], "scenes": [{"nodes": [0, 1]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": p}}]}], "animations": all
    }))
}
fn notes(l: &[Line]) -> String {
    let Line::Header(h) = &l[0] else { panic!() };
    h.ext.as_ref().map_or(String::new(), |e| e.to_string())
}

#[test]
fn good_all_animations_play_together_to_the_end_of_the_longest() {
    let f = clips(&[
        ("CupMove", 0, "translation", [0., 0., 0., 1., 0., 0.], 1.0),
        ("ScreenMove", 1, "translation", [0., 0., 0., 0., 4., 0.], 2.0),
        // the same thing at rest in both is no clash
        ("", 0, "scale", [1.; 6], 1.0),
        ("Rest", 0, "scale", [1.; 6], 2.0),
    ]);
    let l = ok(&f, "together", &opts(2.0));
    let s = samples(&l);
    assert_eq!(s.len(), 4, "two seconds");
    let at = |k: usize, id: &str| s[..=k].iter().rev().find_map(|s| s.nodes.as_ref()?.get(id)).unwrap().world;
    assert!((at(3, "cup")[12] - 1.0).abs() < 1e-9 && (at(3, "screen")[13] - 3.0).abs() < 1e-9);
    assert!(notes(&l).contains("4 animations play together") && notes(&l).contains("#3"), "{}", notes(&l));
}
#[test]
fn good_one_animation_is_picked_by_name_or_number_and_the_rest_is_named() {
    let f = clips(&[
        ("Walk", 0, "translation", [0., 0., 0., 1., 0., 0.], 1.0),
        ("", 0, "translation", [0., 0., 0., 0., 9., 0.], 1.0),
    ]);
    for (want, axis) in [("Walk", 12), ("#1", 12), ("#2", 13)] {
        let l = ok(&f, "picked", &Options { animation: Some(want.into()), ..opts(2.0) });
        let last = samples(&l).last().unwrap().nodes.as_ref().unwrap()["cup"].world;
        assert!(last[axis] > 0.4 && last[25 - axis] == 0.0, "{want}: {last:?}");
        assert!(notes(&l).contains("Left out"), "{}", notes(&l));
    }
    let e = rec(&f, "nope", &Options { animation: Some("Run".into()), ..opts(2.0) }).unwrap_err();
    assert!(e.contains("no animation \"Run\"") && e.contains("\"Walk\", \"#2\""), "{e}");
}
#[test]
fn bad_animations_that_move_one_thing_in_two_ways_are_refused_and_not_guessed() {
    let f = clips(&[
        ("Walk", 0, "translation", [0., 0., 0., 1., 0., 0.], 1.0),
        ("Run", 0, "translation", [0., 0., 0., 9., 0., 0.], 1.0),
    ]);
    let e = rec(&f, "clash", &opts(2.0)).unwrap_err();
    assert!(e.contains("\"Walk\" and \"Run\" both set the place of \"cup\"") && e.contains("--animation"), "{e}");
    // two different places at rest clash too
    let f = clips(&[("A", 0, "translation", [0.; 6], 1.0), ("B", 0, "translation", [1.; 6], 1.0)]);
    assert!(rec(&f, "clash2", &opts(2.0)).is_err());
}
