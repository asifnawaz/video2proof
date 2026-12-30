# sound.peak

The wave stays under the ceiling. Grade: **FAIL** (sound). Code: [crates/2d/src/sound.rs](../../crates/2d/src/sound.rs).

Needs the sound of a video (sound). Without that the check is SKIP, not PASS.

## The law

The true peak of the sound, measured with the samples and three points between each two of them, is nowhere over peak dBTP.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `peak` | 0 | dBTP | full scale: a wave over it cannot be played as it is (ITU-R BS.1770-4, annex 2). A loudness profile brings its own ceiling |

Change one in video2proof.toml:

```toml
[check."sound.peak"]
peak = 0
```

## Why a finding is right

The points between the samples come from a sinc under a Kaiser window, four times the rate, as BS.1770-4, annex 2, asks for. A wave between the points may go higher, never lower, so a finding stays true. The meter reads the test signals 15 to 19 of EBU Tech 3341 within their tolerance; the ripple of the filter is under 0.01 dB, and 0.1 dB is taken as the bound.

## What it does not see

INFO until a limit or a loudness profile is stated: much finished music goes over full scale, and few people hear it. The highest tones may peak up to 0.7 dB higher than is measured. What is measured is the finished file; a service that codes it once more can add some tenths of a decibel.

## How to fix a finding

Lower the ceiling of the limiter, or turn the mix down by the difference.

## Tests

- `good_sound_peak` in `crates/2d/src/sound_tests.rs`: a film without the fault gives no finding.
- `bad_sound_peak` in `crates/2d/src/sound_tests.rs`: a film with the fault gives it, at the right time.
- `prop_sound_peak` in `crates/2d/src/sound_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/sound.peak__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/sound.peak__bad.jsonl --only sound.peak
INFO  sound.peak  0.600-0.700 s  line 2
      the wave reaches 0.8 dBTP (0 is the most); one tenth of a second is over it
      fix: lower the ceiling of the limiter, or turn the mix down by the difference
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026, with the default limits: 43 clips of speech in nine languages, one of noise, 14 pieces of music, 249 short sounds of desktop themes, editors and games, and 13 finished videos with a sound track, of which 11 are silent, all made by other people; and two sets of 120 films made by a script in four sizes, five frame rates, three rates of samples, one to six channels and four codecs, half of them with one planted fault. The first set showed faults in the program, so three things changed after it: how a constant offset is taken off (`sound.gap` had missed two silences), how `sound.stop` treats a fade, and the limit of `sound.click`. The numbers of planted faults are those of the second set.

The true peak was the same as that of the `ebur128` filter of ffmpeg, within 0.3 dB, on every film that was compared. 6 of the 14 pieces of music and 30 of the 249 short sounds go over full scale. That is true of them, and it is why this gives INFO.
