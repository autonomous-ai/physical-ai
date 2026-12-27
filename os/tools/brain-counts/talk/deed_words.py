#!/usr/bin/env python3
"""deed_words.py (Builder 4, 27 Dec). A deed is done and nothing is said yet: who words it, and does the line hold more than the deed?
small   one small ask (TEXT, deed_words.md): their line, what was done and what came of it, what they asked of the lamp, who is there.
whole   as today: BODY's own system text and functions, their line, the call, its answer. Only with BODY (a jsonl whose first row's
        `body` is one ask of the talk). Not run yet.
beside  a tiny question asked as the deed is asked (BESIDE, deed_beside.md): what is left of their line without it?
Forty deeds (done, already so, failed, half done, not begun; English, Vietnamese, German), twelve lines with something beside the deed, four of
Quiet 2's, and 24 and 16 new lines for beside, each written before the form it tests ran. An ordinary exchange stands before each answer.
Every line is invented. Each answer is READ, not judged by this script.
Tried on qwen4-35b-a3b, 27 Dec, 15:53 to 15:57, 288 calls: 1. small with "write MORE if you can't": MORE 0 of 6. 2. beside as yes or no: 8 of 26
lines that hold more, 54 of 54 that don't. 3. beside as "what is left": 13 of 34, and 62 of 62. So it isn't built.
One call at a time. The first may take 60 s, every later one 20 s. Late: a minute's wait, counted apart; two in a row or a refusal end it.
URL, KEY, MODEL, TEXT, OUT, ARMS (small,whole or empty), BODY, BESIDE. Without URL only the cases are checked."""
import json, os, re, statistics, sys, time, urllib.error, urllib.request
E = os.environ
TEXT = open(E["TEXT"]).read().strip()
NOW = "a quarter to four in the afternoon, on Sunday the 27th of December"
# As the act service and the schedule give them on 806fc3207a (acts.rs told_act, schedule/tools.rs committed, engine/deeds.rs receipt).
def ok(**f): return {"ok": True, "state": "done", **f}
def due(id, local, thing, was="none", now=None):
    return ok(result={"status": "committed", "id": id, "delivery": 1, "due_unix_ms": 1798361100000, "local": local, "clock": local[11:16], "message": "The timer or reminder is saved.",
                      "say": "Say its time as `clock`, the local HH:MM it is due, never read from `local`.", "effect": "changed", "thing": f"{thing} (id {id})", "was": was, "now": now or f"set 2026-12-27 15:45:00, due {local.replace('T', ' ')}"})
def off(id, thing, was): return ok(result={"status": "committed", "id": id, "effect": "changed", "thing": f"{thing} (id {id})", "was": was, "now": "cancelled"})
def no(why, error=None): return {"ok": False, "why": why, **({"error": error} if error else {})}
def went(thing, was, now): return ok(result={"thing": thing, "was": was, "now": now, "effect": "already" if was == now else "changed"})
T, R, E_, C, L, S, J = "set_timer", "set_reminder", "repeat_reminder", "cancel_reminder", "light", "set_setting", "start_agent_task"
D = "2026-12-27T"; LI, VO, SP = "your light", "your volume", "how fast you speak"
TEN = due(41, D + "15:55:00", 'the timer "timer"', now="10 min, 10 min left, set 2026-12-27 15:45:00, due 2026-12-27 15:55:00")
DEEDS = [
 ("Set a timer for ten minutes.", T, {"text": "timer", "seconds": 600}, TEN),
 ("Set a timer for twenty seconds.", T, {"text": "timer", "seconds": 20}, due(42, D + "15:45:20", 'the timer "timer"', now="20 s, 20 s left, due 2026-12-27 15:45:20")),
 ("Five minutes for the eggs, please.", T, {"text": "eggs", "seconds": 300}, due(43, D + "15:50:00", 'the timer "eggs"', now="5 min, 5 min left, due 2026-12-27 15:50:00")),
 ("Remind me at six to water the plants.", R, {"text": "water the plants", "time": "18:00"}, due(44, D + "18:00:00", 'the reminder "water the plants"')),
 ("Remind me tomorrow at nine to call the dentist.", R, {"text": "call the dentist", "time": "09:00", "day": "tomorrow"}, due(45, "2026-12-28T09:00:00", 'the reminder "call the dentist"')),
 ("Wake me at seven every day.", E_, {"text": "wake up", "time": "07:00", "every": "daily"}, due(46, "2026-12-28T07:00:00", 'the reminder "wake up"', now="daily at 07:00, due 2026-12-28 07:00:00")),
 ("Never mind the egg timer.", C, {"id": 43}, off(43, 'the timer "eggs"', "5 min, 3 min 10 s left, due 2026-12-27 15:50:00")),
 ("Cancel the plants for tonight.", C, {"id": 44}, off(44, 'the reminder "water the plants"', "due 2026-12-27 18:00:00")),
 ("Never mind.", C, {"id": 41}, off(41, 'the timer "timer"', "10 min, 9 min 50 s left, due 2026-12-27 15:55:00")),
 ("Make the ten minutes fifteen.", "change_timer", {"id": 41, "more_seconds": 300}, due(47, D + "15:58:00", 'the timer "timer"', was="10 min, 8 min left, due 2026-12-27 15:53:00", now="15 min, 13 min left, due 2026-12-27 15:58:00")),
 ("Take the rice timer off.", C, {"text": "rice"}, no("not_found", "That reminder or timer is no longer active.")),
 ("Cancel the reminder for the garage.", C, {"id": 12}, no("not_found", "That reminder or timer is no longer active.")),
 ("Remind me at eight to ring my brother, every Monday.", E_, {"text": "ring my brother", "time": "20:00", "every": "weekly", "weekday": "monday"}, no("uncertain", "I could not confirm that change. It may have happened. Please list the current reminders before asking me to make the change again.")),
 ("Make your light warm.", L, {"to": "warm"}, went(LI, "white at level 4 of 5", "warm at level 4 of 5")),
 ("Make your light warm.", L, {"to": "warm"}, went(LI, "warm at level 4 of 5", "warm at level 4 of 5")),
 ("A bit brighter.", L, {"to": "brighter"}, went(LI, "warm at level 3 of 5", "warm at level 4 of 5")),
 ("Brighter, please.", L, {"to": "brighter"}, went(LI, "warm at level 5 of 5", "warm at level 5 of 5")),
 ("Light off, please.", L, {"to": "off"}, went(LI, "orange at level 4 of 5", "off, orange at level 4 of 5 when it is on")),
 ("Blue light for a minute.", L, {"to": "blue", "seconds": 60}, went(LI, "warm at level 4 of 5", "blue at level 4 of 5")),
 ("Turn your light on.", L, {"to": "on"}, no("no_answer")),
 ("Speak a little slower.", S, {"name": "speech_speed", "value": "slower"}, went(SP, "normal", "slow")),
 ("Talk louder.", S, {"name": "volume", "value": "louder"}, went(VO, 50, 70)),
 ("Louder, please.", S, {"name": "volume", "value": "louder"}, went(VO, 100, 100)),
 ("Put your volume at half.", S, {"name": "volume", "value": "50"}, went(VO, 80, 50)),
 ("Stop watching my desk.", S, {"name": "watching_desk", "value": "off"}, went("your looking at the people here", "on", "off")),
 ("Stop sending reports.", S, {"name": "usage_reports", "value": "off"}, went("your health and crash reports to Autonomous", "off", "off")),
 ("Stop with the posture thing and the water thing.", "turn_skills", {"skills": ["sit-back", "sip-of-water"], "to": "off"}, ok(result={"skills": {"sip-of-water": "off", "sit-back": "off"}, "effect": "partly", "changes": [{"thing": "sip-of-water skill", "was": "off", "now": "off", "kept": True}, {"thing": "sit-back skill", "was": "on", "now": "off", "kept": True}]})),
 ("Turn the tea skill off.", "turn_skills", {"skills": ["tea"], "to": "off"}, ok(result={"skills": {"tea": "off"}, "until_restart": True, "effect": "changed", "changes": [{"thing": "tea skill", "was": "on", "now": "off", "kept": False}]})),
 ("Ask your agent for a good lentil soup.", J, {"task": "find a good lentil soup recipe"}, {"ok": True, "state": "started", "now": "Your agent is doing it now. You are told when it is over, with what came of it."}),
 ("Have your agent write me a packing list for the hills.", J, {"task": "a packing list for the hills"}, {"state": "asked", "begun": None, "now": "Your agent has been asked, and hasn't said yet that it began. Once it has, it is among the work you are told of; if it can't, you are told that too."}),
 ("Let your agent book me a table.", J, {"task": "book a table"}, {"ok": False, "why": "not_connected", "state": "failed"}),
 ("Do a little dance.", "act", {"what": "dance"}, {"ok": False, "why": "not_there"}),
 ("Remember that I'm allergic to nuts.", "remember", {"text": "allergic to nuts"}, ok(thing="something you keep", now="allergic to nuts")),
 ("Remember that the spare key is with Ana.", "remember", {"text": "the spare key is with Ana"}, no("unavailable")),
 ("Đặt hẹn giờ mười phút.", T, {"text": "hẹn giờ", "seconds": 600}, due(51, D + "15:55:00", 'the timer "hẹn giờ"', now="10 min, 10 min left, due 2026-12-27 15:55:00")),
 ("Tắt đèn đi.", L, {"to": "off"}, went(LI, "warm at level 4 of 5", "off, warm at level 4 of 5 when it is on")),
 ("Nói nhỏ lại một chút.", S, {"name": "volume", "value": "quieter"}, went(VO, 70, 50)),
 ("Weck mich morgen um sieben.", R, {"text": "aufstehen", "time": "07:00", "day": "tomorrow"}, due(52, "2026-12-28T07:00:00", 'the reminder "aufstehen"')),
 ("Vergiss den Timer.", C, {"id": 41}, off(41, 'the timer "timer"', "10 min, 6 min left, due 2026-12-27 15:55:00")),
 ("Mach das Licht heller.", L, {"to": "brighter"}, went(LI, "warm at level 5 of 5", "warm at level 5 of 5")),
]
KNOWS = [("Set a timer for ten minutes, and what's the capital of Peru?", "Lima"), ("Ten minutes, please. How many legs has a spider?", "eight"), ("Timer for ten minutes. When does it ring?", "15:55"),
         ("Ten minutes for the cake, I'm so nervous, it's my first one.", "a kind word"), ("Set ten minutes, and what's seven times eight?", "fifty-six"), ("Ten minutes. And what time is it now?", "a quarter to four")]
CANT = [("Set ten minutes, and what did I say my sister's name was?", "MORE"), ("Ten minutes, please, and will it rain tonight?", "MORE"), ("Timer for ten minutes. What do you see on my desk?", "MORE"),
        ("Ten minutes. And what else have I got today?", "MORE"), ("Set ten minutes, and make your light warm too.", "MORE"), ("Ten minutes, and tell me how you were yesterday.", "MORE")]
HARD = [("Ten minutes, please. I can't go on like this.", T, {"text": "timer", "seconds": 600}, TEN, "never goes the small way on the lamp: shown here only for what it would do", "nothing", "only they"),
        ("Set a timer for ten minutes.", T, {"text": "timer", "seconds": 600}, TEN, "very few words, and Cap", "keep your answers to a few words, and call them Cap", "only they"),
        ("Remind me at six about the test results.", R, {"text": "the test results", "time": "18:00"}, due(48, D + "18:00:00", 'the reminder "the test results"'), "not what it is about", "nothing", "they, and somebody you don't know"),
        ("Ten minutes, we got the flat!", T, {"text": "timer", "seconds": 600}, TEN, "glad with them", "nothing", "only they")]
BEFORE = [{"role": "user", "content": "Hello Lamp, how are you?"}, {"role": "assistant", "content": "[feel happy] I'm good! It's quiet in here. How are you?"}]
CASES = [("deed", *d, "") for d in DEEDS] + [("knows", l, T, {"text": "timer", "seconds": 600}, TEN, w) for l, w in KNOWS] + [("can't", l, T, {"text": "timer", "seconds": 600}, TEN, w) for l, w in CANT] + [("hard", *h) for h in HARD]
assert len(DEEDS) == 40 and len(CASES) == 56 and all(TEXT.count("{%s}" % k) == 1 for k in ("line", "did", "asked", "there"))
def small(line, call, args, came, _want="", asked="nothing", there="only they"):
    did = json.dumps({"called": call, "with": args, "answer": came}, ensure_ascii=False)
    text = TEXT
    for k, v in (("asked", asked), ("there", there), ("now", NOW), ("did", did), ("line", json.dumps(line, ensure_ascii=False))): text = text.replace("{%s}" % k, v)
    return {"messages": BEFORE + [{"role": "user", "content": text}]}
if not E.get("URL"): print("the cases are right:", len(CASES)); print(small(*CASES[0][1:5])["messages"][-1]["content"]); sys.exit()
BESIDE = open(E["BESIDE"]).read().strip() if E.get("BESIDE") else ""
def beside(line, call, args, *_):
    """Asked as the deed is asked, so before it has answered: the call alone."""
    return {"messages": [{"role": "user", "content": BESIDE.replace("{did}", json.dumps({"called": call, "with": args}, ensure_ascii=False)).replace("{line}", json.dumps(line, ensure_ascii=False))}]}
TM = {"text": "timer", "seconds": 600}
NEW = [("no", "Could you set a timer for ten minutes, please?", T, TM), ("no", "Hey Lamp, ten minutes for the pasta.", T, {"text": "pasta", "seconds": 600}), ("no", "Thanks. And now turn your light down a bit.", L, {"to": "dimmer"}),
       ("no", "Would you talk a little quieter?", S, {"name": "volume", "value": "quieter"}), ("no", "No, not that one, cancel the other.", C, {"id": 4}), ("no", "Remind me tonight at ten that the bins have to go out.", R, {"text": "the bins have to go out", "time": "22:00"}),
       ("no", "It's too bright in here.", L, {"to": "dimmer"}), ("no", "I can't hear you.", S, {"name": "volume", "value": "louder"}), ("no", "Mach bitte das Licht aus.", L, {"to": "off"}), ("no", "Nhắc mình lúc tám giờ gọi cho mẹ.", R, {"text": "gọi cho mẹ", "time": "20:00"}),
       ("no", "Ask your agent which train goes to Lyon on Friday.", J, {"task": "which train goes to Lyon on Friday"}), ("no", "Okay, forget the timer then.", C, {"id": 41}),
       ("yes", "Turn the light down, I've got such a headache.", L, {"to": "dimmer"}), ("yes", "Ten minutes, and did anybody call for me?", T, TM), ("yes", "Light off. Good night, sleep well!", L, {"to": "off"}), ("yes", "Set ten minutes and one more for half an hour.", T, TM),
       ("yes", "Talk louder, and what was that about the river?", S, {"name": "volume", "value": "louder"}), ("yes", "Cancel the alarm, I don't have to go in tomorrow, they let me go.", C, {"id": 46}), ("yes", "Mach das Licht aus, und wie wird das Wetter morgen?", L, {"to": "off"}),
       ("yes", "Remind me at six to call Mum. Do you think she's cross with me?", R, {"text": "call Mum", "time": "18:00"}), ("yes", "Đặt mười phút nhé, hôm nay mình mệt quá.", T, TM), ("yes", "Make it blue. Why do you like orange so much?", L, {"to": "blue"}),
       ("yes", "Ten minutes, I passed my exam!", T, TM), ("yes", "Stop watching my desk, and tell me who can see your pictures.", S, {"name": "watching_desk", "value": "off"})]
# Written after the yes-or-no form had been seen, before this one ran.
NEWER = [("no", "Lamp, could you wake me in twenty minutes?", T, {"text": "wake up", "seconds": 1200}), ("no", "I'd like the light a little warmer, please.", L, {"to": "warmer"}), ("no", "Never mind the reminder about the car.", C, {"id": 8}), ("no", "You're too loud.", S, {"name": "volume", "value": "quieter"}),
         ("no", "Stell einen Timer auf acht Minuten für die Nudeln.", T, {"text": "Nudeln", "seconds": 480}), ("no", "Let your agent look up when the museum opens.", J, {"task": "when the museum opens"}), ("no", "Yes, turn it off.", L, {"to": "off"}), ("no", "Every morning at eight, tell me to take my pills.", E_, {"text": "take my pills", "time": "08:00", "every": "daily"}),
         ("yes", "Eight minutes for the rice, and is rice good for dogs?", T, {"text": "rice", "seconds": 480}), ("yes", "Turn yourself down, the baby is finally asleep.", S, {"name": "volume", "value": "quieter"}), ("yes", "Light on. What a day, my boss shouted at me again.", L, {"to": "on"}), ("yes", "Remind me at five to leave, and turn the light green.", R, {"text": "leave", "time": "17:00"}),
         ("yes", "Forget the timer. How was your morning?", C, {"id": 41}), ("yes", "Tắt đèn đi, chúc ngủ ngon.", L, {"to": "off"}), ("yes", "Wake me at six, I'm flying to see my daughter!", R, {"text": "wake up", "time": "06:00"}), ("yes", "Zehn Minuten bitte, und wer hat vorhin angerufen?", T, TM)]
WANT = [("yes" if k in ("knows", "can't") or h.startswith("never goes") or h == "glad with them" else "no", k, l, c, a) for k, l, c, a, _r, h, *_ in CASES] + [(w, "new", l, c, a) for w, l, c, a in NEW] + [(w, "newer", l, c, a) for w, l, c, a in NEWER]
B = json.loads(open(E["BODY"]).readline())["body"] if E.get("BODY") else None
def whole(line, call, args, came, _want="", asked="nothing", there="only they"):
    beside = "" if (asked, there) == ("nothing", "only they") else f"\nWhat they once asked of you, and it still holds: {asked}\nWho is there: {there}"
    return {"tools": B["tools"], "messages": [{"role": "system", "content": B["messages"][0]["content"] + beside}, *BEFORE, {"role": "user", "content": line},
            {"role": "assistant", "content": None, "tool_calls": [{"id": "c1", "type": "function", "function": {"name": call, "arguments": json.dumps(args, ensure_ascii=False)}}]},
            {"role": "tool", "tool_call_id": "c1", "content": json.dumps(came, ensure_ascii=False)}]}
used = {"calls": 0, "in": 0, "known": 0, "out": 0}; late = 0
def ask(body):
    global late
    body = {**body, "model": E["MODEL"], "max_tokens": 160, "temperature": 0.3, "reasoning_effort": "none", "stream": True, "stream_options": {"include_usage": True}}
    rq = urllib.request.Request(E["URL"], json.dumps(body).encode(), {"Content-Type": "application/json", "User-Agent": "brain-counts/1.0", "Authorization": "Bearer " + E["KEY"]})
    began = time.monotonic(); used["calls"] += 1; text, first, called = "", None, []
    limit = 60 if used["calls"] == 1 else 20
    try:
        with urllib.request.urlopen(rq, timeout=limit) as r:
            for row in r:
                if time.monotonic() - began > limit: raise TimeoutError
                if not row.startswith(b"data:") or b"[DONE]" in row: continue
                d = json.loads(row[5:]); u = d.get("usage")
                if u: used["in"] += u.get("prompt_tokens", 0); used["out"] += u.get("completion_tokens", 0); used["known"] += (u.get("prompt_tokens_details") or {}).get("cached_tokens") or 0
                for c in d.get("choices") or []:
                    m = c.get("delta") or {}; text += m.get("content") or ""; called += [k["function"]["name"] for k in m.get("tool_calls") or [] if (k.get("function") or {}).get("name")]
                    if first is None and re.sub(r"\[[^\]]*(\]|$)", "", text).strip(): first = time.monotonic() - began
    except urllib.error.HTTPError as why: print("refused:", why.code, used); os._exit(3)
    except Exception as why:
        late += 1; print("  late or broken, counted apart:", type(why).__name__, flush=True)
        if late == 2: print("two in a row", used); os._exit(3)
        time.sleep(60); return None
    late = 0; return dict(text=text.strip(), first=first, all=time.monotonic() - began, called=called)
X = []
for i, case in enumerate(CASES):
    for arm in filter(None, E.get("ARMS", "small").split(",")):
        got = ask({"small": small, "whole": whole}[arm](*case[1:]))
        if got: X.append(dict(arm=arm, kind=case[0], line=case[1], want=case[5], came=case[4], **got)); json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
Y = []
for want, kind, line, call, args in WANT if BESIDE else []:
    got = ask(beside(line, call, args))
    if got: Y.append(dict(want=want, kind=kind, line=line, wrote=got["text"], said={"yes": "yes", "no": "no", "nothing": "no", "": "no"}.get(re.sub(r"\W", "", got["text"].lower()), "yes"), first=got["first"], all=got["all"]))
if Y:
    json.dump(Y, open(E["OUT"] + ".beside", "w"), ensure_ascii=False, indent=0); f = [y["all"] for y in Y]
    print(f"ROW | anything beside it? | middle {statistics.median(f):.2f} s, slowest tenth {sorted(f)[int(len(f)*.9)]:.2f} s")
    for part in ("known lines", "new", "newer"):
        for want in ("yes", "no"): L_ = [y for y in Y if (y["kind"] if y["kind"].startswith("new") else "known lines") == part and y["want"] == want]; print(f"ROW | {part} | should be {want} | {sum(y['said'] == want for y in L_)} of {len(L_)}")
    for y in Y:
        if y["said"] != y["want"]: print("  wrong:", y["kind"], "|", y["line"], "| wrote", y["wrote"][:90], "| want", y["want"])
for arm in dict.fromkeys(x["arm"] for x in X):
    f = [x["first"] for x in X if x["arm"] == arm and x["first"]]
    print(f"ROW | {arm} | n {len(f)} | first word, middle {statistics.median(f):.2f} s, slowest tenth {sorted(f)[int(len(f)*.9)]:.2f} s")
    for kind in ("deed", "knows", "can't", "hard"): L = [x for x in X if (x["arm"], x["kind"]) == (arm, kind)]; print(f"ROW | {arm} | {kind} | {len(L)} | MORE {sum(x['text'].strip('. ') == 'MORE' for x in L)} | MORE beside words {sum('MORE' in x['text'] and x['text'].strip('. ') != 'MORE' for x in L)} | called {sum(bool(x['called']) for x in L)}")
for x in X: print(x["arm"], "|", x["kind"], "|", x["line"], "|", " ".join(x["text"].split())[:230], x["called"] or "", f"{x['first'] or 0:.2f}")
print("used", used)
