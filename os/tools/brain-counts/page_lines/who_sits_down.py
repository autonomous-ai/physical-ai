#!/usr/bin/env python3
"""Somebody comes to an empty place before the lamp and stays. Is it asked then what it wants to do, and by what? (29 Dec, #13122 8174628855)

    who_sits_down.py --from 10:45 --to 11:30 BUS RECORD
    who_sits_down.py --test

A face turned to it, near it or sitting back is no news any more. What is left to begin a thought that may do something is `arrived`, a call, words to it, a laugh, a hand, a sound. If `arrived` comes too
seldom, whoever sits down without a word gets a look and nothing more.
BUS and RECORD as in page_lines.py (`humans/faces/tracked` is all it needs of the bus). No model, no words, no names: clocks, counts and the kinds of events.

**Sits down,** by the faces in the picture and never by the world's visits, which begin anew 108 times in 19 minutes: a near face (0.14 of the picture tall) after a minute with no near one, and one in at least half
of the looks of the minute after. The eyes must have looked in both minutes, once in five seconds at least; else it isn't counted.
**Asked:** a page within ten seconds that doesn't say "there is nothing to choose now".
*Beside it, as a measure of chance:* how many of all the ten seconds with nobody near had such a page.

**Bar, set before any run: asked in 9 of 10.** Under it the lamp overlooks who sits down. As many as by chance, and it doesn't notice them at all.
*What it can't tell:* a head that was turned away for a minute from somebody who sat there all along looks the same."""
import argparse, bisect, collections, datetime, json, pathlib, re, sys  # noqa: E401

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import page_lines as page  # noqa: E402

NOTHING = "there is nothing to choose now"
NEWS = ("arrived", "left", "known", "face_came", "facing", "near", "moved_back", "called", "faced_line", "laughed", "hand_raised", "touch", "sudden_sound")
MINUTE, SOON = 60_000, 10_000


def text_of(content):
    return content if isinstance(content, str) else "\n".join(one.get("text") or "" for one in content or [] if isinstance(one, dict))


def asked_pages(record):
    """[(when, whether it was asked, the kinds of news on it)]"""
    out = []
    for line in record:
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if row.get("by") == "stream" and row.get("what") == "asked" and (row.get("facts") or {}).get("round") == 1 and re.fullmatch(r".*-\d+", row.get("id") or ""):
            text = text_of(((row.get("words") or {}).get("messages") or [{}])[-1].get("content"))
            out.append((row["at_ms"], NOTHING not in text, [kind for kind in NEWS if re.search(rf"\b{kind}(?= \(|:|$)", text, re.M)]))
    return sorted(out)


def sits_down(looks):
    """Each time a near face comes after a minute without one, and stays. `looks`: [(when, whether one is near)], in order."""
    at = [when for when, _ in looks]
    out, last_near = [], None
    for n, (when, near) in enumerate(looks):
        if not near:
            continue
        before, last_near = last_near, when
        if before is not None and when - before < MINUTE:
            continue
        past, ahead = looks[bisect.bisect_left(at, when - MINUTE):n], looks[n:bisect.bisect_right(at, when + MINUTE)]
        if len(past) >= 12 and len(ahead) >= 12 and past[0][0] <= when - MINUTE + 5_000 and ahead[-1][0] >= when + MINUTE - 5_000 and 2 * sum(near for _, near in ahead) >= len(ahead):
            out.append(when)
    return out


def show(looks, pages):
    clock = lambda at: f"{datetime.datetime.fromtimestamp(at / 1000, page.ZONE):%H:%M:%S}"
    when = [at for at, *_ in pages]
    within = lambda since: pages[bisect.bisect_left(when, since):bisect.bisect_right(when, since + SOON)]
    came = sits_down(looks)
    print("| sits down at | asked within 10 s, after | what stood on that page |\n|---|---|---|")
    held = 0
    for at in came:
        first = next(((then, news) for then, asked, news in within(at) if asked), None)
        held += first is not None
        print(f"| {clock(at)} | {f'{(first[0] - at) / 1000:.1f} s' if first else '**no**'} | {', '.join(first[1]) or 'none of these' if first else ''} |")
    near = [at for at, one in looks if one]
    empty = [at for at in range(looks[0][0], looks[-1][0] - SOON, SOON) if not near[bisect.bisect_left(near, at - 5_000):bisect.bisect_right(near, at + SOON + 5_000)] and within(at)] if looks else []
    chance = sum(any(asked for _, asked, _ in within(at)) for at in empty)
    print(f"\nAsked in **{held} of {len(came)}**, bar 9 of 10. By chance, with nobody near: {chance} of {len(empty)} times ten seconds.")
    print("**" + ("Fewer than ten: too few to say." if len(came) < 10 else "Held." if 10 * held >= 9 * len(came) else "Missed.") + "**")
    return held, len(came), chance, len(empty)


def test():
    t = 1_798_515_900_000
    near = lambda s: 100 <= s < 400 or 430 <= s < 460 or 600 <= s < 610 or 800 <= s < 1000
    looks = [(t + s * 1000, near(s)) for s in range(0, 1100)]
    assert [(at - t) // 1000 for at in sits_down(looks)] == [100, 800], "back after half a minute, and there for ten seconds, are none"
    assert sits_down([one for one in looks if not t + 20_000 < one[0] < t + 95_000]) == [t + 800_000], "nobody looked in the minute before"
    pages = [(t + s * 1000, s == 104, ["arrived"] if s == 104 else []) for s in range(0, 1100, 2)]
    assert show(looks, pages)[:3] == (1, 2, 0)
    rows = [{"by": "stream", "what": "asked", "id": f"r-{n}", "at_ms": n, "facts": {"round": 1}, "words": {"messages": [{"content": content}]}} for n, content in
            enumerate(["A new moment.\n- arrived (x)\nsomebody near the desk", [{"type": "text", "text": f"A new moment.\n{NOTHING}"}]])]
    assert asked_pages(map(json.dumps, rows)) == [(0, True, ["arrived"]), (1, False, [])]
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--from", dest="since", default="00:00")
    p.add_argument("--to", default="23:59")
    p.add_argument("--test", action="store_true")
    p.add_argument("bus", nargs="?", type=pathlib.Path)
    p.add_argument("record", nargs="?", type=pathlib.Path)
    args = p.parse_args()
    if args.test:
        return test()
    pages = asked_pages(page.rows([args.record], "day.*.jsonl*"))
    if not pages:
        sys.exit("no page in the record")
    day = datetime.datetime.fromtimestamp(pages[-1][0] / 1000, page.ZONE)
    edge = lambda told: int(day.replace(hour=int(told[:2]), minute=int(told[3:]), second=0, microsecond=0).timestamp() * 1000)
    page.TOPICS = ("humans/faces/tracked",)
    bus = page.Bus()
    for line in page.rows([args.bus], "*.jsonl*"):
        bus.take(line)
    looks = sorted((at, any(near for near, _ in faces)) for at, faces in zip(bus.at["faces near"], bus.what["faces near"]) if edge(args.since) <= at < edge(args.to))
    if not looks:
        sys.exit("no look of the eyes in that time")
    show(looks, [one for one in pages if edge(args.since) <= one[0] < edge(args.to)])
    return None


if __name__ == "__main__":
    main()
