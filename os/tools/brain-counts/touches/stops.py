#!/usr/bin/env python3
"""Row `pai-gate`: a hand or the button stops the lamp, and a hand at rest stops nothing. From recordings of `tools/touch-plays`.

    python3 -B -I stops.py PLAY...

For each kind of hand: how often the gate asks for a stop, how soon after the finger and after the pads' word, how soon `voice/state` says that
it speaks no more, and whether it talks on in the 5 s behind. Milliseconds. No model, no word.

**Bars, set before any run (29 Dec 2026):** over its words, the stop within 100 ms of the pads' word and the voice quiet within 500 ms of the
finger, 19 of 20 of each kind, and it doesn't talk on; a hand on its head at rest: no stop, none."""
import base64, collections, concurrent.futures, json, os, sys  # noqa: E401


def one(d):
    rows=[]
    for l in open(d+'/bus.jsonl'):
        o=json.loads(l);h=o.get('header')
        if h and o.get('payload_b64') and h['topic'] in('act/request','voice/state','controls/touch','speaker/played','act/now'):
            try: rows.append((h['at_unix_ms'],h['topic'],json.loads(base64.b64decode(o['payload_b64']))))
            except ValueError: pass
    out=[]; stops=[t for t,k,b in rows if k=='act/request' and b.get('from')=='gate' and b['action']['kind']=='stop']
    cs=json.load(open(d+'/cases.json'))['cases']; state=[(t,b) for t,k,b in rows if k=='voice/state']
    for c in cs:
        at=c['at']; end=min([x['at'] for x in cs if x['at']>at]+[c.get('end') or 1e18, at+8000])
        told=[t for t,k,b in rows if k=='controls/touch' and at-50<=t<end][:1]
        st=[t for t in stops if at<=t<end]
        sp=[b for t,b in state if t<=at][-1:]
        spoke=bool(sp and sp[0]['state']=='speaking')
        q=[t for t,b in state if t>at and b['state']!='speaking'][:1]
        on=[t for t,b in state if q and q[0]<t<min(end,q[0]+5000) and b['state']=='speaking'][:1]
        out.append((c['name'],spoke,st[0]-at if st else None,(st[0]-told[0]) if st and told else None,q[0]-at if q else None,(on[0]-q[0]) if on else None,len(st),d))
    return out

def says(times):
    came = sorted(t for t in times if t is not None)
    return f"{len(came)}, middle {came[len(came) // 2]:.0f}, longest {came[-1]:.0f}" if came else "none"


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    with concurrent.futures.ProcessPoolExecutor(4) as pool:
        cases = [case for of in pool.map(one, sys.argv[1:]) for case in of]
    kinds = collections.OrderedDict()
    for case in cases:
        kinds.setdefault(case[0], []).append(case)
    for kind, of in kinds.items():
        spoke = [case for case in of if case[1]]
        print(f"{kind}: {len(of)}, it spoke in {len(spoke)}; stopped {sum(case[6] > 0 for case in of)}, more than once {sum(case[6] > 1 for case in of)}; "
              f"finger to stop {says([c[2] for c in of])}; pads' word to stop {says([c[3] for c in of])}; finger to quiet {says([c[4] for c in spoke])}; talks on {says([c[5] for c in spoke])}")


if __name__ == "__main__":
    main()
