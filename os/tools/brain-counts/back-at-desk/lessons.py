#!/usr/bin/env python3
"""The guide's two skills that start by themselves lose "It starts itself" (#13445, 1 January). Are they picked with the sentence they have now? And `goodnight`, a low warm light as somebody leaves late at night, was never asked about at all.

    URL=... KEY=... python3 -B lessons.py       # 60 calls, one at a time, some two minutes
    python3 -B lessons.py --dry | --test

The homecomings of `picked.py` (`returns.json`), and ten made-up leavings between 22:31 and 02:12 (`leavings.json`), after 3 min to 5 h at the desk, to the letter as `pai-thought` writes them. Each twice:
- `back-at-desk`, its new sentence (the old one: 19 of 20, print 4744)
- `goodnight`, its old sentence, and its new one

**Bars, set on 1 January, 17:12, before any run:** each of the two with its new sentence picked in at least 17 of 20, and `goodnight` no more than 2 fewer than with the old one. *Missed by both of its sentences, it isn't the words: then the lamp doesn't think of a goodnight to somebody who has left, and the lesson is the wrong one.*
*It can't show* whether the light is seen: whoever has left may look back from the door, or not."""
import json, re, sys, time  # noqa: E401

from picked import HERE, call, picked

NEW = {"back-at-desk": "The robot gives a small nod and a warm glow when someone comes back to the desk after five minutes or more away.", "goodnight": "The robot shows a low warm light for one minute and requests rest when someone leaves the desk late at night."}
OLD = {"back-at-desk": "When someone comes back to the desk after five minutes or more away, the robot gives a small nod and a warm glow. It starts itself; nobody calls it.", "goodnight": "When someone leaves the desk late at night, the robot shows a low warm light for one minute and requests rest. It starts itself."}
DAYS = {"back-at-desk": "returns.json", "goodnight": "leavings.json"}
WAYS = (("back-at-desk", "new"), ("goodnight", "old"), ("goodnight", "new"))


def days(skill):
    return json.loads((HERE / DAYS[skill]).read_text(encoding="utf-8"))


def asks(one, skill, way):
    system, moment = (message["content"] for message in one["messages"])
    assert system.count(OLD[skill]) == 1, "the question isn't the one we know"
    return [{"role": "system", "content": system.replace(OLD[skill], NEW[skill]) if way == "new" else system}, {"role": "user", "content": moment}]


def run(ask):
    found, failed = {way: [] for way in WAYS}, 0
    for _ in range(2):
        for n in range(10):
            for skill, way in WAYS:
                one = days(skill)[n]
                try:
                    found[skill, way].append((one["what"], ask(asks(one, skill, way)).strip()))
                    failed = 0
                except (OSError, ValueError, KeyError, IndexError) as why:
                    failed += 1
                    print(f"no answer: {type(why).__name__} {getattr(why, 'code', '')}", file=sys.stderr)
                    if failed == 2:
                        sys.exit("NO COUNT: two in a row weren't answered")
    return found


def tell(found):
    many = {key: sum(picked(answer, key[0]) for _, answer in its) for key, its in found.items()}
    print("| | picked |\n|---|---:|")
    for (skill, way), its in found.items():
        print(f"| {skill}, its {way} sentence | {many[skill, way]} of {len(its)} |")
    enough = all(len(its) >= 18 for its in found.values())
    held = (many[WAYS[0]] >= 17, many[WAYS[2]] >= 17 and many[WAYS[2]] >= many[WAYS[1]] - 2)
    print("\n" + ("**NO VERDICT: too many without an answer**" if not enough else " · ".join(f"{skill}: **{'HELD' if ok else 'MISSED'}**" for skill, ok in zip(("back-at-desk", "goodnight"), held))) + "\n\nEvery answer, all of it made up:")
    for (skill, way), its in found.items():
        for what, answer in its:
            print(f"- {skill}, {way}, {what}: {' '.join(answer.split())[:200]}")
    return held if enough else None


def test():
    import contextlib, io  # noqa: E401
    for skill in DAYS:
        assert len(days(skill)) == 10
        for one in days(skill):
            old, new = (asks(one, skill, way)[0]["content"] for way in ("old", "new"))
            assert "(met)" in old and "It starts itself" in old and "It starts itself" not in new and new.replace(NEW[skill], OLD[skill]) == old and len(re.findall(r"^- [a-z-]+: .* Now: ", new, re.M)) == 1
    def model(*yes):
        def ask(messages):
            told = messages[0]["content"]
            at = next(n for n, (skill, way) in enumerate(WAYS) if f"- {skill}: {(NEW if way == 'new' else OLD)[skill]}" in told)
            return f"{WAYS[at][0]}: now" if yes[at] else "none"
        return ask
    with contextlib.redirect_stdout(io.StringIO()):
        assert tell(run(model(1, 1, 1))) == (True, True) and tell(run(model(1, 1, 0))) == (True, False) and tell(run(model(0, 0, 0))) == (False, False)
    print("test: green")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        test()
    elif sys.argv[1:] == ["--dry"]:
        for skill, way in WAYS:
            print(f"== {skill}, {way}\n" + "\n".join(message["content"] for message in asks(days(skill)[0], skill, way)))
    elif sys.argv[1:]:
        sys.exit(__doc__)
    else:
        began = time.time()
        tell(run(call))
        print(f"\n{time.time() - began:.0f} s")
