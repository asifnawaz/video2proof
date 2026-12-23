# text.time

Text stays long enough to be read. Grade: **FAIL** (2D or pixels). Code: [crates/2d/src/legible.rs](../../crates/2d/src/legible.rs).

Needs 2D operations (ops). Without that the check is SKIP, not PASS.

## The law

A text that stays settled for a stretch of time has at most max_cps characters for each second of it.

## Limits

| name | default | unit | source |
|---|---|---|---|
| `max_cps` | 20 | characters a second | our choice; this default only gives INFO. A FAIL needs the user's own number |

Change one in video2proof.toml:

```toml
[check."text.time"]
max_cps = 20
```

## Why a finding is right

The stretch is a run of samples, each holding until the next, and its length is a difference of two sample times; the characters are counted in the string. The quotient is exact arithmetic. The limit is the user's own number, or an INFO default.

## What it does not see

Reading speed depends on the reader, the language and the words. The time is the settled time, without fades, and a text that is redrawn with a new string starts a new stretch. Text that is being typed or taken back letter by letter is read when it is whole, so its steps are not tested. A row of short texts in one place, such as a counter, is told once. In a sparse film a sample holds until the next, which can only make a stretch longer.

## How to fix a finding

Keep the text longer, or say less.

## Tests

- `good_text_time` in `crates/2d/src/legible.rs`: a film without the fault gives no finding.
- `bad_text_time` in `crates/2d/src/legible.rs`: a film with the fault gives it, at the right time.
- `prop_text_time` in `crates/2d/src/legible.rs`: random films, decided again by a second and slower method.
- Golden film: `crates/2d/tests/golden/text.time__bad.jsonl`.

## Example

```text
$ video2proof check crates/2d/tests/golden/text.time__bad.jsonl --only text.time
INFO  text.time  0.000-0.500 s  line 2
      "The next one leaves at ten" has 26 characters and stays 0.50 s, which is 52.0 characters a second (20 is the most)
      fix: keep the text longer, or say less
PASS  1 checks: 0 pass, 0 fail, 1 info, 0 unsure, 0 skip; 0 waived
```

<!-- written by hand from here on -->
