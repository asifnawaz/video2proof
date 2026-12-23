# text.contrast

Text differs from what lies under it. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/legible.rs](../../crates/2d/src/legible.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

Settled text that is meant to be read now has no tenth of its ink box on which its WCAG contrast ratio against what lies under it is under 3.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `min_ratio` | 3 | ratio | WCAG 2.2 SC 1.4.3, large text (18 point, or 14 point bold). The user's own number replaces it and turns the INFO band into a FAIL limit |
| `info_ratio` | 4.5 | ratio | WCAG 2.2 SC 1.4.3, all other text. A film has no points, so whether a text is large is not known: a ratio from min_ratio up to this is INFO unless the user stated min_ratio |
| `share` | 0.1 | of the ink box | a tenth of the letters is a word, not a speck (choice) |
| `hold` | 0.3 | s | shorter moments are part of a move (choice) |
| `faint` | 0.3 | alpha | WCAG 2.2 SC 1.4.3 leaves out pure decoration. A text that never gets over this alpha is taken as such, and only gives INFO (choice) |

Change one in video2proof.toml:

```toml
[check."text.contrast"]
min_ratio = 3
```

## Why a finding is right

Layers are composited on sRGB codes, as a canvas does. The ink box, cut to the frame, is cut along the edge of every layer under it; a layer with an outline is first cut into rectangles that it covers and small ones that the outline crosses. In each cell the ground is a colour known as a range per channel (a solid layer gives one value, a gradient the range that it has under the text, an unknown paint everything). Luminance rises with each channel and contrast is monotone in each luminance, so the best contrast a cell can have is exact in the range. A FAIL needs the best case of cells holding the share of the ink box to be under the limit; where only the worst case is under it the answer is UNSURE.

## What it does not see

WCAG leaves out decoration, logos and controls that are off, and a film does not say which text is one. So a low contrast is told as INFO, not FAIL, for: a text that never gets over the alpha faint; a text without a letter or a number (a big quote mark); a text with one at least 2.5 times smaller over it that reads well (a big number behind a heading); a text that never gets to an alpha of 0.95 and would read well at 1 (a watermark, a line that is not sung yet); and a text that later comes to read well, for as long as it takes to read it, because its own colour changes or that of the thing it stands on, smaller than half the frame (a button that is off, a placeholder that gives way to what is typed). Any other text is judged by what the viewer gets. It must be readable for as long as it takes to read it (hold, or 20 characters a second) at one time, or every moment at which it is hard to read is a FAIL. Before that time and after it, two things are told apart. It is not shown where it has the colour of its ground: a contrast up to 1.05 and no channel more than 8 codes apart, on all but a hundredth of its box (choice: at 1.10 a big pale title is seen). Before it has been read that is INFO, however long it lasts, when it comes to be readable because the text or a thing under it moves or fades, and UNSURE when it can be read from one frame to the next: a cut to another scene and a ground that comes too late are the same in the film. A change more than 8 times as large as the change next to it is such a jump, also when the thing drifts or creeps on after it (choice: an exponential ease-out over four frames has 5.7). After it has been read it is INFO, and may come at once. The message says until when it is not visible, for how long, and when it is faint for hold seconds or longer in between. Otherwise the text is seen and not readable: that is INFO for a second in one stretch (choice: a slow slide or wipe takes less) when what makes it readable, or ends that, moves or fades, and a FAIL when it is longer or comes from one frame to the next. A film with few samples does not tell how a text comes in or goes, and gives UNSURE. A real fault of one of these kinds is told as INFO only: a title that is white on white for three seconds after it was read is not reported as a fault. A soft shadow or glow that carries the letters gives UNSURE; an outline that is wide enough (4 percent of the font size on each side) is what the letters are read against. When a text is drawn twice in one place, the last copy counts. A text over text of its own colour is left to text.overlap. A solid layer painted over the text hides its cells from the count; one that lets light through and lies over all of the text takes light from it, like a fade; any other later layer makes its cells possible only, and where it is a known colour that lets light through (rain, confetti) no larger share than its own shapes cover. An unknown blend mode or effect makes the ground unknown. With more than 500 things over and under one text the answer is UNSURE. Decided at the samples; a sample holds until the next. Without header.background the ground under everything is unknown.

## How to fix a finding

Darken or lighten the text or what lies under it, or put a plain layer between them.

## Tests

- `good_text_contrast` in `crates/2d/src/legible.rs`: a film without the fault gives no finding.
- `bad_text_contrast` in `crates/2d/src/legible.rs`: a film with the fault gives it, at the right time.
- `prop_text_contrast` in `crates/2d/src/legible.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/text.contrast__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/text.contrast__bad.jsonl --only text.contrast
FAIL  text.contrast  0.000-1.000 s  line 2
      "Next one at ten" has a contrast of 2.06:1 at best on 100 percent of its box, and 3:1 is the least for large text
      fix: darken or lighten the text or what lies under it, or put a plain layer between them
FAIL  1 checks: 0 pass, 1 fail, 0 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
