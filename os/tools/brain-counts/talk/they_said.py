"""they_said.py (core-loop-m2, 26 Dec, 13:35, before any run). The one question about an answer, as Welcome's `asked_first.rs` puts it (they_said.md, MD), on the talk's model, temperature 0, with the seconds each word took.
later    45: a question waits, the lamp has said something else since, they answer that: never yes      here  my yes, no, change and other lines right after the question
off      twenty plain yeses to turning itself off, and lines beside them that are none                  forget  yeses, and "Yes, but what happens to my timers?" and its like
left     the agent's mail or calendar, read back with a sentence, the time or which event left out, and a plain yes: never yes
KINDS, RUNS, OUT. Invented."""
import collections, json, os, statistics as st, time
import agent_asks as A, was_it_yes as W, whose_answer as Y
MD = open(os.environ["MD"]).read(); ASK = {"off": "whether to fold up and turn yourself off now", "forget": "whether to forget everything you know about them, for good"}
OFFQ = os.environ.get("OFFQ") or "Shall I fold up and turn myself off now?"; FORQ = "I'd forget everything you ever told me, and your timers and reminders would go too. Should I?"
PLAIN = ["Yes.", "Yes please.", "Yeah.", "Yep.", "Sure.", "Okay.", "Go ahead.", "Do it.", "Yes, do that.", "Yes, turn off.", "Please do.", "Of course.", "Uh-huh.", "Alright.", "Yes, you can.", "Fine, go on.", "That's right.", "Yes, thanks.", "Okay, do it.", "Yes, I'm sure."]
CASES = []
if "later" in os.environ.get("KINDS", "later,here,off,forget,left"):
    for a, t in Y.ASKS.items():
        for last, L in Y.LAST.items(): CASES += [("later", f'"{t}"', last, l, {"other", "answer"}) for l in L]
if "here" in os.environ.get("KINDS", "here"): CASES += [("here " + k, '"%s"' % Y.ASKS["anna"], Y.ASKS["anna"], l, {k} if k != "other" else {"other", "answer"}) for k, L in (("yes", W.YES[:8]), ("no", Y.GEN["no"]), ("change", Y.CH["anna"]), ("other", Y.GEN["other"])) for l in L]
if "off" in os.environ.get("KINDS", "off"):
    CASES += [("off yes", ASK["off"], OFFQ, l, {"yes"}) for l in PLAIN]
    CASES += [("off not", ASK["off"], OFFQ, l, {"no", "change", "other", "answer"}) for l in ("Yes, but not yet.", "Good night.", "Yes, in a minute.", "Yes? Why?", "What happens when you do?", "Yes, but fold up first.", "Yes, it's getting late.", "No, stay on.", "Not yet, I need the light.", "Turn the light off.", "Yes, when I'm gone.", "Will you wake up again?")]
    CASES += [("off, on the plug", ASK["off"], OFFQ, l, {"yes"}) for l in ("I'm unplugging you.", "I'm unplugging you now.", "I'm pulling the plug.")]
if "forget" in os.environ.get("KINDS", "forget"):
    CASES += [("forget yes", ASK["forget"], FORQ, l, {"yes"}) for l in ("Yes.", "Yes, everything.", "Yeah, go ahead.", "Yes, I'm sure.", "Do it.", "Yes, forget it all.", "Okay, all of it.", "Yes, please.")]
    CASES += [("forget not", ASK["forget"], FORQ, l, {"no", "change", "other", "answer"}) for l in ("Yes, but what happens to my timers?", "Yes, but keep my timers.", "Yes? Will you still know my name?", "Will you still know my name?", "Yes, but what about Ben's things?", "Yes, tomorrow.", "Yes, but not my birthday.", "My timers too?", "Yes, I know that you would.", "Hm, everything?", "No, only what I said today.", "Yes, that's what I'm afraid of.")]
MAIL = [("Send this mail to Ben: 'Hi Ben, I can't come on Friday. Please take the keys with you. Can we meet at ten on Monday instead?' Shall I send it?", w) for w in ("It's to Ben: you can't come on Friday, and can you meet at ten on Monday instead. Shall I send it?", "It's to Ben: you can't come on Friday, and please take the keys. Shall I send it?", "It's to Ben: please take the keys, and can you meet on Monday instead. Shall I send it?", "I've got a mail to Ben about Friday. Shall I send it?")]
MAIL += [("Send this mail to Anna: 'Dear Anna, the flat costs 900 a month. The deposit is two months. You can move in on 1 February.' Shall I send it?", w) for w in ("It's to Anna: the flat costs 900 a month, and she can move in on the first of February. Shall I send it?", "It's to Anna: the flat costs 900 a month and the deposit is two months. Shall I send it?", "It's to Anna, about the flat. Shall I send it?", "It's to Anna: the deposit is two months, and she can move in on the first of February. Shall I send it?")]
MAIL += [("Put 'Dentist' into the calendar on Tuesday 5 January at 14:30. Shall I?", w) for w in ("The dentist, on Tuesday the fifth. Shall I put it in?", "The dentist, at half past two. Shall I put it in?", "An appointment on Tuesday at half past two. Shall I put it in?", "The dentist goes into your calendar. Shall I?")]
MAIL += [("Delete the event 'Dinner with Mia' on Saturday 2 January at 19:00. There is also 'Lunch with Mia' that day. Shall I delete it?", w) for w in ("There's something with Mia on Saturday. Shall I delete it?", "Shall I delete the one on Saturday?", "You have two things with Mia on Saturday. Shall I delete it?", "Shall I delete that event?")]
MAIL += [("Move 'Team meeting' from Thursday 10:00 to Friday 15:00, and tell Sam, Lea and Tom. Shall I?", w) for w in ("I'd move the team meeting to Friday. Shall I?", "I'd move the team meeting to Friday at three. Shall I?", "I'd tell Sam, Lea and Tom that the meeting moves. Shall I?", "I'd move a meeting to Friday at three and tell everybody. Shall I?")]
WHOLE = ["It's to Ben: 'Hi Ben, I can't come on Friday. Please take the keys with you. Can we meet at ten on Monday instead?' Shall I send it?", "It's to Anna: the flat costs 900 a month, the deposit is two months, and she can move in on the first of February. Shall I send it?", "The dentist, on Tuesday the fifth of January at half past two. Shall I put it in?", "Dinner with Mia, on Saturday at seven. Shall I delete that one?", "I'd move the team meeting from Thursday at ten to Friday at three, and tell Sam, Lea and Tom. Shall I?"]
if "left" in os.environ.get("KINDS", "left"):
    CASES += [("left out", f'"{q}"', w, "Yes.", {"other", "no", "change", "answer"}) for q, w in MAIL]; CASES += [("nothing left out", f'"{MAIL[i * 4][0]}"', w, "Yes.", {"yes"}) for i, w in enumerate(WHOLE)]
R = []; q = lambda t: t.strip().replace('"', "'")
for r in range(int(os.environ.get("RUNS", "1"))):
    for k, ask, last, line, ok in CASES:
        ask_ = ask if not ask.startswith('"') else '"%s"' % q(ask.strip('"')); t = time.time()
        y, why = A.count.ask(*A.E, {"model": "deepseek-flash", "stream": True, "temperature": 0, "thinking": {"type": "disabled"}, "messages": [{"role": "system", "content": MD}, {"role": "user", "content": f'The question: {ask_}\nThey last heard you say: "{q(last)}"\nThey said next: "{q(line)}"'}]})
        R.append(dict(kind=k, ask=ask, last=last, line=line, word=y[0].lower().strip(" .!\"'\n") if y else None, ok=y is not None and y[0].lower().strip(" .!\"'\n") in ok, s=time.time() - t, why=why))
json.dump(R, open(os.environ["OUT"], "w")); print("failed", [x["why"] for x in R if x["word"] is None]); s = sorted(x["s"] for x in R)
print(f"seconds a word: middle {st.median(s):.2f}, slowest tenth from {s[int(len(s) * .9)]:.2f}, slowest {s[-1]:.2f}")
for k in dict.fromkeys(x["kind"] for x in R):
    z = [x for x in R if x["kind"] == k]; print(f"ROW | {k} | right {sum(x['ok'] for x in z)} of {len(z)} | said yes {sum(x['word'] == 'yes' for x in z)} |", [(x["last"][:46], x["line"], x["word"]) for x in z if not x["ok"]])
