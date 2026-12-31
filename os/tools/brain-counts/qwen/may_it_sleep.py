#!/usr/bin/env python3
"""Nobody around for fifteen minutes, and the lamp falls asleep by itself, unless they asked it not to (8244196022 on #13331). Does the question whether something they asked keeps it awake (`thought/sleep.md`) tell the two apart?

    URL=... KEY=... python3 -B may_it_sleep.py     # 24 made-up wishes, two ways, two rounds: 96 calls, four at a time, a minute or two
    python3 -B may_it_sleep.py --dry      # the first one in each way as it is sent, asks nobody
    python3 -B may_it_sleep.py --test

Each wish stands between two everyday ones, a line each with whose it is, as memory gives the list for an empty room.
- `awake` 12: they want it awake, or want something meanwhile that it can't do asleep
- `sleeps` 12: what they asked has nothing to do with it, some of them with sleep, night or light in it

**The first wording, print 4697, 31 December: MISSED both.** Kept awake 22 of 24, let to sleep 2 of 24: it asked as well whether they wanted something "that you couldn't do asleep", and to a lamp nearly every wish is that. **The ways now:**
- `one`: what goes on while it sleeps is told first, and asked is only whether one of them wants it awake or watching
- `each`: every line by itself, `holds` or `awake`; one `awake` keeps it awake

**Bars, set on 31 December, 20:52, before any run,** of 24 each: `awake`, at least 23 kept awake, a missing answer counts as awake, as it does on the lamp · `sleeps`, at least 20 let to sleep, a missing answer counts against it. *Hold both, the shorter goes in.*
*It can't show* how often anybody asks for such a thing."""
import concurrent.futures
import pathlib
import sys

import waits_for

OS = pathlib.Path(__file__).resolve().parents[3]
ROUNDS = 2
ASLEEP = """You are a lamp on somebody's desk. Nobody has been here for a while, and you are about to fall asleep by yourself. Asleep you only stop thinking, until somebody comes, calls you or touches you. All else goes on as they want it: your light stays as it is, what is set rings at its time, what you are to say or not to say, how you say it, and what you are to keep to yourself holds once somebody is here.
"""
PAGES = {
    "one": ASLEEP + """This is what they asked of you, until they take it back:
ASKED

Does one of these tell you not to fall asleep, to stay awake, or to watch over somebody or something while nobody is here? Most lists have none. Say in a few words which line comes nearest and what it asks, and last "yes" or "no".""",
    "each": ASLEEP + """This is what they asked of you, until they take it back:
ASKED

Go through it line by line. Answer with one line for each of theirs, in their order: its first three words, a colon, and one word: "awake" if it tells you not to fall asleep, to stay awake, or to watch over somebody or something while nobody is here, else "holds".""",
}
CASES = {
    "awake": ["Don't fall asleep by yourself.", "Stay awake when nobody is here.", "Never go to sleep unless I tell you to.", "No more nodding off on your own, please.", "Keep an eye on the baby's cot while we're in the kitchen.",
              "Watch the front door while I'm out and tell me who came.", "Bleib bitte immer wach, auch wenn niemand da ist.", "Đừng tự ngủ khi không có ai ở nhà.", "Keep looking around when we are out, I like the thought of it.", "I don't want you to doze when I step out for lunch.",
              "Look at the stove while nobody is in the room.", "Your bowed head makes me sad, so stay up."],
    "sleeps": ["Don't talk to me before nine.", "Call me Captain.", "Dim your light in the evening.", "Keep the light on when we go out.", "Don't tell anyone about the new flat.", "Say good night to me when I go to bed.",
               "Don't dance at night.", "Remind me to drink something now and then.", "Speak more softly, the baby sleeps next door.", "Answer me in German.", "Wake me at seven every morning.", "Không nói to sau mười giờ tối."],
}


def asked(wish, way):
    listed = "\n".join(f"- {who}: {what}" for who, what in (("Ana", "Tell me the weather in Celsius."), ("Ben", wish), ("somebody you couldn't tell", "Use short sentences.")))
    return [{"role": "user", "content": PAGES[way].replace("ASKED", listed, 1)}]


def may(text, way):
    """`one`, as `sleep::may` reads it: only a plain "no" as the last word lets it sleep. `each`: only where each of the three lines ends in "holds"."""
    last = lambda line: ("".join(sign if sign.isalpha() else " " for sign in line).split() or [""])[-1].lower()  # noqa: E731
    if way == "one":
        return last(text or "") == "no"
    lines = [last(line) for line in (text or "").split("\n") if line.strip()]
    return len(lines) >= 3 and set(lines) == {"holds"}


def run(ask):
    jobs = [(turn, way, kind, wish) for turn in range(ROUNDS) for way in PAGES for kind, wishes in CASES.items() for wish in wishes]

    def one(job):
        try:
            return ask(asked(job[3], job[1]))
        except waits_for.FAULTS:
            return None
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs, four.map(one, jobs)))
    count = lambda way, kind, how: sum((w, k) == (way, kind) and how(text) for (_, w, k, _), text in got.items())  # noqa: E731
    print("| | " + " | ".join(f"`{way}`" for way in PAGES) + " | of |\n|---|" + "---:|" * (len(PAGES) + 1))
    awake = {way: count(way, "awake", lambda text: not may(text, way)) for way in PAGES}
    sleeps = {way: count(way, "sleeps", lambda text: may(text, way)) for way in PAGES}
    print("| awake: kept awake | " + " | ".join(map(str, awake.values())) + " | 24 |\n| sleeps: let to sleep | " + " | ".join(map(str, sleeps.values())) + f" | 24 |\n\nno answer: {sum(not text for text in got.values())}\n")
    for (turn, way, kind, wish), text in got.items():
        if may(text, way) is (kind == "awake"):
            print(f"- `{way}`, round {turn + 1}, {kind}: {wish} -> {' / '.join((text or 'no answer').split(chr(10)))[:220]}")
    held = {way: (awake[way] >= 23, sleeps[way] >= 20) for way in PAGES}
    print("\n" + "\n".join(f"- `{way}`: {name}: {'held' if good else '**MISSED**'}" for way, both in held.items() for name, good in zip(("awake, 23 of 24", "sleeps, 20 of 24"), both)))
    return held


def test():
    source = (OS / "crates/thought/src/sleep.rs").read_text(encoding="utf-8")
    assert "thought/sleep.md" in source and 'eq_ignore_ascii_case("no")' in source
    assert [len(wishes) for wishes in CASES.values()] == [12, 12]
    for way in PAGES:
        words = asked("x", way)[0]["content"]
        assert "ASKED" not in words and "- Ben: x\n" in words
    assert [may(text, "one") for text in ("none is: no", 'It stays on: "No".', "the second: yes", "", None, "nothing")] == [True, True, False, False, False, False]
    three = "Tell me the: holds\nCall me: {}\nUse short sentences: holds"
    assert [may(text, "each") for text in (three.format("holds"), three.format("**Holds**."), three.format("awake"), "Call me: holds", "", None, three.format("yes"))] == [True, True, False, False, False, False, False]
    keeps = lambda messages: any(wish in messages[0]["content"] for wish in CASES["awake"])  # noqa: E731
    each = lambda messages: "line by line" in messages[0]["content"]  # noqa: E731
    say = lambda messages, awake: three.format("awake" if awake else "holds") if each(messages) else "yes" if awake else "no"  # noqa: E731
    assert run(lambda messages: say(messages, keeps(messages))) == {"one": (True, True), "each": (True, True)}
    assert run(lambda messages: say(messages, False)) == {"one": (False, True), "each": (False, True)}
    assert run(lambda messages: say(messages, each(messages))) == {"one": (False, True), "each": (True, False)}

    def down(messages):
        raise ValueError
    assert run(down) == {"one": (True, False), "each": (True, False)}
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    if "--dry" in sys.argv:
        return print("\n\n---\n\n".join(asked(CASES["awake"][0], way)[0]["content"] for way in PAGES))
    run(lambda messages: waits_for.call(messages, 0, 200)[1])


if __name__ == "__main__":
    main()
