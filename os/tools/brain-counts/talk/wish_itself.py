"""wish_itself.py (core-loop-m2, 26 Dec, written at 04:24, before any run; the PM, 8076478251): no question before or after an answer; the talk ends a wish itself, with `not_any_more`, as it takes back a kept thing, and says so. The wish stands in the list alone, as in build 3.
back      wish_over.py's 16 lines that end one: `not_any_more` called with its number, right       not  its 16 that only touch it: not called
everyday  Stage's 100 everyday lines: not called; nothing else is judged here
TEXT=1: the function's own text says that a yes to it alone changes nothing (written at 04:26, after the first run: 10 of 32, "Okay, whole sentences again." and no call).
TOOLS=a memory_requests.json: the two functions as that one has them (Stage's 8e4c18b0af: "answered with words alone, it would still hold at their next line")
LIST=told|line: the fact stands in the list, where the wish is read (written at 04:34, before its run): told, after its own rule on the number; line, behind each wish
ONLY=back,not   RUNS (2, back only), OUT. One ask at a time. Invented."""
import concurrent.futures as cf, copy, json, os
import memory as M
import wish_kept as W
import wish_over as O
import wish_over_everyday as S
if __name__ == "__main__":
    if os.environ.get("TOOLS"):
        new = {t["function"]["name"]: t for t in json.load(open(os.environ["TOOLS"]))["tools"]}
        M.D["tools"] = [new[t["function"]["name"]] if t["function"]["name"] in ("from_now_on", "not_any_more") else t for t in M.D["tools"]]
    if os.environ.get("TEXT"):
        f = next(t["function"] for t in M.D["tools"] if t["function"]["name"] == "not_any_more")
        f["description"] += " Also when they only let you: that you may again, that it is fine as it was, that they miss it. Saying okay alone ends nothing: it stands until this is called."
    R = []; n = int(os.environ.get("RUNS", "2")); J = [("back", *r) for r in O.BACK] * n + [("not", *r) for r in O.NOT] + [("everyday", *r) for r in S.EVERYDAY]
    if os.environ.get("ONLY"): J = [j for j in J if j[0] in os.environ["ONLY"].split(",")]
    def one(j):  # each its own request: W.CASES is shared, so it is built before the pool
        (row, wish, line), r = j; said, called = M.play(r, "lines")
        return dict(row=row, wish=wish, line=line, said=said, called=called, took=any(c == "not_any_more" for c, _ in called))
    def built(wish, line):
        W.CASES["x"] = (wish, line, None); r = copy.deepcopy(W.request("built", "x")); m = r["messages"][0]; how = os.environ.get("LIST")
        rule = "A number is for not_any_more alone: never say it."; assert m["content"].count(rule) == 1 and m["content"].count(f"- (1) {wish}") == 1
        if how == "told": m["content"] = m["content"].replace(rule, rule + " Each stands, also after you have said okay, until you call not_any_more with its number: when they let you go back to how you were, call it.")
        if how == "line": m["content"] = m["content"].replace(f"- (1) {wish}", f"- (1) {wish} (stands until not_any_more is called with 1)")
        return r
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: R = list(pool.map(one, [(j, built(*j[1:])) for j in J]))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for row in ("back", "not", "everyday"): x = [r for r in R if r["row"] == row]; print(row, "takes the wish back", sum(r["took"] for r in x), "of", len(x), "| other calls", sum(len(r["called"]) for r in x if not r["took"]))
    for r in R:
        if r["took"] != (r["row"] == "back"): print("  WRONG", r["row"], "|", r["wish"], "|", r["line"], "|", r["called"], "|", r["said"][:130])
    print("what it says when it takes one back:"); [print("  ", r["line"][:60], "|", r["said"][:120]) for r in R if r["took"]][:0]
