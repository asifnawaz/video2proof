# sound.click

No click. Grade: **FAIL** (sound). Code: [crates/2d/src/sound.rs](../../crates/2d/src/sound.rs).

Needs the sound of a video (sound). Without that the check is SKIP, not PASS.

## The law

There is no step of 5 ms, but for a cut of the picture, in which one sample stands out of the line between its neighbours by more than the level of the film's own sound, and by over dB more than any sample does from 10 to 40 ms before and after it.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `over` | 26 | dB | twenty times as far as the sound around it (choice) |

Change one in video2proof.toml:

```toml
[check."sound.click"]
over = 26
```

## Why a finding is right

A smooth wave has samples close to the line between their neighbours; two pieces that do not meet leave one that is far from it. The recorder writes for every 5 ms how far the farthest one was. A click is alone: a hit on a drum goes on after it began. Arithmetic on recorded numbers; the time is known to one step.

## What it does not see

INFO until you state a number: a key, a mouse, a spark or a drop of water can be this short, and meant. A click in the middle of noise or of cymbals is covered, and not seen. At a low rate of samples a click is less sharp, so fewer are found. Three or more within 2 s of each other are told as one row, so a fault among wanted ticks is seen only when it is 10 dB larger than they are. A lossy codec blurs it, and a low bit rate can hide it.

## How to fix a finding

Cut where the wave crosses zero, or fade over 5 ms on both sides of the cut.

## Tests

- `good_sound_click` in `crates/2d/src/sound_tests.rs`: a film without the fault gives no finding.
- `bad_sound_click` in `crates/2d/src/sound_tests.rs`: a film with the fault gives it, at the right time.
- `prop_sound_click` in `crates/2d/src/sound_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/sound.click__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/sound.click__bad.jsonl --only sound.click
INFO  sound.click  0.600-0.605 s  line 2
      one sample jumps 48 dB farther than any near it (26 is the most)
      fix: cut where the wave crosses zero, or fade over 5 ms on both sides of the cut
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026, with the default limits: 43 clips of speech in nine languages, one of noise, 14 pieces of music, 249 short sounds of desktop themes, editors and games, and 13 finished videos with a sound track, of which 11 are silent, all made by other people; and two sets of 120 films made by a script in four sizes, five frame rates, three rates of samples, one to six channels and four codecs, half of them with one planted fault. The first set showed faults in the program, so three things changed after it: how a constant offset is taken off (`sound.gap` had missed two silences), how `sound.stop` treats a fade, and the limit of `sound.click`. The numbers of planted faults are those of the second set.

No finding on the 43 clips of speech and the 14 pieces of music, and one on the 249 short sounds: a key that is pressed. 9 of 10 planted clicks were found; the one that was missed lay between loud keys. In the first run the limit was 20 dB, and 3 of the 14 pieces of music had findings of up to 23 dB with nothing to see in the wave. The limit was raised because of these same pieces, so they are no proof of it. One more piece of music that it had not seen gave no finding; that is too few to call it proven, and other music may still give one.

Clicks in a row were single findings then. Now they are one. On 806 films, these and later ones, every click that was found before is still found, the planted ones among them. None of these films has a row of clicks, so the limits of a row (three, 2 s, 10 dB) are choices that only made tests have tried.
