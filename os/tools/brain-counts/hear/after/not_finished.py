"""not_finished.py RUN…: why "have they finished?" says no, again and again, into a silence.

    python3 -B -I not_finished.py [--over SECONDS] RUN…     the folder of a list or a day, with hearing/line hearing/turn call/pause call/verdict
    python3 -B -I not_finished.py --test

Two groups of lines that were the lamp's in the end: LONG (open over 2 s in silence, mostly "no": no_into_the_silence.py's own) and the REST that paused. For each group:
what kind of words stood at the pause (by their form alone), whether "how it sounded" was told with the pause the mind was asked about, came only later or never, what it
said, how often "no" was said of that pause and how long each took, and what ended it. Ids, kinds, counts and seconds. No word is printed.

Kinds, the first that fits: trails off (ends on a word that wants another: and, the, to, um …) · one or two words · question · wish · other.

Set before any run: "how it sounded" matters if the first answer is "no" 10 in 100 more often without it than with it, at 20 pauses of each and more. The words matter if
"trails off" is twice as common among LONG as among the REST, and in 5 of the LONG and more."""
import collections, json, os, re, sys, tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bare_greeting import find
from lines import messages
from no_into_the_silence import silences

TRAILS = set("and or but so the a an to of for with my your his her their our at um uh er because if than as like from about then".split())
QUESTION = set("what what's who who's where when why how which is are do does did can could will would should have has may am was were".split())
WISH = set("turn set tell show play stop put make give remind look read say count sing dim move open add let let's please be".split())
OPENING = {"hey", "hi", "hello", "okay", "ok", "so", "um", "lamp"}


def kind(words):
    all_ = re.findall(r"[^\W_]+(?:'[^\W_]+)?", (words or "").lower())
    at = 0
    while at < len(all_) and all_[at] in OPENING:
        at += 1
    rest = all_[at:]
    if not rest:
        return "the name alone" if all_ else "no words"
    if rest[-1] in TRAILS:
        return "trails off"
    if len(rest) <= 2:
        return "one or two words"
    return "question" if rest[0] in QUESTION else "wish" if rest[0] in WISH else "other"


def pauses(run, long_):
    """Each pause of a line for the lamp that the mind was asked about."""
    told, asked, held, ends = {}, collections.defaultdict(list), {}, {}
    for at, topic, body in messages(find(run), ("hearing/line", "hearing/turn", "call/pause", "call/verdict")):
        line, until = body.get("line"), body.get("until_us")
        if topic == "hearing/line" and until is not None and not body.get("since_name"):
            sure = (body.get("sound") or {}).get("finished")
            one = told.setdefault((line, until), {"words": body.get("words"), "sure": sure, "later": None})
            if one["sure"] is None and sure is not None and one["later"] is None:
                one["later"] = sure
        elif topic == "call/pause" and until is not None and not body.get("leaves"):
            asked[(line, until)].append((at, body["finished"]))
        elif topic == "call/verdict" and body.get("settled"):
            held[line] = bool(body["called"].get("open"))
        elif topic == "hearing/turn" and body.get("state") == "ended":
            ends[line] = at
    for (line, until), said in asked.items():
        answers = [(at, what) for at, what in said if what != "asked"]
        if not held.get(line) or (line, until) not in told or not answers:
            continue
        one = told[(line, until)]
        noes = [at for at, what in answers if what == "no"]
        yield {"line": line, "long": line in long_, "kind": kind(one["words"]), "melody": "told" if one["sure"] is not None else "came later" if one["later"] is not None else "never",
               "sure": one["sure"] if one["sure"] is not None else one["later"], "first": answers[0][1], "noes": len(noes), "gaps": [b - a for a, b in zip(noes, noes[1:])],
               "ended": "a yes" if answers[-1][1] == "yes" else "without a yes"}


def middle(all_):
    all_ = sorted(all_)
    return all_[len(all_) // 2] if all_ else None


def tell(runs, over):
    every = []
    for run in runs:
        long_ = {one["line"] for one in silences(run, over) if one["no"]}
        every.extend(pauses(run, long_))
    share = lambda some, of: f"{sum(map(of, some))} of {len(some)}"
    groups = (("LONG", [one for one in every if one["long"]]), ("REST", [one for one in every if not one["long"]]))
    print("\n| pauses asked about | " + " | ".join(name for name, _ in groups) + " |\n|---|---:|---:|")
    print("| all | " + " | ".join(str(len(some)) for _, some in groups) + " |")
    for name in ("trails off", "one or two words", "question", "wish", "other", "the name alone", "no words"):
        print(f"| words: {name} | " + " | ".join(share(some, lambda one: one["kind"] == name) for _, some in groups) + " |")
    for name in ("told", "came later", "never"):
        print(f"| how it sounded: {name} | " + " | ".join(share(some, lambda one: one["melody"] == name) for _, some in groups) + " |")
    for name, low, high in (("under 50", 0, 49), ("50 to 89", 50, 89), ("90 and more", 90, 100)):
        print(f"| it said, {name} of 100 | " + " | ".join(share(some, lambda one: one["sure"] is not None and low <= one["sure"] <= high) for _, some in groups) + " |")
    print("| first answer no | " + " | ".join(share(some, lambda one: one["first"] == "no") for _, some in groups) + " |")
    print("| \"no\" of one pause, middle · most | " + " | ".join(f"{middle([one['noes'] for one in some])} · {max((one['noes'] for one in some), default=None)}" for _, some in groups) + " |")
    print("| from one \"no\" to the next, middle, ms | " + " | ".join(str(middle([gap for one in some for gap in one['gaps']])) for _, some in groups) + " |")
    print("| the pause's last answer a yes | " + " | ".join(share(some, lambda one: one["ended"] == "a yes") for _, some in groups) + " |")
    with_, without = [one for one in every if one["melody"] == "told"], [one for one in every if one["melody"] != "told"]
    print(f"\nfirst answer no: with how it sounded {share(with_, lambda one: one['first'] == 'no')}, without {share(without, lambda one: one['first'] == 'no')}")
    print("\n| LONG, pause | words | how it sounded | it said | noes | ended |\n|---|---|---|---:|---:|---|")
    for one in every:
        if one["long"]:
            print(f"| -{one['line'].rsplit('-', 1)[-1]} | {one['kind']} | {one['melody']} | {'' if one['sure'] is None else one['sure']} | {one['noes']} | {one['ended']} |")
    return every


def test():
    clock = 1_798_000_000_000
    assert [kind(words) for words in ("Hey Lamp, what is the capital of", "Hey Lamp, what time is it?", "Hey Lamp, turn the light on.", "Hey Lamp.", "yes please", "I saw it there yesterday", "", None)] == [
        "trails off", "question", "wish", "the name alone", "one or two words", "other", "no words", "no words"]
    with tempfile.TemporaryDirectory() as run:
        bus = []

        def line(n, words, sure, later, answers, end):
            t, name = n * 60, f"run-line-{n}"
            tell_ = lambda at, topic, body: bus.append({"at": clock + round((t + at) * 1000), "t": topic, "b": {"line": name, **body}})
            tell_(0, "hearing/turn", {"state": "speaking", "since_us": 1})
            tell_(1, "hearing/turn", {"state": "pausing", "since_us": 2})
            tell_(1, "hearing/line", {"until_us": 2, "words": words, "sound": {} if sure is None else {"finished": sure}})
            if later is not None:
                tell_(1.2, "hearing/line", {"until_us": 2, "words": words, "sound": {"finished": later}})
            for at, what in answers:
                tell_(1 + at, "call/pause", {"until_us": 2, "finished": what})
            tell_(1 + end, "hearing/turn", {"state": "ended", "since_us": 3})
            tell_(1.2 + end, "call/verdict", {"settled": True, "called": {"open": True}})

        line(1, "Hey Lamp, secretword and", None, 80, [(0.1, "asked"), (0.5, "no"), (1.0, "no"), (1.5, "no"), (3.0, "yes")], 3.1)
        line(2, "Hey Lamp, what is secretword now", 95, None, [(0.1, "asked"), (0.4, "yes")], 0.5)
        with open(run + "/cases.jsonl", "w"), open(run + "/bus.jsonl", "w") as told:
            told.writelines(json.dumps(one) + "\n" for one in sorted(bus, key=lambda one: one["at"]))
        import contextlib, io
        with contextlib.redirect_stdout(io.StringIO()) as printed:
            got = tell([run], 2)
        got = sorted(got, key=lambda one: one["line"])
        assert [(one["long"], one["kind"], one["melody"], one["sure"], one["first"], one["noes"], one["gaps"], one["ended"]) for one in got] == [
            (True, "trails off", "came later", 80, "no", 3, [500, 500], "a yes"), (False, "question", "told", 95, "yes", 0, [], "a yes")], got
        assert "secretword" not in printed.getvalue()
    print("ok")


if __name__ == "__main__":
    given = sys.argv[1:]
    if "--test" in given:
        test()
    else:
        over = float(given.pop(given.index("--over") + 1)) if "--over" in given else 2.0
        tell([run for run in given if run != "--over"], over)
