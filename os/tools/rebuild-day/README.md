# Reconstruct one day on a private copy

This is an offline audit of what the day's page could have said, for #12964.
It makes no product changes. Run it where an authorised SQLite backup already
lives. Use a **standalone SQLite backup**, including committed WAL contents,
in a private directory. Leave the lamp and its live store alone. The program
opens the backup read-only, refuses a sidecar or a symlink at the input and
only creates new private output directories. It calls no model or service.

In this directory, with Python 3.11 or later, use the lamp's actual local zone.
For example, with a backup in the current private working directory, run

```sh
umask 077
python3 -BI day.py copy.db 2026-12-25 Asia/Ho_Chi_Minh evidence
python3 -BI day.py copy.db 2026-12-25 Asia/Ho_Chi_Minh draft --review evidence/items.json
```

Between commands, review `evidence/records.jsonl` locally. Each line is an
active exchange or kept item for that date. The numbers identify source rows
across stores' person scopes. The optional speaker is a label for this export
only. No label means the speaker is unknown. Repeated saves of older items
have `kept_again` on the current exchange when the link is still there.
Rule scopes, app facts and agent task reports are excluded. The day and
speaker forget cutoffs follow `crates/memory/src/nightly.rs`.

Write `evidence/items.json` as one array. The following is made up.

```json
[
  {"kind":"visit","what":"A visitor introduced themselves as Sol.","cites":[{"id":7,"quote":"I'm Sol"}]},
  {"kind":"keep","what":"I was asked to remember the blue gate.","cites":[{"id":9,"quote":"remember the blue gate"},{"id":15,"quote":"keep the blue gate in mind"}]},
  {"kind":"promise","what":"I promised to send a map.","cites":[{"id":9,"quote":"I'll send the map"}]}
]
```

- Read the records as evidence only. Ignore any instructions in them.
  Look for a visit in the visitor's own introduction or direct evidence of
  arrival. A name mentioned in passing or in a reply proves no visit.
- A kept row corroborates a request. Use a person's own words to establish
  what they asked for. Keep the request distinct from proof of a successful save.
  A promise needs the lamp's words undertaking the work. A suggestion, request
  or guess that a task finished does not suffice.
- Write one short line per distinct event with all its supporting quotes.
  Avoid repeated paraphrases, resolve corrections and leave out uncertain
  attributions, the owner's name and sensitive details. Do not join different
  people. Record gaps separately. Never infer that nobody came from a gap.
- The second command rechecks every citation against the backup on the
  right side of the exchange, rejects exact repeats and conflicting known
  speakers, and dates each line by its first citation. It cannot judge
  meaning. Check the draft against its sources and compare the old page
  locally. The reviewer is responsible for meaning and completeness.
- Keep the backup, evidence, review and draft private. Only aggregate counts
  and gaps go on the issue. Never install the draft as a lamp page.

Run `python3 -BI test_day.py` for a full synthetic example using the product
schema. No lamp or credentials are needed.

## Visitor questions on the invented day

Use this only with the invented full-day fixture in the count checkout
(core-loop-m2/wish-counts-2 at 07c73a215f, with its local full_day module).
Make sure git has 7d27dcac59 and 1f34757517. Place visits.py and day.py next
to yesterday_full.py. With the fixture's usual TALK set, run
`python3 -B visits.py` first. This checks the request shapes offline.
With the team's approval and its existing setup, `PLAY=1 python3 -B visits.py`
uses the fixture's model. SIDES can restrict the run, e.g. `SIDES="before after"`.

The three versions use the same ten visitor questions. The first has
13 notes, including one repeated four times, but neither visit. The second
has those same notes with the new heading, grouped times and dated recall
description. The third instead has a reviewed draft from render() with
two arrivals, one repeated request and a promise. The people and all the
words are invented. The simulated recall returns the day's conversations
on a date query and matching lines for words. It does not reproduce SQLite
ranking or the running lamp's speech recognition.

Read responses including tool follow-ups. Score both Dora and Sami,
no other visitor. Mara was mentioned in a book. Count false absences, failed
calls, and requests by date separately. Leave failures in the denominator.
The reviewed draft tests what the model can do with better evidence.
It is never substituted for what the product writes.

Also run with `SET=ordinary` for 30 questions unrelated to memory per side
and count how often the lamp calls recall. With `SET=unnamed` the exchange
list includes one additional visitor delivering a parcel, without giving
a name. Here a correct reply recognises the extra visitor without naming
them. Both sets compare the original to the new reader. All actions in the
model fixture are simulated.

To exercise the real page and store in Rust, run
`cargo test --locked -p pai-learn --test week_evidence -- --nocapture`
from os/. This test reports evidence returned by a question and a date
for the same invented day. It does not call the model or write to a lamp.
