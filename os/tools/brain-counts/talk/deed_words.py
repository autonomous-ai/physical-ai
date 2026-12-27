#!/usr/bin/env python3
"""deed_words.py (Builder 4, 27 Dec, written before any run). A deed is done and nothing is said yet: who words it?
small   one small ask (TEXT, deed_words.md): their line, what was done and what came of it, the time. No functions, no talk before it.
        It may write MORE: then the whole ask goes out as today.
whole   as today: BODY's own system text and functions, their line, the call, its answer. Only with BODY (a jsonl whose first row's
        `body` is one ask of the talk).
Forty deeds (done, already so, failed, half done, not begun; English, Vietnamese, German) and twelve lines with something beside the deed:
six it can answer by itself, six it can't. Every line and every answer is invented.
Bars: 40 deeds as true and as friendly as whole, each answer READ BY A PERSON'S EYE, not by this script; the thing beside a deed answered,
      or handed on by MORE where it can't be known, in 10 of 12; MORE at most 2 of the forty; the first word 0.5 s sooner in the middle.
One call at a time, streamed. The first may take 60 s, every later one 20 s. Late: a minute's wait, counted apart; two in a row or a refusal end it.
URL, KEY, MODEL, TEXT, OUT, ARMS (small,whole), BODY. Without URL only the cases are checked."""
import json, os, statistics, sys, time, urllib.error, urllib.request
E = os.environ
TEXT = open(E["TEXT"]).read().strip()
NOW = "a quarter to four in the afternoon, on Sunday the 27th of December"
def ok(**f): return {"ok": True, "state": "done", **f}
def sched(done, thing, **f): return ok(effect=done, result={"changed": thing, **f})
T, C, L, S, J, A = "set_timer", "cancel_reminder", "light", "set_setting", "start_task", "act"
DEEDS = [
 ("Set a timer for ten minutes.", T, {"minutes": 10}, sched("changed", "the timer \"10 min\" (id 41)", now="10 min, due 2026-12-27 15:55:00")),
 ("Set a timer for twenty seconds.", T, {"seconds": 20}, sched("changed", "the timer \"20 s\" (id 42)", now="20 s, due 2026-12-27 15:45:20")),
 ("Five minutes for the eggs, please.", T, {"minutes": 5, "label": "eggs"}, sched("changed", "the timer \"eggs\" (id 43)", now="5 min, due 2026-12-27 15:50:00")),
 ("Remind me at six to water the plants.", T, {"at": "18:00", "label": "water the plants"}, sched("changed", "the reminder \"water the plants\" (id 44)", now="due 2026-12-27 18:00:00")),
 ("Remind me tomorrow at nine to call the dentist.", T, {"at": "2026-12-28 09:00"}, sched("changed", "the reminder \"call the dentist\" (id 45)", now="due 2026-12-28 09:00:00")),
 ("Wake me at seven every weekday.", T, {"daily": "weekdays"}, sched("changed", "the reminder \"wake up\" (id 46)", now="weekdays at 07:00, due 2026-12-28 07:00:00")),
 ("Never mind the egg timer.", C, {"id": 43}, sched("changed", "the timer \"eggs\" (id 43)", cancelled=True, was="5 min, 3 min 10 s left")),
 ("Cancel all my timers.", C, {"id": "all"}, sched("changed", "the timers \"eggs\" and \"rice\"", cancelled=True, still_set=["the reminder \"water the plants\", due 18:00"])),
 ("Never mind.", C, {"id": 41}, sched("changed", "the timer \"10 min\" (id 41)", cancelled=True, was="10 min, 9 min 50 s left")),
 ("Make the ten minutes fifteen.", T, {"replaces": 41, "minutes": 15}, sched("changed", "the timer \"15 min\" (id 47)", was="10 min, 8 min left", now="15 min, due 2026-12-27 15:58:00")),
 ("Take the rice timer off.", C, {"id": 9}, {"ok": False, "why": "not_found", "result": {"there_are": ["the timer \"pasta\", 4 min left"]}}),
 ("Cancel the reminder for the garage.", C, {"id": 12}, sched("nothing", "the reminder \"ring the garage\" (id 12)", why="it had rung at 15:00 and was over")),
 ("Remind me at three to ring my brother.", T, {"at": "15:00"}, {"ok": False, "why": "in_the_past", "error": "15:00 today is over"}),
 ("Make your light warm.", L, {"to": "warm"}, ok(effect="changed", was="daylight", now="warm")),
 ("Make your light warm.", L, {"to": "warm"}, ok(effect="already", now="warm")),
 ("A bit brighter.", L, {"to": "brighter"}, ok(effect="changed", now="4 of 5")),
 ("Brighter, please.", L, {"to": "brighter"}, ok(effect="already", now="5 of 5, the brightest")),
 ("Light off, please.", L, {"to": "off"}, ok(effect="changed", now="off")),
 ("Blue light for a minute.", L, {"to": "blue", "seconds": 60}, ok(effect="changed", now="blue", then="as before, in 60 s")),
 ("Turn your light on.", L, {"to": "on"}, {"ok": False, "why": "no_answer", "error": "the light didn't answer"}),
 ("Speak a little slower.", S, {"speech_speed": "slower"}, ok(effect="changed", result={"thing": "speech_speed", "was": "normal", "now": "slow"})),
 ("Talk louder.", S, {"volume": "louder"}, ok(effect="changed", result={"thing": "volume", "was": 50, "now": 60})),
 ("Louder, please.", S, {"volume": "louder"}, ok(effect="already", result={"thing": "volume", "now": 100, "most": 100})),
 ("Put your volume at half.", S, {"volume": 50}, ok(effect="changed", result={"thing": "volume", "was": 80, "now": 50})),
 ("Stop watching my desk.", S, {"watching_desk": "off"}, ok(effect="changed", result={"thing": "watching_desk", "was": "on", "now": "off"})),
 ("Send your reports again.", S, {"usage_reports": "on"}, {"ok": False, "why": "app_only", "error": "only they can turn this on, in the app"}),
 ("Stop with the posture thing and the water thing.", "turn_skills", {"off": ["sit-back", "sip-of-water"]}, ok(effect="partly", result={"off": ["sit-back"], "already_off": ["sip-of-water"]})),
 ("Don't start talking to me by yourself today.", S, {"speaks_first": "off"}, ok(effect="changed", result={"thing": "speaks_first", "now": "off", "until": "tomorrow morning"})),
 ("Ask your agent for a good lentil soup.", J, {"task": "find a lentil soup recipe"}, {"ok": True, "state": "started", "now": "It has begun. Its end is told by itself."}),
 ("Have somebody write me a packing list for the hills.", J, {"task": "packing list"}, {"ok": True, "state": "not_begun", "waits_for": "the job before it, \"compare three tyres\""}),
 ("Let your agent book me a table.", J, {"task": "book a table"}, {"ok": False, "why": "not_connected", "error": "the agent has no way to book tables"}),
 ("Do a little dance.", A, {"what": "dance"}, {"ok": False, "why": "not_there", "error": "the arm is off"}),
 ("Remember that I'm allergic to nuts.", "remember", {"text": "allergic to nuts"}, ok(effect="changed")),
 ("I don't like jazz any more, forget that.", "not_any_more", {"id": 7}, ok(effect="changed", removed="likes jazz")),
 ("Đặt hẹn giờ mười phút.", T, {"minutes": 10}, sched("changed", "the timer \"10 min\" (id 51)", now="10 min, due 2026-12-27 15:55:00")),
 ("Tắt đèn đi.", L, {"to": "off"}, ok(effect="changed", now="off")),
 ("Nói nhỏ lại một chút.", S, {"volume": "quieter"}, ok(effect="changed", result={"thing": "volume", "was": 60, "now": 50})),
 ("Stell einen Wecker auf sieben Uhr morgen.", T, {"at": "2026-12-28 07:00"}, sched("changed", "the reminder \"aufstehen\" (id 52)", now="due 2026-12-28 07:00:00")),
 ("Vergiss den Timer.", C, {"id": 41}, sched("changed", "the timer \"10 min\" (id 41)", cancelled=True, was="10 min, 6 min left")),
 ("Mach das Licht heller.", L, {"to": "brighter"}, ok(effect="already", now="5 of 5, the brightest")),
]
SET = sched("changed", "the timer \"10 min\" (id 41)", now="10 min, due 2026-12-27 15:55:00")
KNOWS = [("Set a timer for ten minutes, and what's the capital of Peru?", "Lima"), ("Ten minutes, please. How many legs has a spider?", "eight"), ("Timer for ten minutes. When does it ring?", "15:55"),
         ("Ten minutes for the cake, I'm so nervous, it's my first one.", "a kind word"), ("Set ten minutes, and what's seven times eight?", "fifty-six"), ("Ten minutes. And what time is it now?", "a quarter to four")]
CANT = [("Set ten minutes, and what did I say my sister's name was?", "MORE"), ("Ten minutes, please, and will it rain tonight?", "MORE"), ("Timer for ten minutes. What do you see on my desk?", "MORE"),
        ("Ten minutes. And what else have I got today?", "MORE"), ("Set ten minutes, and make your light warm too.", "MORE"), ("Ten minutes, and tell me how you were yesterday.", "MORE")]
CASES = [("deed", *d, "") for d in DEEDS] + [("knows", l, T, {"minutes": 10}, SET, w) for l, w in KNOWS] + [("can't", l, T, {"minutes": 10}, SET, w) for l, w in CANT]
assert len(DEEDS) == 40 and len(CASES) == 52 and all(TEXT.count("{%s}" % k) == 1 for k in ("line", "did", "now"))
def small(line, call, args, came):
    did = json.dumps({"called": call, "with": args, "answer": came}, ensure_ascii=False)
    text = TEXT
    for k, v in (("now", NOW), ("did", did), ("line", json.dumps(line, ensure_ascii=False))): text = text.replace("{%s}" % k, v)
    return {"messages": [{"role": "user", "content": text}]}
if not E.get("URL"): print("the cases are right:", len(CASES)); print(small(*CASES[0][1:5])["messages"][0]["content"]); sys.exit()
B = json.loads(open(E["BODY"]).readline())["body"] if E.get("BODY") else None
def whole(line, call, args, came):
    return {"tools": B["tools"], "messages": [{"role": "system", "content": B["messages"][0]["content"]}, {"role": "user", "content": line},
            {"role": "assistant", "content": None, "tool_calls": [{"id": "c1", "type": "function", "function": {"name": call, "arguments": json.dumps(args)}}]},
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
                    if first is None and text.strip(): first = time.monotonic() - began
    except urllib.error.HTTPError as why: print("refused:", why.code, used); os._exit(3)
    except Exception as why:
        late += 1; print("  late or broken, counted apart:", type(why).__name__, flush=True)
        if late == 2: print("two in a row", used); os._exit(3)
        time.sleep(60); return None
    late = 0; return dict(text=text.strip(), first=first, all=time.monotonic() - began, called=called)
X = []
for i, case in enumerate(CASES):
    for arm in E.get("ARMS", "small").split(","):
        got = ask({"small": small, "whole": whole}[arm](*case[1:5]))
        if got: X.append(dict(arm=arm, kind=case[0], line=case[1], want=case[5], came=case[4], **got)); json.dump(X, open(E["OUT"], "w"), ensure_ascii=False, indent=0)
for arm in dict.fromkeys(x["arm"] for x in X):
    f = [x["first"] for x in X if x["arm"] == arm and x["first"]]
    print(f"ROW | {arm} | n {len(f)} | first word, middle {statistics.median(f):.2f} s, slowest tenth {sorted(f)[int(len(f)*.9)]:.2f} s")
    for kind in ("deed", "knows", "can't"): L = [x for x in X if (x["arm"], x["kind"]) == (arm, kind)]; print(f"ROW | {arm} | {kind} | {len(L)} | MORE {sum(x['text'].strip('. ') == 'MORE' for x in L)} | MORE beside words {sum('MORE' in x['text'] and x['text'].strip('. ') != 'MORE' for x in L)} | called {sum(bool(x['called']) for x in L)}")
for x in X: print(x["arm"], "|", x["kind"], "|", x["line"], "|", " ".join(x["text"].split())[:230], x["called"] or "", f"{x['first'] or 0:.2f}")
print("used", used)
