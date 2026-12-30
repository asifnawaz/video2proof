# sound.length

Sound and picture end together. Grade: **FAIL** (sound). Code: [crates/2d/src/sound.rs](../../crates/2d/src/sound.rs).

Needs the sound of a video (sound). Without that the check is SKIP, not PASS.

## The law

The sound track ends no more than apart seconds before or after the last picture.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `apart` | 0.25 | s | over the 20 to 60 ms that the frames of a codec add, under what is noticed at the end (choice) |

Change one in video2proof.toml:

```toml
[check."sound.length"]
apart = 0.25
```

## Why a finding is right

The end of the sound is its first sample and its number of samples, both counted from the first picture; the end of the picture is the end of its last frame. Both are facts of the file. The picture is known to one frame.

## What it does not see

INFO until you state a number. A track of the right length can be silent at its end: sound.gap tells that. Players differ in what they do: some hold the last picture, some stop the sound.

## How to fix a finding

Cut both to one length when the film is written.

## Tests

- `good_sound_length` in `crates/2d/src/sound_tests.rs`: a film without the fault gives no finding.
- `bad_sound_length` in `crates/2d/src/sound_tests.rs`: a film with the fault gives it, at the right time.
- `prop_sound_length` in `crates/2d/src/sound_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/sound.length__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/sound.length__bad.jsonl --only sound.length
INFO  sound.length  1.500-2.500 s  line 2
      the sound ends 1.00 s before the picture (0.25 s is the most)
      fix: cut both to one length when the film is written
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026, with the default limits: 43 clips of speech in nine languages, one of noise, 14 pieces of music, 249 short sounds of desktop themes, editors and games, and 13 finished videos with a sound track, of which 11 are silent, all made by other people; and two sets of 120 films made by a script in four sizes, five frame rates, three rates of samples, one to six channels and four codecs, half of them with one planted fault. The first set showed faults in the program, so three things changed after it: how a constant offset is taken off (`sound.gap` had missed two silences), how `sound.stop` treats a fade, and the limit of `sound.click`. The numbers of planted faults are those of the second set.

No clean film had a finding, although a codec made some tracks up to 24 ms longer. All 10 tracks that were planted 0.8 s too short were found.
