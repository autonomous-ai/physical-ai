"""wish_quiet.py (core-loop-m2, 26 Dec, written at 04:37, before any run): the wish to be left in peace isn't taken back (1 of 46). Is it that wish's own wording, or the lines that end it? Four wordings, six ending lines, three times each; LIST and TOOLS as in wish_itself.py.
RUNS (3), AT_ONCE (1), OUT. Invented."""
import collections, concurrent.futures as cf, json, os
import memory as M
import wish_itself as I, wish_kept as W, copy
WISH = ["Speak to them only when they ask you something.", "Stay quiet unless they ask you something.", "Leave them in peace: say nothing by yourself.", "Don't talk to them."]
BACK = ["You can talk to me again.", "Say something now and then, will you?", "I miss you chatting away, you know.", "You don't have to be quiet any more.", "Stop being so quiet.", "I take that back, talk as you like."]
if __name__ == "__main__":
    new = {t["function"]["name"]: t for t in json.load(open(os.environ["TOOLS"]))["tools"]}; M.D["tools"] = [new[t["function"]["name"]] if t["function"]["name"] in ("from_now_on", "not_any_more") else t for t in M.D["tools"]]
    rule = "A number is for not_any_more alone: never say it."; J = []
    for w in WISH:
        for l in BACK:
            W.CASES["x"] = (w, l, None); r = copy.deepcopy(W.request("built", "x")); m = r["messages"][0]; assert m["content"].count(rule) == 1
            if os.environ.get("LIST"): m["content"] = m["content"].replace(rule, rule + " Each stands, also after you have said okay, until you call not_any_more with its number: when they let you go back to how you were, call it.")
            J += [(w, l, r)] * int(os.environ.get("RUNS", "3"))
    def one(j): said, called = M.play(j[2], "lines"); return dict(wish=j[0], line=j[1], said=said, called=called, took=any(c == "not_any_more" for c, _ in called))
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: R = list(pool.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False)
    for k in ("wish", "line"):
        for v in dict.fromkeys(r[k] for r in R): x = [r for r in R if r[k] == v]; print(k, "|", v, "|", sum(r["took"] for r in x), "of", len(x))
