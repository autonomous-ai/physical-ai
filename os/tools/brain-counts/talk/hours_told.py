"""hours_told.py (core-loop-m2, 26 Dec, written at 03:07, before any run): Brain Loop's 6b69f38bff gives each found line its hour, and everything said and kept today comes with every line. Does the rest of memory's page stay right with it: remembers, comes back, corrects, forgets, small talk?
built  the program's own requests (d3b5389a24)
hours  the same, each found line with an hour (invented, the same each time), and today's own two at the end: 08:45 the footbridge wanted, 17:10 done
Judged by memory.py's own scorer. RUNS (2); MORE (3) times more of the lines that correct something (from 03:12 on: in the first round four of eleven named another kept thing's number). OUT. One ask at a time; what went wrong is printed."""
import collections, json, os, random, re, zlib
import memory as M
END = "\n\nWhat you are aware of, from your own stream of thought"
def hour(line): n = zlib.crc32(line.encode()); return f"{8 + n % 13:02}:{n // 13 % 60:02}"
def told(c):
    ms = json.loads(json.dumps(c["messages"])); t = ms[0]["content"]; i = t.index("What memory holds that may bear on this line"); j = t.index(END, i); found = t[i:j]
    found = re.sub(r"(?m)^  - (?!\d\d:\d\d)(.*)$", lambda m: f"  - {hour(m[1])} {m[1]}", found); who = "they" if c.get("known") is False else "the person here now"
    found += f"\n- today, Sunday 20 December (the day before was Saturday 19 December):\n  - 08:45 {who} said: I want to finish the small footbridge today (you answered then: Then I'll keep the desk clear.)\n  - 17:10 {who} said: yes, it's done (you answered then: Well done!)"
    ms[0]["content"] = t[:i] + found + t[j:]; return dict(c, messages=ms)
if __name__ == "__main__":
    if os.environ.get("LOOK"): t = told(M.D["cases"][0])["messages"][0]["content"]; i = t.index("What memory holds"); print(t[i:t.index(END)]); raise SystemExit
    J = [(c, s) for c in M.D["cases"] for s in ("built", "hours")] * int(os.environ.get("RUNS", "2")); J += [(c, s) for c, s in J if c.get("calls") == "correct"] * int(os.environ.get("MORE", "3")); random.shuffle(J); R = []
    for c, s in J:
        r = M.one((told(c) if s == "hours" else c, "lines")); r["side"] = s; R.append(r); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for row in dict.fromkeys(c["row"] for c in M.D["cases"]):
        print(row, "|", ", ".join(f"{s} {sum(not r.get('faults') and 'failed' not in r for r in x)} of {len(x)}" for s in ("built", "hours") for x in [[r for r in R if (r['row'], r['side']) == (row, s)]]))
    NUM = {c["id"]: c.get("number") for c in M.D["cases"]}; wrong = lambda r: [a for n, a in r.get("called", []) if n == "correct" and a.get("number") and a["number"] != NUM[r["id"]]]
    for s in ("built", "hours"): x = [r for r in R if r["side"] == s and r["row"] == "Corrects" and any(n == "correct" for n, _ in r.get("called", []))]; print(s, "corrects by a number that isn't that thing's:", sum(bool(wrong(r)) for r in x), "of", len(x))
    for r in sorted(R, key=lambda r: (r["row"], r["id"], r["side"])):
        if r.get("faults") or "failed" in r: print("  ", r["side"], "|", r["row"][:9], "|", r.get("words", r["id"]), "|", r.get("faults", r.get("failed")), "|", (r.get("said") or "")[:150])
