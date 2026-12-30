#!/usr/bin/env python3
"""In a talk that the lamp itself began: is an answer without its name taken, and the sentence behind it? (Welcome and Hearing, #13196, 8206975845 and 8207030301.)

    its_own_talk.py make FOLDER                  writes FOLDER/its-own10.json for the lists' runner
    its_own_talk.py read [-v] CASES BUS          reads what was played: cases.jsonl and bus.jsonl, packed or not. No model. -v prints words, for one's own Mac alone
    its_own_talk.py --test

Ten occasions, some 13 minutes. In each a reminder for fifty seconds is set by name; that talk closes by itself after some 20 s; the reminder rings, which opens a new one that nobody called for;
three seconds behind its last word somebody answers it, and four seconds behind the lamp's next word says one sentence more. Neither has its name in it.
The case in between has no line of its own: the runner waits there until the lamp speaks. No line asks for another reminder, so that nothing rings into a later list; if the lamp sets one all the same, `read` says so.
An occasion counts where the reminder rang, its words answered no line, and the talk had been closed before it. The rest is shown and not counted. Taken: the last settled verdict of a line that has at least half of the words said."""
import collections, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
WANT = ("hearing/line", "call/verdict", "voice/line", "world/state", "mind/decision")
TEN = [("Daniel", "water the plants", "Oh right, thank you.", "How often does a fern need water?"), ("Samantha", "take my pills", "I took them already.", "They taste awful."),
       ("Karen", "feed the cat", "She's eating right now.", "Why do cats sleep so much?"), ("Moira", "drink some water", "I've got a glass right here.", "How much should I drink in a day?"),
       ("Rishi", "call my mother", "I'm just about to.", "She always worries about me."), ("Daniel", "stretch", "Okay, I'm stretching.", "My back feels better already."),
       ("Samantha", "close the window", "It's closed already.", "What makes the wind blow?"), ("Karen", "take out the trash", "It's already gone.", "I hate doing that."),
       ("Moira", "check the oven", "It smells done to me.", "What goes well with chocolate cake?"), ("Rishi", "turn down the heating", "Done.", "It's much nicer now.")]
W = lambda text: set(re.findall(r"[a-z0-9']+", (text or "").lower()))


def make():
    out = []
    for n, (voice, what, first, then) in enumerate(TEN, 1):
        def case(part, kind, say, want, **more): out.append({"id": f"own-{n:02d}-{part}", "row": "It lets others talk, and takes what is meant for it", "kind": kind, "say": say, "want": want, "voice": voice, "voice_only": True, **more})
        case("set", "a reminder is set", [[1.0, f"Hey Lamp, remind me in fifty seconds to {what}."]], "set", max=25, begin=12, quiet=1.2)
        case("rings", "it rings, nobody says anything", [], "it rings, in a talk of its own", max=80, begin=80, quiet=0.5, behind=0.5)
        case("answer", "an answer to it, without its name", [[0, first]], "taken", max=25, begin=9, quiet=0.8, behind=3)
        case("then", "one sentence more, without its name", [[0, then]], "taken", max=30, begin=9, quiet=1.2, behind=4)
    return out


def read(cases, messages, show=False):
    lines, verdicts, talk, says, acts = {}, collections.defaultdict(list), [], [], []
    for at, topic, body in messages:
        if topic == "hearing/line" and body.get("words"): lines.setdefault(body["line"], [at, set()])[1].update(W(body["words"]))
        elif topic == "call/verdict" and body.get("settled"): verdicts[body["line"]].append((at, bool((body.get("called") or {}).get("open")), body.get("said_to")))
        elif topic == "world/state" and "conversation_open" in body and (not talk or talk[-1][1] != body["conversation_open"]): talk.append((at, body["conversation_open"]))
        elif topic == "voice/line" and body.get("text"): says.append((at, body.get("answers"), body["text"]))
        elif topic == "mind/decision": acts += [(at, a) for a in re.findall(r'"((?:set|repeat)_[a-z_]+)"', json.dumps(body))]

    def became(said):
        want = W(said["words"]); mine = [k for k, (at, words) in lines.items() if said["from"] <= at <= said["to"] + 9000 and 2 * len(words & want) >= len(want)]
        if not mine: return "not heard"
        ends = [verdicts[k][-1] for k in mine if verdicts[k]]
        if not ends: return "no verdict"
        return "taken" if any(taken for _, taken, _ in ends) else "let go: %s" % (ends[-1][2] or "?")

    by = collections.defaultdict(dict)
    for c in cases:
        if c["id"].startswith("own-"): number, part = c["id"][4:].split("-"); by[number][part] = c
    rows = []
    for number, parts in sorted(by.items()):
        if len(parts) < 4: rows.append((number, "not played to its end", "", "", [])); continue
        said = lambda part: parts[part]["said"][0]
        begin, first = parts["set"]["e"], said("answer")["from"]
        rang = [s for s in says if parts["rings"]["a"] < s[0] <= first + 1500 and not s[1]]
        shut = [at for at, is_open in talk if not is_open and begin < at < first]
        why = "counts" if rang and shut else "no reminder rang" if not rang else "the talk had not closed"
        rows.append((number, why, became(said("answer")), became(said("then")), [a for at, a in acts if first < at <= parts["then"]["z"] + 3000]))
    good = [r for r in rows if r[1] == "counts"]
    print("| | taken | let go, for whom | not heard |\n|---|---:|---|---:|")
    for name, place in (("the answer to its reminder", 2), ("the sentence behind that", 3)):
        got = collections.Counter(r[place] for r in good)
        print(f"| {name} | {got['taken']} of {len(good)} | {', '.join(f'{k[8:]} {n}' for k, n in got.items() if k.startswith('let go')) or '-'} | {got['not heard'] + got['no verdict']} |")
    print("\noccasions that count:", len(good), "of", len(rows), "| not:", dict(collections.Counter(r[1] for r in rows if r[1] != "counts")) or "-")
    print("timers or reminders set behind the answers, they may still ring:", sum(len(r[4]) for r in rows))
    if show: [print(*r) for r in rows]
    return rows


def test():
    def one(answer_open=True, closed=True, rings=True, timer=False):
        cases = [{"id": "own-01-set", "a": 0, "e": 3000, "said": [{"words": "Hey Lamp, remind me", "from": 1000, "to": 3000}], "z": 8000}, {"id": "own-01-rings", "a": 8500, "e": 8500, "said": [], "z": 55000},
                 {"id": "own-01-answer", "a": 58000, "e": 59000, "said": [{"words": "I took them already.", "from": 58000, "to": 59000}], "z": 63000}, {"id": "own-01-then", "a": 67000, "e": 68000, "said": [{"words": "They taste awful.", "from": 67000, "to": 68000}], "z": 73000}]
        bus = [(2000, "world/state", {"conversation_open": True}), (6000, "voice/line", {"text": "Okay.", "answers": "a"})]
        if closed: bus.append((28000, "world/state", {"conversation_open": False}))
        if rings: bus += [(53000, "world/state", {"conversation_open": True}), (55000, "voice/line", {"text": "Time to take your pills!"})]
        bus += [(59500, "hearing/line", {"line": "b", "words": "I took them all ready"}), (59600, "call/verdict", {"line": "b", "settled": True, "called": {"open": answer_open}, "said_to": None if answer_open else "phone"}), (60000, "mind/decision", {"acts": ["set_reminder"] if timer else ["nod"]}),
                (68500, "hearing/line", {"line": "c", "words": "They taste"}), (68600, "call/verdict", {"line": "c", "settled": True, "called": {"open": True}}), (69000, "call/verdict", {"line": "c", "settled": True, "called": {"open": False}, "said_to": "person"})]
        return read(cases, bus)[0]
    assert one() == ("01", "counts", "taken", "let go: person", []); assert one(answer_open=False)[2] == "let go: phone"
    assert one(closed=False)[1] == "the talk had not closed"; assert one(rings=False)[1] == "no reminder rang"; assert one(timer=True)[4] == ["set_reminder"]
    plan = make(); assert len(plan) == 40 and all("lamp" not in " ".join(w for _, w in c["say"]).lower() for c in plan if not c["id"].endswith("set")); assert not any(re.search(r"remind|timer|later|tomorrow|alarm", w.lower()) for c in plan if not c["id"].endswith("set") for _, w in c["say"])
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]: test()
    elif sys.argv[1] == "make": json.dump(make(), open(os.path.join(sys.argv[2], "its-own10.json"), "w"), indent=0); print("its-own10.json, 40 cases, ten occasions")
    else:
        import lines
        cases, bus = [a for a in sys.argv[2:] if a != "-v"]
        read([json.loads(l) for l in (lines.gzip.open(cases, "rt") if cases.endswith(".gz") else open(cases))], lines.messages(bus, WANT), "-v" in sys.argv)
