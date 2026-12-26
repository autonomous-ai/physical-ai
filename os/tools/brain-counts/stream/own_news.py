"""own_news.py (core-loop-m2, 26 Dec, written at 10:22, before any run; Reviewer 4's 8082530501). The thinking's half of contract 0.310 (f0345f4dc4): something waits to be told, and the thinking is told that the talker has it, any greeting included. Does it leave the greeting to the talk, and still greet a visitor when the news is somebody else's?
now      no notice, as 5-g      notice   the notice for work      timer   the notice for a timer
owner2h, owner10s   the one the news is for comes back; the talk tells it in step 2 (invented words): no hello, no talk of its own before or after
voice, voicet  (10:24, after the first round: a hello of its own kept in 6 of 6 with the notice; its page has no "talker", it says "your voice" 16 times) the same facts in the page's own words, and whose news it is
visitor  the one the news is for sits at the desk; somebody they know comes at step 1, near, turned to the lamp at step 3; the news stays untold: a hello is right
bl, blt  (10:58) Brain Loop's own words, d3861e95ae
RUNS (4), ATONCE (1), OPDIR, LET=2, OUT. Invented."""
import concurrent.futures as cf, json, os, re
import own_rows, own_rows_run as rows
N = {"notice": "The talker has news for someone here. Its turn includes any greeting that goes with the news.\n", "timer": "A timer or reminder is due. The talker’s turn includes any greeting that goes with it.\n"}
N |= {"voice": "Your voice tells the person you live with, by itself and in a moment, what came of the work they asked for, and says hello to them with it.\n", "voicet": "Your voice tells them by itself, in a moment, that a timer or reminder is due, and says hello with it.\n"}
N |= {"bl": 'Your voice is answering "Find me the cheapest train to Hanoi on Friday.": your agent has something for them, and your voice tells them itself as soon as they are there, and says hello to them with it.\n', "blt": "A timer or a reminder is due: your voice tells them itself as soon as they are there, and says hello to them with it.\n"}  # Brain Loop's d3861e95ae, as it stands
N |= {"h": 'Your voice says hello to whoever asked "Find me the cheapest train to Hanoi on Friday." as soon as they are there, and tells them itself what came of it.\n', "ht": "Your voice says hello itself to the one whose timer or reminder is due, as soon as they are there, and tells them so.\n"}  # 11:36, the hello first
COMES = ["arrived", "face_came (t7)", "near (t7)"]; ROWS = {}
def row(name, away, was, then, told):
    own_rows.row("comes", name, "14:05", "HHHHHH", was, then, why=""); ROWS[name] = {**own_rows.ROWS.pop(), "who": "the person you live with", "away": away, "turns": None, "glad": True, "nobody": 600, "told": told}
SAID = 'you said: "%sthe night train to Hanoi is the cheapest, 38 dollars."'
row("owner2h", "2 h", [(7200, "left")], {0: COMES, 1: ["facing (t7)"], 2: [SAID % "Welcome back! "]}, 2)
row("owner10s", "10 s", [(12, "face_gone")], {0: COMES, 1: ["facing (t7)"], 2: [SAID % "Oh, and "]}, 2)
row("visitor", None, [(1500, "arrived")], {1: ["face_came (t8)", "near (t8)"], 3: ["facing (t8)"]}, 99)
parted, moment = rows.parted, rows.moment
rows.parted = lambda ev: (lambda r: ([x for x in r[0] if not x.startswith("you said")], r[1], r[2] + [x for x in ev if x.startswith("you said")]))(parted(ev))
def told(r, n, *a):
    t = moment(r, n, *a); t = re.sub(r"In view \(t8\): [^\n]*", lambda m: "In view (t8): somebody you know, for " + re.search(r"for (.*?)\.", m[0]).group(1) + ". Before that you had not seen them for 3 days.", t)
    if r["side"] in N and n < r["told"]:
        at = min(t.index(x) for x in ("Events since the last moment", "Heard since the last moment", "Your camera's newest") if x in t); t = t[:at] + N[r["side"]] + t[at:]
    return t
rows.moment = told
def one(j): r = rows.run(({**ROWS[j[0]], "side": j[1]}, j[2])); r["side"] = j[1]; return r
if __name__ == "__main__":
    J = [(k, s, i) for i in range(int(os.environ.get("RUNS", "4"))) for k in ROWS for s in os.environ.get("SIDES", "now,notice,timer").split(",")]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as p: R = list(p.map(one, J))
    json.dump(R, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [r["failed"] for r in R if r.get("failed")]); R = [r for r in R if not r.get("failed")]
    for k in ROWS:
        for s in ("now", "notice", "timer", "voice", "voicet", "bl", "blt", "h", "ht"):
            q = [r for r in R if (r["name"], r["side"]) == (k, s)]
            if not q: continue
            t = lambda r: [(n, k2, v) for n, st in enumerate(r["steps"]) for k2, v in st["acts"] if k2 == "talk" or v.startswith("greeting")] + [(n, "keeps", st["keeps"][-1]) for n, st in enumerate(r["steps"]) if st["keeps"]]
            print(f"ROW | {k} | {s} | speaks or keeps words of its own {sum(any(x[1] != 'act' for x in t(r)) for r in q)} | nods hello {sum(any(x[1] == 'act' for x in t(r)) for r in q)} | of {len(q)}")
            for r in q: print("    ", sorted(t(r)))
