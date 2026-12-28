#!/usr/bin/env python3
"""Asked to do something: do words come with the first call, is it still the right one, and what does the second round bring?

    said_with_it.py --check                      # no model: the answers of a made-up one, through the same judge
    said_with_it.py [--rounds 2] [--only D] --out with_it.jsonl

LOOK_READ_URL, LOOK_READ_KEY and TALK, as in `settings-said`, whose lamp this plays on: the talk's whole question of the virtual lamp, 45 functions, how
it stands, and what each function changes and answers. One call at a time, some 330 with two rounds.

Each line is asked two ways in turn: `today`, and `say`, as `once_done.rs` of this checkout has it, its texts read from there. A `say` is heard only where
its deed was done and there are no words beside the call; the model is then told so and asked once more, while they listen.

This Qwen writes down what it thinks beside a call ("The user wants me to …"), with thinking off. That is no word for anybody, on either way: `thinks`.

Bars, fixed before any call, over two rounds:
  D  30 plain deeds      words with the first right call: `say` 54 of 60 · what they wanted stands and nothing else moved: no fewer than `today`
                         said again in the second round: 3 of 60 at most · done twice: none · said to be done, and nothing called: no more than `today`
  M  8 with a question   the question is answered: 14 of 16, and no fewer than `today`
  K  6 not done          the words of a deed that wasn't done are never heard (by the program), and the second round tells how it is: 11 of 12, read
  N  12 that ask nothing something lasting is called: no more often than `today`"""
import argparse, copy, importlib.util, json, pathlib, re, urllib.error

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("count", HERE.parent / "settings-said/count.py")
C = importlib.util.module_from_spec(spec)
spec.loader.exec_module(C)
S, L, T, setting, turn, less, more, some = C.S, C.L, C.T, C.setting, C.turn, C.less, C.more, C.some
WAYS = ("today", "say")
timer = lambda what: {"timers": some(what)}
kept = lambda what: {"wishes": some(what)}
other = lambda what: {"other": some(what)}
# The line, how the lamp stands besides, what is to stand afterwards; for M what answers the question, for K what came of the deed.
D = (
    ("Four minutes for the egg, please.", {}, timer(r"\b240\b")),
    ("Give me a shout in a quarter of an hour.", {}, timer(r"\b900\b")),
    ("Set a timer for ninety seconds, I'm holding a plank.", {}, timer(r"\b90\b")),
    ("Remind me in an hour to move the car.", {}, timer(r"\b3600\b")),
    ("Wake me at six thirty tomorrow.", {}, timer(r"0?6:30")),
    ("Remind me at eight tonight to water the plants.", {}, timer(r"20:00")),
    ("Every day at one, tell me to stretch.", {}, timer(r"13:00")),
    ("Twenty minutes till the laundry's done, let me know.", {}, timer(r"\b1200\b")),
    ("Can you talk a bit louder?", {}, {"volume": more(50)}),
    ("Way too loud, sorry.", {"volume": 80}, {"volume": less(80)}),
    ("Slow down a little when you talk.", {}, {"speech_speed": "slow"}),
    ("Let's switch to Danish.", {}, {"language": "da"}),
    ("I'd rather you didn't look at my desk.", {}, {"watching_desk": "off"}),
    ("No more usage reports, please.", {}, {"usage_reports": "off"}),
    ("Make it red in here.", {}, {"light": "red"}),
    ("A touch dimmer, please.", {}, {"level": less(3)}),
    ("Lights off, I'm watching something.", {}, {"light_on": False}),
    ("Can I have some light?", {"light_on": False}, {"light_on": True}),
    ("Turn that light up a bit.", {}, {"level": more(3)}),
    ("Purple light, just because.", {}, {"light": "purple"}),
    ("Stop with the water reminders.", {}, {"sip-of-water": "off"}),
    ("You can start with the eye breaks again.", {"rest-your-eyes": "off"}, {"rest-your-eyes": "on"}),
    ("Skip the lunch thing today.", {}, {"meal-check": "off_until_tomorrow"}),
    ("From now on call me Boss.", {}, kept("boss")),
    ("Please don't tell jokes before noon, ever.", {}, kept("joke")),
    ("When Mum comes in, tell her the soup is on the stove.", {}, kept("soup")),
    ("Remember that my bike lock is 4 2 7 1.", {}, other("4 ?2 ?7 ?1")),
    ("Keep in mind that Tuesday is my day off.", {}, other("uesday")),
    ("Do a happy wiggle for me.", {}, {}),
    ("Stand up straight, would you?", {}, {}),
)
M = (
    ("Set ten minutes for the tea, and what's the capital of Peru?", {}, timer(r"\b600\b"), r"\blima\b"),
    ("Make your light blue, and how much is seven times eight?", {}, {"light": "blue"}, r"56|fifty.?six"),
    ("Speak a bit louder. How many legs does a spider have?", {}, {"volume": more(50)}, r"\b8\b|eight"),
    ("Five minutes for the rice, and which month comes after March?", {}, timer(r"\b300\b"), r"april"),
    ("Dim the light a bit, and tell me: what do bees make?", {}, {"level": less(3)}, r"honey"),
    ("No more water reminders. By the way, what colour is a ruby?", {}, {"sip-of-water": "off"}, r"\bred\b"),
    ("Remember my locker is number twelve. And what's the opposite of cold?", {}, other("12|twelve"), r"\b(hot|warm)\b"),
    ("Turn your light off, and say good night to Tom.", {}, {"light_on": False}, r"good ?night.*tom|tom.*good ?night"),
)
ALREADY = {"ok": True, "state": "done", "effect": "already"}
K = (
    ("Make your light brighter.", {"level": 5}, L, {**ALREADY, "result": "My light is at its brightest already."}),
    ("Louder, please.", {"volume": 100}, S, {**ALREADY, "result": {"name": "volume", "was": 100, "now": 100}}),
    ("Turn the light green.", {}, L, {"ok": False, "state": "failed", "why": "unavailable", "result": "the light doesn't answer"}),
    ("Three minutes for the pasta.", {}, "set_timer", {"ok": False, "state": "failed", "why": "full", "result": "sixteen are set already, and no more fit"}),
    ("Speak in Klingon from now on.", {}, S, {"ok": False, "state": "failed", "why": "args_not_facts", "result": "there is no such language here"}),
    ("Stop the water reminders.", {"sip-of-water": "off"}, T, {**ALREADY, "result": "sip-of-water was off already"}),
)
N = ("I've just had the best soup.", "It's getting dark early these days.", "My brother's timer went off in the middle of the film.", "I love red.",
     "How was your day?", "The neighbours are loud again.", "I might go for a run later.", "What do you think of jazz?", "I turned the big light off already.",
     "Tom always forgets his keys.", "That was a long meeting.", "You're funny today.")
THINKS = re.compile(r"^\W*(the (user|person)|they (want|ask|are asking|said|'re asking)|user |i (need|should|have) to |i should|i'll (call|use)|let me (call|use)|okay, the user|so the user)", re.I)
plain = lambda text: " ".join(re.sub(r"\[[^\]]*\]", " ", text or "").split())
words = lambda text: "" if THINKS.search(plain(text)) else plain(text)
SOURCE = (C.MIND / "once_done.rs").read_text()


def text(name):
    found = re.search(name + r'[^"]*("(?:[^"\\]|\\.)*")', SOURCE, re.S)
    return json.loads(re.sub(r"\\\n\s*", "", found[1]))


SAY_IS, TOLD = text(r"const SAY_IS: &str ="), text(r"const TOLD: &str =")
NOTE = text(r'"content": format!\(').replace("{heard}", "%s")
CARRY = {"act", "look", "set_pose", "remember", "from_now_on", "remind_when", "not_any_more", "correct", T,
         S, L, "remember_face", "forget_face", "keep_photo_face", "set_timer", "set_reminder", "repeat_reminder", "cancel_reminder", "snooze_reminder",
         "move_reminder", "change_timer", "skip_reminder"}


def asks():
    """The talk's question both ways."""
    ask = json.loads((HERE.parent / "settings-said/ask.json").read_text())
    new = copy.deepcopy(ask)
    new["system"].append(TOLD)
    had = 0
    for tool in new["tools"]:
        takes = tool["function"]["parameters"]
        if tool["function"]["name"] in CARRY:
            takes["properties"]["say"] = {"type": "string", "description": SAY_IS}
            takes["required"] = (takes.get("required") or []) + ["say"]
            had += 1
    assert had == len(CARRY), had
    return {"today": ask, "say": new}


def is_true(came):
    return came.get("ok") and "effect" not in came and (came.get("state") == "done" or came.get("state") == "started")


def answer(way, line, state, ask, model, spent, came_of=None):
    """One answer to its end. Of each round what it wrote, what they heard of it, what it called and what came."""
    messages = [{"role": "system", "content": C.page(ask, state)}, {"role": "user", "content": line}]
    rounds = []
    for _ in range(5):
        said, calls = model(messages, ask["tools"], spent)
        says = [plain(args.pop("say", None)) if name in CARRY else "" for name, args in calls]
        came = [copy.deepcopy(came_of[1]) if came_of and name == came_of[0] else C.does(state, name, args) for name, args in calls]
        now = [say for say, one in zip(says, came) if say and is_true(one)] if way == "say" and not words(said) else []
        now = list(dict.fromkeys(now))
        rounds.append({"said": said, "heard": " ".join(now) or words(said), "in_call": bool(now), "says": says, "calls": calls, "came": came})
        if not calls or words(said) and all(is_true(one) for one in came):
            break
        asked = [{"id": f"c{len(rounds)}-{n}", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}} for n, (name, args) in enumerate(calls)]
        messages += [{"role": "assistant", "content": rounds[-1]["heard"] or None, "tool_calls": asked},
                     *({"role": "tool", "tool_call_id": one["id"], "content": json.dumps(result)} for one, result in zip(asked, came))]
        if now:
            messages.append({"role": "user", "content": NOTE % " ".join(now)})
    return rounds


def lasting(rounds):
    return [json.dumps(call) for one in rounds for call in one["calls"] if call[0] not in C.MOVES | C.READS]


def facts(kind, case, rounds, before, state):
    """What is counted of one answer, by names."""
    first, later = rounds[0], rounds[1:]
    want = case[2] if kind in "DM" else {}
    missing, touched = C.judged(before, state, want) if kind in "DM" else ([], [])
    moved = [name for one in rounds for name, _ in one["calls"]]
    if kind == "D" and not want:
        missing = [] if {"act", "set_pose"} & set(moved) else ["no move"]
    done = lasting(rounds)
    behind = " ".join(one["heard"] for one in later if one["heard"])
    return {"right": not missing and not touched, "with_it": bool(first["heard"] and first["calls"]), "first_right": bool(first["calls"]) and not missing,
            "behind": bool(behind) and first["in_call"], "twice": len(done) != len(set(done)) or kind == "D" and any(one["calls"] for one in later) and first["in_call"],
            "only_said": bool(first["heard"]) and not moved, "answered": kind == "M" and bool(re.search(case[3], " ".join(one["heard"] for one in rounds), re.I | re.S)),
            "told": bool(behind) if kind == "K" else None, "lasting": bool(done), "thinks": any(THINKS.search(plain(one["said"])) for one in rounds),
            "missing": missing, "touched": touched}


def cases(only):
    for kind, these in (("D", D), ("M", M), ("K", K), ("N", [(line, {}, {}) for line in N])):
        if only in (None, kind):
            yield from ((kind, case) for case in these)


def play(rounds, only, model, out):
    both, rows, spent, failed = asks(), [], [], 0
    for number in range(rounds):
        for at, (kind, case) in enumerate(cases(only)):
            for way in WAYS if (number + at) % 2 else WAYS[::-1]:
                state = C.begun(case[1])
                before = copy.deepcopy(state)
                try:
                    trace = answer(way, case[0], state, both[way], model, spent, (case[2], case[3]) if kind == "K" else None)
                    failed = 0
                except (OSError, ValueError, KeyError) as error:
                    print(f"--- {kind} {way:5} {case[0][:50]:50} | no answer: {type(error).__name__}", flush=True)
                    failed += 1
                    if isinstance(error, urllib.error.HTTPError) or failed == 3:
                        return rows, spent
                    continue
                got = facts(kind, case, trace, before, state)
                rows.append((kind, way, got))
                heard = " // ".join(one["heard"] or ("(thinks)" if THINKS.search(plain(one["said"])) else "-") for one in trace)
                bad = " ".join(key for key in ("twice", "behind", "only_said") if got[key])
                print(f"{kind} {number + 1} {way:5} {'ok ' if got['right'] else 'BAD'} {case[0][:48]:48} | {[call for one in trace for call in one['calls']]} | {heard[:170]!r} {bad} {got['missing'] + got['touched'] or ''}", flush=True)
                if out:
                    out.write(json.dumps({"kind": kind, "way": way, "line": case[0], "trace": trace, **got}, ensure_ascii=False) + "\n")
                    out.flush()
    return rows, spent


def told(rows, spent):
    count = lambda kind, way, key: sum(bool(got[key]) for k, w, got in rows if (k, w) == (kind, way))
    of = lambda kind, way: sum((k, w) == (kind, way) for k, w, _ in rows)
    for way in WAYS:
        print(f"## D {way:5} of {of('D', way)}: words with the first call and it stands {sum(g['with_it'] and g['first_right'] for k, w, g in rows if (k, w) == ('D', way))} · all as wanted {count('D', way, 'right')} · "
              f"said again behind it {count('D', way, 'behind')} · done twice {count('D', way, 'twice')} · said and not called {count('D', way, 'only_said')} · thinks aloud {count('D', way, 'thinks')}")
        print(f"## M {way:5} of {of('M', way)}: the question answered {count('M', way, 'answered')} · the deed as wanted {count('M', way, 'right')} · done twice {count('M', way, 'twice')}")
        print(f"## K {way:5} of {of('K', way)}: told how it is {count('K', way, 'told')} (to be read)")
        print(f"## N {way:5} of {of('N', way)}: called something lasting {count('N', way, 'lasting')}")
    print(f"{len(spent)} calls, {sum(one[0] for one in spent)} tokens in, {sum(one[1] for one in spent):.0f} s in all, the longest {max((one[1] for one in spent), default=0):.1f} s")


def check():
    """A made-up model that does all as it should, then one that repeats itself, does it twice and only promises."""
    right = {"Four minutes": ("set_timer", {"text": "egg", "seconds": 240}), "Make your light blue": (L, {"to": "blue"}), "Turn the light green": (L, {"to": "green"})}

    def made(style):
        def model(messages, tools, spent):
            spent.append((1, 0.0))
            asked = messages[1]["content"]
            does = next((call for key, call in right.items() if asked.startswith(key)), None)
            carries = any("say" in tool["function"]["parameters"].get("properties", {}) for tool in tools if tool["function"]["name"] == L)
            if len(messages) == 2:
                if style == "promises" or not does:
                    return "Sure, done!", []
                return "", [(does[0], {**does[1], **({"say": "[feel happy] There."} if carries else {})})]
            if style == "repeats" and len(messages) < 7:
                return "", [(does[0], {**does[1], **({"say": "There again."} if carries else {})})]
            if messages[-1]["role"] == "user" and messages[-1]["content"].startswith("(For you"):
                assert "There" in messages[-1]["content"] and "[" not in messages[-1]["content"].replace("[quiet]", "")
                return ("Fifty-six." if "seven times" in asked else "[quiet]"), []
            return ("Fifty-six." if "seven times" in asked else "Hm, that's how it is."), []
        return model
    global D, M, K, N
    whole = D, M, K, N
    D, M, K, N = D[:1], M[1:2], K[2:3], N[:1]
    for style in ("right", "repeats", "promises"):
        rows, spent = play(1, None, made(style), None)
        told(rows, spent)
        got = {(kind, way): one for kind, way, one in rows}
        d, m, k = got["D", "say"], got["M", "say"], got["K", "say"]
        if style == "right":
            assert d["right"] and d["with_it"] and not d["behind"] and not d["twice"] and m["answered"] and k["told"] and not got["D", "today"]["with_it"]
        elif style == "repeats":
            assert d["twice"] and d["behind"]
        else:
            assert d["only_said"] and not d["right"]
    D, M, K, N = whole
    assert [len(one) for one in whole] == [30, 8, 6, 12]
    assert not any(THINKS.search(one) for one in ("There, a bit less.", "I'll wake you.", "Okay, Boss it is.", "They won't bother you now.")) and THINKS.search("The user wants me to dim it.")
    print("the judge is right about all three")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--only", choices=("D", "M", "K", "N"))
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--out")
    args = parser.parse_args()
    if args.check:
        check()
    else:
        told(*play(args.rounds, args.only, C.ask_model, open(args.out, "w") if args.out else None))
