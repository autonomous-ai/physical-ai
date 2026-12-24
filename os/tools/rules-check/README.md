# rules-check

A pull request that adds a rule to the programs lists it here, and one that adds a judgment fails. The rules it holds to
are in [design-rules.md](../../docs/design-rules.md); the issue is #12820.

    python3 -B -I os/tools/rules-check/check.py --base origin/first/brain-v3

It looks only at what a change adds: named numbers, times and word lists, bare times in the code, and "never", "always"
or "at most" lines given to a model. It prints a row for each, ready to paste.

## The register

`register/<crate>.tsv`, one file per crate, rows sorted, three fields split by tabs:

| place | kind | why |
|---|---|---|
| `thought/describe.rs WITHIN` | `plumbing` | the model call's timeout |
| `call/asked.rs STOPS` | `judgment` | 24 Dec audit: a word list decides what "stop" is |
| `prompts/record.md Never say …` | `judgment` | 24 Dec audit |

- **place:** `crate/file NAME`, the file's path under the crate's `src/`, or `crate/file Type::NAME` for one inside an
  `impl`. A line in a prompt file goes into
  `register/prompts.tsv`, under the file's name.
- **kind:** `safety`, `signal`, `reflex` or `plumbing` for a rule that stays; `judgment` for one that should be the
  model's.
- **why:** one line a reviewer can check.

Rules already in the code need no row to pass, and listing one as a `judgment` always passes: the audit's are listed so
the count can go down. A judgment the change itself adds passes only when its why cites the PM's ruling, `ruled c<comment id>`. The check can't tell a
judgment called `plumbing`; the row is in the diff for the reviewer to read.

## What it doesn't find

A bare number in a comparison (`if n > 3`), a rule written as plain code (`if asleep && called`), and a changed value,
which it prints as a note. Those are the reviewer's.
