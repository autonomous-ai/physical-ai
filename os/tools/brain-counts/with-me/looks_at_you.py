#!/usr/bin/env python3
"""The picture said `"facing": false` of whoever sits before the lamp and reads their screen, and that isn't so: they face it, and don't look at it. Now it says `looks_at_you`. Does the thinking do anything else for it?

    URL=… KEY=… python3 -B looks_at_you.py RECORD [RECORD...] --day YYYY-MM-DD [--each 40]
    python3 -B looks_at_you.py RECORD --day YYYY-MM-DD --check     # how many moments there are; no model
    python3 -B looks_at_you.py --test

RECORD, the model, and what stands in for the picture are with_me.py's, beside this: people's words go to the thinking's own model alone, as they did that day; numbers alone are printed, nothing is written.
Real moments, spread evenly over the day: `--each` in whose newest picture somebody doesn't look at the lamp, and half as many in which everybody told of does. Each is asked three times, whole as it was asked then:
- `facing`: with the old words
- `again`: the same once more, letter for letter. *What differs between these two is chance, and without it nobody can say what the words do*
- `looks`: with `looks_at_you`, `look_at_you`, "someone looked at you", "someone looked away", in all its messages
**Bars, written before any run,** for `looks` against the mean of the two others, of the moments in which somebody doesn't look: moves in at most 1 in 10 of the moments more or fewer · talks the same · a whole answer in no fewer, less 1.
And where they do look: talks in no fewer, less 1 in 10. Missed by one of them, the words stay as they are, and somebody finds better ones.
"""
import argparse, collections, concurrent.futures, datetime, os, re, sys, urllib.error  # noqa: E401

import with_me

WAYS = ("facing", "again", "looks")
NEW = {'"facing":': '"looks_at_you":', '"facing_lamp":': '"look_at_you":', "someone turned to you": "someone looked at you", "someone turned away": "someone looked away"}
AT_ONCE = 4
TALKS = ("talk", "when they turn to me")


def told(words, way):
    for old, new in NEW.items() if way == "looks" else ():
        words = words.replace(old, new)
    return words


def asks(one, way):
    messages = [{"role": role, "content": words if role == "system" else told(words, way)} for role, words in one["messages"]]
    messages[-1]["content"] += f"\nThe picture can't be sent with this one. What you see in it now, in your own words: \"{one['seeing']}\"."
    return messages


def kind(one):
    """By the people in its newest picture."""
    said = re.findall(r'"facing":\s*(true|false)', one["messages"][-1][1])
    return "looks elsewhere" if "false" in said else "looks at it" if said else None


def run(picked, ask=with_me.call):
    sums, failed = collections.Counter(), []

    def one_call(given):
        n, one, way = given
        if len(failed) > 1:
            return None
        try:
            return n, kind(one), way, with_me.wishes(ask(asks(one, way), one["model"]))
        except (OSError, ValueError, KeyError) as why:
            failed.append(f"{type(why).__name__} {getattr(why, 'code', '')}")
            if isinstance(why, urllib.error.HTTPError) and why.code < 500:
                failed.append("refused")
            return None

    # The three of a moment one behind another in turns, so that none of them always has the warm place.
    calls = [(n, one, WAYS[(n + at) % 3]) for n, one in enumerate(picked) for at in range(3)]
    had = collections.defaultdict(dict)
    with concurrent.futures.ThreadPoolExecutor(AT_ONCE) as pool:
        for found in pool.map(one_call, calls):
            if found:
                n, of, way, wished = found
                had[of, n][way] = wished
    if failed:
        print(f"{len(failed)} calls failed: {failed[0]}")
    for (of, _), ways in had.items():
        if len(ways) < 3:
            continue
        sums[of, "all"] += 1
        does = {way: (any(act in with_me.MOVES for act in wished or ()), any(act in TALKS for act in wished or ())) for way, wished in ways.items()}
        for way, wished in ways.items():
            sums[of, way, "whole"] += wished is not None
            sums[of, way, "moves"] += does[way][0]
            sums[of, way, "talks"] += does[way][1]
        for way in ("again", "looks"):
            sums[of, way, "else"] += does[way] != does["facing"]
    return sums


def tell(sums):
    print("| somebody there | the words | moments | a whole answer | moves | talks | does something else than `facing` did |\n|---|---|---:|---:|---:|---:|---:|")
    for of in ("looks elsewhere", "looks at it"):
        for way in WAYS:
            if sums[of, "all"]:
                other = "–" if way == "facing" else sums[of, way, "else"]
                print(f"| {of} | `{way}` | {sums[of, 'all']} | {sums[of, way, 'whole']} | {sums[of, way, 'moves']} | {sums[of, way, 'talks']} | {other} |")
    mean = lambda of, what: (sums[of, "facing", what] + sums[of, "again", what]) / 2
    of, many = "looks elsewhere", sums["looks elsewhere", "all"]
    if not many or not sums["looks at it", "all"]:
        print("NOT READ: no moment of the one kind or of the other")
        return None
    held = {
        "moves": abs(sums[of, "looks", "moves"] - mean(of, "moves")) <= many / 10,
        "talks": abs(sums[of, "looks", "talks"] - mean(of, "talks")) <= many / 10,
        "whole answers": sums[of, "looks", "whole"] >= mean(of, "whole") - 1,
        "talks where they look": sums["looks at it", "looks", "talks"] >= mean("looks at it", "talks") - sums["looks at it", "all"] / 10,
    }
    print("\n" + " · ".join(f"{name}: {'held' if yes else '**missed**'}" for name, yes in held.items()))
    return held


def test():
    away = {"at": 1, "model": "m", "seeing": "a desk", "messages": [("system", 'It says "facing": here.'), ("user", 'Earlier: "facing":true'), ("user", 'The picture: {"facing_lamp":0,"news":"someone turned away 3 s ago","people":[{"facing":false}]}')]}
    to_it = {**away, "messages": [away["messages"][0], ("user", '{"facing_lamp":1,"people":[{"facing":true}]}')]}
    assert kind(away) == "looks elsewhere" and kind(to_it) == "looks at it" and kind({**away, "messages": [("user", "nobody")]}) is None
    old, new = asks(away, "facing"), asks(away, "looks")
    assert old == asks(away, "again") and old[0] == new[0] and '"looks_at_you":true' in new[1]["content"]
    assert '"look_at_you":0' in new[2]["content"] and "someone looked away 3 s ago" in new[2]["content"] and "facing" not in new[2]["content"]
    picked = [away] * 10 + [to_it] * 5
    assert all(tell(run(picked, lambda *_: "actions:\n- look: at the window\n")).values())
    # New words that make it say something each time.
    held = tell(run(picked, lambda messages, _: "actions:\n- talk: hello" if "look_at_you" in messages[-1]["content"] else "actions: none"))
    assert held == {"moves": True, "talks": False, "whole answers": True, "talks where they look": True}, held
    # Two failures end it.
    asked = []

    def refuses(*_):
        asked.append(1)
        raise OSError("no")

    assert tell(run(picked, refuses)) is None and len(asked) <= 2 + AT_ONCE, asked
    print("ok")


def main():
    given = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    given.add_argument("records", nargs="*")
    given.add_argument("--day")
    given.add_argument("--each", type=int, default=40)
    given.add_argument("--check", action="store_true")
    given.add_argument("--test", action="store_true")
    given = given.parse_args()
    if given.test:
        return test()
    if not (given.records and given.day):
        sys.exit("RECORD and --day, please")
    since = datetime.datetime.fromisoformat(given.day).replace(tzinfo=with_me.ZONE).timestamp() * 1_000
    found = [one for record in given.records for one in with_me.moments(record, since, since + 86_400_000)]
    elsewhere, at_it = ([one for one in found if kind(one) == of] for of in ("looks elsewhere", "looks at it"))
    picked = with_me.spread(elsewhere, given.each) + with_me.spread(at_it, given.each // 2)
    print(f"{len(found)} moments; somebody looks elsewhere in {len(elsewhere)}, everybody told of looks at it in {len(at_it)}; {len(picked)} picked, {3 * len(picked)} calls")
    if given.check or not picked:
        return None
    if not os.environ.get("KEY"):
        sys.exit("ended before the first call: KEY is not set")
    return tell(run(picked))


if __name__ == "__main__":
    main()
