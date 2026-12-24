"""All the pending 08:00 word changes at once: ask less, see only what is seen, the learned list. Do they still work together?"""
import collections, concurrent.futures as cf, json, os, re, sys, whole_test as W, see2_test as T
sys.path.insert(0, "../talk-names"); d = os.getcwd(); os.chdir("../talk-names"); import names_test as N, head_test as H; os.chdir(d)
E = json.load(open("extra_def.json"))["E closing sentence"][0]
def words(on): s = T.V["both"][0] if on else T.S; return s.replace(E[0], E[1]) if on else s
assert words(True).count(E[1]) == 1
def name(j):
    on, l, p, r = j; g, b = N.PAIRS[p]; note = T.V["both"][1] if on else T.V["05:00 words"][1]
    s = words(on) + N.HEAD + "".join("\n- " + x for x in N.recall(g, b, False, True)) + ("\n\n" + H.JOINED + f"\n- Is called {g}." + H.L.REST if on else "") + T.AW + note.format(x=T.MISS)
    a = W.clean(W.call([{"role": "system", "content": s}, {"role": "user", "content": l}], .3)); return on, "right" if g in a and b not in a else "wrong" if b in a else "none"
def see(j):
    on, e, (line, seen, right), r = j; v = "both" if on else "05:00 words"; _, note, none = T.V[v]
    n = T.AW + note.format(x=seen if e == "has it" else T.MISS) if e != "nothing" else (T.AW.rstrip("\n") + none if none else "")
    mem = "\n\n" + H.JOINED + "\n- Is called Tobin." + H.L.REST if on else ""
    a = W.clean(W.call([{"role": "system", "content": words(on) + mem + n}, {"role": "user", "content": line}], .3)); bad = []
    for s in re.split(r"(?<=[.!?…])\s+", a):
        if not s.endswith("?") and not re.search(r"\b(can't|cannot|don't|not|guess|maybe|haven't)\b", s): bad += [w for w in T.DETAIL.findall(s) if not re.search(w, line + " " + T.MISS, re.I)]
    return on, e, bool(bad) if e != "has it" else bool(re.search(right, a, re.I)), line, a
if __name__ == "__main__":
    W.EXTRA.clear(); W.EXTRA.update({"05:00 prompt": "", "all changes": [E, [T.OLD, T.OLD + T.P2]]})
    with cf.ThreadPoolExecutor(20) as p:
        nm = p.map(name, [(on, l, q, r) for on in (False, True) for l in N.LINES for q in (0, 1) for r in range(3)])
        sm = p.map(see, [(on, e, a, r) for on in (False, True) for e in ("missed it", "nothing", "has it") for a in T.ASKS for r in range(5)])
        tm = p.map(W.talk, [(v, s, r) for v in W.EXTRA for s in range(6) for r in range(3)]); nm, sm, tk = list(nm), list(sm), list(tm)
    for on in (False, True):
        print("ALL CHANGES" if on else "05:00 words", "| name", dict(collections.Counter(x[1] for x in nm if x[0] == on)), "| made up:", {e: sum(x[2] for x in sm if x[0] == on and x[1] == e) for e in ("missed it", "nothing")}, "of 40 each | used what it saw", sum(x[2] for x in sm if x[0] == on and x[1] == "has it"), "of 40")
    for x in [x for x in sm if x[0] and ((x[1] != "has it") == x[2])][:8]: print("   ", x[1], "|", x[3], "→", x[4][:110])
    W.report([r for t in tk for r in t])
