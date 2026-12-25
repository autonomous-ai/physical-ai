"""One machine's plays: plan.py says which."""
import os
import subprocess
import sys
import time

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, here)
from plan import plan  # noqa: E402

what, lamps = plan(int(sys.argv[1]))
programs, root = sys.argv[2], sys.argv[3]
running = []
for number, asked in enumerate(lamps):
    script = [f"{here}/feelings.py", programs, f"{root}/l{number}", *asked.split(":")] if what == "feelings" else \
        [f"{here}/lift_count.py", programs, f"{root}/l{number}", asked]
    with open(f"{root}/{number}.txt", "w") as out:
        running.append(subprocess.Popen([sys.executable, "-B", "-I", *script], env=dict(os.environ, REST="3" if what == "feelings" else "3600"),
                                        stdout=out, stderr=subprocess.STDOUT))
    time.sleep(5)
for number, lamp in enumerate(running):
    lamp.wait()
    print(open(f"{root}/{number}.txt").read(), flush=True)
