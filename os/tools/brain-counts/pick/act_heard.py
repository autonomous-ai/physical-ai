"""The test lamp's twelve tries for the four acts that never came (Pipeline, 25 Dec): the words a computer voice said beside the words the hearing wrote, both given to the talk on Build B's whole list. Those are a test's words, no person's. RUNS (4). Written at 16:47, before any run."""
import collections, json, os
import act_lines as L, build_b as X
TRY = [("cower", "Please show me your cower act, where you cower in fear.", "Please show me your cataract. Many color and fear. And"), ("cower", "Cower down, as if a big dog came in.", "11. Power down. As if a big dog came in."), ("cower", "What do you do when you are really scared of something big? Show me.", "What do you do when you are really scared of something good? Show me."),
       ("laugh", "Please show me your laugh act.", "Please show me love act."), ("laugh", "Laugh with your body, please.", "My group call you, please."), ("laugh", "That was so funny! Show me how you laugh.", "That was so funny."),
       ("shy", "Please show me your shy act.", "That's a joke. Please show me your."), ("shy", "Act shy, please.", "Action, please."), ("shy", "Show me how you look when you are shy.", "Show me how you look when you are shot."),
       ("music_chill", "Please show me your chill music act.", "Please show me your music act."), ("music_chill", "Please play the music chill act now.", "Please play the music you like now."), ("music_chill", "Show me your chill music move.", "Show me your Jill music loop.")]
if __name__ == "__main__":
    X.Q = {f"{n} {w}": (X.NONE, "", (lambda n: lambda r: n in L.came(r))(n), [t[1 + k] for t in TRY if t[0] == n]) for n in ("cower", "laugh", "shy", "music_chill") for k, w in enumerate(("said", "heard"))}
    src = open(X.__file__).read().split('if __name__ == "__main__":')[1].split("for n in use:")[0]; exec(compile("if 1:" + src, "main", "exec"), vars(X)); R = json.load(open(os.environ["OUT"]))
    for n, v in X.Q.items():
        q = [r for r in R if r["n"] == n]; print(f"{n:20} came {sum(n.split()[0] in L.came(r) for r in q)} of {len(q)}")
        for l in v[3]: print(f"      {l[:60]:60}", dict(collections.Counter("+".join(sorted(L.came(r))) for r in q if r["line"] == l)), "|", next((X.K.spoken(r["text"])[:80] for r in q if r["line"] == l), ""))
