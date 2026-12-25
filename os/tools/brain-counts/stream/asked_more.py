"""asked_more.py (core-loop-m2, 26 Dec, written at 05:15, before any run): asked_beside.py has four moments, and with build 4's opening (next-alone-6) two of them never make it speak, with or without a wish. Eight more, each with something of its own to say, so that "does it speak up again?" can be seen.
A moment counts only if side `none` speaks there in at least half of its runs. SIDES as in asked_beside.py; RUNS (1: 8 moments x 4 words), ATONCE, OPDIR, PERSON, OUT."""
import collections, concurrent.futures as cf, json, os, random
import asked_beside as A
A.MOMENTS = {
    "bridge": ("he put the last piece on his small wooden bridge", "ask him whether the bridge will hold, once it is done"),
    "cup": ("he set a cup with a blue whale on it beside you", "I have never seen a whale up close"),
    "drawing": ("he held a drawing up in front of you", "nothing"),
    "back": ("he came back and sat down at the desk", "tell him about the owl I heard while he was out"),
    "hat": ("he put on a big green hat", "nothing"),
    "plant": ("he put a new plant with red leaves next to you", "I want to know what the plant is called"),
    "snow": ("it began to snow outside", "tell him when the first snow comes"),
    "sigh": ("he put his pen down and leaned back", "ask how the letter went, when he puts the pen down"),
}
# ONLY (05:21): the moments of the first round that made it speak without a wish: box (asked_beside.py's), bridge, drawing, hat. `sigh` and `stretch` left out: he leans back and turns to it, and it speaks whatever they asked.
A.MOMENTS["box"] = ("he put a small red box on the desk, right in front of you", "a small red box I have never seen, I want to know what is in it")
A.MOMENTS = {m: A.MOMENTS[m] for m in os.environ["ONLY"].split(",")} if os.environ.get("ONLY") else {m: v for m, v in A.MOMENTS.items() if m != "box"}
if __name__ == "__main__":
    jobs = [(s, m, n, r) for r in range(int(os.environ.get("RUNS", "1"))) for n in range(4) for m in A.MOMENTS for s in A.SIDES]; random.shuffle(jobs)
    with cf.ThreadPoolExecutor(int(os.environ.get("ATONCE", "1"))) as pool: got = list(pool.map(A.one, jobs))
    json.dump(got, open(os.environ["OUT"], "w"), ensure_ascii=False); ok = [r for r in got if "failed" not in r]; print("failed", len(got) - len(ok))
    talks = lambda s, m: [bool(r["talk"]) for r in ok if (r["side"], r["moment"]) == (s, m)]
    good = [m for m in A.MOMENTS if "none" not in A.SIDES or 2 * sum(talks("none", m)) >= len(talks("none", m))]; print("moments that count:", good)
    for s in A.SIDES:
        x = [t for m in good for t in talks(s, m)]; print(f"ROW | {s} | speaks in {sum(x)} of {len(x)} |", {m: f"{sum(talks(s, m))}/{len(talks(s, m))}" for m in A.MOMENTS})
