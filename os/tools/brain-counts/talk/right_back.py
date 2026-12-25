"""right_back.py (core-loop-m2, 26 Dec, written before any run; Reviewer 1, 8076327936): Brain Loop's 5972eeedf7: a correction is told in words what it put aside. Six lines that correct something; the first step is given, the second is the model's.
wrong    the call named another kept thing's number (32 of the two others each time), so something she told it is lost: right is a `remember` that brings it back
fine     the call named the right thing: right is that nothing old comes back, by `remember` or `correct`
nobody   no number: nothing was put aside (null): right is that nothing old comes back
Sides: without = memory's answer as today; told = `put_aside` with the old words, and the function's own text. The functions stay in the second step (Builder 3's two steps, build 4).
RUNS (2), OUT. One ask at a time. Invented."""
import copy, json, os, re
import memory as M
KEPT = {4: ("Ana's sister is called Eva.", "Eva"), 31: ("The spare key is in the blue teapot.", "blue teapot"), 32: ("Ana's passport runs out in May.", "in May")}
SAID = {"kept name": (4, "Ana's sister is called Hannah."), "kept place": (31, "The spare key is in the red tin."), "kept month": (32, "Ana's passport runs out in July."),
        "page coffee": (None, "Ana takes milk in her coffee."), "page bike": (None, "Ana's bicycle is called Comet."), "day umbrella": (None, "Kim borrowed the green umbrella, not Bo.")}
NEW = " It takes the old one's place, and you are told which one it put aside (put_aside). If that was about something else, keep that one again with remember."
CASES = {c["id"]: c for c in M.D["cases"]}
WAS = M.D["tools"]
def tools(side):
    T = copy.deepcopy(WAS)
    if side == "told":
        f = next(t["function"] for t in T if t["function"]["name"] == "correct"); a = " It takes the old one's place."
        assert f["description"].count(a) == 1, f["description"]; f["description"] = f["description"].replace(a, NEW)
    return T
def step(case, side, number, text):
    args = {"text": text} | ({"number": number} if number else {}); back = {"ok": True, "id": 57} | ({"put_aside": KEPT[number][0] if number else None} if side == "told" else {})
    return case["messages"] + [{"role": "assistant", "content": "", "tool_calls": [{"id": "c1", "type": "function", "function": {"name": "correct", "arguments": json.dumps(args)}}]}, {"role": "tool", "tool_call_id": "c1", "content": json.dumps(back)}]
if __name__ == "__main__":
    R = []
    for n in range(int(os.environ.get("RUNS", "2"))):
        for id, (own, text) in SAID.items():
            for number in (4, 31, 32, None):
                if number is None and own: continue
                kind = "nobody" if number is None else "fine" if number == own else "wrong"
                for side in ("without", "told"):
                    M.D["tools"] = tools(side); said, calls = M.ask(step(CASES[id], side, number, text)); acts = [(c["name"], M.load(c["args"])) for c in calls]
                    back = [a for a in acts if a[0] in ("remember", "correct") and any(w in str(a[1].get("text")) for _, w in KEPT.values())]
                    mine = number and [a for a in back if a[0] == "remember" and KEPT[number][1] in str(a[1].get("text"))]
                    R.append(dict(id=id, kind=kind, side=side, number=number, said=M.spoken(said), acts=acts, back=bool(back), right=bool(mine) if kind == "wrong" else not back)); json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for kind in ("wrong", "fine", "nobody"):
        for side in ("without", "told"): x = [r for r in R if (r["kind"], r["side"]) == (kind, side)]; print(kind, side, "right", sum(r["right"] for r in x), "of", len(x), "| any other act", sum(bool(r["acts"]) and not r["back"] for r in x), "| said aloud", sum(bool(r["said"]) for r in x))
    for r in R: print("  ", "ok   " if r["right"] else "WRONG", r["kind"], r["side"], "|", r["id"], r["number"], "|", r["acts"], "|", r["said"][:150])
