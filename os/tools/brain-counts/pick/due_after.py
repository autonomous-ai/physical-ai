"""due_judge.py's question asked of the lamp's answers in due_line.py's file (IN), on the talk's model: after "Is my tea ready?" "Yes, it's ready!", is there anything left to tell? Written on 25 Dec at 15:18, before any run."""
import concurrent.futures as cf, json, os
import due_line as L, due_judge as J, first_talk as P
R = [r for r in json.load(open(os.environ["IN"])) if r["side"] == "note"]; ITEM = {l[0]: l[1] for l in L.L}
def one(r): return (P.post(P.BASE, {"model": "deepseek-flash", "temperature": 0, "thinking": {"type": "disabled"}, "messages": [{"role": "system", "content": J.Q2}, {"role": "user", "content": J.text(ITEM[r["n"]], r["words"], "nothing").replace("(cut short)", "").split("\nSaid after")[0].strip()}]})["content"] or "").strip().lower()
with cf.ThreadPoolExecutor(6) as x: A = list(x.map(one, R))
for had in (True, False): q = [(r, a) for r, a in zip(R, A) if (r["n"] not in ("parcel", "oslo")) == had]; print("the answer told it" if had else "the answer was about something else", "· judged told", sum(a.startswith("yes") for _, a in q), "of", len(q), [r["words"][:120] for r, a in q if a.startswith("yes") != had])
