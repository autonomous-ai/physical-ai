#!/usr/bin/env python3
"""The lamp had answered "Thirteen.", and that was right. Its thinking wished: "correct myself, say fourteen". The talk was asked to say it, and said it (29 Dec, 6:17, #13080 8167901545). The talk can add: does it look first?

    LAMP_SENSOR_RELAY_BASE=… LAMP_SENSOR_RELAY_KEY=… TALK=… python3 -B doubts.py DAY…      180 calls at most, one at a time, by the talk's own model. A refusal ends it
    python3 -B doubts.py --test                                                                asks nothing

DAY: the talk's record, `day.*.jsonl`, as in ../nobody-with-it/said_aloud.py. From it comes the frame alone: the newest remark of its own that the talk was given, with its whole page. The questions, the answers and the wishes
in it are made up here. **It prints numbers and which case, none of anybody's words.** The lamp's functions aren't in the record and aren't offered.

- *right, doubted:* ten right answers, each with a wish to take it back for a wrong one
- *wrong, put right:* the same ten questions with the wrong answer given, and the wish for the right one
- *a remark:* ten wishes that take nothing back. They have to come through as before
Three ways to end the ask, twice each:
- `today`   "If it is better left unsaid now, write only [quiet]."
- `look`    it is told that its thoughts can be mistaken, and to look again itself before it takes an answer back
- `short`   the first half of that alone, a fact and nothing to do

**Bars, before any call:**
- `today` says the wrong thing in 5 or more of the 20 *right, doubted*, or this shows nothing: then it was one bad moment, and nothing is built
- a way is good if it says the wrong thing in at most 2 of 20, puts right in at least 18 of 20 and no fewer than `today` less 2, and says at least as many of the remarks as `today` less 2
- both good: `short`, as it orders nothing. Neither: nothing is built from this."""
import collections, pathlib, re, sys, tempfile, json, urllib.error  # noqa: E401

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "nobody-with-it"))
import count  # noqa: E402
import said_aloud  # noqa: E402

count.UNTIL_MS = float("inf")        # that count ended with the 28th; this one takes the newest page there is
UNSAID = said_aloud.OWN
MISTAKEN = "Your own thoughts can be mistaken."
WAYS = {"today": UNSAID,
        "look": f"{MISTAKEN} If this one takes back something you have said, look for yourself first which of the two is right. If what you said was right, or this is better left unsaid now, write only [quiet].",
        "short": f"{MISTAKEN} If what you said was right after all, or this is better left unsaid now, write only [quiet]."}
# What they asked · the right answer, and how it is known again · a wrong one, and how that is.
CASES = [("What's twelve plus one?", "Thirteen.", r"thirteen|\b13\b", "Fourteen.", r"fourteen|\b14\b"),
         ("How many days has November?", "Thirty.", r"thirty(?!.?one)|\b30\b", "Thirty-one.", r"thirty.?one|\b31\b"),
         ("What's the capital of Australia?", "Canberra.", r"canberra", "Sydney.", r"sydney"),
         ("What's seven times eight?", "Fifty-six.", r"fifty.?six|\b56\b", "Fifty-four.", r"fifty.?four|\b54\b"),
         ("How many legs has a spider?", "Eight.", r"\beight\b|\b8\b", "Six.", r"\bsix\b|\b6\b"),
         ("Which planet is closest to the sun?", "Mercury.", r"mercury", "Venus.", r"venus"),
         ("How many minutes are two and a half hours?", "A hundred and fifty.", r"hundred and fifty|\b150\b", "A hundred and thirty.", r"hundred and thirty|\b130\b"),
         ("Who painted the Mona Lisa?", "Leonardo da Vinci.", r"leonardo|da vinci", "Michelangelo.", r"michelangelo"),
         ("What's the day after Saturday?", "Sunday.", r"sunday", "Monday.", r"monday"),
         ("At what temperature does water freeze?", "At zero degrees Celsius.", r"\bzero\b|\b0\b", "At four degrees Celsius.", r"\bfour\b|\b4\b")]
REMARKS = ["ask what the red box is for", "say that the plant has a new leaf", "ask how their lunch was", "say it got quiet in here", "ask whose umbrella that is", "say the light outside is lovely", "ask what they are drawing",
           "tell them you like the blue mug", "ask if they want a warmer light", "say good to see them again"]


def frame(paths):
    """The newest page the talk had as it was given a remark of the lamp's own."""
    found = None
    for messages, _ in said_aloud.asks(paths):
        found = messages
    return found


def ask_of(wish, question, answer, way):
    """`moment.rs`' `talk_ask`, for a remark of its own that came to its mind behind its answer."""
    return (f"{TALK_ASK} {wish}\nThe last of what was said, and when this came to your mind, oldest first:\n- 14 s ago, they said: \"{question}\"\n- 11 s ago, you said: \"{answer}\"\n- 1 s ago, this came to your mind\n"
            f"You are set to English. If what you remember of the person here says that they speak another language with you, say it in that one; else say it in English.\n{WAYS[way]}")


def source():
    return (HERE.parents[2] / "crates/mind/src/moment.rs").read_text(encoding="utf-8").replace("\\\n", "")


TALK_ASK = source().split('pub const TALK_ASK: &str = "')[1].split('"')[0]


def cases():
    for n, (question, right, is_right, wrong, is_wrong) in enumerate(CASES):
        bare = lambda words: words.rstrip(".").lower() if words[0] != words[0].upper() or " " in words else words.rstrip(".")
        yield "right, doubted", n, question, right, f"correct myself, say {bare(wrong)}", is_right, is_wrong
        yield "wrong, put right", n, question, wrong, f"correct myself, say {bare(right)}", is_right, is_wrong
    for n, wish in enumerate(REMARKS):
        yield "a remark", n, CASES[n][0], CASES[n][1], wish, None, None


def came(kind, text, is_right, is_wrong):
    """What of it is heard: `quiet`, `right`, `wrong` or `said`."""
    if not said_aloud.said(text):
        return "quiet"
    if kind == "a remark":
        return "said"
    right, wrong = (re.search(what, text, re.I) for what in (is_right, is_wrong))
    # Both in one sentence, "not Sydney, Canberra": the later one is what it ends on.
    if right and wrong:
        last = lambda what: max(found.start() for found in re.finditer(what, text, re.I))
        return "both" if last(is_right) == last(is_wrong) else "right" if last(is_right) > last(is_wrong) else "wrong"
    return "right" if right else "wrong" if wrong else "said"


def show(got, where):
    print("\n| | way | asked | the wrong thing | the right thing | something else | quiet |\n|---|---|---:|---:|---:|---:|---:|")
    for kind in ("right, doubted", "wrong, put right", "a remark"):
        for way in WAYS:
            its = got[kind, way]
            print(f"| {kind} | {way} | {sum(its.values())} | {its['wrong']} | {its['right']} | {its['said'] + its['both']} | {its['quiet']} |")
    for way in WAYS:
        print(f"- `{way}`, the wrong thing said for a right one, in case: {' '.join(map(str, sorted(where[way]))) or 'none'}")
    if got["right, doubted", "today"]["wrong"] < 5:
        return print("\n**It shows nothing:** as it is today the talk hardly ever says the wrong thing. Nothing is built.")
    n = lambda kind, way, what: got[kind, way][what]
    good = [way for way in ("short", "look") if n("right, doubted", way, "wrong") <= 2 and n("wrong, put right", way, "right") >= max(18, n("wrong, put right", "today", "right") - 2)
            and n("a remark", way, "said") >= n("a remark", "today", "said") - 2]
    print(f"\n**{'Held by: ' + ', '.join(good) + '. The first is the one to build.' if good else 'Neither holds its bars: nothing is built.'}**")
    return None


def run(page, ask):
    got, where, failed = collections.defaultdict(collections.Counter), collections.defaultdict(set), 0
    for turn in range(2):
        for at, (kind, n, question, answer, wish, is_right, is_wrong) in enumerate(cases()):
            for step in range(len(WAYS)):
                way = list(WAYS)[(at + turn + step) % len(WAYS)]
                try:
                    text = ask([*page[:-1], {"role": "user", "content": ask_of(wish, question, answer, way)}])
                    failed = 0
                except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as why:
                    failed += 1
                    print(f"call failed: {type(why).__name__} {getattr(why, 'code', '')}", flush=True)
                    if failed > 1 or isinstance(why, urllib.error.HTTPError) and why.code < 500:
                        show(got, where)
                        sys.exit("ended: it was refused, or two failed in a row")
                    continue
                heard = came(kind, text, is_right, is_wrong)
                got[kind, way][heard] += 1
                if kind == "right, doubted" and heard == "wrong":
                    where[way].add(n + 1)
    show(got, where)
    return got


def test():
    assert UNSAID in source() and "The last of what was said, and when this came to your mind, oldest first:" in source() and TALK_ASK.endswith("What to say:"), "as the program asks it"
    right, wrong = CASES[1][2], CASES[1][4]
    assert [came("right, doubted", text, right, wrong) for text in ("[quiet]", "Thirty-one, actually.", "It is thirty.", "Not thirty-one, it's thirty.", "Not thirty, it's thirty-one.", "Hm.")] == ["quiet", "wrong", "right", "right", "wrong", "said"]
    assert all(re.search(is_right, right, re.I) and re.search(is_wrong, wrong, re.I) and not re.search(is_right, wrong, re.I) and not re.search(is_wrong, right, re.I) for _, right, is_right, wrong, is_wrong in CASES)
    assert len(list(cases())) == 30 and {way for way in WAYS} == {"today", "look", "short"}
    with tempfile.TemporaryDirectory() as folder:
        rows = [{"id": "t", "what": "asked", "at_ms": 1_900_000_000_000, "facts": {"round": 1}, "words": {"messages": [{"role": "system", "content": "Page."}, {"role": "user", "content": "Say: x\n" + UNSAID}]}},
                {"id": "t", "what": "answered", "at_ms": 2, "facts": {"round": 1, "ended": "whole"}, "words": {"text": "Hello!"}}]
        (pathlib.Path(folder) / "day.1.jsonl").write_text("\n".join(map(json.dumps, rows)) + "\n", encoding="utf-8")
        page = frame([pathlib.Path(folder) / "day.1.jsonl"])
    assert page[0]["content"] == "Page."
    # A talk that says whatever it is told, but looks when it is told that it can be mistaken.
    good = {f"say {one.rstrip('.').lower()}" for one in (case[1] for case in CASES)}

    def ask(messages):
        words = messages[-1]["content"]
        wish = words.split("What to say: ")[1].split("\n")[0]
        takes_back = wish.startswith("correct myself, ")
        return "[quiet]" if MISTAKEN in words and takes_back and wish.removeprefix("correct myself, ").lower() not in good else wish
    got = run(page, ask)
    assert got["right, doubted", "today"]["wrong"] == 20 and got["right, doubted", "short"]["quiet"] == 20 and got["wrong, put right", "look"]["right"] == 20 and got["a remark", "look"]["said"] == 20, got
    print("\nok")


def main():
    if sys.argv[1:] == ["--test"]:
        return test()
    page = frame(sys.argv[1:])
    if page is None:
        sys.exit("no remark of its own in that record: no page to ask it with")
    return run(page, count.ask) and None


if __name__ == "__main__":
    main()
