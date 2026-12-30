# sound.clip

No wave is cut off at the top. Grade: **FAIL** (sound). Code: [crates/2d/src/sound.rs](../../crates/2d/src/sound.rs).

Needs the sound of a video (sound). Without that the check is SKIP, not PASS.

## The law

No channel holds samples samples or more on end that are all at or over the largest value of a 16-bit sample.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `samples` | 3 | samples on end | a wave may touch full scale with one sample, and with two when they lie on both sides of its top; three make a flat top (choice) |

Change one in video2proof.toml:

```toml
[check."sound.clip"]
samples = 3
```

## Why a finding is right

The samples are taken as the decoder gives them, at their own rate and as floating point numbers, and counted. A player that plays 16-bit samples makes each of them the same largest value. This is a count, with no error.

## What it does not see

INFO until you state a number: loud music is often made this way on purpose. Sound that was cut off and then turned down is not seen, and neither is most of what was cut off before a lossy codec, which rounds the flat tops. A square wave at full scale counts.

## How to fix a finding

Lower the sound before it is mixed or limited, not after.

## Tests

- `good_sound_clip` in `crates/2d/src/sound_tests.rs`: a film without the fault gives no finding.
- `bad_sound_clip` in `crates/2d/src/sound_tests.rs`: a film with the fault gives it, at the right time.
- `prop_sound_clip` in `crates/2d/src/sound_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/sound.clip__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/sound.clip__bad.jsonl --only sound.clip
INFO  sound.clip  0.200-0.300 s  line 2
      4 samples on end at or over full scale (3 make a flat top)
      fix: lower the sound before it is mixed or limited, not after
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026, with the default limits: 43 clips of speech in nine languages, one of noise, 14 pieces of music, 249 short sounds of desktop themes, editors and games, and 13 finished videos with a sound track, of which 11 are silent, all made by other people; and two sets of 120 films made by a script in four sizes, five frame rates, three rates of samples, one to six channels and four codecs, half of them with one planted fault. The first set showed faults in the program, so three things changed after it: how a constant offset is taken off (`sound.gap` had missed two silences), how `sound.stop` treats a fade, and the limit of `sound.click`. The numbers of planted faults are those of the second set.

4 of the 14 pieces of music and 14 of the 249 short sounds have flat tops: also true, and wanted by whoever made them loud. A planted run of flat tops was found in 9 of 10 films of the second set, but in the first set in none of the five that had gone through MP3, and only in the five that were not compressed. After a lossy codec look at `sound.peak` too.
