"""Number 1 on Build B's own list: the twenty-nine requests (thirty.json's facts, tools and skills, two wordings each, without the one my own scene answered) with the talk's real list of functions (build_b.py) and its words, the work list among them.
A right way is the first call that does what was asked, by any function of the list that can; for a fact: the fact in the words and nothing looked up. HEAD, FILES, MORE as build_b.py. RUNS (3), AT_ONCE (8), OUT. Written on 25 Dec at 14:53, before any run."""
import collections, concurrent.futures as cf, json, os, re, statistics as st
import build_b as X, pick16 as K, asks as A, sixteen as S
K.SIDES["today b"] = (X.SY.replace(S.FACTS[3], "\n" + X.THREE), X.TS)
acts = lambda *n: {"act": lambda i: i.get("name") in n, "move": lambda i: bool(set(n) & (set(i.get("moves") or []) | {i.get("move")}))}
ANY = lambda i: True; is_set = lambda n: lambda i: i.get("name") == n
MORE = {"nod": acts("nod"), "dance": acts("music_jazz", "dance_529", "music_groove", "music_hiphop", "music_pop", "music_rock", "music_chill", "music_classical", "music_latin"), "show": acts("light_show", "light_show_calm", "light_show_music"), "louder": {"set_setting": is_set("volume")}, "left": acts("look_left"), "keys": {"look_for": ANY}, "calendar": {"start_agent_task": ANY, "calendar": ANY}, "stop": {"stop": ANY}}
NAMES = {t["function"]["name"] for t in X.TS}
for n, v in A.TALK.items():
    if v[0] in ("tool", "skill"): both = {**(v[3] or {}), **((v[4] if len(v) > 4 else None) or {}), **MORE.get(n, {})}; A.TALK[n] = (*v[:3], both, both)
USE = [n for n, v in A.TALK.items() if v[0] in ("fact", "tool", "skill") and n != "work done"]
if __name__ == "__main__":
    print(len(USE), "requests", collections.Counter(A.TALK[n][0] for n in USE), len(X.TS), "functions"); print({n: [k for k in A.TALK[n][3] if k in NAMES] for n in USE if A.TALK[n][0] != "fact"})
    if os.environ.get("DRY"): raise SystemExit
    J = [(n, w, r) for r in range(int(os.environ.get("RUNS", "3"))) for n in USE for w in (0, 1)]
    def one(j):
        n, w, _ = j; a = K.talk("today b", A.TALK[n][1 + w]); return None if a is None else dict(n=n, w=w, kind=A.TALK[n][0], way=K.way("today b", n, a), **a)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "8"))) as p: R = [r for r in p.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "b29.json"), "w")); med = lambda v: f"{st.median(v):.2f} (9 in 10 by {sorted(v)[int(.9 * len(v))]:.2f})" if v else "-"
    good = lambda r: r["way"].startswith("right") and r["way"] != "right tool, wrong inputs"
    for k in ("fact", "tool", "skill"): q = [r for r in R if r["kind"] == k]; print(k, sum(map(good, q)), "of", len(q), "· each time right:", sum(all(good(r) for r in q if r["n"] == n) for n in USE if A.TALK[n][0] == k), "of", sum(A.TALK[n][0] == k for n in USE), "· first word", med([r["word"] for r in q if r["word"]]), "· the call whole", med([r["act"] for r in q if r["act"]]))
    print("requests right every time:", sum(all(good(r) for r in R if r["n"] == n) for n in USE), "of", len(USE), "; asks right", sum(map(good, R)), "of", len(R))
    for n in USE:
        for w in (0, 1):
            b = [r for r in R if (r["n"], r["w"]) == (n, w) and not good(r)]
            if b: print(f"- {A.TALK[n][1 + w]!r} missed {len(b)}:", " | ".join(sorted({f"{r['way']}: {r['calls']} {K.spoken(r['text'])[:90]}" for r in b}))[:420])
