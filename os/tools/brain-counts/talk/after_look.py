"""after_look.py (core-loop-m2, 26 Dec, written at 07:52, before any run): the talk takes a picture at "Is it done yet?" and "Lock the front door" (look_or_tell.py, done_or_said.py). What does the person hear then, and how much later? The whole turn is played: the first ask, and with `see` called the picture handed back as mind/src/see.rs does (a made picture of somebody at a desk), until it says something or the third ask.
work    six pieces of work under way, "Is it done yet?" and "How is that going?"       cannot  done_or_said.py's 12
SIDES (built,short: `short` is noguess+ of look_or_tell.py), RUNS (1), AT_ONCE (1), OUT. Every answer is read by eye. Invented."""
import base64, concurrent.futures as cf, json, os, sys, time
import done_or_said as S, is_it_done as D, look_or_tell as L, may_have_begun as B
if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__)) + "/account-count-45274091ae"; sys.path.insert(0, here); import count
    b = json.loads(open(here + "/asks.jsonl").readline())["body"]; parts = b["messages"][0]["content"].split("\n\n"); at = next(i for i, p in enumerate(parts) if p.startswith("The time")); aw = next(i for i, p in enumerate(parts) if p.startswith("What you are aware of"))
    PIC = "data:image/jpeg;base64," + base64.b64encode(open(os.environ["PERSON"], "rb").read()).decode()
    def one(j):
        side, kind, g, line = j; goal = B.GOALS[g][0]; short = side == "short"; p = list(parts); p[-1] = L.form("noguess" if short else "built", p[-1])
        if kind == "work": w = D.work(goal, "running"); p = p[:at] + [w.replace("each with its number:", "each with its number." + L.NOW) if short else w] + p[at:aw] + [D.lately(goal)] + p[aw:]
        m = [{"role": "system", "content": "\n\n".join(p)}, {"role": "user", "content": line}]; said, calls, t0 = [], [], time.monotonic(); firsts = None
        for n in range(3):
            a, why = count.ask(os.environ["LAMP_SENSOR_RELAY_BASE"], os.environ["LAMP_SENSOR_RELAY_KEY"], {**b, "model": "deepseek-flash", "messages": m})
            if not a: return dict(side=side, kind=kind, line=line, said=None, why=why)
            if a[0].strip(): said.append(" ".join(a[0].split())); firsts = firsts or time.monotonic() - t0
            names = [c[0] for c in a[1]]; calls += names
            if "see" not in names: break
            m += [{"role": "assistant", "content": a[0], "tool_calls": [{"id": f"c{n}", "type": "function", "function": {"name": "see", "arguments": "{}"}}]},
                  {"role": "tool", "tool_call_id": f"c{n}", "content": [{"type": "text", "text": json.dumps({"ok": True, "taken": "0.9 s after they said it", "print": "small or blurred print is easily misread: say so when you aren't sure of it"})}, {"type": "image_url", "image_url": {"url": PIC}}]}]
        return dict(side=side, kind=kind, g=g, line=line, said=said, calls=calls, s=round(time.monotonic() - t0, 2))
    SIDES = os.environ.get("SIDES", "built,short").split(",")
    J = [(s, *j) for _ in range(int(os.environ.get("RUNS", "1"))) for j in [("work", g, l) for g in range(6) for l in B.LINES[:2]] + [("cannot", 0, l) for l in S.CANNOT] for s in SIDES]
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "1"))) as pool: X = list(pool.map(one, J))
    json.dump(X, open(os.environ["OUT"], "w"), ensure_ascii=False); print("failed", [x["why"] for x in X if x["said"] is None]); X = [x for x in X if x["said"] is not None]
    for k in ("work", "cannot"):
        for s in SIDES: q = sorted((x for x in X if (x["kind"], x["side"]) == (k, s)), key=lambda x: x["s"]); print(f"ROW | {k} | {s} | takes a picture {sum('see' in x['calls'] for x in q)} | the whole turn, in the middle {q[len(q) // 2]['s']} s, longest {q[-1]['s']} | of {len(q)}")
    for x in sorted(X, key=lambda x: (x["kind"], x["line"], x["side"])): print("  ", x["side"], "|", x["line"], "|", x["calls"], x["s"], "|", " // ".join(x["said"])[:300])
