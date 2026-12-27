"""play.py quiet|over OUT.csv  : plays one block of list.csv and writes when each line began and ended (this Mac's clock, ms).
It changes no volume and takes no turn: whoever starts it holds the lamp's turn and has set the volume.
  quiet  130 lines, about 8 minutes: 40 at 0.1 with ten "Hey Lamp", the same at 0.05, then Sounds' thirty at 1.0.
         The lamp must say nothing all through, also not when asked.
  over   two minutes of nothing (the lamp's voice alone), then twenty "Hey Lamp", about 6 s apart, two minutes more.
         The lamp must be speaking all through, and must not stop at its name.
A stop (Ctrl-C) leaves what was played so far in OUT.csv."""
import csv, os, subprocess, sys, time
T = __import__("os").path.expanduser("~/lamp-tools/sound-tonight-1227/")
block, out = sys.argv[1:3]; dry = "--dry" in sys.argv
rows = [r for r in csv.DictReader(open(T + "list.csv")) if r["block"] == block]
if not rows: sys.exit("no such block")
if os.path.exists(out): sys.exit("OUT exists already")
now = lambda: round(time.time() * 1000)
with open(out, "w", newline="") as f:
    w = csv.writer(f); w.writerow(["nr", "kind", "voice", "loudness", "from_ms", "to_ms", "clip", "words"])
    print("begin", now(), len(rows), "lines", flush=True)
    if not dry: time.sleep(2)
    for r in rows:
        a = now()
        if not dry: subprocess.run(["afplay", "-v", r["loudness"], r["clip"]], check=True)
        w.writerow([r["nr"], r["kind"], r["voice"], r["loudness"], a, now(), r["clip"], r["words"]]); f.flush()
        if not dry: time.sleep(float(r["gap_s"]))
    print("end", now(), flush=True)
