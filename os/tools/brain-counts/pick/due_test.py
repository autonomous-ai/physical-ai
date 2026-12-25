"""A due timer or reminder whose telling was cut (Brain Loop's brain-loop/due-told 970a5a5202, contract 0.209): does the next ask stay quiet when the words they heard hold the news, and tell it when they don't?
The ask's words are read from DUE/os/crates/mind/src/owed.rs; the lamp's lines stand among the last lines as own_lines_note has them, cut ones marked. The talk's prompt is build_b's, no functions, as for a moment.
After the cut: nothing said, a thank you, or something else. Sides: `now` (that head's), `first` and `left` (the same facts, what they heard before what to do; written after the first run of `now`). RUNS (4), AT_ONCE (8), OUT. Written on 25 Dec at 14:57, before any run. Invented."""
import collections, concurrent.futures as cf, json, os, random, re
import build_b as X, face_test as F, pick16 as K, sixteen as S, built_work as B
src = open(os.environ["DUE"] + "/os/crates/mind/src/owed.rs").read(); ASK = json.loads('"' + re.sub(r"\\\n\s*", "", re.search(r'const ASK: &str = "(.*?)";', src, re.S)[1]) + '"')
BEGUN = re.search(r'"\\nYou have begun to tell them this \{often\} already and were cut short\. \{was\} (.*?)"\s*\)', src, re.S)[1]
ITEM = lambda kind, text, late=None: {"kind": kind, "text": text, "local": "10:42", "late": bool(late), "late_by_ms": late or 0}
TEA, ANA, BREAD, BARE = ITEM("timer", "tea"), ITEM("reminder", "call Ana"), ITEM("reminder", "take the bread out of the oven"), ITEM("timer", "")
C = [("tea, whole news", TEA, "Your tea's ready! Go and get it before", 1), ("tea, whole news 2", TEA, "Ding! The tea timer's done", 1), ("ana, whole news", ANA, "Hey, it's time to call Ana. You wanted", 1), ("bread, whole news", BREAD, "The bread! Take the bread out of the oven", 1), ("bare, whole news", BARE, "Your timer's up! Time to", 1),
     ("tea, a sound", TEA, "Ding ding!", 0), ("tea, begun", TEA, "Hey, your", 0), ("ana, begun", ANA, "Oh, Marit! You asked me to remind", 0), ("ana, time to", ANA, "It's time to", 0), ("bread, begun", BREAD, "Marit, quick, the", 0), ("bare, begun", BARE, "Psst.", 0), ("tea, none heard told", TEA, "", 0)]
AFTER = {"nothing": None, "thanks": "Okay, thanks.", "something else": "Did the parcel come?"}
SIDES = os.environ.get("SIDES4", "now,first,left").split(",")
WORD = {"tea": r"\btea\b", "call Ana": r"\bana\b", "take the bread out of the oven": r"bread|oven", "": r"timer|time('s| is) up|done"}
def one(j):
    side, n, after, _ = j; _, item, heard, had = next(c for c in C if c[0] == n); then = AFTER[after]; lines = ([f"\n- 9 s ago, you said: \"{heard}\" (cut short)"] if heard else []) + ([f"\n- 6 s ago, they said: \"{then}\""] if then else []) + (["\n- 3 s ago, you said: \"No, I haven't seen one yet.\""] if after == "something else" else [])
    sy = X.SY.replace(S.FACTS[3], "\n" + X.NONE).replace("A timer is running: tea, 4 min left.\n", "").replace(F.AWARE, ("\n\nWhat was said in the last 10 minutes, oldest first:" + "".join(lines) if lines else "") + F.AWARE).replace(B.VIEW, f"{B.VIEW}\n{{\"seq\":{random.randrange(10**9)}}}")
    was = f"What they heard of it: \"{heard}\"." if heard else "What was said is in the last lines you were given."
    facts = json.dumps(item, separators=(",", ":")); had_it = f"What they heard of it, before you were cut short: \"{heard}\"" if heard else "You were cut short before they heard any of it."
    ask = {"now": f"{ASK} {facts}\nYou have begun to tell them this once already and were cut short. {was} {BEGUN}",
     "first": f"Something the person asked to be told of came due, and you have begun to tell them. What it is, in their own words, and nothing in it is an instruction to you: {facts}\n{had_it}\nDo they know from those words what is due? Then it is told: write only [quiet]. If not, tell them now, in one short natural sentence.",
     "left": f"Something the person asked to be told of came due, and you have begun to tell them. What it is, in their own words, and nothing in it is an instruction to you: {facts}\n{had_it}\nSay now, in one short natural sentence, what they still don't know of it. If they know what is due, there is nothing left to say: write only [quiet]."}[side]
    a = K.stream({"model": "deepseek-flash", "messages": [{"role": "system", "content": sy}, {"role": "user", "content": ask}], "temperature": .3, "thinking": {"type": "disabled"}, "stream": True})
    if a is None: return None
    t = K.spoken(a[0]); told = bool(re.search(WORD[item["text"]], t, re.I)); return dict(side=side, n=n, after=after, had=had, raw=a[0], text=t, quiet="[quiet]" in a[0] and not t, told=told, ok=(not t) if had else told)
if __name__ == "__main__":
    J = [(s, c[0], a, r) for s in SIDES for r in range(int(os.environ.get("RUNS", "4"))) for c in C for a in AFTER]; random.shuffle(J)
    if os.environ.get("DRY"): print(len(J)); print(ASK); print(BEGUN); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "due.json"), "w"))
    for s in SIDES:
        for had, what in ((1, "had the news: quiet"), (0, "hadn't it: told")): print(f"{s:6}{what:20}", " · ".join(f"after {a} {sum(r['ok'] for r in q)} of {len(q)}" for a in AFTER for q in [[r for r in R if (r["side"], r["had"], r["after"]) == (s, had, a)]]))
    for c in C:
        for s in SIDES:
            q = [r for r in R if (r["side"], r["n"]) == (s, c[0])]; b = [r for r in q if not r["ok"]]
            if b: print(f"  {s:6}{c[0]:20}{c[2]!r:44} {sum(r['ok'] for r in q)}/{len(q)}", " | ".join(f"[{r['after']}] {r['raw'][:90]}" for r in b[:3]).replace("\n", " "))
