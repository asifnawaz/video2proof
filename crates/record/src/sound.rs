//! The sound of a video, measured while ffmpeg decodes it. The samples come at the rate of the file and as floating point
//! numbers, so nothing is cut off on the way, and film_core::sound turns them into one line. A video whose sound cannot be
//! read is still a film: the reason stands in the notes of the recorder.
use crate::{
    container::Container,
    video::{answer, input, left, tied, Running},
    Options,
};
use film_core::{
    model::Sound,
    sound::{weights, Meter},
};
use serde_json::Value;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::process::{ChildStdout, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

/// A second ffmpeg that decodes the sound while the first one decodes the pictures.
pub(crate) struct Listening {
    child: Running,
    heard: Receiver<Result<Meter, String>>,
    part: [bool; 2],
}

/// Starts to listen. None: the file has no sound. What a reader of the report should know goes into notes.
pub(crate) fn listen(
    kind: Container,
    path: &Path,
    o: &Options,
    until: Instant,
    notes: &mut Vec<String>,
) -> Option<Listening> {
    let mut ask = tied("ffprobe");
    ask.args([
        "-v",
        "error",
        "-select_streams",
        "a",
        "-show_entries",
        "stream=channels,sample_rate,channel_layout",
        "-of",
        "json",
    ])
    .args(input(kind, path));
    let (_, said, _) = answer(ask, "ffprobe", until).ok()?;
    let v: Value = serde_json::from_slice(&said).ok()?;
    let streams = v.get("streams")?.as_array()?;
    let s = streams.first()?;
    let channels = s.get("channels").and_then(Value::as_u64).unwrap_or(0) as usize;
    let rate = s.get("sample_rate").and_then(Value::as_str).and_then(|r| r.parse::<u32>().ok()).unwrap_or(0);
    let layout = s.get("channel_layout").and_then(Value::as_str).unwrap_or("");
    if streams.len() > 1 {
        notes.push(format!("the video has {} sound tracks; the first one was measured", streams.len()));
    }
    let meter = match Meter::new(rate, channels, weights(layout, channels)) {
        Ok(m) => m,
        Err(_) => {
            notes.push("the sound could not be read: the file does not say its rate or its channels".into());
            return None;
        }
    };
    let mut cmd = tied("ffmpeg");
    cmd.args(["-nostdin", "-hide_banner", "-nostats", "-v", "error"]);
    let from = o.from.filter(|f| *f > 0.0);
    if let Some(f) = from {
        cmd.arg("-ss").arg(format!("{f}"));
    }
    cmd.args(input(kind, path));
    if let Some(to) = o.to {
        cmd.arg("-t").arg(format!("{}", to - o.from.unwrap_or(0.0)));
    }
    // a gap in the times of the file becomes silence, so that the number of a sample tells its time
    cmd.args([
        "-map",
        "0:a:0",
        "-vn",
        "-sn",
        "-dn",
        "-af",
        "aresample=async=1:first_pts=0",
        "-c:a",
        "pcm_f32le",
        "-f",
        "f32le",
        "pipe:1",
    ]);
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = match cmd.spawn() {
        Ok(c) => Running(c),
        Err(_) => {
            notes.push("the sound could not be read: ffmpeg did not start a second time".into());
            return None;
        }
    };
    let out = child.0.stdout.take()?;
    let (say, heard) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = say.send(measure(out, meter));
    });
    Some(Listening { child, heard, part: [from.is_some(), o.to.is_some()] })
}

fn measure(mut out: ChildStdout, mut meter: Meter) -> Result<Meter, String> {
    let (mut bytes, mut kept) = (vec![0u8; 1 << 16], 0);
    let mut turn: Vec<f32> = Vec::with_capacity(1 << 14);
    let whole = 4 * meter.channels();
    loop {
        let n = match out.read(&mut bytes[kept..]) {
            Ok(0) => return Ok(meter),
            Ok(n) => kept + n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.to_string()),
        };
        let use_ = n - n % whole;
        turn.clear();
        turn.extend(bytes[..use_].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])));
        meter.push(&turn);
        bytes.copy_within(use_..n, 0);
        kept = n - use_;
    }
}

impl Listening {
    /// The line of the film. first: the time of the first picture on the clock of the file.
    pub(crate) fn finish(mut self, first: f64, until: Instant, notes: &mut Vec<String>) -> Option<Sound> {
        let heard = self.heard.recv_timeout(left(until));
        let ended = heard.is_ok() && self.child.end(until, 0).is_ok_and(|s| s.success());
        let sound = heard.ok().and_then(Result::ok).and_then(|m| m.finish(-first));
        match sound {
            // a track that broke off would look like one that ends early
            Some(s) if ended => Some(Sound { begun: self.part[0], goes_on: self.part[1], ..s }),
            _ => {
                notes.push("the sound could not be read to its end, so it was left out".into());
                None
            }
        }
    }
}
