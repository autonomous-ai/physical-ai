"""The first mark of an act that the same answer has just begun is that act (PM 8063983025, on 8063508875): what is left that a person sees done twice, and is a wished second one kept?
No model is asked: it reads the closing words saved by same_act.py's runs (FILES1, a list) by the rule's own words, both ways round (Brain Loop, 8063654627: the mark may come before the call).
Written on 25 Dec at 18:19."""
import json, os, re, sys
marks = lambda t: re.findall(r"\[([a-z_0-9]+)\]", t or "")
R = [r for f in sys.argv[1:] for r in json.load(open(f))]; n = twice = left = again = wished = 0; rest = []
for r in R:
    acts = [a.get("name") for m, a in r["calls"] if m == "act"]
    for side, a in (r.get("after") or {}).items():
        n += 1; m = marks(a["text"]); same = [x for x in m if x in acts]
        if same: twice += 1
        after = list(m)
        for x in acts:
            if x in after: after.remove(x)  # the first mark of it is it
        if any(x in acts for x in after): left += 1; rest.append((r["line"], a["text"][:90].replace("\n", " ")))
print(n, "closing answers: the same act marked again in", twice, "· still a second one with the PM's meaning", left); [print("   ", *x) for x in rest]
words = [r for r in R if r["how"] == "words first"]; print("words before the call:", len(words), "· with the act marked in them too", sum(bool(set(marks(r["first"])) & {a.get("name") for m, a in r["calls"] if m == "act"}) for r in words))
