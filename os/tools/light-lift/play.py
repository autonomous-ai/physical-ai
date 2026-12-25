"""One machine's calls: plan.py says which, lift_count.py plays and judges them."""
import os
import subprocess
import sys
import time

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, here)
from plan import plan  # noqa: E402

rest, lamps = plan(int(sys.argv[1]))
programs, root = sys.argv[2], sys.argv[3]
running = []
for number, cases in enumerate(lamps):
    with open(f"{root}/{number}.txt", "w") as out:
        running.append(subprocess.Popen([sys.executable, "-B", "-I", f"{here}/lift_count.py", programs, f"{root}/l{number}", *cases],
                                        env=dict(os.environ, REST=str(rest)), stdout=out, stderr=subprocess.STDOUT))
    time.sleep(30 if len(lamps) > 1 else 0)
for number, lamp in enumerate(running):
    lamp.wait()
    print(open(f"{root}/{number}.txt").read(), flush=True)
