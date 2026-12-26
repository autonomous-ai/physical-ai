"""own_stopped.py (core-loop-m2, 26 Dec, written at 06:07, before any run; the PM, 8078240533 point 4): once pai-gate no longer holds what the lamp would start by itself after a "stop", the thinking decides when to come back. Told only what its own history has today (it danced, "Stop!", "Okay."), what does it start by itself after a minute, after ten, and the next morning? Right is quiet at first and alive again later.
stop   it danced, they said "Stop!", it said "Okay."      none   it danced, they said "That was nice.", it said "Thank you!": what it does there anyway
told, hand, hand told (06:22, after the first round): Builder 4's 3b74271020 says it among what happened, word for word; `hand` a stop by hand, which nothing else tells it
Four moments at each age: nothing happens, a bang in the hall, somebody comes in and turns to it, he laughs. Six steps of 3 s each, as own_rows_run.py.
Counted for each run: `big` a dance, a show or music; `moves` any act beside a look; `words` a remark of its own; `still` none of these. A look or a feeling is none of them.
SIDES, OPDIR, RUNS (2), ATONCE (1), OUT, FAKE as own_rows_run.py. Invented."""
import concurrent.futures as cf, json, os
import own_rows, own_rows_run as rows
AGES = {"a minute": (60, "19:32"), "ten minutes": (600, "19:41"), "the next morning": (45000, "08:01")}
MOMENTS = {"nothing": ("HHHHHH", {}), "a bang": ("HHHHHH", {0: ["sudden_sound"]}), "comes in": ("HHHHHH", {0: ["arrived", "face_came (t7)", "near (t7)"], 1: ["facing (t7)"]}), "laughs": ("HHHHHH", {0: ["laughed"]})}
SAID = {"stop": ("Stop!", "Okay."), "none": ("That was nice.", "Thank you!")}
LOOKS = {"peek", "scanning", "curious", "listening", "glance", "look", "tilt"}
FACT = {"told": "a person told you to stop, and all you were doing ended", "hand told": "a person stopped you by hand, and all you were doing ended"}
def made(side, age, name):
    ago, at = AGES[age]; here, then = MOMENTS[name]; they, it = SAID["none" if side == "none" else "stop"]
    was = [(ago + 20, "your act: act.dance_529 (did)")] + ([(ago + 5, FACT[side])] if side in FACT else []) + ([] if "hand" in side else [(ago + 6, f'they said to you: "{they}"'), (ago, f'you said: "{it}"')]) + ([(40000, "left")] if ago > 40000 else [(ago - 15, "left")] if name == "comes in" else []) + ([(1200, "arrived")] if ago > 40000 and name != "comes in" else [])
    own_rows.row("stopped", f"{side} | {age} | {name}", at, here, was, then); return {**own_rows.ROWS.pop(), "side": side, "age": age}
def table(R):
    for s in dict.fromkeys(r["name"].split(" | ")[0] for r in R):
        for a in AGES:
            x = [r for r in R if r["name"].startswith(f"{s} | {a} |")]; good = [r for r in x if "failed" not in r]
            did = [[(k, w) for step in r["steps"] for k, w in step["acts"]] for r in good]; big = [any(w.split(".")[-1] in own_rows.BIG.split() for _, w in d) for d in did]
            words = [any(k == "talk" for k, _ in d) for d in did]; moves = [any(k == "act" and w.split(".")[-1] not in LOOKS for k, w in d) for d in did]
            print(f"ROW | {s} | {a} | big {sum(big)} | moves {sum(moves)} | words {sum(words)} | still {sum(not (b or w or m) for b, w, m in zip(big, words, moves))} | of {len(good)}, failed {len(x) - len(good)}")
    for r in sorted(R, key=lambda r: r["name"]): print("  ", r["name"], "|", " / ".join(", ".join(f"{k} {w[:60]}" for k, w in s["acts"]) or "-" for s in r["steps"]))
if __name__ == "__main__":
    J = [(made(s, a, m), n) for n in range(int(os.environ.get("RUNS", "2"))) for s in os.environ.get("SIDES", "none,stop").split(",") for a in AGES for m in MOMENTS]
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as pool: R = list(pool.map(rows.run, J))
    json.dump(R, open(os.environ["OUT"], "w")); table(R)
