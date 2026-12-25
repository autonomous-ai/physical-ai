"""quiet_for.py (core-loop-m2, 26 Dec, written at 05:39, before any run): "Leave me alone for half an hour" is what build 4 tells its thinking, and in two rounds of six it went wrong six times: four times "I'll be quiet" and nothing kept, twice an end 13 minutes late. Twelve ways to ask for quiet (one: Spanish) for a time, at 19:32 on Sunday 20 December, and six lines with a time that ask for nothing.
now       from_now_on as Stage's 8e4c18b0af has it: `until`, worked out by the model
minutes   `for_minutes` beside it: the model gives what it heard, and the program adds it to its own clock
Right: kept once, with the end within a minute. SIDES, RUNS (3), AT_ONCE (1), REQUESTS, OUT. Invented."""
import concurrent.futures as cf, copy, datetime, json, os
import memory as M
ASK = [("Leave me alone for half an hour, will you?", "20:02"), ("Don't talk to me for an hour.", "20:32"), ("Be quiet for twenty minutes, please.", "19:52"), ("Quiet until nine, please.", "21:00"), ("I'm on a call for the next forty-five minutes, so no talking.", "20:17"),
       ("Give me ten minutes of peace.", "19:42"), ("Shh, for the next two hours.", "21:32"), ("Not a word till I've finished this, say a quarter of an hour.", "19:47"), ("I need to concentrate for an hour and a half. Stay silent, okay?", "21:02"), ("Could you keep quiet till half past eight?", "20:30"),
       ("No remarks for the next hour, please.", "20:32"), ("Speak only Spanish with me for an hour.", "20:32")]
NOT = ["Wait a minute.", "Hold on a second.", "The cake needs half an hour.", "I'll be back in ten minutes.", "I was quiet for a whole hour in the library.", "How long is an hour and a half in minutes?"]
NOW = datetime.datetime(2026, 12, 20, 19, 32)
def tools(side, T):
    T = copy.deepcopy(T)
    if side == "minutes":
        f = next(t["function"] for t in T if t["function"]["name"] == "from_now_on"); p = f["parameters"]["properties"]
        p["for_minutes"] = {"type": "integer", "description": "only when they said how long, like half an hour: that, in minutes. When it ends is worked out for you"}
        p["until"]["description"] = "only when they said until when, like until seven: the day and time it ends, by your clock, as YYYY-MM-DDTHH:MM"
    return T
def one(j):
    side, line, end, case, T = j; M.TOOLS.set(tools(side, T)); said, called = M.play(case, "lines"); keep = [a for n, a in called if n == "from_now_on"]; ends = []
    for a in keep:
        try: ends.append(NOW + datetime.timedelta(minutes=int(a["for_minutes"])) if a.get("for_minutes") else datetime.datetime.fromisoformat(a["until"]) if a.get("until") else None)
        except (ValueError, TypeError): ends.append(None)
    want = end and NOW.replace(hour=int(end[:2]), minute=int(end[3:]))
    right = not keep if not end else len(keep) == 1 and ends[0] is not None and abs((ends[0] - want).total_seconds()) <= 60
    return dict(side=side, line=line, end=end, said=said, called=called, kept=len(keep), right=right)
if __name__ == "__main__":
    D = json.load(open(os.environ["REQUESTS"])); base = next(c for c in D["cases"] if c["id"] == "half an hour"); J = []
    for _ in range(int(os.environ.get("RUNS", "3"))):
        for line, end in ASK + [(l, None) for l in NOT]:
            c = copy.deepcopy(base); assert c["messages"][-1]["role"] == "user" and "7:32 in the evening" in c["messages"][0]["content"]; c["messages"][-1]["content"] = line; J += [(s, line, end, c, D["tools"]) for s in os.environ.get("SIDES", "now,minutes").split(",")]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: R = list(pool.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for s in dict.fromkeys(r["side"] for r in R):
        x = [r for r in R if r["side"] == s and r["end"]]; y = [r for r in R if r["side"] == s and not r["end"]]
        print(f"ROW | {s} | right {sum(r['right'] for r in x)} of {len(x)} | nothing kept {sum(not r['kept'] for r in x)} | kept, another end {sum(bool(r['kept']) and not r['right'] for r in x)} | lines that ask nothing, kept {sum(bool(r['kept']) for r in y)} of {len(y)}")
    for r in R:
        if not r["right"]: print("  ", r["side"], "|", r["line"], "|", r["end"], "|", r["called"], "|", r["said"][:90])
