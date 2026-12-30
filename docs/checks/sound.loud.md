# sound.loud

The film is as loud as it was meant to be. Grade: **FAIL** (sound). Code: [crates/2d/src/sound.rs](../../crates/2d/src/sound.rs).

Needs the sound of a video (sound). Without that the check is SKIP, not PASS.

## The law

The loudness of the whole sound, measured as in ITU-R BS.1770-4, lies between the limits of the loudness profile that was named, or no more than within LU from the target that was stated.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `within` | 1 | LU | EBU R 128-2023, item h: the tolerance where a target cannot be met in practice. Only used with a target of your own; the profile ebu-r128 has the same |
| `target` | 0 | LUFS | none: 0 stands for no target. There is no loudness that is right for every film, so state one or name a profile |

Change one in video2proof.toml:

```toml
[check."sound.loud"]
within = 1
```

## Why a finding is right

The recorder filters every channel with the two filters of BS.1770-4 and keeps the weighted power of every tenth of a second. From these come the blocks of 0.4 s, the two gates (-70 LUFS, and 10 LU under the mean) and the mean. The meter reads the test signals 1 to 5 of EBU Tech 3341 within their 0.1 LU, and that is the bound; under 22 kHz the filters bend near half the rate, and it is 0.3 LU.

## What it does not see

Without a target or a profile it is SKIP and only tells the number. EBU R 128 allows 1 LU to either side only where -23 LUFS cannot be met in practice, as in a live programme, and asks for -23 otherwise: PASS with ebu-r128 means inside that widest tolerance, not on the target. It also allows a film to be lower on purpose when that is said, which a file does not say. It is one number for the whole film: a film with a quiet and a loud half can meet it. Sound with one channel reads 3 LU lower than the same sound on two, because the Recommendation counts channels. More channels than 5.1, or an unknown order of them, is UNSURE. A service may turn a film up or down by itself, and most do not publish how.

## How to fix a finding

Turn the whole mix up or down by the difference, then look at sound.peak again.

## Tests

- `good_sound_loud` in `crates/2d/src/sound_tests.rs`: a film without the fault gives no finding.
- `bad_sound_loud` in `crates/2d/src/sound_tests.rs`: a film with the fault gives it, at the right time.
- `prop_sound_loud` in `crates/2d/src/sound_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/sound.loud__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/sound.loud__bad.jsonl --only sound.loud
skip  sound.loud: no target is stated. The film is at -20.9 LUFS. Name one with --loudness, or state it
SKIP  1 checks: 0 pass, 0 fail, 0 info, 0 unsure, 1 skip; 0 waived
Nothing was tested, so this says nothing about the film.
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026, with the default limits: 43 clips of speech in nine languages, one of noise, 14 pieces of music, 249 short sounds of desktop themes, editors and games, and 13 finished videos with a sound track, of which 11 are silent, all made by other people; and two sets of 120 films made by a script in four sizes, five frame rates, three rates of samples, one to six channels and four codecs, half of them with one planted fault. The first set showed faults in the program, so three things changed after it: how a constant offset is taken off (`sound.gap` had missed two silences), how `sound.stop` treats a fade, and the limit of `sound.click`. The numbers of planted faults are those of the second set.

The loudness was the same as that of the `ebur128` filter of ffmpeg on all 60 films that were compared, within 0.15 LU.
