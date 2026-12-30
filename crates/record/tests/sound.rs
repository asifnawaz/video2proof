//! The sound of a video through the real ffmpeg: the times, the level and what happens when there is none.
use film_core::{film::Film, model::*, sound::loudness};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
use video2proof_record::{record, Options};

fn make(name: &str, args: &[&str]) -> Option<PathBuf> {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("film-sound");
    std::fs::create_dir_all(&d).unwrap();
    let f = d.join(name);
    let run = Command::new("ffmpeg").args(["-nostdin", "-v", "error", "-y"]).args(args).arg(&f).status();
    match run {
        Ok(s) => assert!(s.success(), "ffmpeg could not make {name}"),
        Err(_) => {
            eprintln!("ffmpeg is not installed: this test did not run");
            return None;
        }
    }
    Some(f)
}
fn read(f: &Path, o: &Options) -> Film {
    Film::from_lines(record(f, o).unwrap()).unwrap()
}
const PICTURE: [&str; 4] = ["-f", "lavfi", "-i", "color=c=gray:s=64x48:r=10:d=3"];
/// silence for a second, then a tone of 1000 Hz with a peak of -20 dBFS on two channels
const TONE: [&str; 4] =
    ["-f", "lavfi", "-i", "aevalsrc=0.1*sin(2000*PI*t)*gte(t\\,1)|0.1*sin(2000*PI*t)*gte(t\\,1):s=44100:d=3"];

/// the first step with a sound in it, in seconds of the film
fn begins(s: &Sound) -> f64 {
    s.start + s.level.iter().position(|v| *v > -4000).unwrap() as f64 / 200.0
}

#[test]
fn good_the_sound_of_a_video_is_measured_on_the_clock_of_the_picture() {
    let pcm = ["-c:v", "libx264", "-c:a", "pcm_s16le"];
    let Some(f) = make("tone.mkv", &[&PICTURE[..], &TONE, &pcm].concat()) else { return };
    let film = read(&f, &Options::default());
    let s = film.sound.as_ref().unwrap();
    assert_eq!((s.rate, s.channels, s.start, s.duration), (44_100, 2, 0.0, 3.0));
    assert_eq!((s.level.len(), s.peak.len(), s.begun, s.goes_on), (600, 30, false, false));
    assert!((begins(s) - 1.0).abs() < 0.006, "{}", begins(s));
    // 1 kHz on two channels reads as the level of its peak; three of the 20 blocks lie across its beginning
    let want = -20.0 + 10.0 * ((17.0 + 1.5) / 20.0f64).log10();
    assert!((loudness(s).unwrap() - want).abs() < 0.1, "{:?}", loudness(s));
    assert_eq!(film.header.ext, None);
    // a part: the picture and the sound start at the same place
    let part = read(&f, &Options { from: Some(0.5), to: Some(2.0), ..Options::default() });
    let s = part.sound.unwrap();
    assert!(s.begun && s.goes_on && (s.duration - 1.5).abs() < 0.01, "{} s", s.duration);
    assert!((begins(&s) - 0.5).abs() < 0.006, "{}", begins(&s));
}

#[test]
fn good_a_sound_that_starts_later_than_the_picture_keeps_its_time() {
    let late = ["-itsoffset", "0.7"];
    let codec = ["-c:v", "libx264", "-c:a", "aac", "-b:a", "128k"];
    let Some(f) = make("late.mp4", &[&PICTURE[..], &late, &TONE, &codec].concat()) else { return };
    let s = read(&f, &Options::default()).sound.unwrap();
    assert!((begins(&s) - 1.7).abs() < 0.03, "{}", begins(&s));
}

#[test]
fn good_no_sound_and_two_sounds() {
    let Some(f) = make("none.mp4", &[&PICTURE[..], &["-c:v", "libx264"]].concat()) else { return };
    let film = read(&f, &Options::default());
    assert!(film.sound.is_none() && film.header.ext.is_none());
    let two = ["-map", "0:v", "-map", "1:a", "-map", "1:a", "-c:v", "libx264", "-c:a", "pcm_s16le"];
    let film = read(&make("two.mkv", &[&PICTURE[..], &TONE, &two].concat()).unwrap(), &Options::default());
    assert!(film.sound.is_some() && film.header.ext.unwrap().to_string().contains("has 2 sound tracks"));
}
