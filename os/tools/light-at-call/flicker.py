"""flicker.py FOLDER...: does the lifted ring change its mind? For each call: every light the ring was given for the call from its first sign until the lift is over.
One light is right; a second, other one is a flicker, told with how long after the first it came."""
import gzip, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import read
calls = flickers = 0
for folder in sys.argv[1:]:
    rows = [json.loads(l) for l in gzip.open(f"{folder}/kept.jsonl.gz", "rt")]
    shows = [(t, v.get("request")) for t, _, topic, v in rows if topic == "light/show"]
    for c in read.read(folder):
        if c.get("void") or c.get("nobody") or c["before"] != "show": continue
        given = []
        for t, r in shows:
            if not c["call"] <= t <= c["end"]: continue
            if r and r["claim"]["source"] == "expression-called":
                light = read.shade(r["light"])
                if not given or given[-1][1] != light: given.append((t, light))
            elif given: break
        calls += 1; flickers += len(given) > 1
        told = "; ".join(f"{light} at {t - c['sign']:+.2f}" for t, light in given) or "no light for the call"
        print(f"{'FLICKER' if len(given) > 1 else 'one    ' if given else 'NONE   '} {folder.rstrip('/').split('/')[-1]}.{c['n']} on {c['light']} {c['act']}: {told}")
print(f"{flickers} of {calls} calls in a show changed the light they lifted to")
