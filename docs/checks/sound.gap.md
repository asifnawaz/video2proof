# sound.gap

The sound does not fall silent for long. Grade: **FAIL** (sound). Code: [crates/2d/src/sound.rs](../../crates/2d/src/sound.rs).

Needs the sound of a video (sound). Without that the check is SKIP, not PASS.

## The law

After the sound has begun there is no stretch of gap seconds or more in which every step of 5 ms is more than under dB below the level of the film's own sound.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `gap` | 2 | s | as in pixel.still for the picture: this long reads as a fault (choice) |
| `under` | 50 | dB | a quiet room or a low bed under a voice stays over it, an empty track does not (choice) |

Change one in video2proof.toml:

```toml
[check."sound.gap"]
gap = 2
```

## Why a finding is right

Steps of 5 ms under the line are counted on end. Arithmetic on recorded numbers; the length is known to two steps.

## What it does not see

INFO until you state a number: silence can be meant, and it is loudest after a noise. The silence before the first sound belongs to sound.start, and a track that ends before the picture to sound.length. One click in the middle makes two stretches of it. A film whose own sound is a few loud hits has a high level, so a very quiet bed between them can count as silence.

## How to fix a finding

Lay a quiet bed under the stretch, or shorten it.

## Tests

- `good_sound_gap` in `crates/2d/src/sound_tests.rs`: a film without the fault gives no finding.
- `bad_sound_gap` in `crates/2d/src/sound_tests.rs`: a film with the fault gives it, at the right time.
- `prop_sound_gap` in `crates/2d/src/sound_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/sound.gap__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/sound.gap__bad.jsonl --only sound.gap
INFO  sound.gap  1.000-3.400 s  line 2
      silence for 2.4 s, and then it goes on (2 s is the most)
      fix: lay a quiet bed under the stretch, or shorten it
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026, with the default limits: 43 clips of speech in nine languages, one of noise, 14 pieces of music, 249 short sounds of desktop themes, editors and games, and 13 finished videos with a sound track, of which 11 are silent, all made by other people; and two sets of 120 films made by a script in four sizes, five frame rates, three rates of samples, one to six channels and four codecs, half of them with one planted fault. The first set showed faults in the program, so three things changed after it: how a constant offset is taken off (`sound.gap` had missed two silences), how `sound.stop` treats a fade, and the limit of `sound.click`. The numbers of planted faults are those of the second set.

It found two pauses of over 2 s in the speech, the ends of two pieces of music that had already faded away, 7 silences in the recording of a talk over a screen, and the empty second half of one short sound. In the speech and the talk the filter `silencedetect` of ffmpeg finds the same silences, up to 0.2 s shorter, because it looks at single samples and not at 5 ms. Only 2 of the 13 finished videos have anything to hear, one talk in two versions, and all 7 are in one of them. Of 10 planted silences 9 were found within 30 ms; the codec Opus lets a sound die away for about 90 ms, so there the silence begins later.
