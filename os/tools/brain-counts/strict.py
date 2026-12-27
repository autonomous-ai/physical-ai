"""strict.py SCRIPT ARGS: as usage_count.py, and by the PM's rule of 8111258369: a limit on the answer's length (MOST), no second try, and the
count ends itself at the first call that fails or takes over 20 s, or at the minute END=HHMM."""
import os, sys, json, time, threading, urllib.request
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import usage_count as U
inner = urllib.request.urlopen; END = os.environ.get("END", "9999"); MOST = int(os.environ.get("MOST", "700")); took = []
def stop(why): print("STOPPED:", why, flush=True); U.end(); os._exit(3)
class Timed:
    def __init__(s, a, t): s.a, s.t = a, t
    def __getattr__(s, n): return getattr(s.a, n)
    def read(s, *n):
        try: x = s.a.read(*n)
        except Exception as e: stop("reading: " + type(e).__name__)
        d = time.time() - s.t; took.append(d)
        if d > 20: stop(f"a call took {d:.0f} s")
        return x
    def __iter__(s): return iter(s.a)
    def __enter__(s): s.a.__enter__(); return s
    def __exit__(s, *e): return s.a.__exit__(*e)
def opened(q, *a, **k):
    if time.strftime("%H%M") >= END: stop("the row is over")
    b = json.loads(q.data); b.setdefault("max_tokens", MOST); q.data = json.dumps(b).encode(); k["timeout"] = 20; t = time.time()
    try: return Timed(inner(q, *a, **k), t)
    except Exception as e: stop(f"no answer: {getattr(e, 'code', type(e).__name__)} after {time.time() - t:.0f} s")
urllib.request.urlopen = opened
if __name__ == "__main__":
    import atexit, runpy
    atexit.register(lambda: took and print(f"TOOK half {sorted(took)[len(took)//2]:.2f} s · nine in ten {sorted(took)[len(took)*9//10]:.2f} s", flush=True))
    sys.argv = sys.argv[1:]; sys.path.insert(0, os.path.dirname(os.path.abspath(sys.argv[0]))); runpy.run_path(sys.argv[0], run_name="__main__")
