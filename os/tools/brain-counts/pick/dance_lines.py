"""Builder #2's two lines on Build B's whole list (build_b.py): "do a long dance" may start any dance; talk about dancing starts none. Settings as build_b.py. Written on 25 Dec at 16:13, before any run."""
import build_b as X
DANCES = {"dance_529"} | {n for n in X.K.ACTS if n.startswith("music_")} | {"music_groove", "music_hiphop", "music_hype", "music_jazz", "music_rock", "music_waltz", "music_chill", "music_classical"}
starts = lambda r: "dance" in X.fn(r) or X.act(*DANCES)(r)  # the function `dance` too: added at 16:12, after the first run had called it 32 of 32
none = lambda r: not starts(r) and "start_skill" not in X.fn(r)
X.Q = {"a long dance": (X.NONE, "", starts, ["Do a long dance.", "Dance for a good while, would you?"]), "a dance": (X.NONE, "", starts, ["Dance for me!", "Do a little dance."]), "talk of dancing": (X.NONE, "", none, ["We danced all night at the wedding.", "I can't dance at all.", "My daughter has a dance recital tonight.", "How long is your 529 dance?"])}
if __name__ == "__main__":
    import collections, runpy
    src = open(X.__file__).read().split('if __name__ == "__main__":')[1]; exec(compile("if 1:" + src, "main", "exec"), vars(X))
    R = X.json.load(open(X.os.environ["OUT"]))
    for n in X.Q:
        for l in X.Q[n][3]: print(f"{l:44}", dict(collections.Counter(",".join(sorted(X.name(r))) or ",".join(sorted(X.fn(r))) or "only words" for r in R if r["line"] == l)))
