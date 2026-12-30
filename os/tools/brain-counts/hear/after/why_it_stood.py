#!/usr/bin/env python3
"""Each hole in an answer (0.7 s of silence and more, by `speaker/played`): what did the lamp know of the line that was being said, as it fell silent and as it went on?

    why_it_stood.py [-v] RUN…     # RUN/cases.jsonl(.gz), RUN/lamp/{hearing_turn,call_pause,call_verdict,speaker_played,talk_state}.jsonl(.gz)
Everything by the lamp's own clock (`at_us`). Numbers alone."""
import base64, collections, gzip, json, os, statistics as st, sys
def topic(r, n):
    p = f"{r}/lamp/{n}.jsonl"; p = p if os.path.exists(p) else p + ".gz"; out = []
    for l in (gzip.open if p.endswith(".gz") else open)(p, "rt", errors="replace"):
        try: x = json.loads(l); out.append((x["header"]["at_us"] / 1e6, json.loads(base64.b64decode(x["payload_b64"]))))
        except (ValueError, KeyError): pass
    return sorted(out, key=lambda x: x[0])
def last(S, t, ok=lambda b: True):
    got = None
    for u, b in S:
        if u > t: break
        if ok(b): got = (u, b)
    return got
for r in [a for a in sys.argv[1:] if a[0] != "-"]:
    T, P, V, S = (topic(r, n) for n in ("hearing_turn", "call_pause", "call_verdict", "speaker_played")); bits = {}
    for t, b in S:
        if (b.get("level") or 0) > .001 and b.get("of"):
            q = bits.setdefault(b["of"], [])
            if q and t - q[-1][1] < .7: q[-1][1] = t
            else: q.append([t, t])
    began, C, H, K, W, Q = collections.Counter(), collections.Counter(), [], collections.Counter(), [], []
    for of, q in bits.items():
        for a, b in zip(q, q[1:]):
            x, y = a[1], b[0]; H.append(y - x)
            open_ = last(T, x + .15); now = open_ and open_[1].get("state") in ("speaking", "pausing", "resumed", "goes_on") and open_[1]
            others = lambda t, l: (last(P, t, lambda p: p["line"] == l and "to_others" in p) or (0, {}))[1].get("to_others")
            began["a line open, " + now["state"] if now else "no line open"] += 1
            # which lines were said within the hole, and when was each known to be somebody else's?
            L = []; [L.append(m["line"]) for t, m in T if x - .3 <= t <= y and m["line"] not in L and m.get("state") != "ended"]
            C[len(L)] += 1
            known = [min([t for t, p in P if p.get("line") == l and p.get("to_others")] + [t for t, v in V if v.get("line") == l and v.get("settled") and not (v.get("called") or {}).get("open")] or [None], key=lambda z: (z is None, z)) for l in L]
            early = any(p["line"] in L and p.get("to_others") and t < y for t, p in P)
            got = [k for k in known if k is not None and k < y + .05]
            if got: Q.append((y - max(got), (max(got) - x) / (y - x)))
            end = max([t for t, m in T if m["line"] in L and m.get("state") == "ended" and t <= y + .2] or [0])
            K["told `to_others` while it stood" if early else "never told `to_others`"] += 1
            if end: W.append(y - end)
            if "-v" in sys.argv: print(f"  {of[-9:]} hole {y - x:.1f}s", now and now["state"], "| lines", len(L), "| known others' at", [round(k - x, 1) if k else None for k in known], "| last line over at", round(end - x, 1) if end else None, "| to_others before it went on" if early else "")
    q = [round(v, 1) for v in st.quantiles(H, n=4)] if len(H) > 1 else H
    print(os.path.basename(r.rstrip("/")), "holes", len(H), "quarters", q, "| as it fell silent:", dict(began), "| lines said in it:", dict(C), "|", dict(K), "| went on this long behind the last line's end, middle", round(st.median(W), 2) if W else None, "of", len(W))
    print(f"   known to be others' before it went on: {len(Q)} of {len(H)}; it went on this long behind that, middle {st.median(d for d, _ in Q):.2f} s, over 0.3 s at {sum(d > .3 for d, _ in Q)}; and that came after {100 * st.median(f for _, f in Q):.0f} of 100 of the hole") if Q else None
    print("   `to_others` said yes in the whole run", sum(bool(p.get("to_others")) for _, p in P), "of", len(P), "pauses;", "goes_on", sum(m.get("state") == "goes_on" for _, m in T), "of", len(T), "turns")
