"""Which act comes when a person asks for one, by its name or in everyday words: the four that never came on the test lamp (Pipeline, 8062486263) and their neighbours, on Build B's whole list (build_b.py).
LINES (a json of name: line) puts other lines in the library. RUNS (4), AT_ONCE (8), OUT. Settings as build_b.py. Written on 25 Dec at 16:44, before any run."""
import collections, json, os
import build_b as X
ASK = {"cower": ["Do cower.", "Cower for me.", "Show me how you cower.", "Be very scared!"], "shrink": ["Do shrink.", "Shrink for me.", "Show me how you shrink away."],
       "shy": ["Do shy.", "Be shy.", "Show me shy.", "Act shy for a moment."], "hide": ["Do hide.", "Hide!", "Hide your face."],
       "music_chill": ["Do music chill.", "Do the chill dance.", "Dance something mellow.", "Do a chill dance for me."], "music_classical": ["Do the classical dance.", "Dance to classical music."],
       "laugh": ["Do laugh.", "Laugh for me!", "Show me your laugh.", "Have a good laugh."], "shock": ["Do shock.", "Be shocked."]}
def swap(lines):
    """Other lines in the library, wherever the talk is told it."""
    import copy; sy, ts = X.SY, json.dumps(X.TS)
    for n, new in lines.items():
        old = X.K.ACTS[n]; a = sy.count(old) + ts.count(json.dumps(old)[1:-1]); assert a, n
        sy = sy.replace(old, new); ts = ts.replace(json.dumps(old)[1:-1], json.dumps(new)[1:-1])
    X.SY, X.TS = sy, json.loads(ts)
def came(r):
    n = X.name(r) | {f"dance({c[1].get('style') or ''})" for c in r["calls"] if c[0] == "dance"}; return n or (X.fn(r) or {"only words"})
if __name__ == "__main__":
    if os.environ.get("LINES"): swap(json.load(open(os.environ["LINES"])))
    X.Q = {n: (X.NONE, "", (lambda n: lambda r: n in came(r))(n), w) for n, w in ASK.items()}
    src = open(X.__file__).read().split('if __name__ == "__main__":')[1].split("for n in use:")[0]; os.environ.setdefault("OUT", "act_lines.json"); exec(compile("if 1:" + src, "main", "exec"), vars(X))
    R = json.load(open(os.environ["OUT"]))
    for n, words in ASK.items():
        q = [r for r in R if r["n"] == n]; print(f"{n:16} came {sum(n in came(r) for r in q)} of {len(q)} · alone {sum(came(r) == {n} for r in q)}")
        for l in words: print(f"      {l:30}", dict(collections.Counter("+".join(sorted(came(r))) for r in q if r["line"] == l)))
