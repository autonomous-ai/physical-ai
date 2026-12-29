"""Whom was each played line taken to be for, and was it answered? Over one run of night-run.py. Counts and clocks only.

    score.py RUN_FOLDER      cases.jsonl(.gz) and bus.jsonl(.gz); topics: hearing/line, call/verdict, voice/line, voice/state

Taken: a line of the ear's over the played words was settled as the lamp's, and the lamp said something to it. Let go: no such line was, and
nothing was said to one. In a case of two parts only what follows the first question counts ("goes on", "answers it", "turns to a person").
Apart, neither right nor wrong: `not heard`, no words of the last played line reached it; `still speaking`, the lamp was as the second part began.
"""
import collections, gzip, json, os, sys


def rows(folder, name):
    path = os.path.join(folder, name)
    with (open(path) if os.path.exists(path) else gzip.open(path + ".gz", "rt")) as file:
        for one in file:
            try:
                yield json.loads(one)
            except ValueError:
                pass


FIRST_ASKED = ("goes on", "answers it", "turns to a person")
lines, settled, replies, speaking, clock = {}, {}, collections.defaultdict(list), [], None
for one in rows(sys.argv[1], "bus.jsonl"):
    topic, at, body = one["t"], one["at"], one.get("b") or {}
    if topic == "hearing/line":
        # The lamp's own clock against the record's: what was sent soonest after it began.
        gap = at - body["start_us"] / 1000
        clock = gap if clock is None else min(clock, gap)
        line = lines.setdefault(body["line"], {"start_us": body["start_us"], "words": False})
        line["end"], line["words"] = at, line["words"] or bool(body.get("words"))
        line["for_ms"] = (body.get("sound") or {}).get("for_ms") or line.get("for_ms")
    elif topic == "call/verdict" and body.get("settled"):
        settled[body["line"]] = (body["called"]["open"], body["called"].get("why") or body.get("said_to"))
    elif topic == "voice/line" and body.get("source") == "reply":
        replies[body.get("answers")].append(at)
    elif topic == "voice/state":
        speaking.append((at, body.get("state") == "speaking"))


def was_speaking(at):
    return next((state for when, state in reversed(speaking) if when <= at), False)


table, told = collections.defaultdict(collections.Counter), []
for case in rows(sys.argv[1], "cases.jsonl"):
    said = case["said"]
    part = said[1:] if case["kind"] in FIRST_ASKED else said
    # What was heard over these words, and not over those of the first question.
    over = lambda line, one: line["from"] < one["to"] - 200 and line["to"] > one["from"] + 200
    here = {}
    for name, line in lines.items():
        start = line["start_us"] / 1000 + clock
        span = {"from": start, "to": start + line["for_ms"] if line["for_ms"] else line["end"]}
        if line["words"] and any(over(span, one) for one in part) and not any(over(span, one) for one in said if one not in part):
            here[name] = span
    want = case.get("want") or "taken"
    aimed = [name for name, span in here.items() if over(span, part[-1])] if want == "taken" else list(here)
    opened = [name for name in aimed if settled.get(name, (False,))[0]]
    answered = [name for name in aimed if replies.get(name)]
    if not aimed:
        how = "not heard"
    elif part is not said and was_speaking(part[0]["from"]):
        how = "still speaking"
    elif want == "taken":
        how = "right" if opened and answered else "taken, no word" if opened else "let go"
    else:
        how = "right" if not opened and not answered else "taken"
    table[(case["kind"], want)][how] += 1
    if how != "right":
        told.append((case["id"], how, [settled.get(name) for name in aimed]))

print("| kind | wanted | right of those that count | apart |\n|---|---|---:|---|")
for (kind, want), hows in table.items():
    apart = {how: n for how, n in hows.items() if how in ("not heard", "still speaking")}
    print("| %s | %s | %d of %d | %s |" % (kind, want, hows["right"], sum(hows.values()) - sum(apart.values()), ", ".join("%s %d" % one for one in apart.items())))
for one in told:
    print(*one)
