//! Video recorder: known frames through the real ffmpeg, and the pixel statistics against a plain reference.
use film_core::film::Film;
use film_core::model::*;
use std::path::PathBuf;
use std::process::Command;
use video2proof_record::video::{frame_stats, grid_for, lin_table, luma8};
use video2proof_record::Options;

fn have_ffmpeg() -> bool {
    Command::new("ffmpeg").arg("-version").output().map(|o| o.status.success()).unwrap_or(false)
}
fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("film-vid-{name}"));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn good_white_then_black_clip_gives_the_expected_statistics() {
    if !have_ffmpeg() {
        eprintln!("ffmpeg is not installed: this test did not run");
        return;
    }
    let f = dir("wb").join("wb.mp4");
    let st = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=white:s=64x48:r=10:d=0.5",
            "-f",
            "lavfi",
            "-i",
            "color=c=black:s=64x48:r=10:d=0.5",
            "-filter_complex",
            "[0][1]concat=n=2:v=1[v]",
            "-map",
            "[v]",
            "-pix_fmt",
            "yuv420p",
            "-c:v",
            "libx264",
            "-crf",
            "0",
        ])
        .arg(&f)
        .status()
        .unwrap();
    assert!(st.success());
    let lines = video2proof_record::record(&f, &Options::default()).unwrap();
    Film::from_lines(lines.clone()).unwrap();
    let Line::Header(h) = &lines[0] else { panic!() };
    assert_eq!(
        (h.size, h.fps, h.sampling, h.source.as_deref()),
        ([64.0, 48.0], 10.0, Sampling::Frames, Some("wb.mp4"))
    );
    let px: Vec<&Pixels> =
        lines.iter().filter_map(|l| if let Line::Sample(s) = l { s.pixels.as_ref() } else { None }).collect();
    assert_eq!(px.len(), 10);
    assert_eq!((px[0].cols, px[0].rows), (16, 12));
    for (k, p) in px.iter().enumerate() {
        let (lum, white, black) = if k < 5 { (1.0, 1.0, 0.0) } else { (0.0, 0.0, 1.0) };
        assert!(p.lum.iter().all(|v| (v - lum).abs() < 0.02), "frame {k}: {:?}", &p.lum[..3]);
        let t = p.tiles.as_ref().unwrap();
        assert_eq!((t.cols, t.rows, t.luma.len()), (30, 23, 690));
        assert!(t.luma.iter().all(|v| *v == (lum * 2550.0) as u16), "frame {k}: {:?}", &t.luma[..3]);
        assert!(
            (p.white - white).abs() < 1e-9 && (p.black - black).abs() < 1e-9,
            "frame {k}: white {} black {}",
            p.white,
            p.black
        );
        match (k, p.diff) {
            (0, None) => {}
            (5, Some(d)) => assert!(d > 250.0, "the cut shows as a luma jump of about 255, got {d}"),
            (_, Some(d)) if k != 0 => assert!(d < 1.0, "frame {k}: {d}"),
            other => panic!("diff of frame {k}: {other:?}"),
        }
    }
}

#[test]
fn good_from_to_and_size_and_fps_options_take_part_of_a_clip() {
    if !have_ffmpeg() {
        return;
    }
    let f = dir("opt").join("t.mp4");
    assert!(Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=s=128x72:r=20:d=2",
            "-pix_fmt",
            "yuv420p"
        ])
        .arg(&f)
        .status()
        .unwrap()
        .success());
    let l = video2proof_record::record(
        &f,
        &Options { from: Some(0.5), to: Some(1.0), size: Some([32.0, 18.0]), fps: Some(10.0), ..Default::default() },
    )
    .unwrap();
    Film::from_lines(l.clone()).unwrap();
    let Line::Header(h) = &l[0] else { panic!() };
    assert_eq!((h.size, h.fps, h.duration), ([32.0, 18.0], 10.0, 0.5));
    assert_eq!(l.len(), 7);
}

#[test]
fn bad_inputs_give_a_message_that_says_what_to_do() {
    if !have_ffmpeg() {
        return;
    }
    let d = dir("bad");
    let e = video2proof_record::record(&d.join("nope.mp4"), &Options::default()).unwrap_err();
    assert!(e.contains("does not exist"), "{e}");
    let junk = d.join("junk.mp4");
    std::fs::write(&junk, b"this is not a video").unwrap();
    let e = video2proof_record::record(&junk, &Options::default()).unwrap_err();
    assert!(e.contains("not a video file by its content"), "{e}");
    let f = d.join("ok.mp4");
    assert!(Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=16x16:r=5:d=1",
            "-pix_fmt",
            "yuv420p"
        ])
        .arg(&f)
        .status()
        .unwrap()
        .success());
    assert!(video2proof_record::record(&f, &Options { fps: Some(0.0), ..Default::default() })
        .unwrap_err()
        .contains("--fps"));
    assert!(video2proof_record::record(&f, &Options { from: Some(1.0), to: Some(0.5), ..Default::default() })
        .unwrap_err()
        .contains("--to"));
    assert!(video2proof_record::record(&f, &Options { size: Some([0.0, 4.0]), ..Default::default() })
        .unwrap_err()
        .contains("--size"));
}

/// A strobe that nobody asked to check: any film made from it shows that another file was opened.
fn strobe(at: &std::path::Path, extra: &[&str]) {
    let mut c = Command::new("ffmpeg");
    c.args(["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "color=c=white:s=64x48:r=10:d=1"]);
    c.args(["-pix_fmt", "yuv420p", "-c:v", "libx264"]).args(extra);
    assert!(c.arg(at).status().unwrap().success());
}

#[test]
fn bad_a_file_that_names_other_files_is_refused_and_nothing_else_is_opened() {
    if !have_ffmpeg() {
        eprintln!("ffmpeg is not installed: this test did not run");
        return;
    }
    let d = dir("refer");
    let other = d.join("outside");
    std::fs::create_dir_all(&other).unwrap();
    strobe(&other.join("clip.mp4"), &[]);
    strobe(&other.join("out.mpd"), &["-f", "dash", "-use_template", "1", "-use_timeline", "0"]);
    strobe(&other.join("out.m3u8"), &["-f", "hls"]);
    assert!(other.join("out0.ts").is_file() && other.join("init-stream0.m4s").is_file());
    let o = other.to_str().unwrap();
    let dash = std::fs::read_to_string(other.join("out.mpd")).unwrap().replacen(
        "<SegmentTemplate",
        &format!("<BaseURL>{o}/</BaseURL><SegmentTemplate"),
        1,
    );
    assert!(dash.contains("<BaseURL>"));
    let hls = std::fs::read_to_string(other.join("out.m3u8")).unwrap().replace("out0.ts", &format!("{o}/out0.ts"));
    let subs = "1\n00:00:00,000 --> 00:00:01,000\nhello\n";
    let ass = "[Script Info]\nScriptType: v4.00+\n\n[Events]\nFormat: Start, End, Text\n";
    let sdp = "v=0\no=- 0 0 IN IP4 127.0.0.1\ns=x\nc=IN IP4 127.0.0.1\nt=0 0\nm=video 5004 RTP/AVP 96\na=rtpmap:96 H264/90000\n";
    let png: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    let cases: [(&str, &[u8]); 11] = [
        ("dash.mp4", dash.as_bytes()),
        ("hls.mp4", hls.as_bytes()),
        ("concat.mp4", b"ffconcat version 1.0\nfile outside/clip.mp4\n"),
        ("concat.mkv", b"file 'outside/clip.mp4'\n"),
        ("sdp.mov", sdp.as_bytes()),
        ("picture-%03d.mp4", png),
        ("subtitles.webm", subs.as_bytes()),
        ("subtitles.mkv", ass.as_bytes()),
        ("page.mp4", b"<?xml version=\"1.0\"?><smil><video src=\"outside/clip.mp4\"/></smil>"),
        ("empty.mp4", b""),
        ("short.mp4", b"\0\0\0"),
    ];
    for (name, bytes) in cases {
        let f = d.join(name);
        std::fs::write(&f, bytes).unwrap();
        let e = video2proof_record::record(&f, &Options::default()).expect_err(name);
        assert!(e.contains("not a video file by its content"), "{name}: {e}");
    }
    // the reader that ffmpeg would have picked does open the other file, so the test is about something real
    let picked = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=format_name", "-of", "csv=p=0"])
        .arg(d.join("dash.mp4"))
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&picked.stdout).contains("dash"), "{picked:?}");
}

fn at(b: &[u8], tag: &[u8]) -> usize {
    b.windows(4).position(|w| w == tag).unwrap_or_else(|| panic!("no {}", String::from_utf8_lossy(tag)))
}

#[test]
fn bad_a_movie_with_its_pictures_in_another_file_is_refused() {
    if !have_ffmpeg() {
        return;
    }
    let d = dir("dref");
    let ok = d.join("ok.mov");
    strobe(&ok, &[]);
    assert!(video2proof_record::record(&ok, &Options::default()).is_ok());
    let good = std::fs::read(&ok).unwrap();
    let go = |name: &str, change: &dyn Fn(&mut Vec<u8>)| {
        let mut b = good.clone();
        change(&mut b);
        let f = d.join(name);
        std::fs::write(&f, b).unwrap();
        video2proof_record::record(&f, &Options::default()).unwrap_err()
    };
    // an entry of dref: size, type, one byte of version, three of flags; the lowest flag says "in this file"
    let e = go("url.mov", &|b| {
        let k = at(b, b"dref") + 4 + 8;
        b[k + 11] = 0;
    });
    assert!(e.contains("in another file") && e.contains("-c copy"), "{e}");
    let e = go("alias.mov", &|b| {
        let k = at(b, b"dref") + 4 + 8;
        b[k + 4..k + 8].copy_from_slice(b"alis");
        b[k + 11] = 0;
    });
    assert!(e.contains("in another file"), "{e}");
    let e = go("reference.mov", &|b| {
        let k = at(b, b"trak");
        b[k..k + 4].copy_from_slice(b"rmra");
    });
    assert!(e.contains("points to other movies"), "{e}");
    let e = go("packed.mov", &|b| {
        let k = at(b, b"trak");
        b[k..k + 4].copy_from_slice(b"cmov");
    });
    assert!(e.contains("compressed"), "{e}");
    let e = go("cut.mov", &|b| b.truncate(at(b, b"moov") - 4));
    assert!(e.contains("no header"), "{e}");
}

#[test]
fn good_the_four_containers_and_odd_names_are_read() {
    if !have_ffmpeg() {
        return;
    }
    let d = dir("kinds");
    for name in ["a.mp4", "a.mov", "a.mkv", "a:b.mp4", "-dash.mp4", "concat:x|y.mp4", "sp ace 'q'.mov", "%03d.mp4"] {
        let f = d.join(name);
        let plain = d.join("plain").with_extension(f.extension().unwrap());
        let mut c = Command::new("ffmpeg");
        c.args(["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", "color=c=red:s=32x32:r=5:d=1"]);
        assert!(c.args(["-pix_fmt", "yuv420p"]).arg(&plain).status().unwrap().success());
        std::fs::rename(&plain, &f).unwrap();
        let l = video2proof_record::record(&f, &Options::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(l.len(), 7, "{name}");
    }
    // the first bytes decide, not the name: WebM has its own mark
    let webm = [&[0x1A, 0x45, 0xDF, 0xA3, 0x87, 0x42, 0x82, 0x84][..], b"webm"].concat();
    std::fs::write(d.join("m.webm"), &webm).unwrap();
    use video2proof_record::container::{container, Container};
    assert_eq!(container(&d.join("m.webm")), Ok(Container::Matroska));
    let other = [&[0x1A, 0x45, 0xDF, 0xA3, 0x87, 0x42, 0x82, 0x84][..], b"abcd"].concat();
    std::fs::write(d.join("o.webm"), other).unwrap();
    assert!(container(&d.join("o.webm")).unwrap_err().contains("neither WebM nor Matroska"));
}

#[test]
fn property_lut_statistics_equal_a_plain_per_pixel_reference() {
    let mut seed = 5u64;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as u32
    };
    let lin = lin_table();
    for case in 0..80 {
        let (w, h) = (1 + (rnd() % 40) as usize, 1 + (rnd() % 30) as usize);
        let frame = |rnd: &mut dyn FnMut() -> u32| -> Vec<u8> {
            (0..w * h * 3)
                .map(|_| match rnd() % 5 {
                    0 => 0,
                    1 => 255,
                    _ => (rnd() % 256) as u8,
                })
                .collect()
        };
        let (a, b) = (frame(&mut rnd), frame(&mut rnd));
        let (cols, rows) = grid_for(w, h);
        let (_, la) = frame_stats(&a, w, h, cols, rows, None, &lin);
        let (p, lb) = frame_stats(&b, w, h, cols, rows, Some(&la), &lin);
        // reference: straight from the WCAG formulas, cell by cell
        let (mut sums, mut cnt) = (vec![0.0; cols * rows], vec![0usize; cols * rows]);
        let (mut white, mut black, mut diff) = (0usize, 0usize, 0u64);
        for y in 0..h {
            for x in 0..w {
                let px = &b[(y * w + x) * 3..(y * w + x) * 3 + 3];
                let f = |c: u8| {
                    let c = c as f64 / 255.0;
                    if c <= 0.03928 {
                        c / 12.92
                    } else {
                        ((c + 0.055) / 1.055).powf(2.4)
                    }
                };
                let cell = (y * rows / h) * cols + x * cols / w;
                sums[cell] += 0.2126 * f(px[0]) + 0.7152 * f(px[1]) + 0.0722 * f(px[2]);
                cnt[cell] += 1;
                // exact integer form of round(0.2126 r + 0.7152 g + 0.0722 b)
                let l = ((2126 * px[0] as u32 + 7152 * px[1] as u32 + 722 * px[2] as u32 + 5000) / 10000) as u8;
                assert_eq!(l, luma8(px[0], px[1], px[2]), "case {case}: luma");
                assert_eq!(lb[y * w + x], l);
                white += (l == 255) as usize;
                black += (l == 0) as usize;
                diff += (l as i32 - la[y * w + x] as i32).unsigned_abs() as u64;
            }
        }
        for c in 0..cols * rows {
            let want = if cnt[c] == 0 { 0.0 } else { sums[c] / cnt[c] as f64 };
            assert!((p.lum[c] - want).abs() < 1e-6, "case {case} cell {c}: {} vs {want}", p.lum[c]);
            // the table uses 0.04045, the printed WCAG text 0.03928: both give the same to 1e-6 on 8-bit codes
        }
        assert!(
            (p.white - white as f64 / (w * h) as f64).abs() < 1e-12
                && (p.black - black as f64 / (w * h) as f64).abs() < 1e-12
        );
        assert!((p.diff.unwrap() - diff as f64 / (w * h) as f64).abs() < 1e-12);
    }
}

/// Makes a small clip: a source of ffmpeg, what is done to its pictures, and how it is written.
fn clip(at: &std::path::Path, source: &str, filter: &str, how: &[&str]) {
    let mut c = Command::new("ffmpeg");
    c.args(["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i", source, "-vf", filter]);
    c.args(["-fps_mode", "passthrough", "-pix_fmt", "yuv420p"]).args(how);
    assert!(c.arg(at).status().unwrap().success(), "{source} {filter}");
}
fn pictures(l: &[Line]) -> (Header, Vec<(f64, u32, Pixels)>) {
    let Line::Header(h) = &l[0] else { panic!() };
    let of = |l: &Line| match l {
        Line::Sample(s) => s.pixels.clone().map(|p| (s.t, p.frames.unwrap_or(1), p)),
        _ => None,
    };
    (h.clone(), l.iter().filter_map(of).collect())
}

#[test]
fn a_far_gap_is_one_picture_with_its_length() {
    if !have_ffmpeg() {
        eprintln!("ffmpeg is not installed: this test did not run");
        return;
    }
    let d = dir("gap");
    for (name, how) in [("far.mkv", ["-c:v", "libx264"]), ("far.mp4", ["-c:v", "libx264"])] {
        let f = d.join(name);
        // the second of three pictures comes after five and a half hours
        clip(&f, "testsrc=s=1280x720:r=10:d=0.3", "settb=1/1000,setpts='if(eq(N,0),0,20000+N*0.1)/TB'", &how);
        let l = video2proof_record::record(&f, &Options::default()).unwrap();
        let (h, p) = pictures(&l);
        assert_eq!(p.len(), 3, "{name}: no picture is written twice");
        assert!((p[1].0 - 20000.1).abs() < 0.51 / h.fps + 1e-9 && h.duration > 20000.0, "{name}: {} {h:?}", p[1].0);
        assert_eq!(p[0].1 as f64, (p[1].0 * h.fps).round(), "{name}");
        let film = Film::from_lines(l).unwrap();
        assert_eq!(film.samples.len(), 3);
    }
    // more than a day is refused, and a part of it is taken
    let f = d.join("days.mkv");
    clip(&f, "testsrc=s=64x48:r=10:d=0.3", "settb=1/1000,setpts='if(eq(N,0),0,200000+N*0.1)/TB'", &["-c:v", "libx264"]);
    let e = video2proof_record::record(&f, &Options::default()).unwrap_err();
    assert!(e.contains("may be 24 hours long. Use --from and --to"), "{e}");
    let part = Options { to: Some(5.0), fps: Some(10.0), ..Default::default() };
    let (h, p) = pictures(&video2proof_record::record(&f, &part).unwrap());
    assert!(p.len() == 1 && p[0].1 >= 1 && h.duration <= 5.0, "{h:?}");
}

#[test]
fn odd_times_are_put_in_order() {
    if !have_ffmpeg() {
        return;
    }
    let d = dir("times");
    let go = |f: &std::path::Path| {
        let l = video2proof_record::record(f, &Options::default()).unwrap_or_else(|e| panic!("{f:?}: {e}"));
        Film::from_lines(l.clone()).unwrap_or_else(|e| panic!("{f:?}: {e:?}"));
        pictures(&l)
    };
    let x264 = ["-c:v", "libx264", "-bf", "0"];
    // the first times are below 0
    let f = d.join("negative.mkv");
    clip(
        &f,
        "testsrc=s=64x48:r=10:d=1",
        "settb=1/1000,setpts=PTS-0.5/TB",
        &["-c:v", "libx264", "-bf", "0", "-avoid_negative_ts", "disabled"],
    );
    let (h, p) = go(&f);
    assert!(p[0].0 == 0.0 && (5..=10).contains(&p.len()) && (h.duration * h.fps).round() >= p.len() as f64, "{h:?}");
    // pictures two by two at nearly one time: of two in one frame the later one is left
    let f = d.join("equal.mkv");
    clip(&f, "testsrc=s=64x48:r=10:d=1", "settb=1/1000,setpts='floor(N/2)*0.2/TB+mod(N,2)*0.01/TB'", &x264);
    let two = video2proof_record::record(&f, &Options { fps: Some(5.0), ..Default::default() }).unwrap();
    let (_, p) = pictures(&two);
    assert_eq!(p.iter().map(|p| (p.0, p.1)).collect::<Vec<_>>(), [0.0, 0.2, 0.4, 0.6, 0.8].map(|t| (t, 1)));
    // one picture
    let f = d.join("one.mp4");
    clip(&f, "testsrc=s=64x48:r=10:d=0.1", "null", &x264);
    let (h, p) = go(&f);
    assert_eq!((p.len(), p[0].2.diff, (h.duration * h.fps).round() as u32), (1, None, p[0].1));
    // a thousand in a second
    let f = d.join("fast.mp4");
    clip(&f, "testsrc=s=64x48:r=1000:d=0.5", "null", &x264);
    let (h, p) = go(&f);
    assert_eq!((h.fps, p.len(), h.duration), (1000.0, 500, 0.5));
    // uneven times keep every picture
    let f = d.join("uneven.mkv");
    clip(&f, "testsrc=s=64x48:r=30:d=1", "settb=1/1000,setpts='(N+gte(N,10)*47+gte(N,20)*3.3)/30/TB'", &x264);
    let (h, p) = go(&f);
    assert_eq!(p.len(), 30, "at {} frames a second", h.fps);
    assert!(p.iter().any(|p| p.1 as f64 / h.fps > 1.5));
}

#[test]
fn a_wrong_length_in_the_file_changes_nothing() {
    if !have_ffmpeg() {
        return;
    }
    let d = dir("length");
    let ok = d.join("ok.mp4");
    clip(&ok, "testsrc=s=64x48:r=10:d=1", "null", &["-c:v", "libx264", "-bf", "0"]);
    let good = pictures(&video2proof_record::record(&ok, &Options::default()).unwrap());
    let bytes = std::fs::read(&ok).unwrap();
    for (n, long) in [(0u32, "none"), (1, "a moment"), (u32::MAX - 1, "weeks")] {
        let mut b = bytes.clone();
        // mvhd, tkhd and mdhd, version 0: the length lies after two times and the steps of a second, or the track
        for (tag, at) in [(b"mvhd", 16), (b"tkhd", 20), (b"mdhd", 16)] {
            let k = self::at(&b, tag) + 4 + at;
            b[k..k + 4].copy_from_slice(&n.to_be_bytes());
        }
        let f = d.join("wrong.mp4");
        std::fs::write(&f, b).unwrap();
        let (h, p) = pictures(&video2proof_record::record(&f, &Options::default()).unwrap());
        assert_eq!(p.len(), good.1.len(), "{long}");
        for (a, b) in p.iter().zip(&good.1) {
            assert!((a.0 - b.0).abs() < 0.51 / h.fps + 1e-9 && a.2.lum == b.2.lum, "{long}: {} {}", a.0, b.0);
        }
    }
}

#[test]
fn bad_a_picture_that_is_too_large_or_changes_its_size() {
    if !have_ffmpeg() {
        return;
    }
    let d = dir("size");
    let f = d.join("ok.mp4");
    clip(&f, "color=c=red:s=64x48:r=5:d=1", "null", &["-c:v", "libx264"]);
    let e =
        video2proof_record::record(&f, &Options { size: Some([9000.0, 9000.0]), ..Default::default() }).unwrap_err();
    assert!(e.contains("36000000 are the most (8K)"), "{e}");
    let large = d.join("large.mkv");
    clip(&large, "color=c=red:s=8192x4608:r=5:d=0.2", "null", &["-c:v", "ffv1"]);
    let e = video2proof_record::record(&large, &Options::default()).unwrap_err();
    assert!(e.contains("a picture of 8192 x 4608 has 37748736 pixels"), "{e}");
    // two streams one after the other, the second one smaller
    let (a, b) = (d.join("a.h264"), d.join("b.h264"));
    clip(&a, "testsrc=s=64x48:r=5:d=1", "null", &["-c:v", "libx264", "-bf", "0"]);
    clip(&b, "testsrc=s=32x48:r=5:d=1", "null", &["-c:v", "libx264", "-bf", "0"]);
    let both = d.join("both.h264");
    std::fs::write(&both, [std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap()].concat()).unwrap();
    let f = d.join("both.mkv");
    let mut c = Command::new("ffmpeg");
    c.args(["-nostdin", "-v", "error", "-y", "-r", "5", "-i"]).arg(&both).args(["-c", "copy"]).arg(&f);
    assert!(c.status().unwrap().success());
    let e = video2proof_record::record(&f, &Options::default()).unwrap_err();
    assert!(e.contains("64 x 48") && e.contains("32 x 48") && e.contains("Give one size with --size"), "{e}");
    let one = Options { size: Some([32.0, 24.0]), ..Default::default() };
    assert_eq!(pictures(&video2proof_record::record(&f, &one).unwrap()).1.len(), 10);
}

#[test]
fn a_broken_video_gives_the_same_message_on_every_run() {
    if !have_ffmpeg() {
        eprintln!("ffmpeg is not installed: this test did not run");
        return;
    }
    let d = dir("twice");
    let whole = d.join("whole.mp4");
    let parts = ["-movflags", "frag_keyframe+empty_moov", "-c:v", "libx264", "-pix_fmt", "yuv420p"];
    clip(&whole, "testsrc=s=64x48:r=10:d=1", "null", &parts);
    let b = std::fs::read(&whole).unwrap();
    // the head of the film is there, and none of its pictures
    let head = d.join("head.mp4");
    std::fs::write(&head, &b[..at(&b, b"moof") - 4]).unwrap();
    let said = || video2proof_record::record(&head, &Options::default()).unwrap_err();
    let first = said();
    assert!(first.contains("ffmpeg decoded no frames: ["), "{first}");
    assert!(!first.contains(" @ ") && !first.contains("0x"), "{first}");
    for _ in 0..12 {
        assert_eq!(said(), first);
    }
}
#[test]
fn a_video_that_takes_too_long_is_refused_and_says_so() {
    if !have_ffmpeg() {
        eprintln!("ffmpeg is not installed: this test did not run");
        return;
    }
    let f = dir("slow").join("slow.mp4");
    clip(&f, "color=c=gray:s=640x360:r=25:d=1", "null", &["-c:v", "libx264", "-bf", "0"]);
    let long = f.with_file_name("long.mp4");
    let mut c = Command::new("ffmpeg");
    c.args(["-nostdin", "-v", "error", "-y", "-stream_loop", "3599", "-i"]).arg(&f).args(["-c", "copy"]).arg(&long);
    assert!(c.status().unwrap().success());
    for most in [0, 400] {
        let (from, most) = (std::time::Instant::now(), std::time::Duration::from_millis(most));
        let e = video2proof_record::video::record_within(&long, &Options::default(), most).unwrap_err();
        assert!(e.contains("takes too long to read") && e.contains("Use --from and --to"), "{e}");
        assert!(from.elapsed() < most + std::time::Duration::from_secs(3), "{:?}", from.elapsed());
    }
    let _ = std::fs::remove_file(long);
}
