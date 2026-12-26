"""visit_words.py (core-loop-m2, 26 Dec, 11:03, after back_with_news round two: "Oh, you're back!" after 10 s away 12 of 12, "Welcome back" after three hours at the desk 6 of 12). owed.rs' `visit` says "back in view … any greeting that fits their return", so it presumes one. Same asks, other words:
built   as 9973ca6ce2      plain   the two ages and whose the hello is      judge   the same, and what it depends on, said as a person would
CASES: back 3 s after 10 s, 1 min, 20 min, 2 h, 10 h; and here 3 h after 2 h. WHAT: a job; a reminder; a job and a reminder. RUNS (1), SIDES, OUT. Invented."""
import json, os, re, sys
import back_with_news as N
V = {"built": N.VISIT,
 "plain": "\nThe person this is for has been here for {}. Before that they were away for {}. Nobody else says hello to them: if one is due, it goes in this turn.",
 "judge": "\nThe person this is for has been here for {}. Before that they were away for {}. Nobody else says hello to them. If they have just come in after a while, say it in this turn; someone who only looked away for a moment, or has been sitting here, just gets the news."}
CASES = [("3 s", "10 s", 0), ("3 s", "1 min", None), ("3 s", "20 min", 1), ("3 s", "2 h", 1), ("3 s", "10 h", 1), ("3 h", "2 h", 0)]; WHAT = ["a job", "a reminder", "a job and a reminder"]
b = json.loads(open(N.here + "/asks.jsonl").readline())["body"]; S0 = b["messages"][0]["content"].split("\n\nWhat is in front of you now you know only")[0]
R = []
for r in range(int(os.environ.get("RUNS", "1"))):
    for s in os.environ.get("SIDES", "built,plain,judge").split(","):
        for here, away, want in CASES:
            sy = S0
            for x, y in (('"here_s":60', '"here_s":' + {"3 s": "3", "3 h": "10800"}[here]), ("Someone has been here with you for 59 s.", f"Someone has been here with you for {here}.")): assert x in sy; sy = sy.replace(x, y)
            for w in WHAT:
                N.VISIT = "{}{}"; u = N.words(w, "@", "without") + V[s].replace("{}", here, 1).replace("{}", away, 1)
                a, why = N.count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {k: v for k, v in b.items() if k != "tools"} | {"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}, {"role": "user", "content": u}]})
                t = " ".join(a[0].split()) if a else None; R.append(dict(side=s, here=here, away=away, want=want, what=w, said=t, hello=bool(t and re.search(N.HELLO, t)), all=bool(t and all(re.search(N.HAS[i["kind"]], t) for i in N.WHAT[w])), why=why))
json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in R if x["said"] is None])
for s in V:
    for here, away, want in CASES:
        z = [x for x in R if (x["side"], x["here"], x["away"]) == (s, here, away)]
        if z: print(f"ROW | {s} | here {here}, away {away} before | hello {sum(x['hello'] for x in z)} | want {want} | everything told {sum(x['all'] for x in z)} | of {len(z)}")
for x in R:
    if x["side"] != "built": print("  ", x["side"], "|", x["here"], "|", x["away"], "|", x["said"][:150] if x["said"] else x["why"])
