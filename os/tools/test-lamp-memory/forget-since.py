#!/usr/bin/env python3
"""Takes what a test lamp learned since a time out of its memory, after a whole, checked copy.

For a test lamp alone, with pai-memory stopped (it holds memory's own lock, and refuses otherwise):

    forget-since.py --since 2026-12-25T21:55+07:00                   counts, writes nothing
    forget-since.py --since 2026-12-25T21:55+07:00 --copy DIR --do   copies to DIR, then does it

It prints counts, never a word of what memory holds. What it can't date it leaves, and says so.
Nothing here decides anything on a lamp: no program of the lamp runs or knows it.
"""
import argparse
import datetime
import fcntl
import hashlib
import json
import os
import re
import shutil
import sqlite3
import stat
import sys
from pathlib import Path

DB = "memory-days.sqlite3"
MINUTE = re.compile(rb"- (\d\d):(\d\d) ")
DATED = re.compile(rb"- (\d{4}-\d\d-\d\d) ")


def sha(path):
    whole = hashlib.sha256()
    with open(path, "rb") as file:
        for part in iter(lambda: file.read(1 << 20), b""):
            whole.update(part)
    return whole.hexdigest()


def sums(root):
    """Each regular file under root with its sum. Anything but files and directories is refused."""
    found = {}
    for path in sorted(root.rglob("*")):
        mode = path.lstat().st_mode
        if stat.S_ISREG(mode):
            found[str(path.relative_to(root))] = sha(path)
        elif not stat.S_ISDIR(mode):
            sys.exit(f"not a file or a directory, so nothing was done: {path.name}")
    return found


def sync(path):
    fd = os.open(path, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def keep_owner(source, target):
    at = source.lstat()
    os.chown(target, at.st_uid, at.st_gid)


def copy_whole(source, target):
    """The whole directory at target, which mustn't be there yet, read back and compared."""
    before = sums(source)
    target.parent.mkdir(parents=True, exist_ok=True)
    os.umask(0o077)
    shutil.copytree(source, target)
    keep_owner(source, target)
    for path in source.rglob("*"):
        keep_owner(path, target / path.relative_to(source))
    if sums(target) != before or sums(source) != before:
        sys.exit("the copy isn't the same as what was copied: nothing was changed")
    for path in [*target.rglob("*"), target, target.parent]:
        sync(path)
    return before


def write_whole(path, data):
    """In place of the old file, whole or not at all, with its owner and mode."""
    new = path.with_name(f".{path.name}.since")
    with open(new, "xb") as file:
        os.fchmod(file.fileno(), stat.S_IMODE(path.lstat().st_mode))
        file.write(data)
        file.flush()
        os.fsync(file.fileno())
    keep_owner(path, new)
    os.replace(new, path)
    sync(path.parent)


def drop(path):
    path.unlink()
    sync(path.parent)


def pages(root, since, local, options, do):
    """The pages: each line by its own date, each file as it is when none of its lines goes."""
    told, left = {}, {}
    day, minute = local.date().isoformat(), (local.hour, local.minute)
    ms = int(since.timestamp() * 1000)

    def rewrite(path, goes):
        lines = path.read_bytes().splitlines(keepends=True)
        kept = [line for line in lines if not goes(line)]
        if len(kept) < len(lines) and do:
            if any(line.startswith(b"- ") for line in kept):
                write_whole(path, b"".join(kept))
            else:
                drop(path)
        return len(lines) - len(kept), sum(line.startswith(b"- ") for line in kept)

    gone = stay = 0
    for path in sorted((root / "days").glob("*.md")):
        def late(line, that=path.stem):
            at = MINUTE.match(line)
            if that != day:
                return that > day and line.startswith(b"- ")
            return bool(at) and (int(at[1]), int(at[2])) >= minute
        went, kept = rewrite(path, late)
        gone, stay = gone + went, stay + kept
    told["notes on the day pages"] = (gone + stay, stay)

    gone = stay = same_day = routines = 0
    for path in sorted((root / "people").glob("*.md")):
        def after(line):
            dated = DATED.match(line)
            if not dated:
                return options.routines and line.startswith(b"- ") and bool(MINUTE.match(line))
            that = dated[1].decode()
            return that > day or (options.same_day and that == day)
        went, kept = rewrite(path, after)
        gone, stay = gone + went, stay + kept
        if path.exists():
            for line in path.read_bytes().splitlines():
                dated = DATED.match(line)
                same_day += bool(dated) and dated[1].decode() == day
                routines += bool(MINUTE.match(line))
    told["notes on the people's pages"] = (gone + stay, stay)
    if same_day and not options.same_day:
        left[f"people's notes of {day}, which have no hour (--same-day takes them out)"] = same_day
    if routines and not options.routines:
        left["routines on the people's pages, which have no date (--routines takes them out)"] = routines

    lists = [root / "learned.md", *sorted((root / "learned").glob("*.md"))]
    lists = [path for path in lists if path.exists()]
    late = [path for path in lists if path.stat().st_mtime >= since.timestamp()]
    for path in late if do else ():
        drop(path)
    told["learned lists"] = (len(lists), len(lists) - len(late))

    moments = [path for path in sorted((root / "moments").glob("*")) if path.stem.isdigit()]
    late = [path for path in moments if int(path.stem) >= ms]
    for path in late if do else ():
        drop(path)
    count = lambda some: sum(path.suffix == ".md" for path in some)
    told["moments"] = (count(moments), count(moments) - count(late))

    for name in ("place.md", "self.md"):
        path = root / name
        if path.exists() and path.stat().st_mtime >= since.timestamp():
            left[f"{name}, written since then and its lines have no date"] = 1
    return told, left


def seen(path, ms, do):
    """The thinking's descriptions of what it saw. A line is one, or how long one stayed so."""
    lines = path.read_bytes().splitlines(keepends=True) if path.exists() else []

    def at(line):
        try:
            return int(json.loads(line)["at_ms"])
        except (ValueError, KeyError, TypeError):
            return 0
    kept = [line for line in lines if at(line) < ms]
    if len(kept) < len(lines) and do:
        write_whole(path, b"".join(kept))
    whole = lambda some: sum(b'"text"' in line for line in some)
    return whole(lines), whole(kept)


TABLES = {
    "exchanges": "entries WHERE kind='exchange'",
    "kept facts": "entries WHERE kind='kept'",
    "what was drawn from them": "entries WHERE kind='observation'",
    "lines in the word search": "search_content",
    "vectors": "semantic_vectors",
    "service records": "service_records",
    "service contacts": "service_contacts",
    "people's summaries": "summaries",
}


def store(db, ms, do):
    """The store, in one transaction. What goes: what was said or kept since then, and what was
    made of it. A line one of them had replaced stands again."""
    db.execute("PRAGMA foreign_keys=ON")
    db.execute("PRAGMA secure_delete=ON")
    db.execute("PRAGMA synchronous=EXTRA")
    db.execute("PRAGMA temp_store=MEMORY")
    if db.execute("PRAGMA user_version").fetchone()[0] != 1:
        sys.exit("a store of another version than 1: nothing was changed")
    have = {name for (name,) in db.execute("SELECT name FROM sqlite_master WHERE type='table'")}
    tables = {what: part for what, part in TABLES.items() if part.split()[0] in have}
    one = lambda sql, *with_: db.execute(sql, with_).fetchone()[0]
    counts = lambda: {what: one(f"SELECT count(*) FROM {part}") for what, part in tables.items()}
    older = lambda: db.execute(
        "SELECT rid,person,id,kind,at_unix_ms,day,heard,said,text,category FROM entries"
        " WHERE rid NOT IN (SELECT rid FROM gone) ORDER BY rid").fetchall()

    db.execute("BEGIN IMMEDIATE")
    db.execute("CREATE TEMP TABLE gone(rid INTEGER PRIMARY KEY)")
    db.execute(
        "INSERT INTO gone WITH RECURSIVE late(rid) AS ("
        " SELECT rid FROM entries e WHERE at_unix_ms>=? AND (kind!='observation'"
        "  OR NOT EXISTS (SELECT 1 FROM sources s WHERE s.child=e.rid))"
        " UNION SELECT s.child FROM sources s JOIN late l ON s.parent=l.rid) SELECT rid FROM late",
        (ms,))
    before, stays = counts(), older()
    unmade = one(
        "SELECT count(*) FROM entries WHERE at_unix_ms>=? AND rid NOT IN (SELECT rid FROM gone)", ms)
    old_too = one(
        "SELECT count(*) FROM entries WHERE at_unix_ms<? AND rid IN (SELECT rid FROM gone)", ms)
    again = db.execute(
        "UPDATE entries SET active=1 WHERE active=0 AND rid NOT IN (SELECT rid FROM gone) AND rid IN"
        " (SELECT older FROM replacements WHERE newer IN (SELECT rid FROM gone))").rowcount
    people = [who for (who,) in db.execute(
        "SELECT DISTINCT person FROM entries WHERE rid IN (SELECT rid FROM gone)")]
    for who in people:
        # As memory does at each forget: no note or job made before it is used after it.
        db.execute("UPDATE people SET generation=generation+1 WHERE person=?", (who,))
        db.execute("UPDATE sessions SET note='',ids='[]',invalidated=1 WHERE person=?", (who,))
        db.execute("DELETE FROM jobs WHERE person=?", (who,))
    db.execute(
        "DELETE FROM summaries WHERE EXISTS (SELECT 1 FROM json_each(summaries.rids) j"
        " WHERE j.value IN (SELECT rid FROM gone))")
    db.execute("DELETE FROM said_again WHERE at_unix_ms>=?", (ms,))
    db.execute("DELETE FROM service_records WHERE asked_unix_ms>=?", (ms,))
    db.execute("DELETE FROM service_contacts WHERE saved_unix_ms>=?", (ms,))
    # Speakers, sources, vectors and the rest go with their line by the store's own keys.
    db.execute("DELETE FROM entries WHERE rid IN (SELECT rid FROM gone)")
    # The word index made again from its own bodies: the lamp's SQLite may be older than the one
    # memory is built with, and can't read an index that one has deleted from, only make it.
    db.execute("DELETE FROM search_content WHERE id IN (SELECT rid FROM gone)")
    db.execute("UPDATE search_config SET v=4 WHERE k='version'")
    db.execute("INSERT INTO search(search) VALUES('rebuild')")
    db.execute("INSERT INTO search(search) VALUES('integrity-check')")

    after = counts()
    wrong = []
    if older() != stays:
        wrong.append("a line from before isn't as it was")
    if db.execute("PRAGMA foreign_key_check").fetchall():
        wrong.append("a row points to a line that is gone")
    if [row[0] for row in db.execute("PRAGMA integrity_check")] != ["ok"]:
        wrong.append("the store's own check")
    if one("SELECT count(*) FROM search_content WHERE id NOT IN (SELECT rid FROM entries)"):
        wrong.append("the word search holds a line that is gone")
    if wrong:
        db.execute("ROLLBACK")
        sys.exit("the store was left as it was: " + "; ".join(wrong))
    db.execute("COMMIT" if do else "ROLLBACK")
    told = {what: (before[what], after[what]) for what in tables}
    left = {}
    if unmade:
        left["notes drawn since then from older lines alone, which stay"] = unmade
    more = {"lines that a newer one had replaced, which stand again": again,
            "older lines that went with what they were made of": old_too}
    return told, left, {what: many for what, many in more.items() if many}


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ask.add_argument("--since", required=True, help="a time with its offset")
    ask.add_argument("--dir", type=Path, default=Path("/var/lib/pai-memory"))
    ask.add_argument("--copy", type=Path, help="where the whole copy goes, a new directory")
    ask.add_argument("--seen", type=Path, metavar="DIR",
                     help="also the thinking's descriptions of what it saw (/var/lib/pai-thought)")
    ask.add_argument("--same-day", action="store_true",
                     help="also the people's notes of the day it begins on, all of them")
    ask.add_argument("--routines", action="store_true", help="also the people's routines, all of them")
    ask.add_argument("--do", action="store_true")
    options = ask.parse_args()
    since = datetime.datetime.fromisoformat(options.since)
    if since.tzinfo is None:
        ask.error("--since needs its offset, as in 2026-12-25T21:55+07:00")
    if options.do and not options.copy:
        ask.error("--do needs --copy")
    root = options.dir.resolve(strict=True)
    aside = options.seen.resolve(strict=True) if options.seen else None
    if options.copy:
        copy = options.copy.absolute()
        if copy.exists() or any(inside == copy or inside in copy.parents
                                for inside in (root, aside) if inside):
            ask.error("--copy must be a new directory, outside the ones it copies")

    # The lock pai-memory holds while it runs (`Days::open`), kept to the end.
    held = os.open(root, os.O_RDONLY)
    try:
        fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        sys.exit("pai-memory is running: stop it first. Nothing was done")

    ms = int(since.timestamp() * 1000)
    local = since.astimezone()
    print(f"since {local:%Y-%m-%d %H:%M %z}, on this machine's clock; SQLite {sqlite3.sqlite_version}")
    if options.do:
        copy.mkdir(parents=True, mode=0o700)
        listed = {f"memory/{name}": one for name, one in copy_whole(root, copy / "memory").items()}
        if aside:
            listed.update((f"thought/{name}", one)
                          for name, one in copy_whole(aside, copy / "thought").items())
        listing = copy / "SHA256SUMS"
        listing.write_text("".join(f"{one}  {name}\n" for name, one in listed.items()))
        sync(listing)
        sync(copy)
        print(f"copied and checked: {len(listed)} files, sum of the list {sha(listing)}")

    db = sqlite3.connect(root / DB, isolation_level=None) if (root / DB).exists() else sys.exit(
        "no store there: nothing was done")
    told, left, more = store(db, ms, options.do)
    db.close()
    paged, unsure = pages(root / "Pages", since, local, options, options.do)
    told.update(paged)
    left.update(unsure)
    if aside:
        told["descriptions of what it saw"] = seen(aside / "seen.jsonl", ms, options.do)

    print(f"{'':32}{'before':>8}{'after':>8}{'out':>8}")
    for what, (before, after) in told.items():
        print(f"{what:32}{before:8}{after:8}{before - after:8}")
    for what, many in more.items():
        print(f"also: {many} {what}")
    for what, many in left.items():
        print(f"left: {many} {what}")
    print("done" if options.do else "nothing was written: this only counted")


if __name__ == "__main__":
    main()
