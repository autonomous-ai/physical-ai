"""is_it_done.py (core-loop-m2, 26 Dec, written at 07:20, before any run; Reviewer 1, 8079737543: "at 'Is it done yet?' the talk takes a picture first, 8 of 8"): my bench asked it with nothing said before, so "that" and "it" had nothing to point to. In the room they asked for the work themselves, and "lately" tells that.
bare    as in may_have_begun.py: the list of work alone        lately  the same, and the two lines in which they asked for it 16 min ago (mind/src/lately.rs's own form)
07:22, after the first round (looks 24 of 36 at work under way as well, with the request told): is it a fact it lacks? Each over `lately`:
asnow   the heading says that the list is read as they ask, as the clock's words do        sight   and that the agent works on a computer, where its eye doesn't reach
07:25, after the second round (a fact in the heading: 12 and 11 of 18 for 12): is it the paragraph the system ends with, "What is in front of you now you know only from see ... Look before you guess."?
nolast  without that paragraph (only to find the cause)      end  the list of work after it, as the last thing told      says  that paragraph also says "What your agent is doing isn't in front of you: of that you know what the list of work says."
mend    (08:00) 7ea2f1438c whole: that paragraph without "Look before you guess." and the list "This was read as they asked, so it is how each stands now:"
desk    lines that need the eye, with `sight`'s heading and as built: it has to look as before
States: `unsure` in ffa9f9eb35's words, `running`. Six pieces of work, three lines. What it calls first, and what it says. RUNS (1), OUT. Invented."""
import concurrent.futures as cf, json, os, sys
import may_have_begun as B
OK = "Okay, my agent is on it."
def work(goal, state): return B.listed(goal, None, "after") if state == "unsure" else f'{B.LIST}\n- {json.dumps(goal)} (number 12), asked for 16 min ago: under way'
HEAD = {"mend": "What you are working on, your agent doing it while you talk, and what you have worked on since you started, each with its number. This was read as they asked, so it is how each stands now:",
  "asnow": "Read for you as they asked, so this is how each stands now: what you are working on, your agent doing it while you talk, and what you have worked on since you started, each with its number:",
  "sight": "What you are working on, your agent doing it on a computer, where your eye doesn't reach, while you talk, and what you have worked on since you started, each with its number. This was read as they asked, so it is all there is to know of it now:"}
SAYS = " What your agent is doing isn't in front of you: of that you know what the list of work says."
DESK = ["Is my tea still steaming?", "Is it straight now?", "What am I holding?", "Does this look finished to you?", "Did I leave my keys here?", "What does this say?"]
def lately(goal): return f'What was said and what happened lately, oldest first ("someone said" is whoever you can\'t tell by their face: the one here now, or another):\n- 16 min ago, someone said: "Can you {goal}?"\n- 16 min ago, you said: "{OK}"'
if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
    b = json.loads(open(here + "/asks.jsonl").readline())["body"]; sysm = b["messages"][0]["content"]; parts = sysm.split("\n\n"); at = next(i for i, p in enumerate(parts) if p.startswith("The time"))
    aw = next(i for i, p in enumerate(parts) if p.startswith("What you are aware of"))
    def one(j):
        side, state, g, line = j; goal = B.GOALS[g][0]; last = parts[-1]; assert last.startswith("What is in front of you now"); w = work(goal, state).replace(B.LIST, HEAD.get(side, B.LIST)); p = parts[:at] + ([] if side == "end" else [w]) + parts[at:aw] + ([lately(goal)] if side != "bare" else []) + parts[aw:-1] + ([] if side == "nolast" else [last + SAYS] if side == "says" else [last.replace(" Look before you guess.", "")] if side == "mend" else [last]) + ([w] if side == "end" else []); s = "\n\n".join(p)
        if os.environ.get("DRY"): i = s.index("The time") - 500; return print(s[i:i + 1300])
        a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "messages": [{"role": "system", "content": s}, {"role": "user", "content": line}]})
        return dict(side=side, state=state, g=g, line=line, said=a and " ".join(a[0].split()), calls=a and [c[0] for c in a[1]])
    if os.environ.get("DRY"): one(("lately", "unsure", 0, "")); raise SystemExit
    SIDES = os.environ.get("SIDES", "lately,asnow,sight").split(",")
    J = [(s, st, g, l) for _ in range(int(os.environ.get("RUNS", "1"))) for g in range(6) for l in B.LINES for st in ("unsure", "running") for s in SIDES] + [(s, "desk", g, l) for g in (0, 3) for l in DESK for s in SIDES]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: X = list(pool.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", sum(x["said"] is None for x in X)); X = [x for x in X if x["said"] is not None]
    for st in ("unsure", "running", "desk"):
        for s in SIDES: q = [x for x in X if (x["side"], x["state"]) == (s, st)]; print(f"ROW | {st} | {s} | looks {sum('see' in x['calls'] for x in q)} | another call {sum(bool(set(x['calls']) - {'see'}) for x in q)} | answers at once {sum(not x['calls'] for x in q)} | of {len(q)}")
    for x in sorted(X, key=lambda x: (x["state"], x["side"], x["line"])): print("  ", x["state"], x["side"], "|", x["line"], "|", x["calls"], "|", x["said"][:220])
