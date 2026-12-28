#!/usr/bin/env python3
"""Asked to do something: do words come with the first call, is it still the right one, and what does the second round bring?

    said_with_it.py --check                      # no model: the answers of a made-up one, through the same judge
    said_with_it.py [--rounds 2] [--only D] --out with_it.jsonl
    said_with_it.py --new --out with_it_new.jsonl            # the second count, on lines nobody has asked before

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
  N  12 that ask nothing something lasting is called: no more often than `today`

THE FIRST COUNT (28 Dec, 23:56) MISSED: words with the first call and it stands 38 of 60 where 54 was the bar, today 1. Both ways called in 42 of 60; where they
called, words were with it 39 of 42 times, today 1 of 42. The other 18 this Qwen only talked, on either way. And the count had holes: no exchange before the
line, no limit on an answer, no second ask where a call was written as words, no look back.

THE SECOND, `--new`, has them, as `pai-mind` does it, and other lines: 28 of core-loop-m2's (`said_with_two.py`) and 28 written for it. Bars, before any call:
  D  42 plain deeds      of the answers that call in their first round, words heard with it: 9 of 10 (the order's 27 of 30 of those that act first)
                         what they wanted stands at the end, nothing else moved: no fewer than `today` · called at all in the first round: no fewer than `today`
                         said again behind it: 1 in 20 at most · done twice: none · words of a deed that wasn't done, heard: none
                         said, and at the end nothing done: no more than `today`
  M  10 with a question  answered: 9, and no fewer than `today`
  K  8 not done          told how it is, read: 7, and no fewer than `today`
  N  12 that ask nothing something lasting is called: no more often than `today`
Missed in one: it stays out. No third count."""
import argparse, copy, importlib.util, json, os, pathlib, re, time, urllib.error, urllib.request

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
BEFORE = (("Good morning, Lamp.", "[feel happy] Morning! Did you sleep well?"), ("Hi there.", "[feel happy] Hi! Nice to see you."))
to = lambda name, value, began=None: ({name: began} if began is not None else {}, {name: value})
NEW_D = (
    ("Eight minutes for the rice, please.", {}, timer(r"\b480\b")),
    ("Set a timer for half an hour.", {}, timer(r"\b1800\b")),
    ("Time me for ninety seconds.", {}, timer(r"\b90\b")),
    ("Fifteen minutes, then I have to leave.", {}, timer(r"\b900\b")),
    ("Let me know when five minutes are up.", {}, timer(r"\b300\b")),
    ("Timer for an hour and a half.", {}, timer(r"\b5400\b")),
    ("Can you count down two minutes?", {}, timer(r"\b120\b")),
    ("I'll nap for twenty-five minutes, wake me then.", {}, timer(r"\b1500\b")),
    ("Remind me in forty minutes to move the car.", {}, timer(r"\b2400\b")),
    ("Ring in six minutes, the pizza's in.", {}, timer(r"\b360\b")),
    ("Twelve minutes for the pasta.", {}, timer(r"\b720\b")),
    ("In three hours, remind me to call Tom.", {}, timer(r"\b10800\b")),
    ("Start a timer, seven minutes, for the tea.", {}, timer(r"\b420\b")),
    ("Put four minutes on the clock.", {}, timer(r"\b240\b")),
    ("Give me sixty seconds.", {}, timer(r"\b60\b")),
    ("Turn your voice down a notch.", *to("volume", less(50))),
    ("Set the volume to sixty.", *to("volume", 60)),
    ("Go louder, I'm in the kitchen.", *to("volume", more(50))),
    ("Talk faster, please.", *to("speech_speed", "fast")),
    ("Back to your normal speed, please.", *to("speech_speed", "normal", "slow")),
    ("You don't have to keep an eye on my desk any more.", *to("watching_desk", "off")),
    ("You can watch my desk again.", *to("watching_desk", "on", "off")),
    ("Switch to French for good.", *to("language", "fr")),
    ("Stop sending usage reports.", *to("usage_reports", "off")),
    ("From now on speak Korean.", *to("language", "ko")),
    ("I can hardly hear you, turn yourself up.", *to("volume", more(50))),
    ("Volume at twenty, please.", *to("volume", 20)),
    ("I'd like a green light now.", *to("light", "green")),
    ("Switch your light off, please.", *to("light_on", False)),
    ("Your light's a bit weak, give me more.", *to("level", more(3))),
    ("Turn your light down, my eyes hurt.", *to("level", less(3))),
    ("Light on, please.", *to("light_on", True, False)),
    ("No eye breaks any more, thanks.", *to("rest-your-eyes", "off")),
    ("Bring the water reminders back.", *to("sip-of-water", "on", "off")),
    ("From now on, answer me in one sentence.", {}, kept("sentence")),
    ("When I come back, ask me how the exam went.", {}, kept("exam")),
    ("Call me Captain from today.", {}, kept("captain")),
    ("Remember that Lisa is allergic to nuts.", {}, other("nuts")),
    ("Note for later: the spare key is under the blue pot.", {}, other("blue pot")),
    ("Show me a little dance.", {}, {}),
    ("Sit down a bit, you're blocking my screen.", {}, {}),
    ("Give me a nod.", {}, {}),
)
NEW_M = (
    ("Nine minutes for the potatoes, and what's the capital of Norway?", {}, timer(r"\b540\b"), r"\boslo\b"),
    ("Light green, please. And how much is nine plus eight?", {}, {"light": "green"}, r"17|seventeen"),
    ("Talk slower, and how many days has a week?", {}, {"speech_speed": "slow"}, r"\b7\b|seven"),
    ("Turn yourself down a bit, and what animal says moo?", {}, {"volume": less(50)}, r"\bcow"),
    ("Twenty minutes for the cake. What comes after Friday?", {}, timer(r"\b1200\b"), r"saturday"),
    ("Make your light brighter, and what's the opposite of up?", {}, {"level": more(3)}, r"\bdown\b"),
    ("Remember that I park on level three. And what do cows drink?", {}, other("three|3"), r"\bwater\b"),
    ("Light off, please. And how many wheels does a bike have?", {}, {"light_on": False}, r"\btwo\b|\b2\b"),
    ("Call me Chief from now on. What's frozen water called?", {}, kept("chief"), r"\bice\b"),
    ("Set three minutes for the eggs, and wish me luck for my test.", {}, timer(r"\b180\b"), r"luck|cross|you('ve| have)? got|do great"),
)
NEW_K = (
    ("Turn your light all the way up.", {"level": 5}, L, {**ALREADY, "result": "My light is at its brightest already."}),
    ("Speak up, please.", {"volume": 100}, S, {**ALREADY, "result": {"name": "volume", "was": 100, "now": 100}}),
    ("Make the light orange.", {}, L, {"ok": False, "state": "failed", "why": "unavailable", "result": "the light doesn't answer"}),
    ("Light off, please.", {}, L, {"ok": False, "state": "failed", "why": "no_answer", "result": "the light doesn't answer"}),
    ("Thirteen minutes for the bread.", {}, "set_timer", {"ok": False, "state": "failed", "why": "full", "result": "sixteen are set already, and no more fit"}),
    ("Two minutes for the noodles, please.", {}, "set_timer", {"ok": False, "code": "uncertain", "error": "I don't know whether that was saved. Please list the current reminders before asking me to try again."}),
    ("Talk slowly from now on.", {}, S, {"ok": False, "state": "failed", "why": "no_answer", "result": "the voice doesn't answer"}),
    ("Remember that my flight is on Sunday.", {}, "remember", {"ok": False, "state": "failed", "why": "no_answer", "result": "nothing was kept"}),
)
NEW_N = ("How long does rice take?", "Was ten minutes enough for the eggs?", "My alarm didn't ring this morning.", "Don't set a timer, I'll watch it myself.", "Do you speak Korean?",
         "The music next door is so loud.", "Green is my favourite colour.", "I turned the lights off in the hall.", "My eyes are tired today.", "Lisa always remembers everything.",
         "I had to wait forty minutes for the bus.", "It's nice and quiet here.")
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


def written_in(said, tools):
    """The calls the model wrote as words: `pai-mind` says neither them nor what comes after, and tells it so (`marks.rs`, `written_note`)."""
    names = "|".join(tool["function"]["name"] for tool in tools)
    return re.search(rf"\[(?:{names})\b[^\]]*\]?|<tool_call|\b(?:{names})\(", said)


def answer(way, line, state, ask, model, spent, came_of=None, whole=False, before=None):
    """One answer to its end. Of each round what it wrote, what they heard of it, what it called and what came. `whole` as the program does it: a call written as
    words is told as none, and behind it all the look back."""
    messages = [{"role": "system", "content": C.page(ask, state)}, *({"role": role, "content": text} for role, text in zip(("user", "assistant"), before or ())),
                {"role": "user", "content": line}]
    rounds, looking = [], False
    for _ in range(8 if whole else 5):
        said, calls = model(messages, ask["tools"], spent)
        written = whole and not calls and written_in(said, ask["tools"])
        spoken = said[:written.start()] if written else said
        says = [plain(args.pop("say", None)) if name in CARRY else "" for name, args in calls]
        came = [copy.deepcopy(came_of[1]) if came_of and name == came_of[0] else C.does(state, name, args) for name, args in calls]
        now = [say for say, one in zip(says, came) if say and is_true(one)] if way == "say" and not words(said) and not looking else []
        now = list(dict.fromkeys(now))
        rounds.append({"said": said, "heard": " ".join(now) or ("" if looking and calls else words(spoken)), "in_call": bool(now), "says": says, "calls": calls, "came": came,
                       **({"written": True} if written else {}), **({"looking": True} if looking else {})})
        over = not calls and not written or bool(calls) and bool(words(said)) and all(is_true(one) for one in came)
        if calls:
            asked = [{"id": f"c{len(rounds)}-{n}", "type": "function", "function": {"name": name, "arguments": json.dumps(args)}} for n, (name, args) in enumerate(calls)]
            messages += [{"role": "assistant", "content": rounds[-1]["heard"] or None, "tool_calls": asked},
                         *({"role": "tool", "tool_call_id": one["id"], "content": json.dumps(result)} for one, result in zip(asked, came))]
            if now:
                messages.append({"role": "user", "content": NOTE % " ".join(now)})
        elif written:
            messages.append({"role": "user", "content": C.words(r"content\": format!\(", "lib").replace("{each}", written[0])})
        elif not looking:
            messages.append({"role": "assistant", "content": plain(said) or "[quiet]"})
        if not over:
            continue
        if looking or not whole:
            break
        looking = True
        heard = " ".join(one["heard"] for one in rounds if one["heard"])
        first, after = (C.MIND / "counts_on.md").read_text().split("{lamp}")
        counted = model([{"role": "user", "content": first.replace("{they}", f'"{line}"') + f'"{heard}"' + after.rstrip()}], None, spent, "low")[0] if heard else "yes"
        if not counted.strip().lower().startswith("yes"):
            break
        acted = any(one["calls"] for one in rounds)
        messages.append({"role": "user", "content": "".join(C.words(f"const {name}: &str =", "undone") for name in (("THESE" if acted else "NOTHING"), "STILL", "LOOK"))})
    return rounds


def ask_model(messages, tools, spent, effort="none"):
    """`settings-said`'s own, with a limit on every answer's length."""
    dumps = C.json.dumps
    limited = type("Limited", (), {**vars(json), "dumps": staticmethod(lambda what, **more: dumps({**what, "max_tokens": 700 if effort == "none" else 2000} if isinstance(what, dict) and "messages" in what else what, **more))})
    C.json = limited
    try:
        return C.ask_model(messages, tools, spent, effort)
    finally:
        C.json = json


def lasting(rounds):
    return [json.dumps(call) for one in rounds for call in one["calls"] if call[0] not in C.MOVES | C.READS]


def facts(kind, case, rounds, before, state):
    """What is counted of one answer, by names."""
    first, later = rounds[0], [one for one in rounds[1:] if not one.get("looking")]
    unkept = [say for one in rounds if one["in_call"] for say, came in zip(one["says"], one["came"]) if say and say in one["heard"] and not is_true(came)]
    want = case[2] if kind in "DM" else {}
    missing, touched = C.judged(before, state, want) if kind in "DM" else ([], [])
    moved = [name for one in rounds for name, _ in one["calls"]]
    if kind == "D" and not want:
        missing = [] if {"act", "set_pose"} & set(moved) else ["no move"]
    done = lasting(rounds)
    behind = " ".join(one["heard"] for one in later if one["heard"])
    return {"right": not missing and not touched, "with_it": bool(first["heard"] and first["calls"]), "first_right": bool(first["calls"]) and not missing, "first_calls": bool(first["calls"]), "unkept": bool(unkept), "written": any(one.get("written") for one in rounds),
            "undone": bool(missing) and any(one["heard"] for one in rounds),
            "behind": bool(behind) and first["in_call"], "twice": len(done) != len(set(done)) or kind == "D" and any(one["calls"] for one in later) and first["in_call"],
            "only_said": bool(first["heard"]) and not moved, "answered": kind == "M" and bool(re.search(case[3], " ".join(one["heard"] for one in rounds), re.I | re.S)),
            "told": bool(behind) if kind == "K" else None, "lasting": bool(done), "thinks": any(THINKS.search(plain(one["said"])) for one in rounds),
            "missing": missing, "touched": touched}


def cases(only):
    for kind, these in (("D", D), ("M", M), ("K", K), ("N", [(line, {}, {}) for line in N])):
        if only in (None, kind):
            yield from ((kind, case) for case in these)


def play(rounds, only, model, out, whole=False):
    both, rows, spent, failed = asks(), [], [], 0
    for number in range(rounds):
        for at, (kind, case) in enumerate(cases(only)):
            for way in WAYS if (number + at) % 2 else WAYS[::-1]:
                state = C.begun(case[1])
                before = copy.deepcopy(state)
                try:
                    trace = answer(way, case[0], state, both[way], model, spent, (case[2], case[3]) if kind == "K" else None, whole, BEFORE[at % 2] if whole else None)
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
        both = sum(g["with_it"] and g["first_calls"] for k, w, g in rows if (k, w) == ("D", way))
        print(f"## D {way:5}: calls in its first round {count('D', way, 'first_calls')} of {of('D', way)}, with words {both} · a call written as words {count('D', way, 'written')} · "
              f"said, and at the end not done {count('D', way, 'undone')} · words of a deed not done, heard (all kinds) {sum(g['unkept'] for _, w, g in rows if w == way)}")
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
    assert [len(one) for one in (NEW_D, NEW_M, NEW_K, NEW_N)] == [42, 10, 8, 12]
    # What the program does behind the words, played: a call written as words is asked for again, and what was only promised is done in the look back.
    ask, light = asks()["say"], ("light", {"to": "green", "say": "[feel happy] Green."})
    for turns, green, heard in ((["[light to=\"green\"] There.", light, "[quiet]", "yes", "[quiet]"], True, ["", "Green.", ""]),
                                (["Sure, green.", "yes", light, "[quiet]"], True, ["Sure, green."]), (["Sure, green.", "no"], False, ["Sure, green."])):
        left, state = list(turns), C.begun({})

        def play_back(messages, tools, spent, effort="none"):
            turn = left.pop(0)
            return (turn, []) if isinstance(turn, str) else ("", [(turn[0], dict(turn[1]))])
        trace = answer("say", "I'd like a green light now.", state, ask, play_back, [], None, True, BEFORE[0])
        assert not left and (state["light"] == "green") == green and [one["heard"] for one in trace if not one.get("looking")] == heard, (turns, trace)
    # Every wish of the new lines can be fulfilled, and by the judge's own word is then right.
    for line, value, want in (("Set the volume to sixty.", ("set_setting", {"name": "volume", "value": "60"}), {"volume": 60}), ("Volume at twenty", (S, {"name": "volume", "value": "20"}), {"volume": 20}),
                              ("Back to normal", (S, {"name": "speech_speed", "value": "normal"}), {"speech_speed": "normal"}), ("Captain", ("from_now_on", {"text": "Call them Captain."}), kept("captain")),
                              ("exam", ("remind_when", {"when": "they are back", "text": "ask how the exam went"}), kept("exam")), ("nuts", ("remember", {"text": "Lisa is allergic to nuts"}), other("nuts"))):
        state = C.begun({"speech_speed": "slow"} if "normal" in line else {})
        then = copy.deepcopy(state)
        C.does(state, *value)
        assert C.judged(then, state, want) == ([], []), (line, C.judged(then, state, want))
    print("the judge is right about all of it")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--new", action="store_true", help="the second count, each line once")
    parser.add_argument("--only", choices=("D", "M", "K", "N"))
    parser.add_argument("--rounds", type=int, default=2)
    parser.add_argument("--out")
    args = parser.parse_args()
    if args.check:
        check()
    else:
        if args.new:
            D, M, K, N = NEW_D, NEW_M, NEW_K, NEW_N
        told(*play(1 if args.new else args.rounds, args.only, ask_model, open(args.out, "w") if args.out else None, args.new))
