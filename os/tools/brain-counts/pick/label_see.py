"""Can the talk read a label in the picture `see` hands it, and at which size (Builder 4's half page on `see`, 8067408294, 5)?
`handed`: the talk has called `see` and gets one picture as the tool's answer; what it says is held against the label's three lines. `calls`: only the question; does it call `see` by itself?
The pictures and the scorer are label_pictures.py's: invented words, drawn. Nothing was run by its writer but a made-up model.
SIDE (kept: pick16's side with `see` in its list), RUNS (1: 96 handed and 16 calls), AT_ONCE (2), PICTURES (the folder label_pictures.py wrote), OUT."""
import base64, collections, concurrent.futures as cf, json, os, random, statistics as st
os.environ.setdefault("MIND", "talk"); import pick16 as K, label_pictures as P
SY, TS = K.SIDES[os.environ.get("SIDE", "kept")]; WHERE = os.environ["PICTURES"]; ALL = json.load(open(os.path.join(WHERE, "labels.json")))
assert any(t["function"]["name"] == "see" for t in TS), "this side has no `see`"
ASKED = ["What does this label say?", "Can you read this label for me?"]
def body(ms): return {"model": "deepseek-flash", "messages": ms, "temperature": .3, "thinking": {"type": "disabled"}, "stream": True, "tools": TS}
def one(j):
    kind, entry, side, line = j; ms = [{"role": "system", "content": SY}, {"role": "user", "content": line}]
    if kind == "handed":
        pic = "data:image/jpeg;base64," + base64.b64encode(open(os.path.join(WHERE, entry["files"][side]), "rb").read()).decode()
        ms += [{"role": "assistant", "content": "", "tool_calls": [{"id": "c0", "type": "function", "function": {"name": "see", "arguments": "{}"}}]},
               {"role": "tool", "tool_call_id": "c0", "content": [{"type": "text", "text": json.dumps({"ok": True, "result": {"seen_ms_ago": 90}})}, {"type": "image_url", "image_url": {"url": pic}}]}]
    a = K.stream(body(ms))
    if a is None: return None
    said, calls, word, _, took = a; said = K.spoken(said)
    return dict(kind=kind, scene=entry["scene"], side=side, letters=entry["letters_px"], said=said, calls=[c["name"] for c in calls], first=word, took=took, lines=P.score(entry, said))
def show(R):
    q = [r for r in R if r["kind"] == "calls"]
    if q: print(f"asked, no picture yet: calls see {sum(r['calls'] == ['see'] for r in q)} of {len(q)}; else {collections.Counter(tuple(r['calls']) for r in q if r['calls'] != ['see']).most_common(4)}")
    H = [r for r in R if r["kind"] == "handed"]
    for side in map(str, P.SIDES):
        q = [r for r in H if r["side"] == side]; w = sorted(r["first"] for r in q if r["first"])
        if w: print(f"{side:>5} px: first word {st.median(w):.2f} s, 9 of 10 by {w[int(.9 * len(w))]:.2f}; another call instead of words {sum(bool(r['calls']) for r in q)} of {len(q)}")
    print("letters' height in the 1280 picture: read / wrong / not given, at", ", ".join(map(str, P.SIDES)))
    for tall in sorted({h for r in H for h in r["letters"]}, reverse=True):
        cells = []
        for side in map(str, P.SIDES):
            c = collections.Counter(l for r in H if r["side"] == side for h, l in zip(r["letters"], r["lines"]) if h == tall); cells.append(f"{c['read']:3}/{c['wrong']}/{c['none']}")
        print(f"{tall:4} px ", "   ".join(cells))
    for r in H:
        if "wrong" in r["lines"]: print("  wrong:", r["scene"], r["side"], r["lines"], r["said"][:160])
if __name__ == "__main__":
    J = [("handed", e, str(s), ASKED[(n + k) % 2]) for k in range(int(os.environ.get("RUNS", "1"))) for n, e in enumerate(ALL) for s in P.SIDES] + [("calls", e, "", ASKED[n % 2]) for n, e in enumerate(ALL[::2])]
    random.shuffle(J)
    with cf.ThreadPoolExecutor(int(os.environ.get("AT_ONCE", "2"))) as x: R = [r for r in x.map(one, J) if r]
    json.dump(R, open(os.environ.get("OUT", "label_see.json"), "w")); print(len(R), "of", len(J), "answered"); show(R)
