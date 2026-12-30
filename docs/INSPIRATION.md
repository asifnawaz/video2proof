# Inspiration

video2proof takes ideas from other projects and no code. Each entry says what the idea was and what the project's licence is. Where a project is proprietary, only its public documentation was the source of the idea.

The column "checked" says how the licence is known: which copy of the licence file was read, or on which day (all of them on 23 December 2026, from the main branch or the page named). A row that says "not read" is open.

| project | licence | checked | the idea we took |
|---|---|---|---|
| three.js | MIT | yes, package 0.170.0 | The matrix layout (column-major, as in the film format), the frustum as six planes, and bounding boxes as the unit that checks reason about. |
| glTF 2.0 (Khronos) | sources of the specification CC BY 4.0; the published specification has the Khronos specification copyright, which lets anyone use and copy it unchanged | yes, LICENSE.adoc and the notice in the specification | Node, mesh, material and camera names, units of one metre, and the habit of a validator that names the field and the place of an error. |
| glTF Validator (Khronos) | Apache-2.0 | yes, package 2.0.0-dev.3.10 | A missing texture is a plain fact of the file, not an opinion, so it can be a FAIL. |
| Blender | GPL-3.0-or-later | yes, COPYING and release/license/license.md, main branch (5.4 alpha) | Track-to cameras and F-curves as the model of how a camera path is built, and depth of field from aperture and focus distance. |
| Godot | MIT | yes, LICENSE.txt, master branch (4.9 dev) | Collision shapes as simple boxes for solids, a spring arm that pushes a camera out of walls, and joint limits as declared ranges. |
| Bevy | MIT or Apache-2.0 | yes, LICENSE-MIT, LICENSE-APACHE and Cargo.toml, main branch (0.20.0-dev) | Ray casts and swept tests between two frames as the way to answer "did it pass through". |
| OpenUSD | Tomorrow Open Source Technology License 1.0, which is Apache-2.0 with another section 6 (trademarks) | yes, LICENSE.txt, release branch (26.08) | Stage metadata for up axis and metres per unit, so a film says its units instead of guessing them. |
| Cinemachine (Unity) | Unity Companion License 1.4: only for work made with a licensed Unity engine | yes, the licence page of package 3.1.8 and the text of the licence | Dead zones and screen margins for framing, and a collider that keeps a camera out of geometry. Ideas only; its code is not open for reuse. |
| Unreal Engine camera rig and Sequencer | proprietary | not read: the page of its licence refuses programs. No text and no code of it was used | Public documentation only: shots and cuts as the unit in which a line of action is judged. |
| Web Content Accessibility Guidelines 2.2 (W3C Recommendation, 12 December 2024) | W3C document licence, 2023 | yes, the licence page and the Recommendation | Contrast ratio and the flash thresholds, as named standards that a limit can point at. |
| Recommendation ITU-R BS.1770-4 (International Telecommunication Union, 2015) | copyright of the ITU; free to read | yes, the published text, on 30 December 2026. The later version 5 was not read | Loudness: the two filters, the weights of the channels, the blocks and the two gates. True peak: four points for each sample. The numbers of the filters for other rates are worked out here from its table for 48 kHz. |
| EBU R 128-2023, EBU Tech 3341-2023, EBU R37-2007 (European Broadcasting Union) | copyright of the EBU; free to read | yes, the three published texts, on 30 December 2026 | The target of `ebu-r128`, the test signals that the meter has to read right, and how far a sound may be from its picture. |
| AES TD1008 (Audio Engineering Society, 2021) | copyright of the AES; free to read | yes, on 30 December 2026. AES77-2023, which came after it, is sold and was not read | The target of `aes-td1008`. |
| Apple Podcasts for Creators, Spotify for Artists | public help pages | yes, on 30 December 2026 | The targets of `apple-podcasts` and `spotify`. |
| ripgrep | Unlicense or MIT | yes, the copyright file of its Debian package | How a small developer tool is adopted: one claim in the first screen, a result in the README, exit codes that mean something. |
| Biome | MIT or Apache-2.0 | yes, package 2.5.15 | JSON for tools, and a page for each rule. |
| bat, uv | MIT or Apache-2.0 | yes, both licence files and Cargo.toml of each (bat 0.27.0) | An honest list of what the tool does not do. |
| Remotion | its own licence, free for individuals and small companies | yes, package 4.0.543 | Video made by code is common and mostly unverified. That gap is what video2proof tries to fill; we use none of their code. |
| Motion Canvas, Manim | MIT | yes, LICENSE of Motion Canvas (3.17.2), LICENSE and LICENSE.community of Manim (0.22.1) | The same. |
| SARIF 2.1.0 (OASIS Standard, Errata 01, 28 August 2023) | OASIS notice: may be copied and built on when the notice stays | yes, the notices of the standard | The report format that code hosts and editors already read. |
| Camera Lens News 1 (Carl Zeiss, final version of December 1997) | all rights with the publisher | yes, [the document](https://web.archive.org/web/20120307192104/http://www.zeiss.com/C12567A8003B8B6F/EmbedTitelIntern/CLN01e/$File/CLN1.pdf) | One number: how large a blur circle may be, as a share of the diagonal, for the limit of `lens.focus`. |

The two crates that video2proof depends on, `serde` and `serde_json`, are MIT or Apache-2.0 (read in their packages).

## Method ideas that are not from one project

- Certified interval search for "did it ever happen", where a proven speed bound decides each span of time, instead of looking at a few frames.
- A property test against a slow second method as the price of a FAIL, in the spirit of property-based testing (QuickCheck, Hypothesis). The test code here is written by hand.
- Mutation checking: plant a bug in a scratch copy and see whether a test notices.
