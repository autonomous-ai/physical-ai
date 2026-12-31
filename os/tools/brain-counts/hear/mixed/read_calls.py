#!/usr/bin/env python3
"""The hundred calls of calls_mixed.py through our own reader, Parakeet, as pai-hear asks it live: does the text have the lamp's name, how late, and how many calls does that save that the ear isn't sure of?

    read_calls.py read SET OUT.jsonl --at alone|10|5|0|none [--limit N]     none: the same places without any call. Begun again it goes on. RELAY_ENV: the file that holds address and key; TOOLS: the folder with stt_arm_deepgram.py
    read_calls.py nova SET OUT.jsonl EAR.json --at …                       the better reader for each line with a sign of the name (0.5) where neither the ear nor Parakeet has it, as the lamp does (`begins_better`; Hearing, 8242328425)
    read_calls.py tell SET OUT.jsonl EAR.json                               EAR.json: calls_mixed.py's own result
    read_calls.py --test                                                    a made-up reader, no connection

As the lamp: the same query and hint (`stream.rs`, `settings.rs`), blocks of 10 ms at the speed they were spoken, `Finalize` at the end; the name is there where "lamp" stands as a word (`has_name`), nothing like it.
Not as the lamp: the line begins 4 s before the call, whatever the lamp's own ear would have taken for its beginning; no second try; the relay's own address; `Finalize` at the end alone and not at each pause; Nova is asked live as well, where the lamp sends the line as one file.
Two at a time. Two failures in a row end it. The sound is free or a computer's; the words stay in OUT, `tell` prints none."""
import sys, os, re, json, time, argparse, threading, urllib.parse, collections, concurrent.futures as cf
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
PATH, NOVA, BEFORE, BEHIND = "/api/v1/ai/v1/ws/parakeet/audio/transcriptions", "/api/v1/ai/v1/ws/audio/transcriptions", 4.0, 1.5
Q = [("model", "nova-3-general"), ("encoding", "linear16"), ("sample_rate", "16000"), ("channels", "1"), ("language", "en"), ("smart_format", "true"), ("interim_results", "true"), ("endpointing", "300"), ("vad_events", "true"), ("keyterm", "Lamp"), ("keyterm", "Hey Lamp")]
name = lambda t: any(w.lower() == "lamp" for w in re.split(r"[\W_]+", t))
def live(path=PATH):
    sys.path.insert(0, os.environ["TOOLS"]); import stt_arm_deepgram as arm; f = os.environ["RELAY_ENV"]
    return arm.Socket(arm.read_key(f, "LAMP_SENSOR_RELAY_BASE").rstrip("/").replace("https://", "wss://", 1) + path + "?" + urllib.parse.urlencode(Q, quote_via=urllib.parse.quote), {"Authorization": "Token " + arm.read_key(f, "LAMP_SENSOR_RELAY_KEY")})
def ask(socket, pcm, pace=1.0):
    """[(seconds since the sound began, text so far, for good)], and whether it said the end"""
    s = socket(); told, fin, done, end = [], [], threading.Event(), [0]
    t0 = time.monotonic()
    def hear():
        while True:
            try: m = s.receive()
            except (ConnectionError, OSError): return
            if m is None: return
            r = json.loads(m)
            if r.get("type") != "Results": continue
            t = (r["channel"]["alternatives"][0].get("transcript") or "").strip(); told.append((round((time.monotonic() - t0) / pace, 2), " ".join(x for x in fin + [t] if x), bool(r.get("is_final"))))
            if r.get("is_final"): fin.append(t)
            if end[0] and r.get("from_finalize"): done.set()
    threading.Thread(target=hear, daemon=True).start()
    for k in range(len(pcm) // 320): time.sleep(max(0, t0 + k * .01 * pace - time.monotonic())); s.send(pcm[k * 320:k * 320 + 320], 2)
    end[0] = 1; s.send(b'{"type":"Finalize"}', 1); ok = done.wait(4); s.close(); return told, " ".join(x for x in fin if x), ok
def one(j):
    import calls_mixed as c, numpy as np
    out, p, at, path = j; y = c.pcm(f"{out}/c{p['n']}.wav")
    if at == "none": s = int((p["at"] - BEFORE) * c.RATE); x = c.pcm(f"{out}/{p['on']}.wav")[s:s + int((BEFORE + BEHIND) * c.RATE) + len(y)] * 10 ** (-10 / 20)
    else: x = c.piece(out, p, at if at == "alone" else int(at), BEFORE)[:int((BEFORE + BEHIND) * c.RATE) + len(y)]
    try: told, text, ok = ask(lambda: live(path), x.astype("<i2").tobytes())
    except Exception as e: return {"n": p["n"], "at": at, "bad": type(e).__name__}
    return {"n": p["n"], "at": at, "told": told, "text": text, "ended": ok}
def signs(a, P):
    """by EAR.json, for each loudness and call: (sure, a sign); where no call is, by the whole sound's own hearings within the piece"""
    D = json.load(open(a.ear)); E = collections.defaultdict(dict)
    for n, at, H in D["calls"]: e = P[n]["ends"]; near = [h for h in H if e - .6 <= h[0] <= e + 1.5]; E[at][n] = (any(h[1] is not None for h in near), max((h[2] for h in near), default=0) >= .5)
    for n, p in P.items(): near = [h for h in D["none"] if h[0] == p["on"] and p["at"] - BEFORE <= h[1] <= p["at"] + 5]; E["none"][n] = (any(h[2] is not None for h in near), any(h[3] >= .5 for h in near))
    return E
def nova(a):
    P = {p["n"]: p for p in json.load(open(a.set + "/places.json"))}; E = signs(a, P); R = [r for r in map(json.loads, open(a.out)) if r["at"] == a.at]; done = {r["n"] for r in R if r.get("by") == "nova"}
    read(a, [(a.set, P[r["n"]], a.at, NOVA) for r in R if not r.get("by") and r["n"] not in done and E[a.at][r["n"]][1] and not name(r["text"]) and (a.at == "none" or not E[a.at][r["n"]][0])], "nova")
def read(a, J=None, by=None):
    P = json.load(open(a.set + "/places.json")); had = {(r["n"], r["at"]) for r in map(json.loads, open(a.out))} if os.path.exists(a.out) else set(); J = J if by else [(a.set, p, a.at, PATH) for p in P if (p["n"], a.at) not in had][:a.limit]; row = n = 0
    with cf.ThreadPoolExecutor(2) as e, open(a.out, "a") as f:
        os.chmod(a.out, 0o600)
        for i in range(0, len(J), 2):
            for r in e.map(one, J[i:i + 2]):
                row = row + 1 if "bad" in r else 0
                if "bad" in r: print("not read:", r["bad"], file=sys.stderr)
                else: f.write(json.dumps({**r, **({"by": by} if by else {})}) + "\n"); f.flush(); n += 1
            if row >= 2: sys.exit(f"two failures in a row: ended, {n} read")
    print(n, "read,", a.at, by or "")
def tell(a):
    P = {p["n"]: p for p in json.load(open(a.set + "/places.json"))}; R, B = collections.defaultdict(dict), collections.defaultdict(dict); [(B if r.get("by") else R)[r["at"]].__setitem__(r["n"], r) for r in map(json.loads, open(a.out))]; E = signs(a, P)
    print("| the call | read | the ear sure | Parakeet has the name | ear or Parakeet | saved by Parakeet | Nova has it, of those asked | **all three** | nobody |\n|---|---:|---:|---:|---:|---:|---:|---:|---:|")
    for at in [x for x in ("alone", "10", "5", "0") if x in R]:
        for k, f in [("all", lambda p: 1)] + [(x, lambda p, x=x: p["kind"] == x) for x in ("over their talk", "in a gap", "a film")] + [(x, lambda p, x=x: p["call"] == x) for x in ("Hey Lamp", "Hi Lamp", "Hello Lamp", "Good morning Lamp")]:
            N = {n for n in R[at] if f(P[n])}; w = {n for n in N if name(R[at][n]["text"])}; s = {n for n in N if E[at][n][0]}; q = {n for n in N & set(B[at]) if E[at][n][1]} - w - s; b = {n for n in q if name(B[at][n]["text"])}
            print(f"| {at}: {k} | {len(N)} | {len(s)} | {len(w)} | {len(w | s)} | {len(w - s)} | {len(b)} of {len(q)} | **{len(w | s | b)}** | {len(N - w - s - b)} |")
        late = sorted(next(t for t, x, _ in r["told"] if name(x)) - BEFORE - P[n]["ends"] for n, r in R[at].items() if any(name(x) for _, x, _ in r["told"]))
        if late: print(f"\n{at}: the name first stands in Parakeet's text {late[len(late) // 2]:.2f} s behind the end of it in the middle, nine in ten within {late[int(len(late) * .9)]:.2f} s ({len(late)}); written once and taken back: {sum(any(name(x) for _, x, _ in r['told']) and not name(r['text']) for r in R[at].values())}; nothing written: {sum(not r['text'] for r in R[at].values())}; no end told: {sum(not r['ended'] for r in R[at].values())}\n")
    if "none" in R: print(f"no call in it: the name in Parakeet's text {sum(name(r['text']) for r in R['none'].values())} of {len(R['none'])}, in Nova's {sum(name(r['text']) for r in B['none'].values())} of {len(B['none'])} asked, those with a sign; the ear sure in {sum(E['none'][n][0] for n in R['none'])}")
class Made:
    """hears nothing; tells "Hey", then "Hey Lamp" and at the end the whole"""
    def __init__(s): import queue; s.q, s.n = queue.Queue(), 0
    def send(s, b, kind):
        say = lambda t, **k: s.q.put(json.dumps({"type": "Results", "channel": {"alternatives": [{"transcript": t}]}, **k}))
        if kind == 1: say("Hey Lamp, what time is it?", is_final=True, from_finalize=True); return
        s.n += 1; {50: lambda: say("Hey"), 100: lambda: say("Hey Lamp")}.get(s.n, lambda: 0)()
    def receive(s): return s.q.get()
    def close(s): s.q.put(None)
def test():
    told, text, ok = ask(Made, b"\0" * 320 * 150); assert ok and text == "Hey Lamp, what time is it?" and [name(x) for _, x, _ in told] == [False, True, True] and abs(told[1][0] - 1) < .1, told
    assert name("Hey, LAMP!") and not name("lamps") and not name("Hey Lam"); print("ok")
if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]: test(); sys.exit()
    p = argparse.ArgumentParser(); s = p.add_subparsers(dest="do", required=True); q = s.add_parser("read"); q.add_argument("set"); q.add_argument("out"); q.add_argument("--at", required=True, choices=["alone", "10", "5", "0", "none"]); q.add_argument("--limit", type=int, default=10 ** 9)
    q = s.add_parser("nova"); [q.add_argument(x) for x in ("set", "out", "ear")]; q.add_argument("--at", required=True)
    q = s.add_parser("tell"); [q.add_argument(x) for x in ("set", "out", "ear")]; a = p.parse_args(); globals()[a.do](a)
