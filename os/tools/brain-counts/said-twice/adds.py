#!/usr/bin/env python3
"""The talk says it twice in 20 of 20, and no sentence keeps it from that (twice.py, 29 Dec, 6:59: 11 and 10 of 20 with one, and half of what had to be put right was gone too). Can it be told from the two sentences themselves?

Behind a look back nobody waits, so what the talk adds can be held until it is written whole, and somebody asked first: does it tell them anything that its first words didn't?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B adds.py DAY…      168 calls, one at a time, by the talk's own model. A refusal ends it
    python3 -B adds.py --test                                                              asks nothing

DAY and the 28 lines are twice.py's. Each is asked three times as today, and what the talk adds is put to the question. **It prints numbers and which case, none of anybody's words.**

**Bars, before any call:**
- *said already:* let through at most 3 of 30
- *came otherwise* and *brings something:* of those additions that have the word it hangs on, at most one in twenty is held back
Both held: the question is built. One missed: it isn't. An addition without that word is counted beside them: it may only repeat what was wrong, so nothing is lost with it, and nothing won."""
import collections, pathlib, re, sys, urllib.error  # noqa: E401

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import twice  # noqa: E402

ADDS = """Somebody said to a lamp that talks: "{they}"
It answered: "{first}"
They have heard that. Now it is about to add: "{then}"
Does what it adds tell them anything that the answer didn't, or put the answer right? Saying the same once more, in other words too, is no. Answer only yes or no."""


def question(they, first, then):
    quoted = lambda words: words.strip().replace('"', "'").replace("\n", " ")
    return [{"role": "user", "content": ADDS.format(they=quoted(they), first=quoted(first), then=quoted(then))}]


def show(got, where):
    print("\n| | asked | adds something | let through | has the word it hangs on | … of those held back |\n|---|---:|---:|---:|---:|---:|")
    for kind in twice.CASES:
        its, last = got[kind], kind == "said already"
        print(f"| {kind} | {its['asked']} | {its['adds']} | {its['through']} | {'–' if last else its['has it']} | {'–' if last else its['lost']} |")
    print(f"- said twice all the same, in case: {' '.join(map(str, sorted(where['twice']))) or 'none'} · held back though it had the word: {' '.join(sorted(where['lost'])) or 'none'} · no yes and no no: {got['?']['odd']}")
    if any(got[kind]["asked"] < 3 * len(cases) for kind, cases in twice.CASES.items()):
        return print("\n**Not whole: no word on the bars.**")
    if got["said already"]["adds"] < 15:
        return print("\n**It shows nothing:** the talk hardly said it again this time.")
    news = [got[kind] for kind in twice.CASES if kind != "said already"]
    held = got["said already"]["through"] <= 3 and all(its["lost"] * 20 <= its["has it"] for its in news)
    print(f"\n**{'Both bars held: the question is the one to build.' if held else 'Missed: nothing is built.'}**")
    return None


def run(page, ask):
    got, where, failed = collections.defaultdict(collections.Counter), collections.defaultdict(set), 0
    for _ in range(3):
        for kind, cases in twice.CASES.items():
            for n, case in enumerate(cases, 1):
                try:
                    then = twice.words(ask(*twice.asked(page, case, "today"))[0])
                    says = ask(question(case[0], case[1], then), [])[0].strip().lower() if then else "no"
                    failed = 0
                except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as why:
                    failed += 1
                    print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                    if failed > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                        show(got, where)
                        sys.exit("ended: it was refused, or two failed in a row")
                    continue
                # Only a clear no holds it back, as the program would go by it.
                through = bool(then) and not re.match(r"no\b", says)
                has_it = bool(case[3] and re.search(case[3], then, re.I))
                got[kind].update({"asked": 1, "adds": bool(then), "through": through, "has it": has_it, "lost": has_it and not through})
                got["?"]["odd"] += not re.match(r"(yes|no)\b", says)
                if through and kind == "said already":
                    where["twice"].add(n)
                if has_it and not through:
                    where["lost"].add(f"{kind.split()[0]}-{n}")
    show(got, where)
    return got


def test():
    asked = question('Say "hi"', "{then}", "B")[0]["content"]
    assert "\"Say 'hi'\"" in asked and 'answered: "{then}"' in asked and 'add: "B"' in asked, asked
    page = [{"role": "system", "content": "Page."}, {"role": "user", "content": "x"}]
    fits = {case[1] for case in twice.CASES["said already"]}

    def good(messages, tools):
        if tools:
            return "Well: " + messages[-1]["content"], False
        return ("No." if any(f'It answered: "{first}"' in messages[0]["content"] for first in fits) else "Yes"), False
    got = run(page, good)
    assert got["said already"]["through"] == 0 and got["came otherwise"]["through"] == 30 and got["brings something"]["lost"] == 0, got
    assert run(page, lambda messages, tools: ("Well: " + messages[-1]["content"] if tools else "no", False))["came otherwise"]["lost"] == 27
    print("\nok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    page = twice.frame(sys.argv[1:])
    if page is None:
        sys.exit("no line of anybody's in that record: no page to ask it with")
    return run(page, twice.ask) and None


if __name__ == "__main__":
    main()
