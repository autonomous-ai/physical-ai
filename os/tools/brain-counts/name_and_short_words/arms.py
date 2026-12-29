"""The piece at a stop sound, as the lamp cuts it, and with 0.3 s of nothing behind it: who writes a "stop" or "wait" nobody said?  arms.py OUT.json"""
import json, sys, os, collections, re, statistics as st, concurrent.futures as cf, random
from stop_read import read, H, W
if __name__ == "__main__":
    M = json.load(open(H + "/stops/plan.json")); J = []
    for m in M:
        y = open(H + "/stops/" + m["file"], "rb").read(); open(H + "/stops/q-" + m["file"], "wb").write(y + bytes(9600))
        for who in ("parakeet", "nova"): J += [(dict(m, arm="as it is"), who), (dict(m, arm="quiet behind", file="q-" + m["file"]), who)]
    random.Random(3).shuffle(J)
    with cf.ThreadPoolExecutor(2) as e: Z = list(e.map(read, J))
    json.dump(Z, open(sys.argv[1], "w")); print("errors", sum("error" in z for z in Z))
    for real in (False, True):
        for who in ("parakeet", "nova"):
            for arm in ("as it is", "quiet behind"):
                X = [z for z in Z if z["real"] == real and z["who"] == who and z["arm"] == arm and "error" not in z]; h = [z for z in X if W.search(z["got"])]
                print("a stop or wait in the line" if real else "none said", "|", who, "|", arm, "| n", len(X), "writes one", len(h), "no word", sum(not z["got"].strip() for z in X), "s", st.median(z["s"] for z in X if z.get("s")))
