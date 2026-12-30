# human.slide

Who stands or walks has a foot that holds. Grade: **INFO** (3D). Code: [crates/3d/src/human.rs](../../crates/3d/src/human.rs).

Needs a rig; declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

While a person stands or walks and a foot is flat on its lowest level, one of the two feet holds its place: they do not both go on, for 0.15 s or more, over more than far along the ground.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `far` | 0.06 | of the leg | 5 cm of a grown person: more than the rounding of a recorded step (choice) |

Change one in video2proof.toml:

```toml
[check."human.slide"]
far = 0.06
```

## Why a finding is right

A foot holds when its ankle or its toes go slower than 0.15 of a leg a second along the ground, taken over 0.1 s, so a foot that turns on its heel or its ball holds. While none holds, the way of the slower foot is added up. A step, however low, has the other foot to stand on; a walk that is played at the wrong speed has none. A foot is flat while ankle and toes are within 0.03 of a leg of the lowest twentieth of their heights. A person stands or walks while the hips are over 0.75 of a leg above the ground, the trunk leans by less than 45 degrees, and it goes slower than people do when they begin to run (a Froude number of 0.5, with g for a leg of 0.86 m).

## What it does not see

INFO only: skating, a dance step, a moving floor or a walk on the spot slides too, and so may a step onto a thing. One foot that slides while the other one holds is not seen, since a low step looks the same; for that declare a contact, and touch.slide gives a FAIL. A slide slower than 0.15 of a leg a second is not seen. Running, sitting, kneeling and lying are UNSURE. Climbing and being in the air are not told apart from walking; there most often no foot is flat on its lowest level, and then nothing is judged. On stairs and slopes a foot is flat only on the lowest step.

## How to fix a finding

Hold the foot in the world while it stands, or let the body move at the speed of its steps.

## Tests

- `good_human_slide` in `crates/3d/src/human_tests.rs`: a film without the fault gives no finding.
- `bad_human_slide` in `crates/3d/src/human_tests.rs`: a film with the fault gives it, at the right time.
- `prop_human_slide` in `crates/3d/src/human_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/human.slide__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/human.slide__bad.jsonl --only human.slide
INFO  human.slide  1.250-1.650 s  line 29
      both feet of walker slide, 0.36 of a leg while it stands or walks (0.06 is the most), worst at 1.600 s
      fix: hold the foot in the world while it stands, or let the body move at the speed of its steps
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## When a person stands or walks

Only then is a foot judged; at other times the check is UNSURE and says when and why. The line to running is a Froude number of 0.5, the square of the speed over g times the length of the leg: people change from walking to running near it, whatever their size (Kram, Domingo and Ferris 1997, [Effect of reduced gravity on the preferred walk-run transition speed](https://journals.biologists.com/jeb/article/200/4/821/7425/Effect-of-Reduced-Gravity-on-The-Preferred-Walk)). It is a mean, so near the line the state is a guess. g is taken for a leg of 0.86 m, a choice for a grown person, and in the same measure for any other size: a leg of 0.80 or 0.95 m would move that speed by 4 or 5 percent.

## On what it was tried

It was tried on 30 December 2026 on 42 films that are not in the repository: 31 recordings of people (walking, dancing, climbing, sitting down, jumping; 20 of them were kept back and run once, after the last change of a rule) and 11 clips of the sample character of a game engine, at 30 to 33 poses a second, up to 20 s each. Faults were then put into copies of each film.

- A finding on 1 of the 42, for 0.13 s, where a person steps up onto something. On 19 of them a part was UNSURE.
- The whole body moved by 0.35 of a leg within 0.6 s or less while a foot stood: 38 of 40 found, and 23 of 23 where all of the film is standing or walking.
- 90 films made by a script (walking, side steps, turning, waving, squats, jumps, a walk drawn on twos, noise; nine rates from 12 to 120 pictures a second, three sizes from a leg of 0.05 to one of 86, any direction): no finding. The slide put into them: 90 of 90 found.
- The first 11 recordings at their own rate, up to 120 pictures a second, and with legs of 0.05 and of 86: the same verdicts.
- 12 clips of a drawn hero, which are not among the 42: findings on 4, in which both feet move at once.

The inner numbers, 0.15 of a leg a second, 0.15 s and 0.03 of a leg, are choices that were made after looking at the first 22 films. The law was changed on the way. The first one said that a flat foot must not travel, and it was wrong on 4 of 11 clips: in a low step the foot is 1 to 2 cm up, and the other one stands.

## Why it only warns

People move in more ways than a rule holds. An older set of rules for the whole body, made on 19 recorded people, failed on 5 of them when each was left out in turn. A check for people who float was built with this one and is not here: with a known ground it still found floating in 4 of 20 recordings, where the person climbed or stood on something.
