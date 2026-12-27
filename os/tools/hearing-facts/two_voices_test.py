"""python3 -I two_voices_test.py: the count against lines whose answers are known. Every word is invented."""
import json, os, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
SAID = ["Hey Lamp, what time is it in Lisbon?", "Hey Lamp, set a timer for ten minutes.", "Hey Lamp, who wrote Hamlet?"]
LINES = [  # its words as it was over, the question (words, theirs) or none
    ("Hey Lamp, what time is it in Lisbon?", None),
    ("Kayla, what time is it in Lisbon?", None),  # A name read wrongly is nobody else.
    ("and now the news Hey Lamp, set a timer for ten minutes.", ("and now the news Hey Lamp, set a timer for ten minutes. In the north", (4, 12))),
    ("Hey Lamp, who wrote Hamlet? It was cloudy all day", ("Hey Lamp, who wrote Hamlet? It was cloudy all day", (0, 7))),
    ("Hey Lamp, who wrote", ("news Hey Lamp, who wrote Hamlet? It rained", (1, 5))),
    ("Hey Lamp, set a timer for ten minutes. Yes dear", ("Hey Lamp, set a timer for ten minutes. Yes dear", None)),
    ("We went to the sea and it was cold.", None),
    ("Oh dear me Hey Lamp, who wrote Hamlet?", None), ("Hey Lamp, who wrote Hamlet? Oh dear me", None), ("Oh dear me Hey Lamp, who wrote Hamlet?", None)]
SOUNDS = {2: 0.95, 3: 0.95, 5: 0.6, 7: 0.6, 8: 0.95}
def run(*more):
    with tempfile.TemporaryDirectory() as at:
        with open(os.path.join(at, "bus.jsonl"), "w") as bus:
            tell = lambda t, b: print(json.dumps({"t": t, "at": 1, "b": b}), file=bus)
            for n, (words, asked) in enumerate(LINES):
                line = f"l-{n}"
                if n in SOUNDS: tell("name/heard", {"hearing": n * 9_000_000 + 500_000, "score": SOUNDS[n]})
                if asked:
                    tell("hearing/line", {"line": line, "until_us": 5, "since_name": True, "words": asked[0], "final": False})
                    tell("call/pause", {"line": line, "until_us": 5, "finished": "yes" if asked[1] else "no", **({"theirs": asked[1]} if asked[1] else {})})
                if n == 8: tell("call/pause", {"line": line, "until_us": 9, "finished": "no", "others_follow": True})
                tell("call/verdict", {"line": line, "called": {"open": True, "why": "name"}, "settled": True})
                tell("hearing/line", {"line": line, "final": True, "words": words, "start_us": n * 9_000_000, "sound": {"for_ms": 4000, "heard_by": "nova"}})
        said = os.path.join(at, "x.tsv")
        with open(said, "w") as file: print(*(f"{n}\t{text}" for n, text in enumerate(SAID)), sep="\n", file=file)
        return subprocess.run([sys.executable, "-I", os.path.join(HERE, "two_voices.py"), *(["--said", said, *more[1:]] if more else []), at], capture_output=True, text=True, check=True).stdout
out = run("said")
for row in ("| called lines | 10 |", "| in which the mind was asked whose words | 4 |", "| told which words are the caller's | 3 |", "| they may go on | 1 |",
            "| none | 3 | 0 | 1 |", "| before | 3 | 10 | 1 |", "| behind | 3 | 10 | 2 |", "| not placed | 1 | | |",
            "| somebody else behind them | 4 | 1 | 1 | 1 | 1 |", "| only the caller, up to here | 0 | 0 | 0 | 0 | 0 |", "| asked | 1 | 2 |",
            "| a sure sound of the name, not asked | 0 | 1 |", "| one that wasn't sure, not asked | 1 | 0 |", "| no sound of the name, not asked | 1 | 0 |", "6 read by the talk's reader"):
    assert row in out, f"{row}\n{out}"
assert "1 at a pause of which the judge said that another had spoken on, 0 of these never asked" in out
SOUNDS[8] = 0.5
assert "1 of these never asked about, as no sound of the name was sure, 1 of those with another's words behind" in run("said")
assert "**9 of 10 called lines were placed" in out
assert "nobody can tell" in run() and "Lisbon" not in out and "l-1" not in out
assert "\tl-3\tbehind\t0\t5" in run("said", "--which")
print("ok")
