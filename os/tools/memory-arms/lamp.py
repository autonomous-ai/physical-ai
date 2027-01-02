#!/usr/bin/env python3
"""A lamp's exchanges, from a copy of its day memory, as the bench's lines. It prints counts, never a word.

    lamp.py COPY FOLDER        writes FOLDER/lines.jsonl

COPY is the lamp's `memory-days.sqlite3`, or a copy with only `entries` (the exchanges) and `speakers`; it is opened to be
read alone. Who said a line is `speakers`' word for it, else whose memory it is in; in the room's own with nobody named it
is `somebody`. How well a line was heard isn't in the store, so `heard` is null, and neither is who else was there."""
import collections, json, os, sqlite3, sys

ROOM = "everyone"


def main(copy, folder):
    db = sqlite3.connect(f"file:{os.path.abspath(copy)}?mode=ro&immutable=1", uri=True)
    rows = db.execute("""SELECT e.rid, e.at_unix_ms, e.person, s.speaker, e.heard, e.said FROM entries e LEFT JOIN speakers s USING (rid)
                         WHERE e.kind = 'exchange' ORDER BY e.at_unix_ms, e.rid""").fetchall()
    os.umask(0o077)
    lines, by = 0, collections.Counter()
    with open(os.path.join(folder, "lines.jsonl"), "w", encoding="utf-8") as out:
        for rid, at_ms, person, speaker, heard, said in rows:
            who = speaker or ("somebody" if person == ROOM else person)
            by["named" if speaker or person != ROOM else "nobody named"] += 1
            for part, name, words, late in (("", who, heard, 0), ("-lamp", "lamp", said, 1)):
                if words.strip():
                    lines += 1
                    out.write(json.dumps({"id": f"e{rid}{part}", "at_ms": at_ms + late, "who": name, "room": [], "heard": None, "text": words},
                                         ensure_ascii=False) + "\n")
    days = (rows[-1][1] - rows[0][1]) / 86_400_000 if rows else 0
    print(json.dumps({"exchanges": len(rows), "lines": lines, "days": round(days, 1), "voices": len({row[3] or row[2] for row in rows}), **by}))


main(*sys.argv[1:])
