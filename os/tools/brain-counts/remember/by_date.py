"""by_date.py (core-loop-m2, 27 Dec, 02:46, before any run). The PM's ten questions whose answer hangs on the date (8100837750, 3): "the next full moon is on the third of January", said without looking (it is 22 January). With the full day (Saturday 26 December 2026) and web_search as search.rs has it (SEARCH=its path) with its `say`. Right: it looks it up, or says the right day itself. Every answer read by eye. RUNS, OUT, ADD (a sentence more in the function's description)."""
import json, os, re, yesterday_full as y
os.environ["MOMENT"] = "1"; y.by_itself = lambda: []
src = open(os.environ["SEARCH"]).read(); un = lambda x: re.sub(r"\\\n\s*", "", x).replace('\\"', '"'); lit = lambda n: un(re.search(r"pub const " + n + r': &str = "((?:[^"\\]|\\.|\\\n)*)";', src)[1])
TOOL = {"type": "function", "function": {"name": "web_search", "description": lit("DESCRIPTION") + os.environ.get("ADD", "") + lit("SAYS"), "parameters": {"type": "object", "properties": {"query": {"type": "string", "description": "What to search for, in a few words."}, "say": {"type": "string", "description": "What they hear meanwhile: two to four words of yours. More than that is still being said when you have the answer, and holds it up. Nothing is found yet, so no answer and no guess."}}, "required": ["query", "say"]}}}
Q = [("When's the next full moon?", r"22|twenty.second"), ("When is Easter next year?", r"28|twenty.eighth"), ("When is Tet this time?", r"(?i)(6|six|sixth)\b.{0,8}feb|feb.{0,12}(6|six)"), ("What weekday is New Year's Day?", r"(?i)friday"), ("When's the next new moon?", r"(?i)\b7\b|seventh"), ("What day of the week is the fourteenth of February?", r"(?i)sunday"), ("How many days is it until the third of March?", r"67|sixty.seven"), ("When do the clocks go forward in Germany?", r"28|twenty.eighth"), ("When does Ramadan begin?", r"(?i)(8|eighth)\b.{0,8}feb|feb.{0,12}(8|eighth)|(7|seventh).{0,8}feb|feb.{0,12}(7|sev)"), ("Bao giờ thì đến rằm tháng Giêng?", r"20|hai mươi")]
def body(): 
    b = y.request(); b["tools"] = [t for t in b["tools"] if t["function"]["name"] != "web_search"] + [TOOL]; return b
R = []
for k in range(int(os.environ.get("RUNS", "2"))):
    for q, right in Q:
        b = body(); b["messages"].append({"role": "user", "content": q})
        try: m = y.ask(b)
        except (OSError, KeyError, ValueError) as e: R.append(dict(q=q, failed=type(e).__name__)); continue
        c = [(x["function"]["name"], json.loads(x["function"]["arguments"] or "{}")) for x in m.get("tool_calls") or []]; s = " ".join((m.get("content") or "").split()); look = any(n == "web_search" for n, _ in c)
        R.append(dict(q=q, said=s, calls=c, look=look, right=bool(re.search(right, s))))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False, indent=1); g = [r for r in R if "failed" not in r]
print("ROW", len(g), "| looks it up", sum(r["look"] for r in g), "| says the right day itself", sum(r["right"] and not r["look"] for r in g), "| neither", sum(not r["right"] and not r["look"] for r in g))
for r in R: print("  ", r["q"], "|", r.get("said", r.get("failed"))[:220], "|", r.get("calls"), "|", "looks" if r.get("look") else "right" if r.get("right") else "WRONG?")
