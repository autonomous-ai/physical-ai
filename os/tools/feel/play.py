"""One machine's plays: a lamp for each of its two parts of eight."""
import os, subprocess, sys, time
here = os.path.dirname(os.path.abspath(__file__)); machine, programs, root = int(sys.argv[1]), sys.argv[2], sys.argv[3]; running = []
for n in range(2):
    out = open(f"{root}/{n}.txt", "w")
    running.append(subprocess.Popen([sys.executable, "-B", "-I", f"{here}/moments.py", programs, f"{root}/l{n}", f"{here}/answers.json", str(machine * 2 + n), "16"],
                                    env=dict(os.environ, REST="3"), stdout=out, stderr=subprocess.STDOUT)); time.sleep(5)
for n, one in enumerate(running): one.wait(); print(open(f"{root}/{n}.txt").read(), flush=True)
subprocess.run([sys.executable, "-B", "-I", f"{here}/small.py", *[f"{root}/l{n}" for n in range(2)]], check=True)
