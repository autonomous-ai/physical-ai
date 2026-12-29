"""The stored readings of the piece up to the name: is "Lamp" written in it, and is it a call (`has_name` and not `needs_judge` of pai_msgs::address)? is_call.py CALLS.json LOW.json OTHERS.json"""
import json, re, sys
SOUNDS = {"um", "uh", "oh", "ah", "okay", "ok"}; GREET = {"hey", "hi", "hello"}; STOP = ",.!?，。！？"
def name(t): return any(w.lower() == "lamp" for w in re.split(r"[^\w]|_", t or ""))
def judge(t):
    mentioned = greeting = False; opening = True
    for m in re.finditer(r"[^\W_]+", t):
        w = m.group().lower()
        if w == "lamp":
            tail = t[m.end():].lstrip()
            if greeting or opening and (not tail or tail[0] in STOP): return False
            mentioned = True
        greeting = w in GREET; opening = opening and w in SOUNDS
    return mentioned
call = lambda t: name(t) and not judge(t or "")
if __name__ == "__main__":
    A = [z for z in json.load(open(sys.argv[1])) if z["to"] == 150]; B = json.load(open(sys.argv[2])); lost = []
    if B and "to" in B[0]: B = [z for z in B if z["to"] == 150]
    seen = {(z["kind"], z["hearing"]) for z in A}; X = {(z["kind"], z["hearing"]): z for z in B if (z["kind"], z["hearing"]) not in seen}; X.update({(z["kind"], z["hearing"]): z for z in A})
    for kind in sorted({k for k, _ in X}):
        for lo, hi in ((.9, 2), (.8, .9), (.5, .8)):
            Z = [z for z in X.values() if z["kind"] == kind and lo <= z["score"] < hi]
            if not Z: continue
            print(kind, lo, "n", len(Z), "| line written", sum(name(z["got_all"]) for z in Z), "| piece written", sum(name(z["got"]) for z in Z), "a call", sum(call(z["got"]) for z in Z), "| line written, or the piece: written", sum(name(z["got_all"]) or name(z["got"]) for z in Z), "a call", sum(name(z["got_all"]) or call(z["got"]) for z in Z))
            lost += [(kind, lo, z["got"]) for z in Z if name(z["got"]) and not call(z["got"]) and not name(z["got_all"])]
    O = [z for z in json.load(open(sys.argv[3])) if z["how"] == "piece"]; print("other names", len(O), "piece written", sum(name(z["got"]) for z in O), "a call", sum(call(z["got"]) for z in O)); print("what the stricter one loses:", lost)
assert call("Hey Lamp.") and call("Okay. Lamp,") and call("Hello? Hey Lamp") and not call("Look at the lamp.") and not call("Hey man")
