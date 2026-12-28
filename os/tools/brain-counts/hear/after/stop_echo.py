"""Echo's `over_voice` of names-b and night35: every played line to our own Parakeet alone, all at once, as 2 s that end 0.08 s behind it: has it "stop" or "wait", and how soon? stop_echo.py OUT.jsonl    Never to another reader (PM, 28 Dec, 20:55)."""
import sys, os, json, wave, re, statistics as st, concurrent.futures as cf
import stop_read as q
H = q.H; O = H + "/echo-ov/"; M = []
for n in ("names-b", "night35"):
    w = wave.open(O + n + ".over_voice.wav"); assert (w.getframerate(), w.getnchannels(), w.getsampwidth()) == (16000, 1, 2); pcm = w.readframes(w.getnframes())
    for l in open(O + n + ".lines.tsv"):
        a, b, kind, f = l.rstrip("\n").split("\t"); a, b = float(a), float(b); e = b + .08; s = max(a - .9, e - max(2.0, b - a + .3)); name = f"echo-{n}-{f}.pcm"
        open(H + "/stops/" + name, "wb").write(pcm[int(s * 16000) * 2:int(e * 16000) * 2]); M.append(dict(file=name, list=n, kind=kind, long=round(b - a, 2)))
if __name__ == "__main__":
    with cf.ThreadPoolExecutor(2) as p: R = list(p.map(q.read, [(m, "parakeet") for m in M]))
    open(sys.argv[1], "w").write("\n".join(json.dumps(r) for r in R)); print("errors", sum("error" in r for r in R)); R = [r for r in R if "error" not in r]
    for n in ("names-b", "night35"):
        for k in ("stop", "name"): Z = [r for r in R if r["list"] == n and r["kind"] == k]; print(n, k, len(Z), "with stop or wait", sum(bool(q.W.search(r["got"])) for r in Z), "nothing written", sum(not r["got"] for r in Z))
    s = sorted(r["s"] for r in R if r["s"]); print("s: middle", st.median(s), "9 of 10", s[int(.9 * len(s))]); [print(r["list"], r["kind"], r["file"][-6-4:], r["long"], repr(r["got"])) for r in R]
