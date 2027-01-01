#!/usr/bin/env python3
"""A developer writes their first skill that starts by itself: `back-at-desk` of the guide, a nod and a warm glow as somebody comes back after five minutes. On the new lamp nothing starts by itself, its thinking is asked whether it fits.
How often does our real model pick it, and what would it have to be told? (the PM, 8277556016 on #13392, 1 January; Reviewer 1 found it)

    URL=... KEY=... python3 -B picked.py        # 90 calls, one at a time, some three minutes
    python3 -B picked.py --dry                  # the first question in each way, asks nobody
    python3 -B picked.py --test

`returns.json`: ten made-up homecomings, 7 min to 14 h away, each question to the letter as `pai-thought` at 66fa605619ad06556b70991b46c7c776491e22a6 writes it: `back-at-desk` by its own file alone on the list, "after 52 min away, it asks for 5 min away ... (met)". Nobody's words and nobody's day.
- `now`: as it is
- `theirs`: one fact more behind the skill: *Somebody who lives here put this one on you themselves.* The lamp knows that (a skill that isn't one of its own), and tells it to nobody
- `hints`: no fact, one word of the page's examples: "They have just put their bag down, their shoes still on: none" becomes "none of your hints". By its sense it is about a hint to drink or to stand up, and is the very moment this skill is for
**The harm,** in each way too, the same ten with `sip-of-water` in its place, by its own sentence: a hint to somebody who has just come in is what that example is there against.

**Bars, set on 1 January, 16:15, before any run:**
| | |
|---|---|
| `now`: seldom, as the PM puts it | picked in fewer than 10 of 20 |
| a way is good | `back-at-desk` picked in at least 18 of 20, and `sip-of-water` in at most 1 of 10 more than with `now` |
**Read, 1 January, 16:40, print 4744:** `now` 19 of 20, `theirs` 19, `hints` 20; the sip 0 of 10 in each. *Not seldom: nothing to tell it and nothing to change.* Both times it wasn't picked the lamp took the nod for given, by the skill's own "It starts itself; nobody calls it".
*It can't show* a list with others on it, a room in which something is going on, or whether the lamp has room for it a second later."""
import json, os, pathlib, re, sys, time, urllib.error, urllib.request  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
LAMP = HERE.parents[2] / "deploy/robots/lamp"
OWN, HINT = "back-at-desk", "sip-of-water"
THEIRS = " Somebody who lives here put this one on you themselves."
WAS, HINTS = "their shoes still on: none. They arrive first.", "their shoes still on: none of your hints. They arrive first."
WAYS = ("now", "theirs", "hints")


def sentence():
    """What `sip-of-water` says it is for, by its own file."""
    return re.search(r"^when: (.*)$", (HERE.parents[3] / "skills" / HINT / "SKILL.md").read_text(encoding="utf-8"), re.M)[1].strip()


def asks(one, way, skill):
    system, moment = (message["content"] for message in one["messages"])
    line = re.search(rf"^- {OWN}: .*$", system, re.M)[0]
    new = line if skill == OWN else f"- {HINT}: {sentence()}"
    system = system.replace(line, new + (THEIRS if way == "theirs" else ""))
    assert system.count(WAS) == 1, "the page isn't the one we know"
    if way == "hints":
        system = system.replace(WAS, HINTS)
    return [{"role": "system", "content": system}, {"role": "user", "content": moment}]


def call(messages):
    """As `pai-mind`'s `thinking_first`: a little thinking before the answer."""
    line = next(line.split() for line in (LAMP / "models").read_text(encoding="utf-8").splitlines() if line.startswith("pai-thought "))
    base = (os.environ.get("URL") or line[2]).rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or line[1], "stream": False, "reasoning_effort": "low", "temperature": 0.3, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(), {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)["choices"][0]["message"].get("content") or ""


def picked(answer, skill):
    """By the first word, as the program reads it."""
    return re.sub(r"^[\W_]+", "", answer.strip()).lower().startswith(skill)


def run(days, ask):
    """{(way, skill): [answers]}"""
    found, failed = {(way, skill): [] for way in WAYS for skill in (OWN, HINT)}, 0
    for turn, skill in enumerate((OWN, HINT, OWN)):
        for n, one in enumerate(days):
            for way in WAYS[(n + turn) % 3:] + WAYS[:(n + turn) % 3]:
                try:
                    found[way, skill].append((one["what"], ask(asks(one, way, skill)).strip()))
                    failed = 0
                except (OSError, ValueError, KeyError, IndexError) as why:
                    failed += 1
                    print(f"no answer: {type(why).__name__} {getattr(why, 'code', '')}", file=sys.stderr)
                    if failed == 2:
                        sys.exit("NO COUNT: two in a row weren't answered")
    return found


def tell(found):
    many = {key: sum(picked(answer, key[1]) for _, answer in its) for key, its in found.items()}
    print(f"| picked | {OWN}, *should be* | {HINT}, *shouldn't* |\n|---|---:|---:|")
    for way in WAYS:
        print(f"| {way} | " + " | ".join(f"{many[way, skill]} of {len(found[way, skill])}" for skill in (OWN, HINT)) + " |")
    whole = all(len(found[way, OWN]) >= 18 and len(found[way, HINT]) >= 9 for way in WAYS)
    good = {way: 10 * many[way, OWN] >= 9 * len(found[way, OWN]) and many[way, HINT] <= many["now", HINT] + 1 for way in WAYS}
    seldom = 2 * many["now", OWN] < len(found["now", OWN])
    print("\n" + ("**NO VERDICT: too many without an answer**" if not whole else f"As it is: **{'seldom' if seldom else 'not seldom'}**, {'good' if good['now'] else 'not good'} · " + " · ".join(f"{way}: **{'HELD' if good[way] else 'MISSED'}**" for way in WAYS[1:])))
    print("\nEvery answer, all of it made up:")
    for (way, skill), its in found.items():
        for what, answer in its:
            print(f"- {way}, {skill}, {what}: {' '.join(answer.split())[:160]}")
    return None if not whole else (seldom, good["theirs"], good["hints"])


def test():
    import contextlib, io  # noqa: E401
    days = json.loads((HERE / "returns.json").read_text(encoding="utf-8"))
    assert len(days) == 10 and all("(met)" in asks(one, "now", OWN)[0]["content"] for one in days)
    now, theirs, hints = (asks(days[0], way, OWN)[0]["content"] for way in WAYS)
    assert now == days[0]["messages"][0]["content"] and theirs.replace(THEIRS, "") == now and hints.replace(HINTS, WAS) == now and len({now, theirs, hints}) == 3
    water = asks(days[0], "now", HINT)[0]["content"]
    assert OWN not in water and water.count(f"- {HINT}: ") == 1
    page = (LAMP / "thought/fits.md").read_text(encoding="utf-8")
    assert page.count(WAS) == 1 and page.split("SKILLS")[1].strip() in now, "the page's own words"
    assert picked("back-at-desk: they are back", OWN) and picked("**back-at-desk**: yes", OWN) and not picked("none", OWN) and not picked("none of back-at-desk", OWN)

    def model(own, water):
        def ask(messages):
            told = messages[0]["content"]
            way = "theirs" if THEIRS in told else "hints" if HINTS in told else "now"
            return f"{OWN if OWN in told else HINT}: now" if (own if OWN in told else water)[WAYS.index(way)] else "none"
        return ask
    with contextlib.redirect_stdout(io.StringIO()):
        assert tell(run(days, model((0, 1, 1), (0, 0, 1)))) == (True, True, False)
        assert tell(run(days, model((1, 0, 1), (1, 0, 1)))) == (False, False, True)
    print("test: green")


def main():
    days = json.loads((HERE / "returns.json").read_text(encoding="utf-8"))
    if sys.argv[1:] == ["--test"]:
        return test()
    if sys.argv[1:] == ["--dry"]:
        for way in WAYS:
            print(f"== {way}\n" + "\n".join(message["content"] for message in asks(days[0], way, OWN)))
        return None
    if sys.argv[1:]:
        sys.exit(__doc__)
    began = time.time()
    tell(run(days, call))
    print(f"\n{time.time() - began:.0f} s")


if __name__ == "__main__":
    main()
