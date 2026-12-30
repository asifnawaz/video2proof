# human.joint

Knees and elbows bend as those of people do. Grade: **INFO** (3D). Code: [crates/3d/src/human.rs](../../crates/3d/src/human.rs).

Needs a rig; declared intent, in the film or in video2proof.toml. Without that the check is SKIP, not PASS.

## The law

In a rig that is declared human, no knee is bent over knee degrees and no elbow over elbow degrees, and no knee is bent over back degrees toward the side to which the toes point.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `knee` | 165 | degrees | the most mobile group of the CDC study of 2003 to 2006 (girls from 2 to 8) bends it 152.6 on average; 12 more for single people (choice) |
| `elbow` | 165 | degrees | the same study: 152.9 on average; 12 more for single people (choice) |
| `back` | 15 | degrees | the same study: a knee goes 5.4 past straight on average in its most mobile group; 10 more for single people (choice) |

Change one in video2proof.toml:

```toml
[check."human.joint"]
knee = 165
```

## Why a finding is right

The bend is the angle between two lines, from the hip to the knee and from the knee to the ankle, or from the shoulder over the elbow to the wrist: 0 when straight. Seen from the shin, the thigh leans to one side and the toes point to one side. In a knee that is the same side, however far it is bent and the leg is turned. Both are taken square to the shin, and they count as opposite sides within 60 degrees. A second witness is the hinge of the knee, square to thigh and shin: it points to the left of the pelvis in both legs. Only when both say so is a knee bent the wrong way.

## What it does not see

INFO only: joints of a rig do not lie exactly where those of a person do, and a drawn figure may bend as it likes. An elbow that bends the wrong way is not seen, since the places of the joints do not tell which side is which, and neither are hips, shoulders, wrists, the neck and the twist of a limb. With no toes, with toes that point along the shin, or in a leg that is turned out by more than 60 degrees, the direction of a knee is not judged.

## How to fix a finding

Check the pole of the leg, the sign of the angle, and that the hand or foot is not pulled nearer than the bones allow.

## Tests

- `good_human_joint` in `crates/3d/src/human_tests.rs`: a film without the fault gives no finding.
- `bad_human_joint` in `crates/3d/src/human_tests.rs`: a film with the fault gives it, at the right time.
- `prop_human_joint` in `crates/3d/src/human_tests.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/3d/tests/golden/human.joint__bad.jsonl`.

## Example

```text
$ video2proof check crates/3d/tests/golden/human.joint__bad.jsonl --only human.joint
INFO  human.joint  0.400-0.700 s  line 12
      the left knee of walker is bent the wrong way by 70 degrees (15 is the most), worst at 0.500 s
      fix: check the pole of the leg, the sign of the angle, and that the hand or foot is not pulled nearer than the bones allow
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->

## Where the limits come from

The Normal Joint Range of Motion Study of the CDC measured more than 600 people without joint disease from November 2003 to July 2006 ([table](https://archive.cdc.gov/www_cdc_gov/ncbddd/jointrom/index.html), read on 30 December 2026). In its most mobile group, girls of 2 to 8 years, a knee bends 152.6 degrees and goes 5.4 past straight on average, and an elbow bends 152.9. These are means and not the most that a person can do, and no source was found for that, so what is added to them is a choice.

## Which joints it finds

The names were tried as lists, and on files from several makers; no VRM or Rigify file was at hand. Names are split into words, so `mixamorig:LeftUpLeg`, `J_Bip_L_UpperLeg`, `DEF-thigh.L`, `thigh_l`, `Bip001 L Thigh` and `lThigh` are all the left upper leg. Helpers such as `ORG-`, `MCH-`, `ik`, `twist` and `end` are passed over. The hips are the nearest joint above both legs, and the chest the nearest one above both arms. When one is not found the check is UNSURE and names it; write it in `[[human]]`, for example `left_foot = "Bone.012"`.

## On what it was tried

It was tried on 30 December 2026 on 42 films that are not in the repository: 31 recordings of people (walking, dancing, climbing, sitting down, jumping; 20 of them were kept back and run once, after the last change of a rule) and 11 clips of the sample character of a game engine, at 30 to 33 poses a second, up to 20 s each. Faults were then put into copies of each film.

- A finding on 1 of the 42: a deep squat in which the recorded knee reaches 167 degrees.
- A knee bent the wrong way by 45 degrees for 0.4 s: 41 of 42 found. An elbow folded to 175 degrees for 0.3 s: 42 of 42.
- 90 films made by a script (walking, side steps, turning, waving, squats, jumps, a walk drawn on twos, noise; nine rates from 12 to 120 pictures a second, three sizes from a leg of 0.05 to one of 86, any direction): no finding. Knee and elbow put into them: 90 of 90 found each.

That the two sides must agree within 60 degrees is a choice that was made after looking at the first 11 recordings. A first version asked only the toes, and called a knee wrong when a recorded foot had tipped over. Therefore two witnesses are needed now.

## Why it only warns

People move in more ways than a rule holds. An older set of rules for the whole body, made on 19 recorded people, failed on 5 of them when each was left out in turn. This check asks far less, but 31 recordings are few.
