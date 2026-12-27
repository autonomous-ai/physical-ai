"""Made lines, each with a known change; twice.py has to name it, and print no word unless asked."""
import gzip, json, os, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__)); run = tempfile.mkdtemp()
CASES = [("Hey Lamp, what time is it?", "Hey Lamp, what time is it", "same"), ("Hey, ma'am, what time is it?", "Hey Lamp, what time is it?", "only the call at its beginning"),
         ("Hey Lamp, set a timer for 10 minutes.", "Hey Lamp, set a timer for ten minutes.", "a number written otherwise"), ("Hey Lamp, a sausage by train.", "Hey Lamp, how long is it by train?", "words of the request"),
         ("Louder.", None, "nobody spoke, by the second"), (None, "Hey Lamp, hello.", "had none before"), ("Hey Lamp, good night.", "Hey Lamp, goodnight.", "same, parted otherwise")]
with gzip.open(os.path.join(run, "bus.jsonl.gz"), "wt") as o:
    say = lambda at, t, b: o.write(json.dumps({"t": t, "at": at, "by": "x", "b": b}) + "\n")
    for n, (first, second, _) in enumerate(CASES):
        at, line = 100_000 * (n + 1), {"line": f"line-{n:04}", "called": {"open": True}, "start_us": 1}
        say(at, "name/heard", {"score": .95 if n != 1 else .87, "ago_ms": 100})
        say(at + 900, "hearing/line", {**line, "final": False, "until_us": 5, "words": first if n != 3 else "Hey Lamp"})
        if n == 4: say(at + 1500, "speaker/played", {"of": "a", "from": 0, "to": 480})
        say(at + 2000, "hearing/line", {**line, "final": True, "again": "coming", "words": first, "person_sure": 90, "sound": {"for_ms": 1500, "over_room_db": 12, "heard_by": "parakeet"}})
        say(at + 3300, "hearing/line", {**line, "final": True, "again": "better" if second else "none", "words": second})
go = lambda **env: subprocess.run([sys.executable, "-I", os.path.join(HERE, "twice.py"), run], capture_output=True, text=True, env={**os.environ, **env})
out = go(); bad = 0
each = {l.split()[1]: l for l in out.stdout.split("Each line:")[-1].splitlines() if l.strip()}
for n, (*_, want) in enumerate(CASES):
    got = each.get(f"ine-{n:04}", out.stderr[-200:]); ok = f"| {want}," in got and "+1.30 s" in got and ("over the lamp's own voice True" in got) == (n == 4); bad += not ok
    print("ok " if ok else "BAD", want, "|", got.strip()[:150])
ok = not any(w in out.stdout for w in ("time is it", "sausage", "train")) and "sausage" in go(WORDS="1").stdout and "7 lines read twice" in out.stdout; bad += not ok
print("ok " if ok else "BAD", "no word unless asked"); print(out.stdout.split("Each line:")[0] if bad == 0 else out.stdout + out.stderr); sys.exit(bad)
