"""python3 test_would_open.py: made-up calls."""
import json, os, subprocess, sys, tempfile
from would_open import calls, stretches

SECOND = 1_000_000
name = lambda s, score, hearing=None: (s * 1000, int(s * SECOND), "name/heard", {"score": score, "ago_ms": 200, "hearing": int((hearing or s - 0.2) * SECOND)})
line = lambda start, end, words, **more: (end * 1000, end * SECOND, "hearing/line", {"line": f"l-{start}", "final": True, "start_us": start * SECOND, "words": words, **more})

assert calls([name(10.2, 0.6), name(10.3, 0.93, 10.0), line(10, 12, "Hey, Lamp. What time is it?")]) == ([0.93], 0)
assert calls([line(10, 12, "Hey Lamp.")]) == ([0], 0), "a call without any sound told counts"
assert calls([name(10.3, 0.82), line(10, 12, "Lamp, stop.")]) == ([0.82], 0)
assert calls([name(10.3, 0.95), line(10, 12, "I like the lamp there.")]) == ([], 1), "a mention is no call"
assert calls([name(10.3, 0.95), line(10, 12, None)]) == ([], 1)
assert calls([name(5, 0.95), line(10, 12, "Hey Lamp.")]) == ([0], 1), "a name long before isn't its"
assert calls([line(10, 12, "Hey Lamp.", opened="typed")]) == ([], 0)
assert calls([name(10.3, 0.95), line(10, 12, "Hey Lamp."), name(20.3, 0.7), line(20, 22, "Hi Lamp!")]) == ([0.95, 0.7], 0)
assert calls([name(10.3, 0.95), line(10, 12, "Hey, man."), name(12.5, 0.99), line(10, 13, "Hey Lamp.")]) == ([0.95], 1), "ended twice, one call"
# The power goes at 100 s and the lamp's clock begins anew: a sound from before the cut lies in no line behind it.
cut = lambda row, by: (row[0] + by, *row[1:])
day = [name(10.3, 0.95), line(10, 12, "Hey Lamp.")] + [cut(row, 500_000) for row in (line(10, 12, "Hey Lamp."), name(20.3, 0.7))]
assert [calls(part) for part in stretches(day)] == [([0.95], 0), ([0], 0)]
# A record without the lamp's clock is refused, and not answered with "0 of 1".
with tempfile.TemporaryDirectory() as folder:
    for stamped, code, says in ((True, 0, "1 of 1 calls sound at least 0.9"), (False, 2, "NOT COUNTED, no stamp in it (2 rows")):
        path = os.path.join(folder, str(stamped))
        with open(path, "w") as file:
            for at, stamp, topic, body in (name(10.3, 0.95), line(10, 12, "Hey Lamp.")):
                file.write(json.dumps({"t": topic, "at": at, "b": body, **({"at_us": stamp} if stamped else {})}) + "\n")
        run = subprocess.run([sys.executable, "-B", "would_open.py", path], capture_output=True, text=True)
        assert run.returncode == code and says in run.stdout, run
print("it says what it should")
