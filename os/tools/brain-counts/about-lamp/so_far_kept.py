"""so_far.py with the key through a pipe, and each answer kept as it comes (KEEP), so that a run that is cut goes on where it was."""
import json, os, sys, threading
D = os.path.dirname(os.path.abspath(__file__)) + "/os/tools/brain-counts/about-lamp"; sys.path.insert(0, D)
r, w = os.pipe(); os.write(w, os.environ.pop("LAMP_SENSOR_RELAY_KEY").encode()); os.close(w)
sys.argv = ["so_far.py", "--url", os.environ.pop("LAMP_SENSOR_RELAY_BASE"), "--key-file", f"/dev/fd/{r}", *sys.argv[1:]]
import urllib.request
named = urllib.request.build_opener(); named.addheaders = [("User-Agent", "so-far")]; urllib.request.install_opener(named)
import so_far
keep, lock, was = os.environ["KEEP"], threading.Lock(), so_far.ask; had = {}
if os.path.exists(keep): had = {(a, t): (x, s) for a, t, x, s in map(json.loads, open(keep))}
def ask(given, key, asks, text):
    k = (asks[:9] + str(len(asks)), text)
    if k in had: return had[k]
    x = was(given, key, asks, text)
    if x[0] is not None:
        with lock: open(keep, "a").write(json.dumps([*k, *x]) + "\n")
    return x
so_far.ask = ask; so_far.main()
