# sound.start

The sound begins with the film. Grade: **FAIL** (sound). Code: [crates/2d/src/sound.rs](../../crates/2d/src/sound.rs).

Needs the sound of a video (sound). Without that the check is SKIP, not PASS.

## The law

Within late seconds of the first picture there is a step of 5 ms that is no more than under dB below the level of the film's own sound.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `late` | 1 | s | long enough for a fade from silence, short enough to be missed when nothing comes (choice) |
| `under` | 40 | dB | a sound this far under the rest is lost in the room of the listener (choice) |

Change one in video2proof.toml:

```toml
[check."sound.start"]
late = 1
```

## Why a finding is right

The level of the film's own sound is the mean power of all steps of 5 ms over -70 dBFS that are no more than 10 dB under the mean of those. The first step that comes near it is looked for. Arithmetic on recorded numbers; the time is known to one step.

## What it does not see

INFO until you state a number: a silent first picture can be meant. A quiet sound that a listener would hear at night can lie more than under below a very loud film. A track with no sound in it at all is told as one that never begins.

## How to fix a finding

Let the sound begin with the first picture, or move it forward.

## Tests

- `good_sound_start` in `crates/2d/src/sound_tests.rs`: a film without the fault gives no finding.
- `bad_sound_start` in `crates/2d/src/sound_tests.rs`: a film with the fault gives it, at the right time.
- `prop_sound_start` in `crates/2d/src/sound_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/sound.start__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/sound.start__bad.jsonl --only sound.start
INFO  sound.start  0.000-1.600 s  line 2
      the first sound comes at 1.60 s (1 s is the most)
      fix: let the sound begin with the first picture, or move it forward
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026, with the default limits: 43 clips of speech in nine languages, one of noise, 14 pieces of music, 249 short sounds of desktop themes, editors and games, and 13 finished videos with a sound track, of which 11 are silent, all made by other people; and two sets of 120 films made by a script in four sizes, five frame rates, three rates of samples, one to six channels and four codecs, half of them with one planted fault. The first set showed faults in the program, so three things changed after it: how a constant offset is taken off (`sound.gap` had missed two silences), how `sound.stop` treats a fade, and the limit of `sound.click`. The numbers of planted faults are those of the second set.

No speech and no music began late. 2 of the short sounds did, and 11 of the 13 finished videos had a sound track with nothing in it. All 10 planted late starts were found.
