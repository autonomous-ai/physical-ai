#!/usr/bin/env python3
"""Does one of its skills fit? asked again of real moments, and this time heard to the end. On 28 December somebody had sat for 40 minutes and more in 1,640 of these questions, and 1,551 of them
were let go before their answer; of 79 answered none was yes to water, a break, the eyes or a meal. Is it the asking alone, or does the question itself say no?

    URL=… KEY=… python3 -B if_it_may_finish.py RECORD [--day YYYY-MM-DD] [--from 09:55] [--to 18:20] [--each 40] [--dry] [--sat]
    python3 -B if_it_may_finish.py --test

RECORD: memory's folder with `day.*.jsonl`. Each question goes to the same model with the very messages it had then, thinking a little first as on the lamp (`route::thinking_first`, effort low, 0.3),
one call at a time. Three kinds, at most one of a minute: **sat** 40 minutes and more told · **stale** air told, nobody told as sitting so long · **neither**. Names of skills, numbers and clocks are
printed, no words. A refusal ends it.

**What each outcome means, written before the run**
| sat: yes to one for their body (water, a break, the eyes, a meal, how they sit) | then |
|---|---|
| in 0 to 2 of 40 | the question keeps it silent: letting it finish won't help these, and its words are the next count |
| in 3 to 20 | the question does its work, and the asking was all that was wrong: `0b17de8f3c`, in the 5:30 build, is the mend |
| in more than 20 | asked each minute it would nag: what holds it back then is only that it knows what it did last |
`--sat`, the second run (29 Dec, after the first: 0 of 26 for their body, and 12 of these 26 for the air). One answer takes one skill, and all 26 lay in stale air, in one sitting. So only those, four ways:
**as it was** · **said**: `stuffy-air` is told as done 10 min ago · **fine**: nothing is told of the air, and its skill isn't on offer · **long**: as fine, and they have sat for 2 h 10 min.
| a yes for their body, of 26 | then |
|---|---|
| said, fine and long all at most 1 | the question says no to a hint for the body whatever else is so: its words are the next count |
| long 2 or more, fine at most 1 | 40 minutes aren't long to it, two hours are: nothing is wrong |
| fine 2 or more, said at most 1 | the air crowds them out even once it's said |
| said 2 or more | the air was in the way, and once it is said they come: `7509c0778e` lets it be said |
In any way more than 13: it would nag.

`--why`, the third run (29 Dec, after the second: fine 0 and long 0 of 26). What in the moment makes it say no? As **long** each time, and one thing less: **no page** (what they asked of the lamp) ·
**no day** (the day so far) · **no news** (what just happened, whoever speaks, and the picture) · **bare**: the time, that somebody is there and has sat for 2 h 10 min, and nothing else.
| a yes for their body, of 26 | then |
|---|---|
| bare at most 2 | the question and the skills' sentences alone never lead there: they are what is to be changed |
| bare 3 or more, one of the others 3 or more | what was left out there held it back, and whether it's right to is the question then |
| bare 3 or more, none of the others | several things together; in a room full of people it leaves them alone, and that may well be right |

`--again` (29 Dec, after the second run: told that it had spoken of the air 10 min ago, it said yes to it again in 7 of 26). *That run told it as "You last did it 10 min ago", which the lamp says only of a skill whose parts it doesn't know; of this one it says "Last run 10 min ago, speech completed". So the first way here is the real one, and takes that number's place.* Neither says that nothing has changed since. Does
that fact end it? The air told as said 10 and 60 min ago, each as today and with "It has been so ever since."
| a yes for the air, of 26 | then |
|---|---|
| 10 min, with the fact: at most 1, and as today 4 or more | the fact was missing, and it's what is to be told |
| 10 min, with the fact: 2 or more | the fact alone doesn't hold it back, and nothing is built from this |
| 60 min, with the fact: 0 | *for the PM to weigh:* then it says it once and never again while it lasts, all afternoon |

`--words` (29 Dec, after `--why`: never a yes for the body, not even with nothing told but the time and the two hours). Which words of the question keep it silent? The same moments, no air told and sat for 2 h 10 min
(**sat**), and those where nobody had sat long nor was the air bad (**neither**), each without the sentence "Most of the time none is.", and each without the examples.
| a yes | then |
|---|---|
| for the body 3 or more of 26 sat, and any at most 4 of 40 neither | those words are what held it back, and I look for better ones |
| 3 or more, but more than 4 of 40 neither | it would only talk more, also where nothing calls for it: the words stay |
| for the body at most 2 in both ways | it isn't these words: the skills' own sentences are what's left, and they are team tc69's |

**neither:** a yes in more than 2 of 40 is one nobody needs, and worse than silence."""
import argparse, collections, datetime, json, os, pathlib, re, sys, time, urllib.error, urllib.request  # noqa: E401

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from offered import Day, clock  # noqa: E402
from said_by_itself import lines  # noqa: E402

SAT, STALE = re.compile(r"sitting at the desk for (?:\d+ h|[4-9]\d min)"), re.compile(r"CO₂: (?:very )?stuffy")
BODY = {"sip-of-water", "stand-up", "stretch-break", "rest-your-eyes", "meal-check", "posture", "sit-back", "comfort-break"}
AIR = {"stuffy-air", "dusty-air", "clean-room"}
MODEL = "qwen/qwen4-35b-a3b"


class Asked(Day):
    """As [`Day`], with the whole messages of each question's first round."""
    def __init__(self):
        super().__init__()
        self.whole = {}

    def take(self, row):
        name = str(row.get("id") or "")
        if name.endswith("-fits") and row.get("what") == "asked" and (row.get("facts") or {}).get("round") == 1:
            messages = (row.get("words") or {}).get("messages") or []
            self.whole[name] = [{"role": one.get("role"), "content": self.text(one.get("content"))} for one in messages]
        super().take(row)


def kinds(day, since, until, each):
    """{kind: [(at, messages, on offer)]}, spread over the time, at most one of a minute."""
    found = {"sat": {}, "stale": {}, "neither": {}}
    for at, name, offered, now in day.asked:
        if since <= at < until and len(day.whole.get(name) or []) > 1 and offered:
            kind = "sat" if SAT.search(now) else "stale" if STALE.search(now) else "neither"
            found[kind].setdefault(at // 60_000, (at, day.whole[name], offered))
    out = {}
    for kind, by_minute in found.items():
        its = [by_minute[minute] for minute in sorted(by_minute)]
        step = max(len(its) / each, 1)
        out[kind] = [its[int(n * step)] for n in range(min(each, len(its)))]
    return out


# Everything a moment tells of the air: in words, as readings, and in the picture, whose own words for it differ (`air_for_model`).
AIR_LINES = re.compile(r"^(?:Stuffiness from CO₂|CO₂|PM2\.5|The air is|Fine dust)[^\n]*\n?", re.M)


def without_air(words):
    """The same with nothing told of the air."""
    def picture(found):
        try:
            seen = json.loads(found[1])
        except ValueError:
            return found[0]
        for name in ("air", "air_unavailable"):
            seen.pop(name, None)
        return "The picture: " + json.dumps(seen, ensure_ascii=False, separators=(",", ":"))
    return re.sub(r"^The picture: (\{.*\})$", picture, AIR_LINES.sub("", words), flags=re.M)


AGAIN = {f"{ago} min ago{fact}": (ago, fact) for ago in (10, 60) for fact in ("", ", so ever since")}
MOSTLY = " Most of the time none is."
WORDS = ("no mostly", "no examples")
WHY = ("no page", "no day", "no news", "bare")


def way(how, messages, offered):
    """The messages as they'd be if it were so, and what is on offer then."""
    if how == "as it was":
        return messages, offered
    (first, *between, last), offered = [dict(one) for one in messages], set(offered)
    if how in WORDS:
        was = first["content"]
        first["content"] = was.replace(MOSTLY, "") if how == "no mostly" else re.sub(r"\n\nMoments, and what was right:\n(?:- [^\n]*\n?)+", "\n", was)
        assert was != first["content"], "the question's words are others: " + how
        return [first, *between, last], offered
    if how in WHY:
        (first, *between, last), offered = way("long", messages, offered)
        if how in ("no page", "bare"):
            first["content"] = first["content"].split("\n\nWhat they asked of you")[0]
        before, mark, now = last["content"].partition("Now:\n")
        if how == "no day":
            last["content"] = mark + now
        elif how == "no news":
            last["content"] = before + mark + "\n".join(line for line in now.split("\nJust now, oldest first:")[0].split("\n") if not re.match(r"The picture: |Someone (?:is speaking|has paused|else goes on|last spoke)|What you saw before", line))
        elif how == "bare":
            time_ = re.search(r"^It is .*$", now, re.M)
            last["content"] = mark + (time_[0] + "\n" if time_ else "") + "Someone has been here with you for 2 h 10 min.\nSomeone has been sitting at the desk for 2 h 10 min.\n"
        return [first, *between, last], offered
    line = re.compile(r"^(- stuffy-air: .*?)(?: (?:You last did it|Last run) [^\n]*)?$", re.M)
    if how == "said" or how in AGAIN:
        ago, fact = AGAIN.get(how, (10, ""))
        told = f"{ago} min" if ago < 60 else "1 h"
        first["content"] = line.sub(rf"\1 Last run {told} ago, speech completed{'. It has been so ever since' if fact else ''}.", first["content"])
    else:
        for name in AIR & offered:
            first["content"] = re.sub(rf"^- {name}: .*\n?", "", first["content"], flags=re.M)
        offered -= AIR
        last["content"] = without_air(last["content"])
        if how == "long":
            last["content"] = re.sub(r"(sitting at the desk for )(?:\d+ h(?: \d+ min)?|\d+ min)", r"\g<1>2 h 10 min", last["content"])
    return [first, *between, last], offered


def call(messages):
    base = os.environ["URL"].rstrip("/").removesuffix("/chat/completions")
    body = {"model": os.environ.get("MODEL") or MODEL, "stream": False, "reasoning_effort": "low", "temperature": 0.3, "max_tokens": 4000, "messages": messages}
    request = urllib.request.Request(base + "/chat/completions", json.dumps(body).encode(),
                                     {"Authorization": "Bearer " + os.environ["KEY"], "Content-Type": "application/json", "User-Agent": "lamp-count/1"})
    with urllib.request.urlopen(request, timeout=90) as response:
        return json.load(response)["choices"][0]["message"].get("content") or ""


def named(text, offered):
    word = re.split(r"[^\w-]", text.strip().lstrip("*-`# "), maxsplit=1)[0]
    return word if word in offered or word == "none" else "no name on offer"


def show(answers):
    print("| the moment | asked | none | for their body | for the air | another | no name on offer | which |\n|---|---:|---:|---:|---:|---:|---:|---|")
    for kind, its in answers.items():
        count = collections.Counter("none" if name == "none" else "body" if name in BODY else "air" if name in AIR else name if name == "no name on offer" else "another" for _, name in its)
        which = collections.Counter(name for _, name in its if name not in ("none", "no name on offer"))
        print(f"| {kind} | {len(its)} | " + " | ".join(str(count[one]) for one in ("none", "body", "air", "another", "no name on offer")) + " | " + " · ".join(f"{name} {n}" for name, n in which.most_common()) + " |")
    for kind, its in answers.items():
        print(f"- {kind}, the yeses at: " + (" ".join(clock(at) for at, name in its if name not in ("none", "no name on offer")) or "none"))
    body = sum(name in BODY for _, name in answers.get("sat", []))
    asked = len(answers.get("sat", []))
    if asked:
        said = "the question keeps it silent" if body * 40 < 3 * asked else "the asking was all that was wrong" if body * 2 <= asked else "asked each minute it would nag"
        print(f"\n**By what I wrote beforehand:** {body} of {asked} for somebody who had sat long: {said}." + (" *Fewer than 20 moments, so this is thin.*" if asked < 20 else ""))


def test():
    day, t = Asked(), int(datetime.datetime(2026, 12, 28, 16, 0, tzinfo=datetime.timezone(datetime.timedelta(hours=7))).timestamp() * 1000)
    day.take({"what": "part", "is": "p", "text": "these are your skills:\n- sip-of-water: A drink.\n- stuffy-air: Says it.\n\nMoments:\n- x"})
    for n, now in enumerate(["Someone has been sitting at the desk for 47 min.", "Someone has been sitting at the desk for 12 min.\nStuffiness from CO₂: stuffy for 5 min.", "Fine.", "Someone has been sitting at the desk for 1 h 2 min."]):
        for again in (0, 5_000):
            day.take({"what": "asked", "id": f"r-{n}{again}-fits", "at_ms": t + n * 60_000 + again, "facts": {"round": 1}, "words": {"messages": [{"role": "system", "content": {"part": "p"}}, {"role": "user", "content": "Your day so far:\nx\n\nNow:\n" + now}]}})
    found = kinds(day, 0, t * 2, 40)
    assert {kind: len(its) for kind, its in found.items()} == {"sat": 2, "stale": 1, "neither": 1}, found
    assert found["sat"][0][1][0]["content"].startswith("these are your skills") and found["sat"][0][2] == {"sip-of-water", "stuffy-air"}
    assert [named(text, {"sip-of-water"}) for text in ("**sip-of-water**: dry", "none", "tea: yes")] == ["sip-of-water", "none", "no name on offer"]
    air = [{"role": "system", "content": "skills:\n- sip-of-water: A drink.\n- stuffy-air: Says it. You last did it 3 h ago.\n\nMoments:"}, {"role": "user", "content": 'Now:\nThe picture: {"air":{"feel":"stuffy","dust":"dusty"}}\nStuffiness from CO₂: stuffy for 5 min.\nCO₂: 1561 ppm.\nPM2.5: 93 µg/m³ (6 times).\nThe air is dusty.\nSomeone has been sitting at the desk for 47 min.'}]
    on = {"sip-of-water", "stuffy-air"}
    assert "- stuffy-air: Says it. Last run 10 min ago, speech completed.\n" in way("said", air, on)[0][0]["content"] and way("said", air, on)[1] == on
    (first, last), left = way("long", air, on)
    assert left == {"sip-of-water"} and "stuffy" not in first["content"] + last["content"] and not re.search("dust|CO₂|PM2|air", last["content"]) and "The picture: {}" in last["content"] and last["content"].endswith("desk for 2 h 10 min."), last
    assert way("fine", air, on)[0][1]["content"].endswith("for 47 min.") and air[1]["content"].count("stuffy") == 2
    full = [{"role": "system", "content": "skills:\n- sip-of-water: A drink.\n\nMoments:\n- x: none\n\nWhat they asked of you:\n1. No word on how I sit."}, {"role": "user", "content": "Your day so far, oldest first:\nIt danced.\n\nNow:\nIt is 16:40.\nThe picture: {}\nSomeone is speaking, for 2 s.\nSomeone has been sitting at the desk for 47 min.\nJust now, oldest first:\n  - 2 s ago, x\n"}]
    got = {how: way(how, full, {"sip-of-water"})[0] for how in WHY}
    assert "No word" not in got["no page"][0]["content"] and "It danced" in got["no page"][1]["content"] and "It danced" not in got["no day"][1]["content"] and "No word" in got["no day"][0]["content"]
    assert got["no news"][1]["content"].endswith("Now:\nIt is 16:40.\nSomeone has been sitting at the desk for 2 h 10 min."), got["no news"][1]
    assert got["bare"][1]["content"] == "Now:\nIt is 16:40.\nSomeone has been here with you for 2 h 10 min.\nSomeone has been sitting at the desk for 2 h 10 min.\n"
    asks = [{"role": "system", "content": "skills:\n- sip-of-water: A drink.\n\nThink. Most of the time none is. Answer.\n\nMoments, and what was right:\n- x: none\n- y: a drink\n\nWhat they asked of you:\n1. a"}, {"role": "user", "content": "Now:\nx"}]
    assert way("no mostly", asks, on)[0][0]["content"] == asks[0]["content"].replace(" Most of the time none is.", "")
    assert way("no examples", asks, on)[0][0]["content"] == "skills:\n- sip-of-water: A drink.\n\nThink. Most of the time none is. Answer.\n\nWhat they asked of you:\n1. a", way("no examples", asks, on)[0][0]
    said = {how: way(how, air, on)[0][0]["content"].split("\n")[2] for how in AGAIN}
    assert said == {"10 min ago": "- stuffy-air: Says it. Last run 10 min ago, speech completed.", "10 min ago, so ever since": "- stuffy-air: Says it. Last run 10 min ago, speech completed. It has been so ever since.",
                    "60 min ago": "- stuffy-air: Says it. Last run 1 h ago, speech completed.", "60 min ago, so ever since": "- stuffy-air: Says it. Last run 1 h ago, speech completed. It has been so ever since."}, said
    show({"sat": [(t, "sip-of-water"), (t, "none")], "neither": [(t, "none")]})
    print("\nok")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--day", default="2026-12-28")
    p.add_argument("--from", dest="since", default="09:55")
    p.add_argument("--to", default="18:20")
    p.add_argument("--each", type=int, default=40)
    p.add_argument("--dry", action="store_true", help="how many moments of each kind there are; no call")
    p.add_argument("--sat", action="store_true", help="only who had sat long, four ways")
    p.add_argument("--why", action="store_true", help="only who had sat long, told as 2 h 10 min, one thing left out each time")
    p.add_argument("--again", action="store_true", help="the air told as said before, with and without that it has been so since")
    p.add_argument("--words", action="store_true", help="who had sat long and who hadn't, without two of the question's own pieces")
    p.add_argument("--test", action="store_true")
    p.add_argument("record", nargs="*", type=pathlib.Path)
    args = p.parse_args()
    if args.test:
        return test()
    day = Asked()
    for file in sorted(file for path in args.record for file in (path.glob("day.*.jsonl*") if path.is_dir() else [path])):
        for row in lines(file):
            day.take(row)
    at = lambda told: int(datetime.datetime.fromisoformat(f"{args.day}T{told}:00+07:00").timestamp() * 1000)
    found = kinds(day, at(args.since), at(args.to), args.each)
    print("moments: " + " · ".join(f"{kind} {len(its)}" for kind, its in found.items()))
    if args.dry:
        return None
    if not (os.environ.get("KEY") and os.environ.get("URL")):
        sys.exit("ended before the first call: URL and KEY are not both set")
    if args.words:
        # The same moments as `--why`: no air told, and they have sat for 2 h 10 min.
        long = [(when, *way("long", messages, offered)) for when, messages, offered in found["sat"]]
        found = {f"{kind}, {how}": [(when, *way(how, messages, offered)) for when, messages, offered in its] for how in WORDS for kind, its in (("sat", long), ("neither", found["neither"]))}
    elif args.sat or args.why or args.again:
        found = {how: [(when, *way(how, messages, offered)) for when, messages, offered in found["sat"]] for how in (AGAIN if args.again else WHY if args.why else ("as it was", "said", "fine", "long"))}
    answers, took = {kind: [] for kind in found}, []
    for kind, its in found.items():
        for when, messages, offered in its:
            began = time.time()
            try:
                answers[kind].append((when, named(call(messages), offered)))
            except (urllib.error.URLError, TimeoutError, ValueError, KeyError) as why:
                show(answers)
                sys.exit(f"ended: the model gave no answer ({getattr(why, 'code', type(why).__name__)})")
            took.append(time.time() - began)
    show(answers)
    print(f"\n{len(took)} calls, {sorted(took)[len(took) // 2]:.1f} s in the middle, {max(took):.1f} at the most.")
    return None


if __name__ == "__main__":
    main()
