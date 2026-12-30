"""open_hearing.py RUN…: the bar for a line that will wait for the ear's last word (Builder 4, #13196 8215927460), counted as it is today. One hearing = one `hearing` of `name/heard`: it begins (at - ago_ms) with its first word and has its last with the
one that isn't `rising`. Taken: hearings under 0.9 (a sure one waits for nothing) that begin inside a line of an awake lamp. Printed, by lines still uncalled when the hearing began:
 last word to verdict   the first settled `call/verdict` behind the last word. Bar for the new ear: at nine in ten no more than 0.3 s above this
 end to verdict         from the line's end to it
 would have waited      the verdict came first, the last word behind it, and by how much. That's what the wait will cost
 both there to verdict  from whichever came later, the line's end or the ear's last word. The one that says what our own program takes
 if the word came later as today, had the ear's last word come 0.6 s later: how many lines would have waited, and how long, 0 for the rest
Numbers only."""
import sys, os, collections
from bare_greeting import find
from lines import messages
def q(v, p): v = sorted(v); return v[min(len(v) - 1, int(p * len(v)))] if v else float('nan')
def row(name, v): return f"  {name:24} {len(v):4} | half {q(v, .5):5.2f} | nine in ten {q(v, .9):5.2f} | longest {max(v):5.2f}" if v else f"  {name:24}    0"
def one(d):
    L, V, H, G, out = {}, collections.defaultdict(list), {}, [], []
    for at, t, b in messages(find(d), ('hearing/line', 'call/verdict', 'name/heard', 'gate/senses')):
        if t == 'hearing/line':
            x = L.setdefault(b['line'], [at, None]); x[1] = x[1] or (at if b.get('final') else None)
        elif t == 'call/verdict': V[b['line']].append((at, bool(b.get('settled')), bool((b.get('called') or {}).get('open'))))
        elif t == 'gate/senses': G.append((at, bool(b.get('open')) and not b.get('why')))
        else:
            x = H.setdefault(b.get('hearing'), [at - (b.get('ago_ms') or 0), None, 0.0]); x[2] = max(x[2], b.get('score') or 0); x[1] = at if not b.get('rising') and x[1] is None else x[1]
    for h, (a, z, top) in H.items():
        if h is None or z is None or top >= .9: continue
        g = [o for at, o in G if at <= a]
        if g and not g[-1]: continue
        for l, (s, e) in L.items():
            if e is None or not s - 1500 <= a <= e: continue
            if any(op and at <= a for at, _, op in V[l]): break
            first = next((at for at, se, _ in V[l] if se), None)
            if first is None: break
            called = [op for _, se, op in V[l] if se][-1]
            out.append(dict(after=(first - z) / 1000, end=(first - e) / 1000, called=called, hears=(z - a) / 1000, last_behind_end=(z - e) / 1000)); break
    return out
if __name__ == '__main__':
    A = []
    for r in sys.argv[1:]:
        try: A += one(os.path.expanduser(r.rstrip('/')))
        except (Exception, SystemExit) as e: print('left out', os.path.basename(r), type(e).__name__)
    for k in (True, False):
        o = [x for x in A if x['called'] == k]; ok = [x for x in o if x['after'] >= 0]
        print('taken for the lamp' if k else 'let go', len(o)); print(row('last word to verdict, s', [x['after'] for x in ok])); print(row('end to verdict, s', [x['end'] for x in o])); print(row('would have waited, s', [-x['after'] for x in o if x['after'] < 0])); print(row('both there to verdict, s', [min(x['end'], x['after']) for x in ok])); w = [max(0, .6 - x['after']) for x in o]; print(row('if the word came later', w), '| waits at all', sum(x > 0 for x in w)); print(row('last word behind the end', [x['last_behind_end'] for x in o if x['last_behind_end'] > 0]))
