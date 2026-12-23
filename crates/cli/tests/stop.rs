//! ffmpeg ends with the program, however the program ends.
#![cfg(unix)]
use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

fn runs(program: &str) -> bool {
    Command::new(program)
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}
/// A video of two hours, made of one second that is repeated without being encoded again.
fn long_video(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("stop-{name}"));
    std::fs::create_dir_all(&d).unwrap();
    let (one, long) = (d.join("one.mp4"), d.join("long.mp4"));
    let ffmpeg = |args: &[&str], out: &Path| {
        let mut c = Command::new("ffmpeg");
        assert!(c.args(["-nostdin", "-v", "error", "-y"]).args(args).arg(out).status().unwrap().success());
    };
    ffmpeg(
        &["-f", "lavfi", "-i", "color=c=gray:s=640x360:r=25:d=1", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-bf", "0"],
        &one,
    );
    ffmpeg(&["-stream_loop", "7199", "-i", one.to_str().unwrap(), "-c", "copy"], &long);
    long
}
fn ps(args: &[&str]) -> String {
    String::from_utf8(Command::new("ps").args(args).output().unwrap().stdout).unwrap()
}
/// The ffmpeg that this program started.
fn ffmpeg_of(p: &Child) -> Option<String> {
    ps(&["-A", "-o", "ppid=,pid=,comm="]).lines().find_map(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        (w[0] == p.id().to_string() && w[2].ends_with("ffmpeg")).then(|| w[1].to_string())
    })
}
/// A process that has ended may still be on the list until the system takes it off: Z.
fn lives(pid: &str) -> bool {
    let state = ps(&["-p", pid, "-o", "stat="]);
    !state.trim().is_empty() && !state.trim().starts_with('Z')
}
fn signal(sign: &str, pid: &str) {
    assert!(Command::new("kill").args([sign, pid]).status().unwrap().success());
}
fn until(most: Duration, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + most;
    while !done() {
        if Instant::now() > end {
            return false;
        }
        sleep(Duration::from_millis(20));
    }
    true
}

/// Kills the program in the middle of the video. frozen: its ffmpeg is stopped first, so that it cannot see that its pipe is
/// closed, and only the system can end it.
fn kill_it(video: &Path, sign: &str, path: Option<&Path>, frozen: bool) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_video2proof"));
    c.arg("check").arg(video).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(p) = path {
        c.env("PATH", p);
    }
    let mut p = c.spawn().unwrap();
    let mut child = None;
    let found = until(Duration::from_secs(20), || {
        child = ffmpeg_of(&p);
        child.is_some()
    });
    assert!(found, "no ffmpeg was started");
    let child = child.unwrap();
    sleep(Duration::from_millis(300));
    assert!(p.try_wait().unwrap().is_none() && lives(&child), "the video is too short for this test");
    if frozen {
        signal("-STOP", &child);
    }
    signal(sign, &p.id().to_string());
    p.wait().unwrap();
    let gone = until(Duration::from_secs(2), || !lives(&child));
    if !gone {
        signal("-KILL", &child); // leave nothing behind
    }
    assert!(gone, "ffmpeg lives on after {sign}, frozen: {frozen}");
}

#[test]
fn no_ffmpeg_is_left_when_the_program_is_killed() {
    if !runs("ffmpeg") {
        eprintln!("ffmpeg is not installed: this test did not run");
        return;
    }
    let video = long_video("kill");
    for sign in ["-KILL", "-TERM", "-INT"] {
        kill_it(&video, sign, None, false);
    }
    // without setpriv the closed pipe has to do it
    let bin = video.with_file_name("bin");
    let _ = std::fs::remove_dir_all(&bin);
    std::fs::create_dir_all(&bin).unwrap();
    for tool in ["ffmpeg", "ffprobe"] {
        let at = Command::new("sh").args(["-c", &format!("command -v {tool}")]).output().unwrap().stdout;
        std::os::unix::fs::symlink(String::from_utf8(at).unwrap().trim(), bin.join(tool)).unwrap();
    }
    kill_it(&video, "-KILL", Some(&bin), false);
    // a parent-death signal ends even an ffmpeg that does nothing
    let ties = Command::new("setpriv").args(["--pdeathsig", "KILL", "true"]).stderr(Stdio::null()).status();
    if cfg!(target_os = "linux") && ties.is_ok_and(|s| s.success()) {
        kill_it(&video, "-KILL", None, true);
    }
    let _ = std::fs::remove_file(video);
}
