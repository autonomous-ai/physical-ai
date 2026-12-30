"""beside_others.py RUN…: a list played while people sit near the lamp: which calls fell into somebody else's talk, or under a loud sound? For each case, from the lamp's own record around its first said line:
 open   a line with words was open for over a second before the call began (somebody was talking), and it isn't the lamp's
 speech the lamp's own ear for kinds of sound heard speech in the 8 s before (0.5 and over), while the lamp itself was silent
 loud   the room was 6 dB or more louder during the call than the list's calls usually are; "own": the lamp spoke or was speaking then
 taken  some line that was open during the call, or began with it, was taken for a call by its name, or by its words
Times, levels and counts, never a word. For counting alone, not for the lamp."""
import sys, os, json, gzip, datetime, statistics as st
from lines import messages
T = lambda a: datetime.datetime.fromtimestamp(a / 1000).strftime('%H:%M:%S')
def find(d, n): return next(d + n + e for e in ('', '.gz') if os.path.exists(d + n + e))
def cases(d):
    p = find(d, '/cases.jsonl'); return [json.loads(x) for x in (gzip.open(p, 'rt') if p.endswith('.gz') else open(p)) if x.strip()]
def read(d):
    L, V, lv, sp = {}, {}, [], []
    for at, t, b in messages(find(d, '/bus.jsonl'), ('hearing/line', 'call/verdict', 'ears/level', 'ears/classes')):
        if t == 'hearing/line':
            x = L.setdefault(b['line'], dict(at=at, end=at, fin=None, first=None)); x['end'] = at
            if (b.get('words') or '').strip() and not x['first']: x['first'] = at
            if b.get('final') and not x['fin']: x['fin'] = at
        elif t == 'call/verdict':
            if b.get('settled'): V[b['line']] = ((b.get('called') or {}).get('open'), (b.get('called') or {}).get('why'))
        elif t == 'ears/level': lv.append((at, b['level_db'], b.get('own_voice')))
        else: sp.append((at, max([k['score'] for k in b.get('kinds') or [] if k['name'] in ('Speech', 'Conversation', 'Narration, monologue')], default=0)))
    out = []
    for c in cases(d):
        s = next((s for s in c['said'] if s.get('from')), None)
        if not s: continue
        a, z = s['from'], s['to']; own = [t for t, _, o in lv if o]; q = [(v, o) for t, v, o in lv if a <= t <= z + 300]
        on = [l for l, x in L.items() if x['at'] <= z + 1500 and (x['fin'] or x['end']) >= a]
        out.append(dict(id=c['id'], at=a, open=any(L[l]['at'] < a - 1000 and L[l]['first'] and L[l]['first'] < a for l in on),
            speech=any(v > .5 and not any(abs(o - t) < 1500 for o in own) for t, v in sp if a - 8000 <= t < a - 900),
            peak=max((v for v, _ in q), default=None), own=any(o for _, o in q), taken=next((V[l][1] for l in on if V.get(l, (0,))[0]), None)))
    if not any(r['peak'] is not None for r in out): sys.exit(os.path.basename(d) + ': no play times in its cases, so nothing to say')
    m = st.median(r['peak'] for r in out if r['peak'] is not None)
    for r in out: r['loud'] = r['peak'] is not None and r['peak'] >= m + 6
    return out
if __name__ == '__main__':
    for d in sys.argv[1:]:
        R = read(os.path.expanduser(d.rstrip('/'))); print('==', os.path.basename(d.rstrip('/')))
        for r in R: print(f"{T(r['at'])} {r['id']:22} {'open' if r['open'] else '-':5}{'speech' if r['speech'] else '-':7}{'loud' if r['loud'] else '-':5}{'own' if r['own'] else '-':4}{r['peak']:.0f} dB | {r['taken'] or 'NOT TAKEN'}")
        B = [r for r in R if r['open'] or r['speech'] or r['loud']]; A = [r for r in R if r not in B]
        print(f"by themselves {sum(bool(r['taken']) for r in A)} of {len(A)} | beside others or under a loud sound {sum(bool(r['taken']) for r in B)} of {len(B)}")
