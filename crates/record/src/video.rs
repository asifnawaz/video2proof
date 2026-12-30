//! Video to a film of pixel statistics, through ffmpeg. See docs/DESIGN.md, section 8.
//!
//! For every decoded frame: a coarse grid of mean relative luminance (WCAG: linear light, Rec. 709 weights), the share
//! of pixels whose 8-bit luma is 255 and the share at 0, the mean absolute luma change from the frame before, and the
//! mean luma of tiles of a thirtieth of the width.
//! Frames are measured while the next ones are decoded. Each comes with its own time, and a picture that stands for a
//! while is written once, with the number of frames it stands: no frame is ever repeated to fill a gap.
//! Before ffmpeg starts, container.rs has read what the file is and that it refers to no other file. ffmpeg and ffprobe
//! then get their arguments as a list, never through a shell, with the one reader for that container, with references to
//! other files switched off, and with no way to an address.
use crate::{
    container::{container, Container},
    picture::{tiles, Codes, Matrix, Plan, Screen},
    sound, Options,
};
use film_core::model::*;
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

type R<T> = Result<T, String>;

/// Decoded pictures in one film.
pub const MAX_FRAMES: usize = 200_000;
/// Pixels in one picture: 8K (7680 x 4320) and a little more.
pub const MAX_PIXELS: usize = 36_000_000;
/// Seconds: a day.
pub const MAX_LENGTH: f64 = 86_400.0;
/// The most time that one video may take. 200,000 pictures of 1080 x 1920 take about a sixth of it on a desktop computer.
pub const MAX_WORK: Duration = Duration::from_secs(3600);
pub const GRID_COLS: usize = 16;

const NO_FFMPEG: &str = "ffmpeg is not installed, or not on the PATH. Install ffmpeg (ffprobe comes with it) and run the command again. A film (.jsonl), glTF or GLB needs no ffmpeg";

fn run_err(tool: &str, e: &std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::NotFound {
        NO_FFMPEG.to_string()
    } else {
        format!("cannot start {tool}: {e}")
    }
}

struct Probe {
    w: usize,
    h: usize,
    fps: f64,
    /// how to read the planes of the decoder as they are, with their name; None: as rgb
    planes: Option<(String, Matrix, bool)>,
}

fn ratio(s: &str) -> Option<f64> {
    let (n, d) = s.split_once('/').unwrap_or((s, "1"));
    let (n, d): (f64, f64) = (n.trim().parse().ok()?, d.trim().parse().ok()?);
    (n > 0.0 && d > 0.0).then_some(n / d)
}
/// Frames a second for the times of a film. mean: pictures over length. finest: the rate that all times of the file fit in,
/// as ffprobe guesses it. Pictures at uneven times get the finest one, 1000 at most, so that no picture falls on another.
fn rate(mean: Option<f64>, finest: Option<f64>) -> Option<f64> {
    match (mean, finest) {
        (Some(m), Some(f)) if m < 0.9 * f => Some(f.min(1000.0)),
        (Some(m), _) => Some(m),
        (None, f) => f,
    }
    .map(|f| f.clamp(1.0, 1000.0))
}

/// The arguments that open the file: one reader, this file only. file: makes a name with a colon or a dash a plain name.
pub(crate) fn input(kind: Container, path: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> =
        ["-protocol_whitelist", "file", "-format_whitelist", kind.whitelist(), "-f", kind.demuxer()]
            .iter()
            .map(OsString::from)
            .collect();
    if kind == Container::Mov {
        a.extend(["-enable_drefs", "0", "-use_absolute_path", "0"].iter().map(OsString::from));
    }
    let mut name = OsString::from("file:");
    name.push(path);
    a.extend(["-i".into(), name]);
    a
}

fn probe(kind: Container, path: &Path, until: Instant) -> R<Probe> {
    let mut ask = tied("ffprobe");
    ask.args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height,avg_frame_rate,r_frame_rate,pix_fmt,color_space,color_range:stream_tags=rotate:stream_side_data=rotation",
            "-of",
            "json",
        ])
        .args(input(kind, path));
    let (status, said, errors) = answer(ask, "ffprobe", until)?;
    if !status.success() {
        return Err(format!(
            "ffprobe could not read the file: {}",
            no_address(&String::from_utf8_lossy(&errors)).trim()
        ));
    }
    let v: Value = serde_json::from_slice(&said).map_err(|e| format!("ffprobe gave unreadable output: {e}"))?;
    let s = v.get("streams").and_then(Value::as_array).and_then(|a| a.first()).ok_or("the file has no video stream")?;
    let (mut w, mut h) = (
        s.get("width").and_then(Value::as_u64).unwrap_or(0) as usize,
        s.get("height").and_then(Value::as_u64).unwrap_or(0) as usize,
    );
    if w == 0 || h == 0 {
        return Err("the video stream has no size".into());
    }
    let rot = s
        .get("side_data_list")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find_map(|x| x.get("rotation").and_then(Value::as_f64)))
        .or_else(|| s.pointer("/tags/rotate").and_then(Value::as_str).and_then(|r| r.parse().ok()))
        .unwrap_or(0.0);
    if (rot.abs().round() as i64) % 180 == 90 {
        std::mem::swap(&mut w, &mut h); // ffmpeg turns the picture upright when it decodes
    }
    let text = |k: &str| s.get(k).and_then(Value::as_str).unwrap_or("");
    let fps = rate(ratio(text("avg_frame_rate")), ratio(text("r_frame_rate")))
        .ok_or("the video has no frame rate that ffprobe can tell. Give one with --fps")?;
    let matrix = match text("color_space") {
        "bt709" => Some(Matrix::Bt709),
        // what ffmpeg takes too when the file does not say
        "" | "unknown" | "smpte170m" | "bt470bg" => Some(Matrix::Bt601),
        _ => None,
    };
    let planes = match (text("pix_fmt"), matrix) {
        (f @ ("yuv420p" | "yuvj420p"), Some(m)) => {
            Some((f.to_string(), m, f == "yuvj420p" || text("color_range") == "pc"))
        }
        _ => None,
    };
    Ok(Probe { w, h, fps, planes })
}

/// 8-bit sRGB code to linear light.
pub fn lin_table() -> [f64; 256] {
    let mut t = [0.0; 256];
    for (i, v) in t.iter_mut().enumerate() {
        let c = i as f64 / 255.0;
        *v = if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    }
    t
}

pub fn grid_for(w: usize, h: usize) -> (usize, usize) {
    grid_of(GRID_COLS, w, h)
}
/// cols cells over the width, or one for each pixel when there are fewer, and as many rows as make them near to square
pub fn grid_of(cols: usize, w: usize, h: usize) -> (usize, usize) {
    let cols = cols.min(w).max(1);
    let rows = ((cols as f64 * h as f64 / w as f64).round() as usize).clamp(1, h.max(1));
    (cols, rows)
}

/// 8-bit luma of a pixel: Rec. 709 weights on the sRGB codes, rounded.
#[inline]
pub fn luma8(r: u8, g: u8, b: u8) -> u8 {
    ((2126 * r as u32 + 7152 * g as u32 + 722 * b as u32 + 5000) / 10000) as u8
}

/// The statistics of one rgb24 frame. prev is the luma plane of the frame before. Returns the pixels and this luma plane.
pub fn frame_stats(
    rgb: &[u8],
    w: usize,
    h: usize,
    cols: usize,
    rows: usize,
    prev: Option<&[u8]>,
    lin: &[f64; 256],
) -> (Pixels, Vec<u8>) {
    let mut luma = Vec::with_capacity(w * h);
    let mut sums = vec![0.0f64; cols * rows];
    let mut counts = vec![0u64; cols * rows];
    let xc: Vec<usize> = (0..w).map(|x| x * cols / w).collect();
    let (mut white, mut black, mut diff) = (0u64, 0u64, 0u64);
    for y in 0..h {
        let rc = (y * rows / h) * cols;
        let row = &rgb[y * w * 3..(y + 1) * w * 3];
        for x in 0..w {
            let (r, g, b) = (row[x * 3], row[x * 3 + 1], row[x * 3 + 2]);
            let l = luma8(r, g, b);
            luma.push(l);
            white += (l == 255) as u64;
            black += (l == 0) as u64;
            if let Some(p) = prev {
                diff += (l as i32 - p[y * w + x] as i32).unsigned_abs() as u64;
            }
            let c = rc + xc[x];
            sums[c] += 0.2126 * lin[r as usize] + 0.7152 * lin[g as usize] + 0.0722 * lin[b as usize];
            counts[c] += 1;
        }
    }
    let n = (w * h) as f64;
    let lum = sums.iter().zip(&counts).map(|(s, c)| if *c == 0 { 0.0 } else { s / *c as f64 }).collect();
    (
        Pixels {
            cols,
            rows,
            lum,
            white: white as f64 / n,
            black: black as f64 / n,
            diff: prev.map(|_| diff as f64 / n),
            frames: None,
            tiles: Some(tiles(&luma, w, h)),
        },
        luma,
    )
}

/// A program that ends with this one. A pipe that is closed ends ffmpeg when it writes its next picture, on every system. On
/// Linux setpriv (of util-linux) also asks the system to end it at once when the thread that started it is gone, however
/// that came about; setpriv then becomes the program, so there is no third one.
pub(crate) fn tied(program: &str) -> Command {
    static TIES: OnceLock<bool> = OnceLock::new();
    let sign = ["--pdeathsig", "KILL"];
    let ties = || {
        let mut c = Command::new("setpriv");
        c.args(sign).arg("true").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        cfg!(target_os = "linux") && c.status().is_ok_and(|s| s.success())
    };
    if !*TIES.get_or_init(ties) {
        return Command::new(program);
    }
    let mut c = Command::new("setpriv");
    c.args(sign).arg(program);
    c
}
/// What setpriv ends with when there is no such program.
const NOT_FOUND: i32 = 127;

pub(crate) fn left(until: Instant) -> Duration {
    until.saturating_duration_since(Instant::now())
}
fn too_long(done: usize) -> String {
    format!("the video takes too long to read: the time was up after {done} pictures. Use --from and --to to take a part, or make a smaller copy of it first")
}
/// Runs a program to its end: how it ended, what it said, and its errors.
pub(crate) fn answer(mut cmd: Command, name: &str, until: Instant) -> R<(ExitStatus, Vec<u8>, Vec<u8>)> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = Running(cmd.spawn().map_err(|e| run_err(name, &e))?);
    let (give, taken) = mpsc::channel();
    let all = |mut from: Box<dyn Read + Send>, first: bool| {
        let give = give.clone();
        std::thread::spawn(move || {
            let mut said = Vec::new();
            let _ = from.read_to_end(&mut said);
            let _ = give.send((first, said));
        });
    };
    all(Box::new(child.0.stdout.take().ok_or("no stdout")?), true);
    all(Box::new(child.0.stderr.take().ok_or("no stderr")?), false);
    let (mut said, mut errors) = (Vec::new(), Vec::new());
    for _ in 0..2 {
        match taken.recv_timeout(left(until)).map_err(|_| too_long(0))? {
            (true, s) => said = s,
            (false, s) => errors = s,
        }
    }
    let status = child.end(until, 0)?;
    if status.code() == Some(NOT_FOUND) {
        return Err(run_err(name, &std::io::ErrorKind::NotFound.into()));
    }
    Ok((status, said, errors))
}

/// ffmpeg ends with the reading of its pictures, whatever happens.
pub(crate) struct Running(pub(crate) Child);
impl Running {
    /// Waits for the end, but not for ever.
    pub(crate) fn end(&mut self, until: Instant, done: usize) -> R<ExitStatus> {
        loop {
            if let Some(s) = self.0.try_wait().map_err(|e| format!("ffmpeg: {e}"))? {
                return Ok(s);
            }
            if left(until).is_zero() {
                return Err(too_long(done));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// What ffmpeg says of a picture before it hands it over.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Told {
    /// seconds; None when the file gives no time
    t: Option<f64>,
    length: Option<f64>,
    size: (usize, usize),
}
/// Reads the lines of the showinfo filter. The seconds it prints are rounded, so the steps of its clock are taken.
#[derive(Default)]
struct Clock {
    step: f64,
}
impl Clock {
    /// ffmpeg writes from several threads at once, so what one of them says may stand anywhere in a line, but always in one
    /// piece.
    fn read(&mut self, line: &str) -> Option<Told> {
        if let Some((_, r)) = line.split_once("config in time_base: ") {
            self.step = r.split(',').next().and_then(ratio).unwrap_or(0.0);
            return None;
        }
        // n:   0 pts:    -40 pts_time:-0.04   duration:     40 duration_time:0.04    fmt:yuv420p ... s:64x48 i:P iskey:1
        let (before, rest) = line.split_once(" pts:")?;
        let n = before.rsplit_once("n:")?.1.trim_start();
        if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let rest = &rest[..rest.find(" iskey:")?];
        let (pts, rest) = rest.trim_start().split_once(" pts_time:")?;
        // the value after a name; there may be room before it
        let field = |name: &str| rest.split_once(name)?.1.split_whitespace().next();
        let time = |s: &str| s.parse::<i64>().ok().filter(|_| self.step > 0.0).map(|n| n as f64 * self.step);
        let size = field(" s:")?.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))?;
        Some(Told { t: time(pts), length: field(" duration:").and_then(time), size })
    }
}

/// Puts pictures at their times into frames of an even rate. A picture stands until the next one comes; of two in one frame
/// the later one is shown.
struct Reel {
    fps: f64,
    /// frames that were asked for with --to
    stop: Option<u64>,
    first: Option<i64>,
    /// the frame of the picture that stands now, and the last one it is known to fill
    now: Option<(u64, u64)>,
    /// from where to where the one before it stood
    next: Option<(u64, u64)>,
    samples: Vec<Line>,
}
enum Place {
    /// after what was asked for
    Beyond,
    /// in the frame of the picture that stands now, or before it
    Same,
    /// in a frame of its own, up to which the one before it stands
    Next,
}
impl Reel {
    fn frame(&self, t: f64) -> i64 {
        (t * self.fps).round() as i64
    }
    /// Where a picture belongs that is shown from t on for a while.
    fn place(&mut self, t: f64, length: f64) -> R<Place> {
        let first = *self.first.get_or_insert((t * self.fps).round() as i64);
        let k = self.frame(t).saturating_sub(first).max(0) as u64;
        let end = self.frame(t + length).saturating_sub(first).max(0) as u64;
        if self.stop.is_some_and(|n| k >= n) {
            return Ok(Place::Beyond);
        }
        for (k, what) in [(k, "a picture comes"), (end, "the last picture ends")] {
            if k as f64 / self.fps > MAX_LENGTH && self.stop.is_none() {
                return Err(format!(
                    "{what} at {:.0} s, and a video may be {} hours long. Use --from and --to to take a part",
                    k as f64 / self.fps,
                    MAX_LENGTH / 3600.0
                ));
            }
        }
        let at = self.now.map(|n| n.0);
        if at.is_some_and(|at| k <= at) {
            self.now = at.map(|at| (at, end));
            return Ok(Place::Same);
        }
        self.next = self.now.map(|n| (n.0, k));
        self.now = Some((k, end));
        Ok(Place::Next)
    }
    /// The picture p stood from frame to frame.
    fn close(&mut self, at: u64, next: u64, p: Pixels) {
        let stands = next.saturating_sub(at).clamp(1, u32::MAX as u64) as u32;
        self.samples.push(Line::Sample(Sample {
            t: at as f64 / self.fps,
            ops: None,
            camera: None,
            nodes: None,
            rigs: None,
            lights: None,
            pixels: Some(Pixels { frames: (stands > 1).then_some(stands), ..p }),
            ext: None,
        }));
    }
    /// The frames of the film, after the last picture.
    fn finish(&mut self, p: Pixels) -> u64 {
        let (at, end) = self.now.unwrap_or_default();
        let end = end.max(at + 1).min(self.stop.unwrap_or(u64::MAX)).max(at + 1);
        self.close(at, end, p);
        end
    }
}

/// How the pictures come through the pipe, and how each is measured.
enum Way {
    /// the planes of the decoder, each picture after a line of text
    Planes(Vec<Codes>),
    Rgb(Box<[f64; 256]>),
}

pub fn record(path: &Path, o: &Options) -> R<Vec<Line>> {
    record_within(path, o, MAX_WORK)
}
/// The same with another limit of time. The clock decides only whether the video is refused, never what is found in it.
pub fn record_within(path: &Path, o: &Options, most: Duration) -> R<Vec<Line>> {
    let until = Instant::now() + most;
    if !path.is_file() {
        return Err("the file does not exist".into());
    }
    let kind = container(path)?;
    let p = probe(kind, path, until)?;
    let fps = o.fps.unwrap_or(p.fps);
    if !(fps > 0.0 && fps <= 1000.0) {
        return Err(format!("--fps {fps} is not between 0 and 1000"));
    }
    let (w, h) = match o.size {
        Some([w, h])
            if w >= 1.0 && h >= 1.0 && w.fract() == 0.0 && h.fract() == 0.0 && w <= 16384.0 && h <= 16384.0 =>
        {
            (w as usize, h as usize)
        }
        Some(s) => return Err(format!("--size {}x{} is not a whole size of at least 1x1", s[0], s[1])),
        None => (p.w, p.h),
    };
    for (w, h) in [(p.w, p.h), (w, h)] {
        if w.saturating_mul(h) > MAX_PIXELS {
            return Err(format!(
                "a picture of {w} x {h} has {} pixels, and {MAX_PIXELS} are the most (8K). Make a smaller copy of the video first",
                w.saturating_mul(h)
            ));
        }
    }
    let mut cmd = tied("ffmpeg");
    cmd.args(["-nostdin", "-hide_banner", "-nostats", "-v", "level+info"]);
    if let Some(f) = o.from.filter(|f| *f > 0.0) {
        cmd.arg("-ss").arg(format!("{f}"));
    }
    cmd.args(input(kind, path));
    let mut stop = None;
    if let Some(to) = o.to {
        let span = to - o.from.unwrap_or(0.0);
        if span.is_nan() || span <= 0.0 {
            return Err(format!("--to {to} must be above --from {}", o.from.unwrap_or(0.0)));
        }
        cmd.arg("-t").arg(format!("{span}"));
        stop = Some(((span.min(MAX_LENGTH) * fps).round() as u64).max(1));
    }
    let mut filter = String::from("showinfo=checksum=0");
    if o.size.is_some() {
        filter = format!("scale={w}:{h},{filter}");
    }
    cmd.args(["-an", "-sn", "-dn", "-vf", &filter, "-fps_mode", "passthrough", "-pix_fmt"]);
    let mut way = match p.planes {
        Some((name, matrix, full)) => {
            cmd.args([&name, "-f", "yuv4mpegpipe"]);
            // a small picture is measured faster than a thread is started
            let bands =
                if w * h < 300_000 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()).min(4) };
            Way::Planes((0..bands).map(|_| Codes::new(matrix, full)).collect())
        }
        None => {
            // the quick way of ffmpeg from planes to rgb is up to 3 codes off
            cmd.args(["rgb24", "-sws_flags", "bicubic+accurate_rnd+full_chroma_int", "-f", "rawvideo"]);
            Way::Rgb(Box::new(lin_table()))
        }
    };
    cmd.arg("pipe:1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = Running(cmd.spawn().map_err(|e| run_err("ffmpeg", &e))?);
    let mut notes = vec![];
    let ear = sound::listen(kind, path, o, until, &mut notes);
    let err = child.0.stderr.take().ok_or("no stderr")?;
    let out = child.0.stdout.take().ok_or("no stdout")?;
    let (cols, rows) = grid_for(w, h);
    let plan = Plan::new(w, h, cols, rows);
    let mut reel = Reel { fps, stop, first: None, now: None, next: None, samples: vec![] };
    let mut n = 0;
    let planes = matches!(way, Way::Planes(_));
    let bytes = if planes { plan.bytes() } else { w * h * 3 };
    // a picture is measured when the next one shows that it stands: until then another may take its frame
    let mut now: Option<Vec<u8>> = None;
    let mut screen = Screen::default();
    let mut shown: Option<Vec<u8>> = None;
    let mut measure = |planes: Vec<u8>| match &mut way {
        Way::Planes(codes) => screen.show(planes, &plan, codes),
        Way::Rgb(lin) => {
            let (px, luma) = frame_stats(&planes, w, h, cols, rows, shown.as_deref(), lin);
            shown = Some(luma);
            (px, planes)
        }
    };

    let (say, told) = mpsc::channel::<Told>();
    let (give, taken) = mpsc::sync_channel::<R<Vec<u8>>>(2);
    let (back, empty) = mpsc::channel::<Vec<u8>>();
    let words = std::thread::spawn(move || listen(err, &say));
    let reader = std::thread::spawn(move || {
        let mut out = BufReader::with_capacity(1 << 16, out);
        if let Err(e) = hand_over(&mut out, planes, bytes, [w, h], &give, &empty) {
            let _ = give.send(Err(e));
        }
    });
    let (mut first_t, mut last_t) = (None, None::<f64>);
    loop {
        if left(until).is_zero() {
            return Err(too_long(n));
        }
        let picture = match taken.recv_timeout(left(until)) {
            Ok(p) => p?,
            Err(RecvTimeoutError::Timeout) => return Err(too_long(n)),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        n += 1;
        if n > MAX_FRAMES {
            return Err(format!("more than {MAX_FRAMES} frames. Use --from and --to to take a part"));
        }
        // the word on a picture is out before the picture is
        let about = told.recv_timeout(left(until)).map_err(|e| match e {
            RecvTimeoutError::Timeout => too_long(n),
            RecvTimeoutError::Disconnected => format!("this ffmpeg does not say when picture {n} is shown"),
        })?;
        if about.size != (w, h) {
            let size = about.size;
            return Err(format!(
                "the picture changes its size from {w} x {h} to {} x {} after {} frames. Give one size with --size",
                size.0,
                size.1,
                n - 1
            ));
        }
        // the file gives a picture no time of its own: then it comes one frame after the one before
        let t = about.t.unwrap_or_else(|| last_t.map_or(0.0, |t| t + 1.0 / fps));
        last_t = Some(t);
        first_t = first_t.or(last_t);
        let mut used = match reel.place(t, about.length.unwrap_or(1.0 / fps))? {
            Place::Beyond => Some(picture),
            Place::Same => now.replace(picture),
            Place::Next => match now.replace(picture).zip(reel.next) {
                None => None,
                Some((p, (at, next))) => {
                    let (px, old) = measure(p);
                    reel.close(at, next, px);
                    Some(old)
                }
            },
        };
        used.take().into_iter().for_each(|p| drop(back.send(p)));
    }
    let _ = reader.join();
    let status = child.end(until, n)?;
    let msg = words.join().unwrap_or_default();
    if status.code() == Some(NOT_FOUND) && n == 0 {
        return Err(run_err("ffmpeg", &std::io::ErrorKind::NotFound.into()));
    }
    if msg.contains("fps_mode") {
        return Err("this ffmpeg is too old: version 5.1 or a newer one is needed to read a video".into());
    }
    let Some(last) = now else {
        // the first line is the cause; the lines after it come from several threads, in another order on each run
        let cause = msg.trim().lines().next().map(|l| format!(": {l}")).unwrap_or_default();
        return Err(format!("ffmpeg decoded no frames{cause}"));
    };
    if !status.success() {
        return Err(format!("ffmpeg stopped with an error after {n} frames: {}", msg.trim()));
    }
    let frames = reel.finish(measure(last).0);
    let samples = reel.samples;
    let heard = ear.and_then(|e| e.finish(first_t.unwrap_or(0.0), until, &mut notes));
    let header = Header {
        format: 1,
        size: [w as f64, h as f64],
        fps,
        duration: frames as f64 / fps,
        sampling: Sampling::Frames,
        delta: false,
        cuts: vec![],
        safe: BTreeMap::new(),
        fonts: vec![],
        background: None,
        metres_per_unit: 1.0,
        up: [0.0, 1.0, 0.0],
        clip_z: None,
        depth_bits: None,
        recorder: Some(concat!(film_core::name!(), " video").into()),
        source: path.file_name().and_then(|f| f.to_str()).map(str::to_string),
        ext: (!notes.is_empty()).then(|| serde_json::json!({ "recorder_notes": notes })),
    };
    let n = samples.len();
    let mut lines = vec![Line::Header(header)];
    lines.extend(heard.map(Line::Sound));
    lines.extend(samples);
    lines.push(Line::End(End { samples: n }));
    Ok(lines)
}

/// A message of ffmpeg without the places in memory that it names, as in "[mov @ 0x5e2d85a14340]": they differ from run to
/// run, and the same file must give the same message. Windows writes them without 0x.
fn no_address(text: &str) -> String {
    let mut parts = text.split(" @ ");
    let mut out = parts.next().unwrap_or_default().to_string();
    for p in parts {
        let hex = p.strip_prefix("0x").unwrap_or(p);
        let rest = hex.trim_start_matches(|c: char| c.is_ascii_hexdigit());
        if rest.len() < hex.len() && rest.starts_with(']') {
            out.push_str(rest);
        } else {
            out.push_str(" @ ");
            out.push_str(p);
        }
    }
    out
}

/// Passes on what the showinfo filter says of each picture, and gives back the errors at the end.
fn listen(err: impl Read, say: &mpsc::Sender<Told>) -> String {
    let (mut err, mut line, mut clock, mut errors) = (BufReader::new(err), Vec::new(), Clock::default(), String::new());
    loop {
        line.clear();
        // a line without an end is cut: ffmpeg writes parts of the file into its messages
        match (&mut err).take(1 << 16).read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return errors,
            Ok(_) => {}
        }
        let text = String::from_utf8_lossy(&line);
        if let Some(t) = clock.read(&text) {
            let _ = say.send(t);
        } else if errors.len() < 1 << 16 && ["[error] ", "[fatal] ", "[panic] "].iter().any(|l| text.contains(l)) {
            errors.push_str(&no_address(&text).replace("[error] ", "").replace("[fatal] ", ""));
        }
    }
}

/// Reads picture after picture and gives each to who measures it, in memory that comes back from there.
fn hand_over(
    out: &mut impl BufRead,
    planes: bool,
    bytes: usize,
    [w, h]: [usize; 2],
    give: &mpsc::SyncSender<R<Vec<u8>>>,
    empty: &mpsc::Receiver<Vec<u8>>,
) -> R<()> {
    let failed = |e: std::io::Error| format!("reading from ffmpeg failed: {e}");
    let mut line = Vec::new();
    if planes {
        // YUV4MPEG2 W64 H48 F10:1 ... C420jpeg
        out.take(1024).read_until(b'\n', &mut line).map_err(failed)?;
        if line.is_empty() {
            return Ok(());
        }
        let text = String::from_utf8_lossy(&line);
        let mut parts = text.split_whitespace();
        let mut number = |k: char| parts.find_map(|x| x.strip_prefix(k)).and_then(|x| x.parse::<usize>().ok());
        let size = [number('W'), number('H')];
        if let ([Some(a), Some(b)], true) = (size, size != [Some(w), Some(h)]) {
            return Err(format!(
                "the first picture is {a} x {b}, and the file says {w} x {h}: the size changes, or is wrong. Give one size with --size"
            ));
        }
        if !(text.starts_with("YUV4MPEG2 ") && size == [Some(w), Some(h)] && text.contains(" C420")) {
            return Err(format!("ffmpeg gave pictures of another kind than was asked for: {}", text.trim()));
        }
    }
    loop {
        if planes {
            line.clear();
            out.take(1024).read_until(b'\n', &mut line).map_err(failed)?;
            if line.is_empty() {
                return Ok(());
            }
            if !line.starts_with(b"FRAME") {
                return Err("ffmpeg gave something that is no picture".into());
            }
        }
        let mut p = empty.try_recv().unwrap_or_default();
        p.resize(bytes, 0);
        if !read_full(out, &mut p).map_err(failed)? || give.send(Ok(p)).is_err() {
            return Ok(());
        }
    }
}

/// Fills buf from r. Ok(false) at the end of the stream (a partial last frame is dropped).
fn read_full(r: &mut impl Read, buf: &mut [u8]) -> std::io::Result<bool> {
    let mut at = 0;
    while at < buf.len() {
        match r.read(&mut buf[at..]) {
            Ok(0) => return Ok(false),
            Ok(n) => at += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn places_in_memory_are_cut_from_messages() {
        for (said, want) in [
            ("[mov,mp4 @ 0x5e2d85a14340] moov atom not found", "[mov,mp4] moov atom not found"),
            ("[vost#0:0/rawvideo @ 000001e2C9a7] [enc:rawvideo @ 0x1] no", "[vost#0:0/rawvideo] [enc:rawvideo] no"),
            ("me @ home.mp4: no [x @ y] [x @ 0x12 y] at 0x12", "me @ home.mp4: no [x @ y] [x @ 0x12 y] at 0x12"),
            ("", ""),
        ] {
            assert_eq!(no_address(said), want);
        }
    }

    const SAYS: [&str; 7] = [
        "[Parsed_showinfo_0 @ 0x7c27] [info] config in time_base: 1/1000, frame_rate: 1/1\n",
        "[Parsed_showinfo_0 @ 0x7c27] [info] config out time_base: 0/0, frame_rate: 0/0\n",
        "[Parsed_showinfo_0 @ 0x7c27] [info] n:   0 pts:    -40 pts_time:-0.04   duration:     40 duration_time:0.04    fmt:yuv420p cl:left sar:1/1 s:64x48 i:P iskey:1 type:I \n",
        "[Parsed_showinfo_0 @ 0x7c27] [info]   side data - User Data: n: 1 pts: 9 s:1x1\n",
        "[info]   Stream #0:0[info]     title: n:   1 pts:     80 pts_time:0.08 duration: 40 duration_time:0.04 fmt:yuv420p s:64x48 i:P iskey:0 type:P [info] Press\n",
        "[Parsed_showinfo_0 @ 0x7c27] [info] n:   1 pts:20000040 pts_time:20000   pos:  9 fmt:yuv420p s:1920x1080 i:P iskey:0\n",
        "[Parsed_showinfo_0 @ 0x7c27] [info] n:   2 pts:NOPTS pts_time:NOPTS fmt:yuv420p s:64x48 i:P iskey:0\n",
    ];
    #[test]
    fn the_times_of_the_pictures_are_read_from_the_steps_of_the_clock() {
        let mut c = Clock::default();
        let told: Vec<Option<Told>> = SAYS.iter().map(|l| c.read(l)).collect();
        let is = |t, length, size| Some(Told { t, length, size });
        let want = [
            None,
            None,
            is(Some(-0.04), Some(0.04), (64, 48)),
            None,
            // another thread spoke on the same line
            is(Some(0.08), Some(0.04), (64, 48)),
            // the seconds that are printed have lost the 0.04
            is(Some(20000.04), None, (1920, 1080)),
            is(None, None, (64, 48)),
        ];
        assert_eq!(told, want);
        for no in [
            "[error] n: 0 pts: 1 s:1x1",
            "n: pts: 1 pts_time:1 s:1x1 iskey:1",
            "nn:1x pts:1 pts_time:1 s:1x1 iskey:1",
            "",
        ] {
            assert_eq!(c.read(no), None, "{no}");
        }
    }

    #[test]
    fn uneven_times_get_a_rate_that_no_picture_is_lost_in() {
        assert_eq!(rate(Some(30.0), Some(30.0)), Some(30.0));
        assert_eq!(rate(Some(29.8), Some(30.0)), Some(29.8), "a wrong length in the file");
        assert_eq!(rate(Some(17.0), Some(60.0)), Some(60.0));
        assert_eq!(rate(Some(29.9), Some(90000.0)), Some(1000.0));
        assert_eq!(rate(Some(1000.0), Some(1000.0)), Some(1000.0));
        assert_eq!(rate(Some(0.0001), Some(0.00005)), Some(1.0), "two pictures in five hours");
        assert_eq!((rate(None, Some(25.0)), rate(None, None)), (Some(25.0), None));
    }

    fn px(white: f64) -> Pixels {
        Pixels { cols: 1, rows: 1, lum: vec![0.5], white, black: 0.0, diff: None, frames: None, tiles: None }
    }
    /// the picture that is left, its first frame and its length
    type Left = (usize, u64, u32);
    /// what is left of the pictures, and the frames of the film
    fn reel(fps: f64, stop: Option<u64>, times: &[(f64, f64)]) -> R<(Vec<Left>, u64)> {
        let mut r = Reel { fps, stop, first: None, now: None, next: None, samples: vec![] };
        let mut last = 0;
        for (n, (t, length)) in times.iter().enumerate() {
            match r.place(*t, *length)? {
                Place::Beyond => {}
                Place::Same => last = n,
                Place::Next => {
                    if let Some((at, next)) = r.next {
                        r.close(at, next, px(last as f64));
                    }
                    last = n;
                }
            }
        }
        let frames = r.finish(px(last as f64));
        let of = |l: &Line| match l {
            Line::Sample(Sample { t, pixels: Some(p), .. }) => {
                (p.white as usize, (t * fps).round() as u64, p.frames.unwrap_or(1))
            }
            _ => panic!("no picture"),
        };
        Ok((r.samples.iter().map(of).collect(), frames))
    }
    #[test]
    fn pictures_stand_until_the_next_one() {
        let d = 0.1;
        // even times, from any start
        for start in [0.0, 7.31, -3.0] {
            let t: Vec<_> = (0..4).map(|k| (start + k as f64 * d, d)).collect();
            assert_eq!(reel(10.0, None, &t), Ok((vec![(0, 0, 1), (1, 1, 1), (2, 2, 1), (3, 3, 1)], 4)), "{start}");
        }
        // a far gap is one picture with its length
        assert_eq!(reel(10.0, None, &[(0.0, d), (20_000.0, d)]), Ok((vec![(0, 0, 200_000), (1, 200_000, 1)], 200_001)));
        // two at the same time, and one that goes back: the later one is shown
        let t = [(0.0, d), (0.1, d), (0.1, d), (0.04, d), (0.2, d)];
        assert_eq!(reel(10.0, None, &t), Ok((vec![(0, 0, 1), (3, 1, 1), (4, 2, 1)], 3)));
        // one picture, with a length, with none, and with a length below 0
        assert_eq!(reel(10.0, None, &[(5.0, 2.0)]), Ok((vec![(0, 0, 20)], 20)));
        assert_eq!(reel(10.0, None, &[(5.0, 0.0)]), Ok((vec![(0, 0, 1)], 1)));
        assert_eq!(reel(10.0, None, &[(5.0, -9.0)]), Ok((vec![(0, 0, 1)], 1)));
        // what comes after the end that was asked for
        let t: Vec<_> = (0..9).map(|k| (k as f64 * d, d)).collect();
        assert_eq!(reel(10.0, Some(2), &t), Ok((vec![(0, 0, 1), (1, 1, 1)], 2)));
        assert_eq!(reel(10.0, Some(5), &[(0.0, d), (0.2, 9e9)]), Ok((vec![(0, 0, 2), (1, 2, 3)], 5)));
        // longer than a day
        let e = reel(30.0, None, &[(0.0, d), (90_000.0, d)]).unwrap_err();
        assert!(e.contains("comes at 90000 s, and a video may be 24 hours long"), "{e}");
        let e = reel(30.0, None, &[(0.0, d), (1.0, 1e300)]).unwrap_err();
        assert!(e.contains("the last picture ends at"), "{e}");
        assert!(reel(1000.0, None, &[(0.0, d), (86_399.0, d)]).is_ok());
    }
    /// Against the slow way: every frame of the film is asked which picture is the last one that came by then.
    #[test]
    fn prop_pictures_stand_until_the_next_one() {
        let mut r = film_core::testkit::Rng(8);
        let (mut held, mut lost) = (0, 0);
        for round in 0..2000 {
            let fps = [1.0, 10.0, 24.0, 30.0, 1000.0][r.below(5)];
            let mut t = r.range(-5.0, 5.0);
            let mut times = vec![];
            for _ in 0..1 + r.below(12) {
                times.push((t, r.range(0.0, 0.3)));
                t += [0.0, 1.0 / fps, 0.4 / fps, r.range(0.0, 3.0)][r.below(4)];
            }
            let (got, frames) = reel(fps, None, &times).unwrap();
            let at = |t: f64| (t * fps).round() as i64 - (times[0].0 * fps).round() as i64;
            let end = at(times[times.len() - 1].0 + times[times.len() - 1].1).max(at(times[times.len() - 1].0) + 1);
            assert_eq!(frames as i64, end, "round {round}");
            let mut shown = got.iter().flat_map(|(n, _, long)| std::iter::repeat_n(*n, *long as usize));
            for k in 0..end {
                let want = times.iter().rposition(|x| at(x.0) <= k);
                assert_eq!(shown.next(), want, "round {round}, frame {k}: {times:?} {got:?}");
            }
            assert_eq!(shown.next(), None);
            held += got.iter().filter(|g| g.2 > 1).count();
            lost += times.len() - got.len();
        }
        println!("pictures: {held} stand for more than a frame, {lost} are replaced in their frame");
        assert!(held > 1000 && lost > 500);
    }
}
