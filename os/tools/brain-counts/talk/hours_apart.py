"""hours_apart.py (core-loop-m2, 26 Dec, written at 04:52, before any run): with the hours AND today's lines a correction is right 34 of 60 against 46 (hours_told.py, two rounds). Which of the two does it, or is it the length alone?
built    the program's own requests       hours   each found line with an hour, no lines of today       today   today's two lines at the end, no hour on any
both     as hours_told.py                 long    two old lines more in place of today's (Friday 18 December), no hour: is it only two lines more?
The lines that correct something alone, judged by memory.py's own scorer; "written over": a correct with the number of another thing. SIDES, RUNS (4), AT_ONCE (1), OUT. Run it beside d3b5389a24's memory_requests.json."""
import concurrent.futures as cf, json, os, re, sys
import memory as M, hours_told as H
MOMENT = "\n\nThe moment, from the lamp's own senses"
FIRST = "\n\nWhat was said with you today, by the hour, from everyone who talked with you. A line says whose it is when that is known:"
def first(c):
    """first (06:06, before its run): 4a7f9a2d09, today's lines as a list of their own right after the lamp's pages, before the moment; what the line found stays without an hour."""
    who = "they" if c.get("known") is False else "the person here now"; ms = json.loads(json.dumps(c["messages"])); t = ms[0]["content"]; assert t.count(MOMENT) == 1
    ms[0]["content"] = t.replace(MOMENT, FIRST + f"\n- 08:45 {who} said: I want to finish the small footbridge today (you answered then: Then I'll keep the desk clear.)\n- 17:10 {who} said: yes, it's done (you answered then: Well done!)" + MOMENT); return dict(c, messages=ms)
def told(c, side):
    if side == "first": return first(c)
    if side == "built": return c
    old = c["messages"][0]["content"]; both = H.told(c)["messages"][0]["content"]
    if side == "both": new = both
    else:
        i = both.index("\n- today, Sunday 20 December ("); j = both.index(H.END, i); end = both[i:j]
        if side == "hours": new = both[:i] + both[j:]
        else:
            if side == "long": end = re.sub(r"  - \d\d:\d\d ", "  - ", end).replace("today, Sunday 20 December (the day before was Saturday 19 December)", "on Friday 18 December (the day before was Thursday 17 December; the day after was Saturday 19 December)").replace("today", "this week")
            assert old.count(H.END) == 1; new = old.replace(H.END, end + H.END)
    ms = json.loads(json.dumps(c["messages"])); ms[0]["content"] = new; return dict(c, messages=ms)
def one(j): c, s = j; r = M.one((told(c, s), "lines")); r["side"] = s; return r
if __name__ == "__main__":
    sides = os.environ.get("SIDES", "built,hours,today,both,long").split(","); C = [c for c in M.D["cases"] if c.get("calls") == "correct"]; NUM = {c["id"]: c["number"] for c in C}
    if os.environ.get("DRY"):
        for s in sides: t = told(C[0], s)["messages"][0]["content"]; print("==", s, len(t), t[t.index(H.END) - 420:t.index(H.END)])
        print(len(C), "cases"); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: R = list(pool.map(one, [(c, s) for _ in range(int(os.environ.get("RUNS", "4"))) for c in C for s in sides]))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for s in sides:
        x = [r for r in R if r["side"] == s]; ok = [r for r in x if "failed" not in r]; w = sum(any(n == "correct" and a.get("number") and a["number"] != NUM[r["id"]] for n, a in r["called"]) for r in ok)
        print(f"ROW | {s} | right {sum(not r['faults'] for r in ok)} of {len(ok)} | another number {w} | failed {len(x) - len(ok)}")
    for r in R:
        if r.get("faults"): print("  ", r["side"], "|", r["words"][:70], "|", r["faults"], "|", r["called"])
