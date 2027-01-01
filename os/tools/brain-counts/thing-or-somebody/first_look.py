#!/usr/bin/env python3
"""The first look at a place: of what it writes the thinking is told the first 300 letters (`SAID_CHARS`), the rest is cut off. How many of the things there does that leave out, and does a page that asks for no more than fits tell it more? (`describe.md`; the PM on #13331, 31 December: fewer letters from our Qwen, nothing lost)

At 13:30 such a look wrote 505 letters in the middle, 95 times an hour (print 1638). People stand first in it, things behind, so what's cut off is things.

    URL=… KEY=… python3 -B first_look.py          240 calls, four at once, on a Mac (`sips`); it ends at a refusal
    python3 -B first_look.py --from PRINT
    python3 -B first_look.py --page               the page that asks for what fits
    python3 -B first_look.py --test

Two pages, each asked everything twice, in turns: `today`, and `fits`.
- **things:** Look-up's forty pictures of desks and other places with the 148 things that are plainly there, written down by eye before any model saw them (`anywhere.json`).
- **somebody:** twenty stills of `all.json`, in each of which somebody sits and talks: is somebody named?

**Bars, before any call. What counts is what the thinking is told, the first 300 letters:**
- **zero loss:** of the things `today` tells both times, none is missing from what `fits` tells both times
- in all, `fits` tells at least as many things as `today` · somebody in at least as many of the 40 asks, less one
- at most two thirds of today's letters. More than 3 of 240 without an answer, or unread: no verdict.
**What it can't show:** the lamp's own room, and whether a thought acts otherwise by it. The pictures are free: what it says may be printed."""
import argparse, base64, collections, concurrent.futures, json, os, pathlib, re, statistics, sys, tempfile, time, urllib.error, urllib.request  # noqa: E401

import in_fields
from apart import OS, WIDE, pictures

TOLD, WAYS, ROUNDS, AT_ONCE, PEOPLE = 300, ("today", "fits"), 2, 4, 20
SOMEBODY = re.compile(r"(?i)\b(somebody|someone|person|people|man|woman|boy|girl|child|they)\b")
OLD = "seen: what the picture shows, fully, in plain sentences, all on this one line: who is there,"
NEW = "seen: what the picture shows, in at most 45 words, all on this one line, so in few words and nothing twice: who is there,"
LINE = re.compile(r"^(things|somebody) · (.+?) · (today|fits) · (\d) · told: (.*?) · cut off: (.*?) · (\d+) letters · ([\d.]+) s")


def pages():
    page = (OS / "deploy/robots/lamp/thought/describe.md").read_text(encoding="utf-8").strip()
    assert page.count(OLD) == 1, "the page has changed"
    return {"today": page, "fits": page.replace(OLD, NEW)}


def asked(page, picture):
    model, base = next(line.split() for line in (OS / "deploy/robots/lamp/models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))[1:3]
    base = (os.environ.get("URL") or base).rstrip("/").removesuffix("/chat/completions")
    content = [{"type": "text", "text": "What you see now:\n/no_think"}, {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64," + picture}}]
    body = {"model": os.environ.get("MODEL") or model, "stream": False, "temperature": 0.3, "reasoning_effort": "none", "max_tokens": 700, "messages": [{"role": "system", "content": page}, {"role": "user", "content": content}]}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)["choices"][0]["message"].get("content") or ""


def shown(folder):
    """[(kind, name, picture, things or None)]"""
    out, every = [], json.loads((in_fields.HERE / "anywhere.json").read_text(encoding="utf-8"))
    for n, one in enumerate(every["desks"] + every["elsewhere"]):
        plain = folder / "one.bmp"
        pictures._sips("-s", "format", "bmp", pictures.fetched(one, folder), "--out", plain)
        rows = [bytes(row) for row in pictures._shrunk(*pictures._read_bmp(plain), {"at": [0.5, 0.5], "share": 1.0}, WIDE)]
        out.append(("things", one["name"], in_fields.jpeg(rows, folder, f"t{n}"), one["things"]))
    stills = json.loads((in_fields.HERE / "all.json").read_text(encoding="utf-8"))["stills"][:PEOPLE]
    return out + [("somebody", str(n), in_fields.jpeg(in_fields.still(one, 0, folder), folder, f"s{n}"), None) for n, one in enumerate(stills, 1)]


def named(text, things):
    if things is None:
        return ["somebody"] if SOMEBODY.search(text) else []
    return [name for name, words in things if re.search(rf"\b(?:{words})(?:e?s)?\b", text, re.I)]


def told(answer, things):
    """(what stands in the letters the thinking is told, what in those cut off alone), or None without a line `seen`."""
    seen = in_fields.read(answer).get("seen")
    if not seen:
        return None
    has = named(seen[:TOLD], things)
    return has, [one for one in named(seen, things) if one not in has]


def run(every, ask):
    page, ended = pages(), []
    jobs = [(one, way, n) for n in range(ROUNDS) for at, one in enumerate(every) for way in (WAYS if (n + at) % 2 else WAYS[::-1])]
    print(f"{len(jobs)} calls, {AT_ONCE} at once", flush=True)

    def one(job):
        for wait in (5, 0):
            if ended:
                return None
            began = time.monotonic()
            try:
                return ask(page[job[1]], job[0][2]), time.monotonic() - began
            except urllib.error.HTTPError as error:
                if error.code < 500 and error.code != 429:
                    ended.append(error.code)
                    return None
            except (OSError, KeyError, ValueError):
                pass
            time.sleep(wait)
        return None
    lines = []
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as many:
        for ((kind, name, _, things), way, n), got in zip(jobs, many.map(one, jobs)):
            has = got and told(got[0], things)
            if not has:
                if not ended:
                    print(f"{'unread' if got else 'no answer'}: {kind} {name}, {way} {n}", flush=True)
                continue
            lines.append(f"{kind} · {name} · {way} · {n} · told: {'; '.join(has[0])} · cut off: {'; '.join(has[1])} · {len(got[0])} letters · {got[1]:.1f} s")
            print(lines[-1], flush=True)
    if ended:
        print(f"ended: refused, {ended[0]}")
    return lines, len(jobs)


def verdict(lines, many=240):
    has, cut, letters, took = {}, {}, collections.defaultdict(list), collections.defaultdict(list)
    for found in filter(None, map(LINE.match, lines)):
        kind, name, way, n, told_, cut_, long, seconds = found.groups()
        has[kind, name, way, int(n)], cut[kind, name, way, int(n)] = (set(filter(None, what.split("; "))) for what in (told_, cut_))
        letters[way].append(int(long))
        took[way].append(float(seconds))
    names = sorted({key[:2] for key in has})
    all_ = lambda pair, way: [has.get((*pair, way, n), set()) for n in range(ROUNDS)]  # noqa: E731
    lost = [f"{name}: {what}" for kind, name in names if kind == "things" for what in sorted(set.intersection(*all_((kind, name), "today")) - set.union(*all_((kind, name), "fits")))]
    won = [f"{name}: {what}" for kind, name in names if kind == "things" for what in sorted(set.intersection(*all_((kind, name), "fits")) - set.union(*all_((kind, name), "today")))]
    count = lambda of, kind, way: sum(len(value) for key, value in of.items() if key[0] == kind and key[2] == way)  # noqa: E731
    middle = lambda its: statistics.median(its or [0])  # noqa: E731
    print("\n| | today | fits |\n|---|---:|---:|")
    for what, by in (("things the thinking is told, of 296", {way: count(has, "things", way) for way in WAYS}), ("things written, and cut off", {way: count(cut, "things", way) for way in WAYS}),
                     (f"somebody told, of {PEOPLE * ROUNDS}", {way: count(has, "somebody", way) for way in WAYS}), ("letters, middle", {way: middle(letters[way]) for way in WAYS}), ("seconds, middle", {way: middle(took[way]) for way in WAYS})):
        print(f"| {what} | {by['today']:g} | {by['fits']:g} |")
    print(f"\n**told by today's both times and by `fits` neither time: {len(lost)}**" + (": " + ", ".join(lost) if lost else "") + f"\nthe other way round: {len(won)}")
    if many < 240 or many - len(has) > 3:
        misses = [f"no verdict: {many - len(has)} of {many} without an answer or unread"]
    else:
        misses = [what for what, missed in ((f"{len(lost)} lost", lost), ("fewer things told", count(has, "things", "fits") < count(has, "things", "today")), ("somebody told less often", count(has, "somebody", "fits") < count(has, "somebody", "today") - 1),
                                            ("more than two thirds of today's letters", middle(letters["fits"]) * 3 > middle(letters["today"]) * 2)) if missed]
    print(f"\n**{'HELD' if not misses else misses[0] if misses[0].startswith('no verdict') else 'MISSED: ' + '; '.join(misses)}**")
    return misses


def test():
    page = pages()
    assert page["fits"] != page["today"] and "in at most 45 words" in page["fits"] and "each thing on the desk and where it is" in page["fits"]
    things = [["a mug", "mug|cup"], ["a plant", "plant"]]
    far = "seen: " + "A desk. " * 40 + "A plant."
    assert told("seen: A cup at the left.", things) == (["a mug"], []) and told(far, things) == ([], ["a plant"]) and told("I see a desk.", things) is None
    assert told("seen: A woman types.", None) == (["somebody"], []) and told("seen: A desk.", None) == ([], [])
    every = [("things", f"t{n}", f"t{n}", things) for n in range(40)] + [("somebody", str(n), f"s{n}", None) for n in range(20)]

    def lamp(fault=""):
        def ask(prompt, picture):
            fits = "at most 45" in prompt
            if picture[0] == "s":
                return "seen: " + ("A desk." if fits and fault == "nobody" else "Somebody talks. ") + ("" if fits else "The wall is white. " * 20)
            if fits:
                return "seen: " + ("A plant." if fault == "lost" and picture == "t3" else "A cup, a plant.") + (" It is so." * 60 if fault == "long" else "")
            return "seen: A cup. " + "The wall is white. " * 20 + "A plant."
        return ask
    for fault, word in (("", None), ("lost", "1 lost"), ("nobody", "somebody"), ("long", "two thirds")):
        lines, many = run(every, lamp(fault))
        misses = verdict(lines, many)
        assert many == 240 and (not misses if word is None else len(misses) == 1 and word in misses[0]), (fault, misses)
    assert verdict(lines[:230])[0].startswith("no verdict")

    def refused(*_):
        raise urllib.error.HTTPError("", 403, "", None, None)
    assert run(every, refused)[0] == []
    print("\ntest: green")


def main():
    given = argparse.ArgumentParser()
    given.add_argument("--from", dest="printed", type=pathlib.Path)
    given.add_argument("--page", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if given.page:
        return print(pages()["fits"])
    if given.printed:
        return verdict(given.printed.read_text(encoding="utf-8").splitlines())
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    with tempfile.TemporaryDirectory() as made:
        verdict(*run(shown(pathlib.Path(made)), asked))


if __name__ == "__main__":
    main()
