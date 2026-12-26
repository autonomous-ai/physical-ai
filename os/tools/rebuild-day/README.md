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
