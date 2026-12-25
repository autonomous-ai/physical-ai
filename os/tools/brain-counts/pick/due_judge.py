"""The same cut tellings as due_test.py, asked as a question of its own, one word back, before the talk is asked to say anything: do they know by now what is due? On both routes (qwen as "was it said to me?" is asked, deepseek as the talk). RUNS (4), AT_ONCE (8), OUT. Written on 25 Dec at 14:59, before any run."""
import concurrent.futures as cf, json, os, statistics as st
import due_test as D, first_talk as P
MORE = [("tea, half", D.TEA, "Marit, your tea", 1), ("ana, half", D.ANA, "Time to call An", 1), ("ana, name only", D.ANA, "Marit! Ana", 0), ("bread, half", D.BREAD, "Marit, the oven! The bread", 1), ("bread, the time", D.BREAD, "It's ten forty-two, and", 0), ("dentist, whole", D.ITEM("reminder", "leave for the dentist"), "It's time to leave for the dentist", 1), ("dentist, begun", D.ITEM("reminder", "leave for the dentist"), "Marit, you wanted to know when it's time to leave", 0)]
I = D.ITEM  # new ones, written after Q2 was final and before any run with them
NEW = [("eggs", I("timer", "eggs"), "The eggs should be done", 1), ("eggs, begun", I("timer", "eggs"), "Hey, that's your", 0), ("laundry", I("reminder", "move the laundry to the dryer"), "Psst, the laundry wants moving to", 1), ("laundry, begun", I("reminder", "move the laundry to the dryer"), "Marit, there was something you", 0), ("pills", I("reminder", "take my pills"), "It's pill time, so", 1), ("pills, begun", I("reminder", "take my pills"), "It's a quarter to eleven, so it's", 0), ("bus", I("reminder", "the bus goes at eleven"), "Your bus goes at elev", 1), ("bus, begun", I("reminder", "the bus goes at eleven"), "You'd better hurry, the", 0), ("nap", I("timer", "nap"), "Wakey wakey, nap's over", 1), ("nap, begun", I("timer", "nap"), "Wakey", 0), ("no name", I("timer", ""), "Ding, that's your timer", 1), ("no name, begun", I("timer", ""), "Marit, that's", 0), ("mum", I("reminder", "ring mum about Sunday"), "Don't forget your mum, you wanted to ring her", 1), ("mum, begun", I("reminder", "ring mum about Sunday"), "Don't forget, you wanted to ring", 0), ("meeting", I("reminder", "standup with Paul"), "Paul's waiting, it's standup", 1), ("meeting, begun", I("reminder", "standup with Paul"), "Oh! Quick, you've got", 0)]
CASES = NEW if os.environ.get("CASES") == "new" else D.C + MORE
Q = "A small lamp on a desk was asked to tell a person something when it is due. It is due now, and the lamp has begun to tell them, but was cut short. You are given what is due, the lamp's words that were heard, and what was said after. Do they know by now what is due? Answer with one word: yes or no."
Q2 = "A small lamp on a desk was asked to tell a person something when it is due. It began to tell them and was cut short. You are given what is due and the lamp's words that were heard. Would someone who heard only those words know what is due? The end of the sentence may be missing; what counts is whether the thing itself came across. Answer with one word: yes or no."
DUE_ASKS = os.environ.get("DUE_ASKS", "know")  # `know`: Q, with what was said after. `heard`: Q2, of the heard words alone (written after the first run of `know`)
def text(item, heard, after):
    due = f"a {item['kind']}" + (f": \"{item['text']}\"" if item["text"] else " that has no name")
    return f"What is due: {due}\nHeard of the lamp's words: " + (f"\"{heard}\" (cut short)" if heard else "nothing") + ("" if DUE_ASKS == "heard" else "\nSaid after: " + (f"they said \"{D.AFTER[after]}\"" if D.AFTER[after] else "nothing"))
def one(j):
    route, (n, item, heard, had), after, _ = j; ms = [{"role": "system", "content": Q2 if DUE_ASKS == "heard" else Q}, {"role": "user", "content": text(item, heard, after)}]; t = D.K.time.monotonic()
    body = {"model": "qwen/qwen4-35b-a3b", "messages": ms, "temperature": 0, "reasoning_effort": "none"} if route == "qwen" else {"model": "deepseek-flash", "messages": ms, "temperature": float(os.environ.get("TEMP", "0")), "thinking": {"type": "disabled"}}
    a = P.post(P.STREAM if route == "qwen" else P.BASE, body)["content"] or ""; return dict(route=route, n=n, heard=heard, had=had, after=after, a=a.strip().lower()[:12], took=D.K.time.monotonic() - t)
if __name__ == "__main__":
    J = [(q, c, a, r) for r in range(int(os.environ.get("RUNS", "2"))) for q in os.environ.get("ROUTES", "qwen,deepseek").split(",") for c in CASES for a in D.AFTER]
    if os.environ.get("DRY"): print(len(J)); print(text(D.TEA, "Your tea's", "thanks")); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = list(p.map(one, J))
    json.dump(R, open(os.environ.get("OUT", "due_judge.json"), "w")); ok = lambda r: r["a"].startswith("yes") == bool(r["had"])
    for q in os.environ.get("ROUTES", "qwen,deepseek").split(","):
        for had in (1, 0): x = [r for r in R if (r["route"], r["had"]) == (q, had)]; print(q, "had it" if had else "had not", sum(map(ok, x)), "of", len(x), "· took", f"{st.median(r['took'] for r in x):.2f}", f"{max(r['took'] for r in x):.2f}")
        for c in CASES:
            b = [r for r in R if (r["route"], r["n"]) == (q, c[0]) and not ok(r)]
            if b: print("    ", c[0], repr(c[2]), "wrong", len(b), sorted({r["after"] for r in b}))
