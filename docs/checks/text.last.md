# text.last

The last words of a page can be read. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/page.rs](../../crates/2d/src/page.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

When texts that came one after another leave together, each one that came after at least two of the others was settled for at least read seconds for each of its words.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `read` | 0.25 | s for each word | silent reading of English non-fiction, 238 words a minute on average (Brysbaert 2019, a review of 190 studies). An average is no law, so this default only gives INFO. A FAIL needs the user's own number |

Change one in video2proof.toml:

```toml
[check."text.last"]
read = 0.25
```

## Why a finding is right

Which texts leave together is read from the samples: they are drawn in the same sample and in none after it. The order in which they came is the order of their first samples. The settled time is a sum of differences of sample times. The limit is the user's own number, or an INFO default.

## What it does not see

It knows only words that are operations of their own; a line that is typed as one text is for text.time. Texts that are drawn until the end of the film are not tested, since a recording may stop early, and neither are single letters, which are often parts of a word. A word that is drawn again over the same word, or over its line, counts as settled for as long as the longer of the two. Whether something covers the text is not looked at. In a sparse film a sample holds until the next, which can only make a time longer.

## How to fix a finding

Let the page stand until its last word has been read, or start the next page with that word.

## Tests

- `good_text_last` in `crates/2d/src/page.rs`: a film without the fault gives no finding.
- `bad_text_last` in `crates/2d/src/page.rs`: a film with the fault gives it, at the right time.
- `prop_text_last` in `crates/2d/src/page.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/text.last__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/text.last__bad.jsonl --only text.last
INFO  text.last  1.200-1.400 s  line 14
      "nine" is settled for 0.20 s before it leaves at 1.40 s with the 3 texts that came before it (0.25 s is the least)
      fix: let the page stand until its last word has been read, or start the next page with that word
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
