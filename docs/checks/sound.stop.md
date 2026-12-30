# sound.stop

No sound breaks off. Grade: **FAIL** (sound). Code: [crates/2d/src/sound.rs](../../crates/2d/src/sound.rs).

Needs the sound of a video (sound). Without that the check is SKIP, not PASS.

## The law

There is no time, but for the end of the track and a cut of the picture, at which the level falls by fall dB within 20 ms and stays 20 dB down for away seconds, when the sound had been going on evenly for even seconds or its background goes with it.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `fall` | 30 | dB | a sound that dies out in a room falls by a few dB in this time (choice) |
| `even` | 0.15 | s | a tap or a click is shorter and ends as fast as it began (choice) |
| `away` | 0.15 | s | longer than the closed lips before a p or the tongue before a t in speech (choice) |

Change one in video2proof.toml:

```toml
[check."sound.stop"]
fall = 30
```

## Why a finding is right

Steps of 5 ms are compared with the one 20 ms later, where the sound was no more than 30 dB under the level of the film's own sound. Even means that no 20 ms of the time before were 12 dB under the loudest 20 ms of it. A sound that is already 6 dB lower than it was 20 to 40 ms before is fading, not breaking. The background goes with it when what is left is 15 dB under the quietest 20 ms of the 0.3 s before. Arithmetic on recorded numbers; the time is known to one step.

## What it does not see

INFO until you state a number: a hard stop can be meant, and a gate on a voice makes them too. Where another sound covers the break the level does not fall, and nothing is said. A hole of under away seconds is not seen. A zero line of the wave that wanders slowly counts as sound, though nobody hears it, and its return can look like a break. The end of the track is not judged, because a loop ends like that. A change of the picture within 50 ms, seen in the film or declared as a cut, makes it an edit, and it passes.

## How to fix a finding

Fade the sound out over 50 ms or more, or let its echo ring on.

## Tests

- `good_sound_stop` in `crates/2d/src/sound_tests.rs`: a film without the fault gives no finding.
- `bad_sound_stop` in `crates/2d/src/sound_tests.rs`: a film with the fault gives it, at the right time.
- `prop_sound_stop` in `crates/2d/src/sound_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/sound.stop__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/sound.stop__bad.jsonl --only sound.stop
INFO  sound.stop  1.080-1.100 s  line 2
      the sound falls by over 60 dB in 20 ms and stays away, and it had been going on evenly
      fix: fade the sound out over 50 ms or more, or let its echo ring on
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## On what it was tried

On 30 December 2026, with the default limits: 43 clips of speech in nine languages, one of noise, 14 pieces of music, 249 short sounds of desktop themes, editors and games, and 13 finished videos with a sound track, of which 11 are silent, all made by other people; and two sets of 120 films made by a script in four sizes, five frame rates, three rates of samples, one to six channels and four codecs, half of them with one planted fault. The first set showed faults in the program, so three things changed after it: how a constant offset is taken off (`sound.gap` had missed two silences), how `sound.stop` treats a fade, and the limit of `sound.click`. The numbers of planted faults are those of the second set.

No finding on the 43 clips of speech and the 14 pieces of music. 8 of the 249 short sounds had findings. In 7 the wave shows a sound that ends within 30 ms: beeps, a ringing phone, a riser. One was wrong: after a busy tone the zero line of the wave wanders off and comes back, which nobody hears. All 10 planted breaks were found. In the first run a straight fade of 50 ms was called a break, and so was a made-up voice whose syllables ended within 10 ms; a sound that is already on its way down is let pass since then, and that is a test. A real voice behind a hard gate can still give a finding.
