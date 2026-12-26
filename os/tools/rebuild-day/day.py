"""Inspect one day on a private SQLite backup. No network or writes to memory."""

import argparse
import datetime as dt
import json
import os
import sqlite3
from contextlib import closing
from pathlib import Path
from zoneinfo import ZoneInfo

# Use row ids, since two people can each have exchange 1. A repeated keep on this
# day has a new exchange even if the kept object itself is months old.
# Follow memory/src/nightly.rs FORGET_TURN_MS for both the room and its speaker.
ROWS = """
SELECT e.rid, e.at_unix_ms, e.heard, e.said, e.text, e.kind, e.person, s.speaker
FROM entries e LEFT JOIN speakers s USING(rid)
WHERE e.day=? AND e.active=1 AND e.kind IN ('exchange','kept')
 AND e.person NOT GLOB 'r-*' AND e.category IS NOT 'agent_task'
 AND NOT EXISTS (SELECT 1 FROM app_facts a WHERE a.rid=e.rid)
 AND NOT EXISTS (SELECT 1 FROM nightly_forgets f WHERE f.day=e.day
     AND f.person IN (e.person,s.speaker) AND e.at_unix_ms<=f.at_unix_ms+60000)
ORDER BY e.at_unix_ms, e.rid
"""


def read(copy, day, zone):
    # immutable is only correct on an offline, fully checkpointed snapshot.
    if (
        copy.is_symlink()
        or not copy.is_file()
        or any(os.path.lexists(str(copy) + suffix) for suffix in ("-wal", "-journal", "-shm"))
    ):
        raise ValueError("need a standalone SQLite backup")
    speakers, rows = {}, {}
    with closing(sqlite3.connect(copy.resolve().as_uri() + "?mode=ro&immutable=1", uri=True)) as db:
        db.execute("PRAGMA trusted_schema=OFF")
        db.execute("PRAGMA query_only=ON")
        for rid, ms, heard, said, text, kind, scope, speaker in db.execute(ROWS, (day,)):
            at = dt.datetime.fromtimestamp(ms / 1000, zone)
            if at.date().isoformat() != day:
                raise ValueError("the lamp day and zone disagree")
            who = speaker if scope == "everyone" else scope
            row = {"id": rid, "time": at.strftime("%H:%M")}
            if who and who.startswith("p-"):
                row["speaker"] = speakers.setdefault(who, len(speakers) + 1)
            if kind == "kept":
                row["kept"] = text
            else:
                row.update(heard=heard, said=said)
            rows[rid] = row
        # An older kept row is not an arrival or a request. Link only a repeat that
        # still has its originating exchange in this day's eligible evidence.
        for (rid,) in db.execute(
            """
              SELECT DISTINCT e.rid FROM said_again a
              JOIN entries k ON k.rid=a.rid AND k.active=1 AND k.kind='kept'
              JOIN entries e ON e.person=k.person AND e.id=a.origin AND e.kind='exchange'
              WHERE e.day=?""",
            (day,),
        ):
            if rid in rows:
                rows[rid]["kept_again"] = True
    return rows


def render(day, rows, items):
    """Each event has one short line and one or more literal, attributed citations."""
    if not isinstance(items, list):
        raise TypeError("expected a list")
    seen, events = set(), []
    for item in items:
        kind, what, cites = item["kind"], item["what"], item["cites"]
        if kind not in ("visit", "keep", "promise") or not isinstance(cites, list) or not cites:
            raise ValueError("need an event and evidence")
        if not isinstance(what, str) or not what.strip() or not what.isprintable() or len(what) > 280:
            raise ValueError("need a short single line")
        key = (kind, " ".join(what.casefold().split()))
        if key in seen:
            raise ValueError("combine repeat evidence on one event")
        seen.add(key)
        ids = []
        speakers = set()
        side = "said" if kind == "promise" else "heard"
        for cite in cites:
            rid, quote = cite["id"], cite["quote"]
            if (
                type(rid) is not int
                or not isinstance(quote, str)
                or not quote.strip()
                or quote not in rows[rid].get(side, "")
            ):
                raise ValueError("citation missing on the required side of that exchange")
            if "speaker" in rows[rid]:
                speakers.add(rows[rid]["speaker"])
            ids.append(rid)
        if len(speakers) > 1:
            raise ValueError("do not join different speakers")
        first = min(ids, key=lambda rid: (rows[rid]["time"], rid))
        events.append((rows[first]["time"], first, kind, what.strip()))
    return f"# {day}\n\n" + "".join(f"- {time} {what}\n" for time, _, _, what in sorted(events))


def write_new(path, text):
    with os.fdopen(os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "w", encoding="utf8") as out:
        out.write(text)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backup", type=Path)
    parser.add_argument("day", type=dt.date.fromisoformat)
    parser.add_argument("zone")
    parser.add_argument("out", type=Path, help="a fresh private folder outside the store")
    parser.add_argument("--review", type=Path, help="local decisions with literal citations")
    args = parser.parse_args()
    day = args.day.isoformat()
    rows = read(args.backup, day, ZoneInfo(args.zone))
    if not rows:
        raise ValueError("no evidence")
    if not args.review:
        args.out.mkdir(mode=0o700)
        write_new(
            args.out / "records.jsonl",
            "".join(json.dumps(r, ensure_ascii=False) + "\n" for r in rows.values()),
        )
        print(
            "Exchanges",
            sum("heard" in r for r in rows.values()),
            "kept rows",
            sum("kept" in r for r in rows.values()),
        )
    else:
        items = json.loads(args.review.read_text(encoding="utf8"))
        page = render(day, rows, items)
        args.out.mkdir(mode=0o700)
        write_new(args.out / (day + ".md"), page)
        print(" ".join(f"{k}={sum(x['kind'] == k for x in items)}" for k in ("visit", "keep", "promise")))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, TypeError, KeyError, OverflowError, sqlite3.Error):
        raise SystemExit(
            "Check the standalone backup, local date and zone, new output directory or review citations."
        )
