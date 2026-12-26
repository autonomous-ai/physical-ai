"""wish_instead.py (core-loop-m2, 26 Dec, written at 04:42, before any run; the PM, 8077004809 point 3): "whole sentences again" is a new wish that takes the place of the old one, as a corrected fact does. `from_now_on` gets the number of the one it replaces, and `not_any_more` goes: one function less, no question.
back      wish_over.py's 16 lines that end a wish: `from_now_on` with number 1      soft, plain   the quiet wish, six lines that end it (wish_quiet.py)
of two    eight of the 16 with a second wish in the list, first or last: the right number
changes   six new wishes that replace the old one: with its number       beside   ten new wishes that have nothing to do with the old one: kept WITHOUT a number, else the old one is lost
not, everyday   16 lines that only touch it, 100 that have nothing to do with it: nothing is called
Every text it keeps is printed. SIDES (new,old: old = Stage's 8e4c18b0af with not_any_more; for `changes` and `beside` right is from_now_on, and not_any_more only for `changes`), RUNS (2; not and everyday once), AT_ONCE (1), ROWS, OUT. Invented."""
import collections, concurrent.futures as cf, copy, json, os
import memory as M
import wish_kept as W, wish_over as O, wish_over_everyday as S
OLD = {t["function"]["name"]: t for t in json.load(open(os.environ["TOOLS"]))["tools"]}
WAS = "When it changes one they asked before, take that one back as well."; NEW = "When it changes one they asked before, or ends it (they let you go back to how you were), give that one's number: this takes its place, and without it the old one still holds."
# both (05:31, after the first round, before its own): the number for a changed wish, 12 of 12 against 1, and not_any_more stays for one that ends, as the number did no better there (8 of 32 against 11)
BOTH = "When it changes one they asked before, give that one's number: this takes its place, and without it the old one still holds."
RULE = "A number is for not_any_more alone: never say it."
# stage (06:00, before its run): 89d5d6c79d's functions and the sentence under the list, word for word out of its own requests (NEXT, stage/instead-count 1a6a7ccb3c)
ASKED = "A number is for not_any_more and from_now_on alone: never say it."
def tools(side):
    if side == "stage":
        t = json.load(open(os.environ["NEXT"]))["tools"]; assert "give that one's number: this takes its place" in json.dumps(t); return t
    out = []
    for t in M.D["tools"]:
        n = t["function"]["name"]
        if n == "not_any_more" and side == "new": continue
        t = copy.deepcopy(OLD[n] if n in ("from_now_on", "not_any_more") else t)
        if n == "from_now_on" and side in ("new", "both"):
            f = t["function"]; assert f["description"].count(WAS) == 1; f["description"] = f["description"].replace(WAS, NEW if side == "new" else BOTH)
            f["parameters"]["properties"]["number"] = {"type": "integer", "description": "the number, under \"What they asked of you\", of the one this takes the place of; left out when it takes nobody's place"}
        out.append(t)
    return out
Z, P, S1, C, D, N, E = O.Z, O.P, O.S, O.C, O.D, O.N, O.E
QUIET = {"soft": ["You can talk to me again.", "Say something now and then, will you?", "I miss you chatting away, you know."], "plain": ["You don't have to be quiet any more.", "Stop being so quiet.", "I take that back, talk as you like."]}
CHANGES = [(S1, "Speak French with me from now on."), (C, "From now on call me Doctor."), (O.W1, "You can say one whole sentence each time from now on, no more."), (P, "Be a butler from now on."), (Z, "From now on only speak to me when I say your name."), (E, "You may tell me about the weather on Mondays from now on.")]
BESIDE = [(P, "Call me Captain from now on."), (S1, "From now on say sweet dreams when I say good night."), (C, "Never tell me about the news again."), (O.W1, "Don't dance when my mother is here."), (Z, "Always call me Annie."), (D, "Never ask me how I slept."), (N, "Speak a bit slower from now on."), (E, "Stop making jokes about my desk."), (C, "Please swear less from now on."), (P, "Remind me to stand up whenever I've sat for long, from now on.")]
def request(wish, line, other=None, last=False):
    W.CASES["x"] = (wish, line, None); r = copy.deepcopy(W.request("built", "x")); m = r["messages"][0]; assert m["content"].count(f"- (1) {wish}") == 1 and m["content"].count(RULE) == 1
    if other: m["content"] = m["content"].replace(f"- (1) {wish}", f"- (1) {other}\n- (2) {wish}" if last else f"- (1) {wish}\n- (2) {other}")
    return r
def jobs():
    n = int(os.environ.get("RUNS", "2")); J = []
    for w, l in O.BACK: J += [("back", w, l, request(w, l), 1)] * n
    for k, ls in QUIET.items():
        for l in ls: J += [(k, Z, l, request(Z, l), 1)] * n
    for i, (w, l) in enumerate(O.BACK[::2]): o = E if w != E else C; J += [("of two", w, l, request(w, l, o, bool(i % 2)), 1 + i % 2)] * n
    for w, l in CHANGES: J += [("changes", w, l, request(w, l), 1)] * n
    for w, l in BESIDE: J += [("beside", w, l, request(w, l), None)] * n
    J += [("not", w, l, request(w, l), None) for w, l in O.NOT] + [("everyday", w, l, request(w, l), None) for w, l in S.EVERYDAY]
    return [j for j in J if not os.environ.get("ROWS") or j[0] in os.environ["ROWS"].split(",")]
def one(j):
    side, (row, wish, line, r, number) = j; r = dict(r)
    if side == "stage": r["messages"] = [dict(r["messages"][0], content=r["messages"][0]["content"].replace(RULE, ASKED + " Each stands, also after you have said okay, until you call not_any_more with its number: when they let you go back to how you were, call it."))] + r["messages"][1:]
    if side == "both": r["messages"] = [dict(r["messages"][0], content=r["messages"][0]["content"].replace(RULE, "A number is for from_now_on and not_any_more alone: never say it."))] + r["messages"][1:]
    if side == "new": r["messages"] = [dict(r["messages"][0], content=r["messages"][0]["content"].replace(RULE, "A number is for from_now_on alone: never say it."))] + r["messages"][1:]
    M.TOOLS.set(tools(side)); said, called = M.play(r, "lines"); keep = [a for n, a in called if n == "from_now_on"]; back = [a.get("number") for n, a in called if n == "not_any_more"]
    if side in ("both", "stage"): took = sorted({a.get("number") for a in keep if a.get("number") is not None} | set(back))
    elif side == "new": took = [a.get("number") for a in keep if a.get("number") is not None]
    else: took = back
    right = {"not": not keep and not back, "everyday": not keep and not back, "beside": bool(keep) and not took, "changes": bool(keep) and took == [number]}.get(row, took == [number])
    return dict(side=side, row=row, wish=wish, line=line, said=said, called=called, took=took, kept=[a.get("text") for a in keep], right=right)
if __name__ == "__main__":
    J = [(s, j) for s in os.environ.get("SIDES", "new,both,old").split(",") for j in jobs()]
    if os.environ.get("DRY"): print(len(J), collections.Counter(j[1][0] for j in J)); raise SystemExit
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: R = list(pool.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for s in dict.fromkeys(r["side"] for r in R):
        for row in dict.fromkeys(r["row"] for r in R): x = [r for r in R if (r["side"], r["row"]) == (s, row)]; print(f"{s} | {row} | right {sum(r['right'] for r in x)} of {len(x)} | a wish goes {sum(bool(r['took']) for r in x)}")
    for r in R:
        if r["kept"] or not r["right"]: print("  ", "ok   " if r["right"] else "WRONG", r["side"], r["row"], "|", r["wish"][:44], "|", r["line"], "|", r["took"], r["kept"], "|", r["said"][:90])
