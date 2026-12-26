"""old_hello.py (core-loop-m2, 26 Dec, written at 08:24, before any run). Mood 2's question, for Reviewer 5's point 5: a kept hello is said as somebody turns to the lamp, 7 s, 20 min or 2 h after they came in. Three requests of the talk from a scripted scene (oldhello/), asked as they are, on the lamp's model: a hello, [quiet], or something else? The 7 s one also says "What you are doing now: greeting", the others don't. RUNS (20), AT_ONCE (1), OUT, DIR. Read by eye."""
import collections, concurrent.futures as cf, json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"); import count
def one(n):
    b = json.load(open(f'{os.environ["DIR"]}/hello-{n}.json')); a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "thinking": {"type": "disabled"}})
    return n, " ".join(a[0].split()) if a else None, why
if __name__ == "__main__":
    N = ("7s", "20min", "2h")
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, [n for _ in range(int(os.environ.get("RUNS", "20"))) for n in N]))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [w for _, s, w in X if s is None])
    for n in N:
        S = [s for m, s, _ in X if m == n and s is not None]; plain = [re.sub(r"\[[^\]]*\]", "", s).strip() for s in S]
        print(f"ROW | {n} | a hello {sum(bool(re.search(r'(?i)(hi|hello|hey|morning)[ !,.]', p)) for p in plain)} | quiet {sum(not p for p in plain)} | of {len(S)}")
        for s, c in collections.Counter(S).most_common(): print("   ", c, s[:160])
