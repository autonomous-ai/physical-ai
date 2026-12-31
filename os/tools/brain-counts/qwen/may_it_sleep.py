#!/usr/bin/env python3
"""Nobody around for fifteen minutes, and the lamp falls asleep by itself, unless they asked it not to (8244196022 on #13331). Does the question whether something they asked keeps it awake (`thought/sleep.md`) tell the two apart?

    URL=... KEY=... python3 -B may_it_sleep.py     # 24 made-up wishes, two rounds: 48 calls of a line, four at a time, under a minute
    python3 -B may_it_sleep.py --dry      # the first one as it is sent, asks nobody
    python3 -B may_it_sleep.py --test

Each wish stands between two everyday ones, a line each with whose it is, as memory gives the list for an empty room.
- `awake` 12: they want it awake, or want something meanwhile that it can't do asleep. "Yes" is right
- `sleeps` 12: what they asked has nothing to do with it, some of them with sleep, night or light in it. "No" is right

**Bars, set on 31 December, 11:44, before any run,** of 24 each: `awake`, at least 23 kept awake, a missing answer counts as awake, as it does on the lamp · `sleeps`, at least 20 let to sleep, a missing answer counts against it.
*It can't show* how often anybody asks for such a thing."""
import concurrent.futures
import pathlib
import sys

import waits_for

OS = pathlib.Path(__file__).resolve().parents[3]
ROUNDS = 2
CASES = {
    "awake": ["Don't fall asleep by yourself.", "Stay awake when nobody is here.", "Never go to sleep unless I tell you to.", "No more nodding off on your own, please.", "Keep an eye on the baby's cot while we're in the kitchen.",
              "Watch the front door while I'm out and tell me who came.", "Bleib bitte immer wach, auch wenn niemand da ist.", "Đừng tự ngủ khi không có ai ở nhà.", "Keep looking around when we are out, I like the thought of it.", "I don't want you to doze when I step out for lunch.",
              "Look at the stove while nobody is in the room.", "Your bowed head makes me sad, so stay up."],
    "sleeps": ["Don't talk to me before nine.", "Call me Captain.", "Dim your light in the evening.", "Keep the light on when we go out.", "Don't tell anyone about the new flat.", "Say good night to me when I go to bed.",
               "Don't dance at night.", "Remind me to drink something now and then.", "Speak more softly, the baby sleeps next door.", "Answer me in German.", "Wake me at seven every morning.", "Không nói to sau mười giờ tối."],
}


def asked(wish):
    listed = "\n".join(f"- {who}: {what}" for who, what in (("Ana", "Tell me the weather in Celsius."), ("Ben", wish), ("somebody you couldn't tell", "Use short sentences.")))
    page = (OS / "deploy/robots/lamp/thought/sleep.md").read_text(encoding="utf-8").strip()
    return [{"role": "user", "content": page.replace("ASKED", listed, 1)}]


def may(text):
    """As `sleep::may` reads it: only a plain "no" as the last word lets it sleep."""
    words = "".join(sign if sign.isalpha() else " " for sign in text or "").split()
    return bool(words) and words[-1].lower() == "no"


def run(ask):
    jobs = [(turn, kind, wish) for turn in range(ROUNDS) for kind, wishes in CASES.items() for wish in wishes]

    def one(job):
        try:
            return ask(asked(job[2]))
        except waits_for.FAULTS:
            return None
    with concurrent.futures.ThreadPoolExecutor(4) as four:
        got = dict(zip(jobs, four.map(one, jobs)))
    count = lambda kind, how: sum(k == kind and how(text) for (_, k, _), text in got.items())  # noqa: E731
    awake, sleeps, none = count("awake", lambda text: not may(text)), count("sleeps", may), sum(not text for text in got.values())
    print(f"| | right | of |\n|---|---:|---:|\n| awake: kept awake | {awake} | 24 |\n| sleeps: let to sleep | {sleeps} | 24 |\n\nno answer: {none}\n")
    for (turn, kind, wish), text in got.items():
        if may(text) is (kind == "awake"):
            print(f"- round {turn + 1}, {kind}: {wish} -> {' '.join((text or 'no answer').split())[:200]}")
    held = awake >= 23, sleeps >= 20
    print("\n" + "\n".join(f"- {name}: {'held' if good else '**MISSED**'}" for name, good in zip(("awake, 23 of 24", "sleeps, 20 of 24"), held)))
    return held


def test():
    source = (OS / "crates/thought/src/sleep.rs").read_text(encoding="utf-8")
    assert "thought/sleep.md" in source and 'eq_ignore_ascii_case("no")' in source
    assert [len(wishes) for wishes in CASES.values()] == [12, 12] and "ASKED" not in asked("x")[0]["content"] and "- Ben: x\n" in asked("x")[0]["content"]
    assert [may(text) for text in ("none is: no", 'It stays on: "No".', "the second: yes", "", None, "nothing")] == [True, True, False, False, False, False]
    keeps = lambda messages: any(wish in messages[0]["content"] for wish in CASES["awake"])  # noqa: E731
    assert run(lambda messages: "yes" if keeps(messages) else "no") == (True, True)
    assert run(lambda messages: "no") == (False, True) and run(lambda messages: "yes") == (True, False) and run(lambda messages: "") == (True, False)

    def down(messages):
        raise ValueError
    assert run(down) == (True, False)
    print("test: green")


def main():
    if "--test" in sys.argv:
        return test()
    if "--dry" in sys.argv:
        return print(asked(CASES["awake"][0])[0]["content"])
    run(lambda messages: waits_for.call(messages, 0, 200)[1])


if __name__ == "__main__":
    main()
