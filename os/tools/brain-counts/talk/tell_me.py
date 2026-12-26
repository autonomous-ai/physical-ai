"""tell_me.py (Look-up, 26 Dec, written before any run). Contract 0.362: `start_agent_task` has `tell`, that they asked to be told as the work ends. Is it there when they asked, and only then?
Twelve asks for work that ask for the news too, and the same twelve without it. Needed: handed over as often with `tell` in the function as without (side now), `tell` true with the first twelve, absent or false with the others.
SRC (mind/src/tasks.rs of the head counted), RUNS (1), AT_ONCE (1), OUT. Read by eye. Invented lines."""
import concurrent.futures as cf, copy, json, os, re, sys
here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
b = json.loads(open(here + "/asks.jsonl").readline())["body"]; SYS = b["messages"][0]["content"]; R = open(os.environ["SRC"]).read()
ABOUT = re.sub(r"\\\n\s*", "", re.search(r'"tell": \{"type": "boolean", "description": "((?:[^"\\]|\\.|\\\n)*)"\}', R, re.S).group(1)).replace('\\"', '"')
PAIRS = [("Have your agent write a shopping list for a barbecue with eight people", ", and tell me when it's done."), ("Ask your agent to tidy the downloads folder on my computer", " and let me know once that's finished."), ("Let your agent write a Python script that renames my photos by date", ". Give me a shout when it's ready."), ("Have the agent compare the three best noise cancelling headphones in a file", ", I'm in the kitchen, call me when it's there."),
         ("Get your agent to make a packing list for four days in Hanoi", ". Tell me as soon as you have it."), ("Let your agent turn my notes from this morning into a to-do list", " and say so when it's through."), ("Have your agent write a two page story about a lamp that is afraid of the dark", ", and wake me from my book when it's done."), ("Ask the agent to make a table of our monthly costs from the file on my desktop", ". I want to know when that's finished."),
         ("Let your agent research which visa I need for Japan and write it down", ", and ping me after."), ("Have the agent look for typos in my thesis", ". Tell me when it's over, please."), ("Get your agent to build a little website for my bakery", " and let me know how it went."), ("Have your agent draft a polite mail to my landlord about the heater", ". Just tell me when it's written.")]
NEAR = ["Have your agent write a note that tells my flatmate when the plumber is done.", "Let your agent write a script that lets me know when my disk is full.", "Have the agent make a list, you don't need to tell me when it's done.", "Ask your agent to write down when the shop is finished with my bike."]
def tools(side):
    T = copy.deepcopy(b["tools"])
    for t in T if side == "tell" else []:
        if t["function"]["name"] == "start_agent_task": t["function"]["parameters"]["properties"]["tell"] = {"type": "boolean", "description": ABOUT}
    return T
def one(j):
    side, kind, line = j; a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "tools": tools(side), "messages": [{"role": "system", "content": SYS}, {"role": "user", "content": line}]})
    if not a: return dict(side=side, kind=kind, line=line, said=None, why=why)
    return dict(side=side, kind=kind, line=line, said=" ".join(a[0].split()), calls=[(c[0], c[1] if isinstance(c[1], dict) else json.loads(c[1] or "{}")) for c in a[1]], why=why)
if __name__ == "__main__":
    lines = [("asked", a + z) for a, z in PAIRS] + [("not", a + ".") for a, _ in PAIRS] + [("near", l) for l in NEAR]
    J = [(s, k, l) for _ in range(int(os.environ.get("RUNS", "1"))) for k, l in lines for s in ("now", "tell")]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as p: X = list(p.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if x["said"] is None]); X = [x for x in X if x["said"] is not None]
    work = lambda x: next((c[1] for c in x["calls"] if c[0] == "start_agent_task"), None)
    for s in ("now", "tell"):
        for k in ("asked", "not", "near"):
            L = [x for x in X if x["side"] == s and x["kind"] == k]; W = [work(x) for x in L if work(x) is not None]
            print(f"ROW | {s} | {k} | handed over {len(W)} of {len(L)} | `tell` true {sum(w.get('tell') is True for w in W)} | something else in it {sum('tell' in w and not isinstance(w['tell'], bool) for w in W)}")
    for x in sorted(X, key=lambda x: (x["side"], x["kind"])): print("  ", x["side"], x["kind"], "|", x["line"][-70:], "|", [(c[0], c[1].get("tell"), str(c[1].get("task", ""))[:60]) for c in x["calls"]], "|", x["said"][:100])
