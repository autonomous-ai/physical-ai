#!/usr/bin/env python3
"""The small look names somebody who has only moved as a thing: "moved, somebody closer to the table", in 6 of 38 finds of the first films (Reviewer 6 on #13270, 31 December), and each began a thought. The page says already that somebody is
no thing. Does it hold once they have been asked for before the thing is, so that whoever moved has a line of their own by then?

    URL=... KEY=... python3 -B who_first.py      243 calls, at most four at once, on a Mac (`sips`) with `ffmpeg`. A refusal or three failures in a row end it
    python3 -B who_first.py --dry FOLDER         fetches the films, makes the pictures and the three pages, asks nobody
    python3 -B who_first.py --test

Three pages, the lamp's own (`describe-again.md`) with its lines in another order and not a word changed; the program reads them in any order (`describe::read`):
`now`: thing, who, doing · `who first`: who, thing, doing · `thing last`: who, doing, thing.

| pictures | | right | how many |
|---|---|---|---:|
| only moved | two of one free film, 1 to 23 s apart: the same people, who stand up, sit down, come nearer | no thing that is somebody | 27 |
| came · left | two of the same films, before and after | `who` says it | 12 · 12 |
| box · box gone | a red box drawn into the second, or the first, picture of somebody who sits there (`in_fields.py`) | named, as new · as gone | 15 · 15 |

Each pair was looked at by one reader before any run; five were left out as somebody in them came, went or couldn't be told (`who_first.json`).

**Bars, set before any run (Quiet 2, 31 December, 6:40):**
1. the pictures show the fault: `now` names somebody as a thing in 6 of 27 and more. *Else they say nothing.*
2. another order: in 3 of 27 at most, and in at most half as many as `now`
3. who came and left: 22 of 24 at least, and at most one fewer than `now`
4. the box, new and gone: each at most one fewer than `now`
5. somebody who only moved told as come or gone: at most one more than `now`
6. an answer that can be read: 49 of 50
Holds none, the page stays. Hold both, the one that names fewer.
*It can't show* the lamp's own light and room, nor what a thought would have done with it."""
import argparse, base64, collections, concurrent.futures, hashlib, json, os, pathlib, subprocess, sys, tempfile, threading, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import apart  # noqa: E402
import in_fields  # noqa: E402
from a_person_as_a_thing import names_somebody  # noqa: E402

PAGE = apart.OS / "deploy/robots/lamp/thought/describe-again.md"
ORDERS = {"now": ("thing", "who", "doing"), "who first": ("who", "thing", "doing"), "thing last": ("who", "doing", "thing")}
FILMS = json.loads((HERE / "who_first.json").read_text(encoding="utf-8"))
BOX = {"box": "came", "box gone": "gone"}
WANTED = {"only moved": 27, "came": 12, "left": 12, "box": 15, "box gone": 15}


def page(order):
    """The lamp's page with these three lines in this order, where the first of them stood."""
    lines = PAGE.read_text(encoding="utf-8").strip().split("\n")
    at = {label: next(n for n, line in enumerate(lines) if line.startswith(label + ":")) for label in order}
    first = min(at.values())
    if sorted(at.values()) != list(range(first, first + len(order))):
        raise SystemExit("NO RESULT: the page no longer has these lines one behind the other")
    return "\n".join([*lines[:first], *(lines[at[label]] for label in order), *lines[first + len(order):]])


def fetched(film, folder):
    kept = folder / f"{film}.mp4"
    if not kept.exists():
        with urllib.request.urlopen(FILMS["url"].format(film=film), timeout=120) as answer:
            kept.write_bytes(answer.read())
    if hashlib.sha256(kept.read_bytes()).hexdigest() != FILMS["sha256"][film]:
        raise SystemExit(f"NO RESULT: {film} is another file than the one that was looked at")
    return kept


def picture(film, at, folder):
    ready = folder / f"{film}-{at}.jpg"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", str(at), "-i", str(fetched(film, folder)), "-frames:v", "1", "-vf", f"scale={apart.SMALL}:-2", "-q:v", "4", str(ready)], check=True, stdin=subprocess.DEVNULL)
    return base64.b64encode(ready.read_bytes()).decode()


def all_pairs(folder):
    """[(case, name, older, newer)]"""
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        list(pool.map(lambda film: fetched(film, folder), FILMS["sha256"]))
        out = [(case, film, pool.submit(picture, film, a, folder), pool.submit(picture, film, b, folder)) for case, pairs in FILMS["pairs"].items() for film, a, b in pairs]
        out = [(case, f"{film} {n}", a.result(), b.result()) for n, (case, film, a, b) in enumerate(out, 1)]
    asks = [(mine, number, str(folder)) for mine, numbers in boxes().items() for number in numbers]
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        return out + list(pool.map(boxed, asks))


def boxes():
    """Which recordings: those that `in_fields.py` takes for the same case."""
    return {mine: [number for number in range(1, 46) if in_fields.wanted(number, theirs)][:WANTED[mine]] for mine, theirs in BOX.items()}


def boxed(which):
    """The pictures of `in_fields.rooms`, but only the two that are asked of; in a folder of its own, as each is made by way of one file."""
    mine, number, folder = which
    folder = pathlib.Path(folder) / f"{mine.replace(' ', '-')}-{number}"
    folder.mkdir(exist_ok=True)
    still = json.loads((HERE / "all.json").read_text(encoding="utf-8"))["stills"][number - 1]
    made = {"first": lambda: in_fields.still(still, 0, folder), "second box": lambda: in_fields.drawn(in_fields.still(still, 1, folder), in_fields.BOX_DRAWN)}
    return mine, f"still {number}", *(in_fields.jpeg(made[name](), folder, name) for name in in_fields.CASES[BOX[mine]])


def judged(case, answer):
    has = in_fields.fields(answer, "short")
    thing = has["thing"] if has["ok"] else ""
    right = {"came": has["who"] == "came", "left": has["who"] == "left", "box": has["how"] == "new", "box gone": has["how"] == "gone"}.get(case, False)
    return {"ok": has["ok"], "somebody a thing": names_somebody(thing), "came or left": has["ok"] and bool(has["who"]), "a find": bool(thing or has["who"]) and has["ok"],
            "right": has["ok"] and right and (case not in BOX or bool(apart.DRAWN.search(thing)))}


def run(pairs, ask):
    pages, sums, stop, failed, lock = {way: page(order) for way, order in ORDERS.items()}, collections.Counter(), threading.Event(), [0], threading.Lock()

    def one(which):
        (case, name, older, newer), way = which
        if stop.is_set():
            return
        try:
            answer = ask(pages[way], older, newer)
        except (OSError, KeyError, ValueError) as error:
            with lock:
                failed[0] += 1
                print(f"no answer: {type(error).__name__} {getattr(error, 'code', '')}", flush=True)
                if failed[0] == 3 or isinstance(error, urllib.error.HTTPError) and error.code < 500:
                    stop.set()
            return
        got, said = judged(case, answer), in_fields.read(answer)
        with lock:
            failed[0] = 0
            sums[way, case] += 1
            for what, holds in got.items():
                sums[way, case, what] += holds
            print(f"{name} · {case} · {way} · " + " ".join(what if holds else "" for what, holds in got.items()).strip() + " · " + " · ".join(f"{label}: {said[label]}" for label in ("changed", *ORDERS["now"]) if said.get(label)), flush=True)
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        list(pool.map(one, [(pair, way) for n, pair in enumerate(pairs) for way in (*list(ORDERS)[n % 3:], *list(ORDERS)[:n % 3])]))
    return sums, stop.is_set()


def verdict(sums):
    """([(bar, its word)], the order to take or None)"""
    lacks = [f"{way}, {case}" for way in ORDERS for case, many in WANTED.items() if sums[way, case] < many]
    if lacks:
        return [("answers are missing: " + "; ".join(lacks), "no verdict")], None
    today = sums["now", "only moved", "somebody a thing"]
    out, holds = [(f"1. these pictures show the fault: {today} of 27, 6", "yes" if today >= 6 else "no, and so the rest says nothing")], []
    for way in list(ORDERS)[1:]:
        n = lambda case, what="right", way=way: sums[way, case, what]  # noqa: E731
        named, people, before = n("only moved", "somebody a thing"), n("came") + n("left"), n("came", way="now") + n("left", way="now")
        passed, was = n("only moved", "came or left"), n("only moved", "came or left", "now")
        ok = sum(n(case, "ok") for case in WANTED)
        bars = [(f"2. {way}: somebody named as a thing {named}, 3 at most and half of {today}", named <= 3 and named * 2 <= today),
                (f"3. {way}: who came and left {people} of 24, 22 and at most one fewer than {before}", people >= 22 and people >= before - 1),
                *((f"4. {way}: {case} {n(case)} of 15, at most one fewer than {n(case, way='now')}", n(case) >= n(case, way="now") - 1) for case in BOX),
                (f"5. {way}: who only moved, told as come or gone {passed}, at most one more than {was}", passed <= was + 1),
                (f"6. {way}: can be read {ok} of {sum(WANTED.values())}, 49 of 50", ok * 50 >= sum(WANTED.values()) * 49)]
        out += [(bar, "held" if held else "MISSED") for bar, held in bars]
        if today >= 6 and all(held for _, held in bars):
            holds.append((named, list(ORDERS).index(way), way))
    return out, min(holds)[2] if holds else None


def show(sums):
    print("\n| pictures | what is counted | " + " | ".join(ORDERS) + " |\n|---|---|" + "---:|" * len(ORDERS))
    for case, what in [*(("only moved", what) for what in ("somebody a thing", "came or left", "a find")), *((case, "right") for case in list(WANTED)[1:]), *((case, "somebody a thing") for case in ("came", "left"))]:
        print(f"| {case} | {what} | " + " | ".join(f"{sums[way, case, what]} of {sums[way, case]}" for way in ORDERS) + " |")
    bars, way = verdict(sums)
    print("\n" + "\n".join(f"- {bar}: **{word}**" for bar, word in bars) + f"\n\n**{'Take: ' + way if way else 'The page stays as it is.'}**")
    return way


def test():
    now, first, last = (page(order) for order in ORDERS.values())
    assert now == PAGE.read_text(encoding="utf-8").strip() and sorted(now.split("\n")) == sorted(first.split("\n")) == sorted(last.split("\n")) and len({now, first, last}) == 3
    place = lambda text, label: text.index("\n" + label + ":")  # noqa: E731
    assert place(first, "who") < place(first, "thing") < place(first, "doing") < place(first, "seen") and place(last, "changed") < place(last, "who") < place(last, "doing") < place(last, "thing") < place(last, "seen")
    assert {case: len(pairs) for case, pairs in FILMS["pairs"].items()} == {case: many for case, many in WANTED.items() if case not in BOX}
    assert all(a < b and film in FILMS["sha256"] for pairs in FILMS["pairs"].values() for film, a, b in pairs) and len({tuple(one) for pairs in FILMS["pairs"].values() for one in pairs}) == 51

    assert {mine: len(numbers) for mine, numbers in boxes().items()} == {mine: WANTED[mine] for mine in BOX}

    def answer(way, thing="no", who="no"):
        lines = {"thing": thing, "who": who, "doing": "they talk"}
        return "\n".join(["changed: yes", *(f"{label}: {lines[label]}" for label in ORDERS[way]), "seen: Somebody.", "next: they go on", "hurt: not at all"])

    for way in ORDERS:
        walks, box = judged("only moved", answer(way, "moved, somebody closer to the table")), judged("box", answer(way, "new, a red box beside somebody"))
        assert walks == {"ok": True, "somebody a thing": True, "came or left": False, "a find": True, "right": False} and box["right"] and not box["somebody a thing"]
        assert judged("left", answer(way, who="left, a man"))["right"] and not judged("came", answer(way, who="left, a man"))["right"] and not judged("box gone", answer(way, "new, a red box"))["right"] and not judged("box", answer(way, "new, a cup"))["right"]
        assert judged("only moved", "changed: no") == {"ok": True, "somebody a thing": False, "came or left": False, "a find": False, "right": False} and not judged("came", "I see a man")["ok"]
    pairs = [(case, f"{case} {n}", case, str(n)) for case, many in WANTED.items() for n in range(many)]

    def play(names, slips=None):
        """By way, how many of `only moved` are named as a thing; `slips`: (way, case, how many it gets wrong)."""
        def ask(prompt, case, n):
            way = next(way for way, order in ORDERS.items() if page(order) == prompt)
            wrong = slips and slips[:2] == (way, case) and int(n) < slips[2]
            thing = "moved, somebody" if case == "only moved" and int(n) < names[way] else {"box": "new, a red box", "box gone": "gone, a red box"}.get(case, "no")
            who = {"came": "came, a man", "left": "left, a man"}.get(case, "no")
            if wrong:
                return "hm" if case == "only moved" else answer(way)
            return answer(way, thing, who)
        sums, ended = run(pairs, ask)
        assert not ended
        return show(sums)

    good = {"now": 10, "who first": 3, "thing last": 1}
    assert play(good) == "thing last" and play({**good, "thing last": 4}) == "who first" and play({**good, "thing last": 3}) == "who first" and play({"now": 5, "who first": 0, "thing last": 0}) is None
    assert play({"now": 6, "who first": 4, "thing last": 4}) is None
    for slip in (("thing last", "came", 3), ("thing last", "box", 2), ("thing last", "box gone", 2), ("thing last", "only moved", 3)):
        assert play(good, slip) == "who first", slip
    def fails(*_):
        raise OSError
    sums, ended = run(pairs, fails)
    assert ended and verdict(sums)[1] is None and verdict(sums)[0][0][1] == "no verdict"
    print("test: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--dry", type=pathlib.Path)
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not given.dry and not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    folder = given.dry or pathlib.Path(tempfile.mkdtemp(prefix="who-first-"))
    folder.mkdir(parents=True, exist_ok=True)
    pairs = all_pairs(folder)
    print(", ".join(f"{case}: {many}" for case, many in collections.Counter(case for case, *_ in pairs).items()) + f"; {len(pairs) * len(ORDERS)} calls", flush=True)
    if given.dry:
        for way, order in ORDERS.items():
            (folder / f"{way.replace(' ', '-')}.md").write_text(page(order) + "\n", encoding="utf-8")
        return print(folder)
    sums, ended = run(pairs, apart.asked)
    if ended:
        print("ended: refused, or three in a row")
    show(sums)


if __name__ == "__main__":
    main()
