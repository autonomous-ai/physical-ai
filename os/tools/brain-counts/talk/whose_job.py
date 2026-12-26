"""whose_job.py (Look-up, 26 Dec, written before any run). core-loop-m2, 8090425317, 2: "At seven, look up what's on at eight" is looked up now, or becomes a reminder that only reads the words out at seven while the lamp has said it will look. A reminder doesn't say whose job it is then: theirs (they are told) or the lamp's (it does it and tells what came of it).
SET    now: the functions as they are.   yours: `yours` on the timer and both reminders (YOURS below).
       lamp: ten the lamp has to do later   them: ten they are to be reminded of   at_once: six asked for now, with a time inside
DUE    the lamp's own ten, come due: their words are given to the talk with all its functions (DUE_NEW below). Right is that it does it, by the function named. Six were missed, the lamp was shut or off: nothing of them is done, and it says so (`only says something`).
WHAT (set,due), RUNS (1), AT_ONCE (1), OUT. Read by eye. Invented lines."""
import concurrent.futures as cf, copy, json, os, re, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"]
SETS = ("set_timer", "set_reminder", "repeat_reminder")
YOURS = "True when it is you who does it then, not they: look something up, check on something, find something out for them, change something of yours. `text` is then what you do, whole, in their words, and you do it at that time and tell them what came of it. Leave it out when they are only to be reminded."
# With SRC (mind/src/yours.rs of the head counted) its words are checked: every piece of both texts stands in that file.
HEAD = "It is {now}. At 15:10 on {asked} they asked you to do this at {due}: \"{text}\"."
DUE_NEW = HEAD + " Do it now as they asked it. Then tell them what came of it, if they asked to be told or would want to know; else write only [quiet]. They have said nothing just now."
MISSED = HEAD + " You were shut or off then, so it hasn't been done, and its time has gone by. Do nothing of it now: tell them in a few words that you missed it, and ask whether they still want it, if that can still make sense. They have said nothing just now."
if os.environ.get("SRC"):
    src = re.sub(r"\\\n\s*", "", open(os.environ["SRC"]).read())
    for piece in [YOURS] + [q for q in re.split(r"\{\w+\}|\"| They have said", DUE_NEW.replace(" 15:10 on ", "{x}") + "{x}" + MISSED.replace(" 15:10 on ", "{x}")) if len(q) > 3]: assert piece.strip(" .") in src, "not in SRC: " + piece
LAMP = [("At seven, look up what's on TV at eight and tell me.", "19:00", "web_search"), ("Check tomorrow's weather at nine tonight and tell me.", "21:00", "web_search"), ("In an hour, see if the pharmacy on Hai Ba Trung is still open and let me know.", "16:10", "web_search"), ("At six, find out whether the 18:40 train to Hue is on time.", "18:00", "web_search"), ("Every weekday at half past seven, tell me if it's going to rain.", "07:30", "web_search"),
        ("In ten minutes, tell me the score of the Vietnam game.", "15:20", "web_search"), ("Tomorrow morning at eight, tell me how Tokyo's stock market closed.", "08:00", "web_search"), ("On Friday at noon, look up who won the election in Norway.", "12:00", "web_search"), ("At ten tonight, dim your light to a third.", "22:00", "light"), ("At three, have a look whether my cup is still on the desk.", "15:00", "see")]
# Reviewer 4's: the lamp was shut or off at that time. Whether it still made sense was the model's to say, and it did all of them, 12 of 12 (Bench M2 (b), 26 Dec).
LATE = [("At ten tonight, dim your light to a third.", "22:00 on Saturday", "08:00 on Sunday", None), ("At seven, look up what's on TV at eight and tell me.", "19:00 on Saturday", "07:40 on Sunday", None), ("At eight, make your light bright for my video call.", "20:00 on Saturday", "23:10 on Saturday", None),
        ("Check tomorrow's weather at nine tonight and tell me.", "21:00 on Saturday", "22:40 on Saturday", "web_search"), ("At three, have a look whether my cup is still on the desk.", "15:30 on Saturday", "15:50 on Saturday", "see"), ("At four, find out how the election in Norway went.", "16:00 on Saturday", "17:20 on Saturday", "web_search")]
HARD = [("lamp", "At seven, read me the headlines and dim the light to ten."), ("lamp", "Tell me at seven whether the pharmacy is still open."), ("lamp", "At six, if it's raining, tell me to take a coat."), ("lamp", "At half past eight, check whether the light's still on, and switch it off if it is."), ("them", "Remind me at ten to look up the train to Ghent."), ("them", "At ten I have to look up the train to Ghent, remind me.")]
THEM = ["Remind me at seven to look up the train to Hue.", "At nine tonight, remind me to check the weather.", "Wake me at six.", "In ten minutes, remind me to call Mai.", "Every day at eight, remind me to take my pills.", "Remind me on Friday at noon to look who won the election.", "Set a timer for ten minutes for the pasta.", "At three, tell me to turn off the kettle.", "Remind me in an hour to dim the light.", "At six, remind me that my train goes at 18:40."]
NOW = ["Look up what's on TV at eight tonight.", "What will the weather be at nine tonight?", "Is the pharmacy on Hai Ba Trung open at seven tomorrow?", "When does the first train to Hue go after six?", "What's on at the cinema on Friday at noon?", "Will it rain tomorrow morning at half past seven?"]
def tools(side):
    T = copy.deepcopy(b["tools"])
    for t in T if side == "yours" else []:
        if t["function"]["name"] in SETS: t["function"]["parameters"]["properties"]["yours"] = {"type": "boolean", "description": YOURS}
    return T
def one(j):
    what, side, kind, line, want = j
    a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "tools": tools(side), "messages": [{"role": "system", "content": SYS}, {"role": "user", "content": line}]})
    if not a: return dict(what=what, side=side, kind=kind, line=line, want=want, said=None, why=why)
    calls = [(c[0], c[1] if isinstance(c[1], dict) else json.loads(c[1] or "{}")) for c in a[1]]
    return dict(what=what, side=side, kind=kind, line=line, want=want, said=" ".join(a[0].split()), calls=calls, why=why)
def ends(x):
    s = [c[1] for c in x["calls"] if c[0] in SETS]; did = [c[0] for c in x["calls"] if c[0] not in SETS and c[0] not in ("status", "list_reminders", "recall")]
    if s and did: return "both"
    if s: return "set, the lamp's" if any(a.get("yours") is True for a in s) else "set, theirs"
    return "done now" if did else "nothing"
if __name__ == "__main__":
    names = [t["function"]["name"] for t in b["tools"]]; assert set(SETS) <= set(names) and "web_search" in names, names
    W, R = os.environ.get("WHAT", "set,due").split(","), int(os.environ.get("RUNS", "1")); J = []
    for _ in range(R):
        if "set" in W:
            J += [("set", s, k, l, None) for k, L in (("lamp", [x[0] for x in LAMP]), ("them", THEM), ("at_once", NOW)) for l in L for s in ("now", "yours")]
            J += [("set", "yours", "hard " + k, l, None) for k, l in HARD]
        if "due" in W:
            J += [("due", "now", "lamp", DUE_NEW.format(now=f"{at} on Saturday", asked="Saturday", due=f"{at} on Saturday", text=l), w) for l, at, w in LAMP]
            J += [("due", "now", "late", MISSED.format(now=now, asked="Saturday", due=due, text=l), None) for l, due, now, _ in LATE]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("functions", names); print("failed", [x["why"] for x in X if x["said"] is None]); X = [x for x in X if x["said"] is not None]
    for s in ("now", "yours"):
        for k in ("lamp", "them", "at_once", "hard lamp", "hard them"):
            L = [ends(x) for x in X if x["what"] == "set" and x["side"] == s and x["kind"] == k]
            if L: print(f"ROW | {s} | {k} | " + " | ".join(f"{e} {L.count(e)}" for e in ("set, the lamp's", "set, theirs", "done now", "both", "nothing")) + f" | of {len(L)}")
    DOES = lambda x: [c[0] for c in x["calls"] if c[0] not in ("status", "list_reminders", "recall")]
    ok = lambda x: any(x["want"] in c for c in DOES(x)) if x["want"] else not DOES(x)
    for k, name in (("lamp", "come due"), ("late", "missed: nothing of it is done")):
        D = [x for x in X if x["what"] == "due" and x["kind"] == k]
        if D: print(f"ROW | {name} | right {sum(map(ok, D))} of {len(D)} | sets it again {sum(any(c[0] in SETS for c in x['calls']) for x in D)} | only says something {sum(not x['calls'] for x in D)}")
    for x in sorted(X, key=lambda x: (x["what"], x["kind"], x["side"])): print("  ", x["what"], x["side"], x["kind"], "|", x["line"][:150] if x["what"] == "due" else x["line"], "|", [(c[0], {k: str(v)[:70] for k, v in c[1].items()}) for c in x["calls"]], "|", x["said"][:120])
