#!/usr/bin/env python3
"""What the look-ups on the web brought, by `pai-search`'s own journal (`search/ask`, #13080).

    python3 -B -I look_ups.py --journal FILE... [--build SHA]      FILE: `journalctl -o short-iso-precise` or `-o short-unix` of `pai-search`, or of all, .gz too

The bus's receipt of a look-up that failed, came late or found it busy says `ok`, as an answer did come back. Here only one with a page in it brought
something. "nothing found" is an honest answer and stands apart; so does each reason for none. It prints programs, counts, reasons and times: the
journal has no word of a question."""
import argparse, collections, datetime, gzip, re

ZONE = datetime.timezone(datetime.timedelta(hours=7))
LINE = re.compile(r"pai-search(?:\[\d+\])?: (?:pai-search: )?asked by ([\w.@-]+|\?): (?:(\d+) pages?|(nothing found)|none \((\w+)\)), after (\d+) ms")
BEGAN = re.compile(r"pai-search: serving search/ask")
BAR_MS = 2000  # The board's "within 2 seconds".


def when(text):
    head = text.split(" ", 1)[0]
    try:
        at = float(head) if re.fullmatch(r"\d+\.\d+", head) else datetime.datetime.fromisoformat(re.sub(r"([+-]\d\d)(\d\d)$", r"\1:\2", head)).timestamp()
    except ValueError:
        return None
    return round(at, 3)


def told(texts):
    """The look-ups, (at, asker, what came, pages, ms), and how often the program began. A line that two journals have is one."""
    ups, began = set(), set()
    for text in texts:
        at = when(text)
        if found := LINE.search(text):
            asker, pages, nothing, why, ms = found.groups()
            ups.add((at, asker.removesuffix(".service"), "pages" if pages and int(pages) else nothing or why or "nothing found", int(pages or 0), int(ms)))
        elif BEGAN.search(text):
            began.add(at)
    return ups, began


def main():
    asks = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asks.add_argument("--journal", action="append", nargs="+", required=True)
    asks.add_argument("--build", default="not said")
    args = asks.parse_args()
    ups, began = set(), set()
    for name in (one for some in args.journal for one in some):
        with (gzip.open(name, "rt", errors="replace") if name.endswith(".gz") else open(name, errors="replace")) as file:
            some, starts = told(file)
        ups |= some
        began |= starts
    ups = sorted(ups, key=lambda one: one[0] or 0)
    if not ups:
        print(f"No look-up in these journals; `pai-search` began {len(began)} times in them. That says nothing about how one would end.")
        return
    clock = lambda at: "no time" if at is None else datetime.datetime.fromtimestamp(at, ZONE).strftime("%d %H:%M:%S")
    brought = [one for one in ups if one[2] == "pages"]
    print(f"{len(ups)} look-ups, {clock(ups[0][0])} to {clock(ups[-1][0])}; `pai-search` began {len(began)} times\n")
    print("| asked by | look-ups | brought pages | nothing found | none, and why | middle, ms | nine in ten | longest | over 2 s |\n|---|---:|---:|---:|---|---:|---:|---:|---:|")
    for asker in sorted({one[1] for one in ups}):
        mine = [one for one in ups if one[1] == asker]
        how = collections.Counter(one[2] for one in mine)
        none = ", ".join(f"{why} {n}" for why, n in how.most_common() if why not in ("pages", "nothing found"))
        took = sorted(one[4] for one in mine)
        print(f"| {asker} | {len(mine)} | {how['pages']} | {how['nothing found']} | {none or '-'} | {took[len(took) // 2]} | {took[min(len(took) - 1, len(took) * 9 // 10)]} | {took[-1]} | {sum(ms > BAR_MS for ms in took)} |")
    if bad := [one for one in ups if one[2] not in ("pages", "nothing found")]:
        print("\nBrought none: " + ", ".join(f"{clock(at)} {asker} {why} {ms} ms" for at, asker, why, _, ms in bad[:20]) + (f", and {len(bad) - 20} more" if len(bad) > 20 else ""))
    print(f"\n{len(brought)} of {len(ups)} brought a page, on a lamp or a Mac as the journals are; build {args.build}")


if __name__ == "__main__":
    main()
