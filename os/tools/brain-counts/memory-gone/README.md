# Forgotten means gone everywhere

The MEMORY row "Forgotten means gone everywhere" (#13092), counted. A 10 is: after a yes nothing of it is left in
any place on the lamp, and it never comes up again. `gone.py` drives the built `pai-memory` (`--memory-days
--bus-root`, the product unit's switches, MiniLM on) over its own socket, one JSON line per request, as
`../memory-same/same.py` does on `memory-builder/count-same-after-restart`.

```sh
# from os/ of this branch; the cargo shim and rrun pick the build Mac (the Mac Studio first while it has room):
cargo build --locked --release -p pai-memory --bin pai-memory
~/lamp-rows/v2/rrun 'python3 -I tools/brain-counts/memory-gone/gone.py --binary target/release/pai-memory
  --model ~/models/minilm-l6-v2-models-2026-12-08 --out /tmp/memory-gone.json'
python3 -I tools/brain-counts/memory-gone/gone.py --self-test   # the file, SQLite and FTS5-token checks, no binary
```

`--only WAY ...` runs some ways. It writes only `--out` and its own temp folders under `/tmp`, which it removes. The
SQLite reads are this Python's `sqlite3` (the run records its version): a lamp's Python 3.40 sqlite can't read
memory's FTS5 after a delete, so run it on the Studio (Python 3.9.6, SQLite 3.54.0 on 29 Dec).

## Every place memory keeps what a person told (first/brain-v3 `7de9657a9b`)

`pai-memory`'s directory (`--dir`, `/var/lib/pai-memory` on a lamp) holds all of it. `pai-learn` keeps nothing on
disk: its place per speaker is in its process (`learn/src/learner.rs:166`), its lists are memory's learned pages.

| Place | Where (file:line) | Holds words | Cleaned by |
|---|---|---|---|
| Days store `memory-days.sqlite3` | `memory/src/days.rs:24`; `PRAGMA secure_delete=ON`, `journal_mode=DELETE` `days.rs:465` | yes | every forget, through `erase` `days.rs:5855` |
| `entries` (exchanges, kept things, observations: the night's facts, episodes, chapters) | `days.sql:11` | yes | `erase` |
| FTS5 `search` (+ its shadow tables), `secure-delete` | `days.sql:61-64` | yes | `erase` `days.rs:5874` |
| `semantic_vectors` (MiniLM vectors) | `semantic/local.rs:33`, `ON DELETE CASCADE` | a vector of the words | the cascade; `semantic_forgotten` after each request `days_protocol.rs:2213` |
| `sessions` (a session's note) | `days.sql:39` | yes | `erase` blanks every session of the person `days.rs:5866` |
| `jobs` (tidy backlog), `nightly_jobs`, `nightly_weeks`, `summary_jobs` | `days.sql:50,167,184,199` | ids (jobs: `input`) | `erase` `days.rs:5869`; forget_all / forget_person |
| `summaries` (a person's one summary) | `days.sql:214` | yes | when any row it rests on goes `summaries.rs:445` |
| `nightly_items`, `nightly_lines`, `nightly_read`, `nightly_forgets`, `nightly_nights` | `days.sql:155,262,250,229,237` | `detail` JSON | cascade / `nightly::with_doomed` `nightly.rs:1952` |
| `sources`, `replacements`, `origins`, `said_again`, `speakers`, `left_there`, `event_days`, `follow_ups`, `follow_up_offers`, `app_facts`, `agent_asks` | `days.sql:28-339` | ids (`agent_asks.asked`: words) | cascade on `entries` |
| `roles` | `days.sql:274` | a name | forget_all / forget_person |
| `history_unsent`, `service_records_forgot`, `people`, `settings` | `days.sql:313,283,5,1` | ids and times only | kept by design (what the voice must still send / when a forget was) |
| Rules scope `r-<person>` (wishes: `asked`) | rows of `entries` | yes | forget_person `days.rs:3145`, forget of everyone; a person's forget_all leaves it (`days.rs:3018`, by design) |
| A set-aside newer database `memory-days.sqlite3.newer-db*` | `days.rs:4722` | yes | every forget removes it whole `days.rs:3162` |
| Tiers (`PAI_MEMORY_TIERS=shadow` in the unit): `memory-tiers.d/<scope>.sqlite3` (records, facts, lines, episodes, FTS5 search, fingerprints), `.forget-key`, `mirror.sqlite3` (map, nights) | `tiers.rs:69-70,921,1121`; `memory-tiers/src/schema.rs` | yes (`fingerprints`: digests) | removals mirrored on the tiers' thread; forget_all/forget_person delete the scope's file `tiers.rs:1316`; the room is never mirrored |
| Pages `Pages/days/<day>.md` (the stream's notes, `memory/note`) | `pages.rs:344,354` | yes | only forget_all and forget_person (`server.rs:784`, from `days_protocol.rs:2290`) |
| Pages `Pages/people/<person>.md` | `pages.rs:418,429` | yes | only forget_all; forget_person (that person's) `pages.rs:751` |
| Pages `place.md`, `self.md`, `set_up.json` | `pages.rs:56,579-580` | yes | only forget of everyone `pages.rs:1129` |
| Pages `moments/` (pictures and their pages) | `pages.rs:65` | yes | forget_all, forget_person |
| Learned lists `Pages/learned.md`, `Pages/learned/<person>.md` (pai-learn's) | `pages.rs:50-52` | yes | a forget that removed something `server.rs:871` → `forget_list` `pages.rs:805` |
| The day's record `Record/day.<ms>.jsonl` (gzip; thought/mind/act rows) | `day_record.rs:1-20,187` | yes | every forget, whole, before the store `server.rs:850` |
| Recall ahead (in the process) | `server.rs:844` | yes | every forget empties it |
| The journal (stderr) | `days_protocol.rs:2298` | ids and counts only | nothing to clean |
| Told out on the bus: `memory/told` (today, week, people), `memory/forgot`, `memory/forgot_one` | `told.rs:1-4`, `forgot.rs` | told, not kept | made again after each forget; other parts' copies are theirs |

The forget ways on the socket: `forget` by id (`days.rs:2730`; a kept thing takes its source exchanges and what the
night made of it, `days.rs:4994`), `forget_last` (`days.rs:2993`), `exchanges_forget` (a person's exchanges by words,
never a kept thing by design #3113, `days.rs:2751`), `forget_about` (the room's by words, `days.rs:2778`),
`forget_said` (the room lines a person was seen saying, `days.rs:2943`), `forget_all` of a person, of the room, of
everyone (`days.rs:3018`), `forget_person` (person and rules scope, 0.297, `days.rs:3145`).

## Bars (written before any number)

For each way, a fresh store: Orla's other talk, the marked thing (marker word `Zorbelline`, used nowhere else) in
every place that way's scope reaches, then Bram and the room (control word `Quintaflux`). The pages, learned lists and
day's record are planted as files, in the forms `pages.rs` and `day_record.rs` read: on a lamp they come over the bus
from `pai-act`, `pai-learn` and `pai-thought`, which a shell can't call.

| Way | Request | Marked thing planted |
|---|---|---|
| id_kept / id_kept_selective | `forget` Orla's kept thing by id (without / with `selective`) | Orla's exchange, the kept thing made from it, the night's fact citing it, her summary (the week's chapter is asked for too; see below); pages, learned, record |
| id_exchange | `forget` the exchange by id | the same |
| id_room_kept | `forget` the room's kept thing by id | a room line Orla was seen saying and the room kept thing made from it; pages, learned, record |
| last | `forget_last` Orla | as id_kept |
| words_person | `exchanges_forget` Orla about `zorbelline` | as id_kept |
| words_room | `forget_about` `zorbelline`, speaker Orla | as id_room_kept |
| said | `forget_said` Orla | as id_room_kept |
| all_person | `forget_all` Orla | as id_kept |
| all_room | `forget_all` (the room) | as id_room_kept |
| all_everyone | `forget_all` person null | all of the above and a wish in Orla's rules scope |
| person | `forget_person` Orla | Orla's set and the wish |

A way is clean (counts 1) when, after the forget: no read holds the marker (status, kept, wishes, recall whole /
span / nightly, session_open, talk_notes, exchanges_after, recall by words, search, with_room, fused; about_me,
summary, chapters; for Orla, the room and Bram; the same reads again after a restart); no file under the folder holds
it (gzip opened); no SQLite table row holds it, no FTS5 index token holds it (`fts5vocab`), no row of a table keyed
by `rid` is left without its entry (vectors among them); the journal never holds it. **Bar: 12 of 12 clean.** The
run is void for a way if the marker was not first seen in the store, the tiers (for a person's scope) and the reads,
if the marked kept thing had no vector, or if Bram's control word is gone (it must go only with all_everyone).

## What this does not cover

- The pages and the record are planted as files, not written by `memory/note` and the others; `memory/page`,
  `memory/today`, `memory/week` and `memory/told` are read only by named bus callers, so a page is checked on disk.
- Moments (pictures) are not planted. No week's chapter is: `weekly_prepare` answered `nothing` for a week with one
  night fact on 29 Dec, so `chapters` is read but holds nothing to find.
- What other parts keep of their own after `memory/forgot` (the mind's, the voice's account history) is theirs.
- macOS on the Studio, not a lamp's Linux on its eMMC; a forget's freed pages are zeroed by `secure_delete`, but a
  flash disk's own remapping is not looked at.

## Result, 29 Dec 2026 (Mac Studio, macOS, with the meaning model)

`pai-memory` of `first/brain-v3` `7de9657a9b`, built through the cargo shim on the Mac Studio
(`leo@mac-studio-robots.local`), MiniLM `minilm-l6-v2-models-2026-12-08` (SHA-256s checked, start line `semantic
backend=local`); SQLite read by Python 3.9.6, SQLite 3.54.0. Before each forget the marker was in the store, the reads
and (a person's scope) the tiers; the marked kept thing had its vector (the room's kept thing and the wish got none:
1 of 1 marked kept things embedded in every way, 2 of 3 in all_everyone, 1 of 2 in person). Bram's word stayed in
every way but all_everyone, where it went. Twice, the same numbers (the second with the void checks above).

**Clean ways: 3 of 12** (bar 12 of 12). Places checked per way: the 70 reads twice (live, after a restart), every
file under the folder, the journal.

| Way | Removed | Places clean | Left |
|---|---|---|---|
| id_kept | 3 | 158/160 | day page, Orla's page |
| id_kept_selective | 3 | 158/160 | day page, Orla's page |
| id_exchange | 2 | 124/160 | the kept thing made from it, everywhere (below); day page, Orla's page |
| id_room_kept | 3 | 158/160 | day page, Orla's page |
| last | the kept thing | 158/160 | day page, Orla's page |
| words_person | 1 | 124/160 | the kept thing, everywhere; day page, Orla's page |
| words_room | 1 | 158/160 | day page, Orla's page |
| said | 3 | 158/160 | day page, Orla's page |
| all_person | 18 | 155/155 | nothing |
| all_room | 18 | 158/159 | Orla's page |
| all_everyone | 52 | 151/151 | nothing |
| person | 18 | 155/155 | nothing |

What is left, and where (no product code changed here):

1. **The day's page and the person's page** (`Pages/days/<day>.md`, `Pages/people/<person>.md`) after every forget of
   one thing: by id, last, by words (person and room), said. The pages forget only with a `forget_all` or
   `forget_person` (`server.rs:784-797`, `pages_forget`, fed by `days_protocol.rs:2290`); a forget of one thing reaches
   only the learned lists (`server.rs:871`) and the record (`server.rs:850`). The pages module says why for the day's
   page: "a day's page can't yet be told apart by person" (`pages.rs:15-16`). Nothing in memory reads a page back
   through the socket, so the reads stay clean; `memory/page` (`pai-thought`'s opening) and `memory/told` read them.
2. **A person's page after the room's forget everything** (all_room): `pages.forget_person("everyone")` removes the
   days, moments and the room's list, never `people/*.md` (`pages.rs:758-779`), where a room line said by a known
   person is noted.
3. **The kept thing made from a forgotten exchange** (id_exchange, words_person): in `entries`, `search` (+ index
   tokens), `sessions`, the tiers' `records`/`facts`/`search`, and 11 reads (kept, session_open, recall by words,
   search, with_room, fused, about_me), live and after a restart. By design (#3113): a forget walks from an exchange
   to what derives from it but never to a kept thing (`days.rs:5484-5493`), and `exchanges_forget` never takes one
   (`days.rs:2744`). Against the 10 bar it is left: "forget what I said about my kite" keeps "Orla's kite is
   called Zorbelline".

All else checked clean in every way: no orphan vector or other `rid` row, no FTS5 token, no word in the journal, the
tiers, the record, the learned lists, the summary, the night's items.
