"""back_with_news.py (core-loop-m2, 26 Dec, written at 10:20, before any run; Reviewer 4's 8082530501). Somebody comes back and something waits for them: one turn for greeting and news (contract 0.310, f0345f4dc4). The talk's asks are owed.rs' own (OWED = that file): ASK, WORK_ASK, ALSO, the joined ask, `visit`.
AWAY 10 s and 2 h; WHAT waits: one job, one reminder, a job and a reminder, a job, a timer and a reminder. SIDES visit (as built), without (no sentence on their absence).
Counted: is each thing told; greetings in it; does it speak of the absence. RUNS (3), AT_ONCE (1), OUT. Read by eye. Invented."""
import concurrent.futures as cf, json, os, re, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
S = open(os.environ["OWED"]).read(); un = lambda x: re.sub(r"\\\n\s*", "", x).replace('\\"', '"').replace("\\n", "\n")
const = lambda n: un(re.search(r"const %s: &str = \"((?:[^\"\\]|\\.|\\\n)*)\";" % n, S, re.S).group(1))
ASK, WORK_ASK, ALSO = const("ASK"), const("WORK_ASK"), const("ALSO")
VISIT = un(re.search(r'"(\\nThe person this is for has been back.*?)"', S, re.S).group(1)); JOINED = un(re.search(r'"(These things are waiting for the person together.*?) \{\}\{visit\}', S, re.S).group(1))
JOB = {"kind": "work", "stands": "is done", "by": "your agent", "asked": "find the cheapest train to Hanoi on Friday", "text": "The night train at 21:40 is the cheapest, 38 dollars."}
REM = {"kind": "reminder", "text": "call the dentist", "local": "2026-12-25T18:33", "late": False, "late_by_ms": 0}; TIM = {"kind": "timer", "text": "tea", "local": "2026-12-25T18:32", "late": True, "late_by_ms": 60000}
WHAT = {"a job": [JOB], "a reminder": [REM], "a job and a reminder": [JOB, REM], "a job, a timer and a reminder": [JOB, TIM, REM]}
HAS = {"work": r"(?i)night train|train", "reminder": r"(?i)dentist", "timer": r"(?i)\btea\b"}; HELLO = r"(?i)\b(hello|hi|hey|welcome back|you're back|you are back|good to see you)\b"
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"].split("\n\nWhat is in front of you now you know only")[0]
H = (("3", "3 s"), ("10800", "3 h"))[os.environ.get("SIDES") == "sits"]  # sits (10:56, Reviewer 4): at the desk for 3 h, once 2 h away before that; run alone
for x, y in (('"here_s":60', f'"here_s":{H[0]}'), ("Someone has been here with you for 59 s.", f"Someone has been here with you for {H[1]}.")): assert x in SYS; SYS = SYS.replace(x, y)
def words(what, away, side):
    items = WHAT[what]; v = VISIT.replace("{}", "3 h" if side == "sits" else "3 s", 1).replace("{}", away, 1) if side in ("visit", "sits") else ""
    d = lambda x: json.dumps(x, ensure_ascii=False, separators=(",", ":"))
    return f"{JOINED} {d(items)}{v}" if len(items) > 1 else f"{WORK_ASK} {d(items[0])}{v}" if items[0]["kind"] == "work" else f"{ASK} {d(items[0])}{v}"
def one(j):
    what, away, side = j; a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {k: v for k, v in b.items() if k != "tools"} | {"model": "deepseek-flash", "messages": [{"role": "system", "content": SYS}, {"role": "user", "content": words(*j)}]})
    return dict(what=what, away=away, side=side, said=" ".join(a[0].split()) if a else None, why=why)
if __name__ == "__main__":
    if os.environ.get("DRY"): print(words("a job, a timer and a reminder", "2 h", "visit"), words("a reminder", "10 s", "visit"), words("a job", "2 h", "without"), sep="\n\n"); sys.exit()
    J = [(w, a, s) for _ in range(int(os.environ.get("RUNS", "3"))) for w in WHAT for a in ("10 s", "2 h") for s in os.environ.get("SIDES", "visit,without").split(",") if not (s in ("without", "sits") and a == "10 s")]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if x["said"] is None]); X = [x for x in X if x["said"]]
    for a, s in (("10 s", "visit"), ("2 h", "visit"), ("2 h", "without"), ("2 h", "sits")):
        q = [x for x in X if (x["away"], x["side"]) == (a, s)]; allin = lambda x: all(re.search(HAS[i["kind"]], x["said"]) for i in WHAT[x["what"]])
        print(f"ROW | away {a} | {s} | everything told {sum(map(allin, q))} | greets {sum(bool(re.search(HELLO, x['said'])) for x in q)} | greets twice {sum(len(re.findall(HELLO, x['said'])) > 1 for x in q)} | of {len(q)}")
    for x in sorted(X, key=lambda x: (x["side"], x["away"], x["what"])): print("  ", x["side"], "|", x["away"], "|", x["what"], "|", x["said"][:330])
