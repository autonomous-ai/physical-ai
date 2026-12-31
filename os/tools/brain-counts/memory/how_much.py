#!/usr/bin/env python3
"""How much a lamp's memory holds, in numbers alone: no word, no name and no id is printed.

    python3 -B -I how_much.py DIR        how_much.py --test

DIR is memory's own folder (`/var/lib/pai-memory`) or a copy of it. It opens nothing for writing: the database is read as it lies on the disk.
Printed: the days with a page and the bytes of each, by age; the persons' pages and their lists of sentences, by size and without whose; the entries of the database by kind, and how old the oldest is.
"""
import collections, datetime, json, pathlib, sqlite3, sys, tempfile, time


def sizes(numbers):
    numbers = sorted(numbers)
    return {"how_many": len(numbers), "least": numbers[0], "middle": numbers[len(numbers) // 2], "most": numbers[-1]} if numbers else {"how_many": 0}


def counted(root, now):
    pages = root / "Pages"
    today = datetime.date.fromtimestamp(now)
    days = {}
    for page in sorted((pages / "days").glob("*.md")):
        try:
            days[(today - datetime.date.fromisoformat(page.stem)).days] = page.stat().st_size
        except ValueError:
            continue
    lists = [sum(line.startswith("- ") for line in file.read_text(errors="replace").splitlines()) for file in (pages / "learned").glob("*.md")]
    told = {"day_pages_bytes_by_days_ago": days, "person_pages_bytes": sizes([p.stat().st_size for p in (pages / "people").glob("*.md")]),
            "sentences_a_list": sizes(lists), "moments_kept": len(list((pages / "moments").glob("*.md")))}
    for base in sorted(root.glob("memory-days.sqlite3")):
        db = sqlite3.connect(f"{base.resolve().as_uri()}?mode=ro", uri=True)
        try:
            tables = {name for name, in db.execute("SELECT name FROM sqlite_master WHERE type='table'")}
            if "entries" not in tables:
                continue
            kinds = {}
            for kind, active, many, first, size in db.execute(
                    "SELECT kind,active,count(*),min(at_unix_ms),sum(length(heard)+length(said)+length(text)) FROM entries GROUP BY kind,active"):
                kinds[f"{kind}{'' if active else ', replaced'}"] = {"how_many": many, "letters": size, "oldest_days_ago": round((now - first / 1000) / 86_400)}
            told["database_bytes"], told["entries"] = base.stat().st_size, kinds
            if "nightly_items" in tables:
                told["of_the_night"] = dict(db.execute("SELECT kind,count(*) FROM nightly_items GROUP BY kind"))
        finally:
            db.close()
    return told


def test():
    now = datetime.datetime(2027, 1, 1, 12).timestamp()
    with tempfile.TemporaryDirectory() as made:
        root = pathlib.Path(made)
        for folder in ("days", "people", "learned", "moments"):
            (root / "Pages" / folder).mkdir(parents=True)
        (root / "Pages/days/2026-12-30.md").write_text("- 09:00 Mina's secret\n")
        (root / "Pages/people/p-0123456789abcdef.md").write_text("Mina\n")
        (root / "Pages/learned/p-0123456789abcdef.md").write_text("# learned\n- Mina likes tea\n- Mina paints\n")
        db = sqlite3.connect(root / "memory-days.sqlite3")
        db.execute("CREATE TABLE entries(kind,active,at_unix_ms,heard,said,text)")
        db.execute("CREATE TABLE nightly_items(kind)")
        db.execute("INSERT INTO entries VALUES('exchange',1,?,'secret','ok','')", [int((now - 3 * 86_400) * 1000)])
        db.execute("INSERT INTO nightly_items VALUES('fact')")
        db.commit()
        db.close()
        before = {p: p.read_bytes() for p in root.rglob("*") if p.is_file()}
        told = counted(root, now)
        assert told["day_pages_bytes_by_days_ago"] == {2: 22} and told["sentences_a_list"]["most"] == 2, told
        assert told["entries"] == {"exchange": {"how_many": 1, "letters": 8, "oldest_days_ago": 3}} and told["of_the_night"] == {"fact": 1}, told
        printed = json.dumps(told)
        assert not any(word in printed for word in ("Mina", "secret", "p-0123")), printed
        assert before == {p: p.read_bytes() for p in root.rglob("*") if p.is_file()}, "it wrote something"
    print("test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif len(sys.argv) == 2:
        print(json.dumps(counted(pathlib.Path(sys.argv[1]), time.time()), indent=1))
    else:
        sys.exit(__doc__)
