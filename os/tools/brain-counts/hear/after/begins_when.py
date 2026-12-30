"""begins_when.py RUN…: where did the line that has a played call begin, by the ear's own `start_us`, held against the call's first sample? The ear's clock is laid over the record's by the line told soonest behind its beginning, so all are late by the same little; and when had the line before it ended. Times in ms and what became of it, no word."""
import sys, os, json, gzip, re
from lines import messages
from bare_greeting import find, LAMP
ST = set('the a an is are to of in on it what how who which do does did with me you i and for hey lamp'.split()); W = lambda s: {{'17': 'seventeen', '4': 'four', '25': 'twenty'}.get(w, w) for w in re.findall(r'[a-z0-9]+', s.lower())} - ST   # as settled_when.py
def main():
    for r in sys.argv[1:]:
        d = os.path.expanduser(r.rstrip('/')); p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n)); L = {}; N = []
        S = [(s['from'], s['to'], s['words'], c['id'][-2:]) for c in map(json.loads, filter(str.strip, (gzip.open if p.endswith('gz') else open)(p, 'rt'))) for s in c.get('said') or [] if s.get('from') and LAMP.search(s['words']) and len(s['words'].split()) > 3]
        for at, t, b in messages(find(d), ('hearing/line', 'call/verdict')):
            x = L.setdefault(b['line'], dict(told=at, start=None, over=None, w=set(), called=None))
            if t == 'hearing/line':
                if x['start'] is None and b.get('start_us'): x['start'] = b['start_us'] / 1000; x['told'] = at
                if b.get('final') and x['over'] is None: x['over'] = at
                x['w'] |= W(b.get('words') or '')
            elif b.get('settled'): x['called'] = (b.get('called') or {}).get('open')
        V = [x for x in L.values() if x['start']]; off = min(x['told'] - x['start'] for x in V); print(os.path.basename(d))
        for a, z, w, i in S:
            own = W(w); c = [x for x in V if x['told'] < z + 5000 and (x['over'] or z) > a and len(x['w'] & own) * 2 >= len(own)] or [x for x in V if x['start'] + off < z and (x['over'] or z) > z - 300]
            if not c: print(' ', i, 'no line'); continue
            x = min(c, key=lambda x: x['start']); s = x['start'] + off; b = [y['over'] for y in V if y is not x and y['over'] and y['over'] <= x['told'] + 50]
            print(f"  {i}  line begins {s - a:+7.0f} ms from the call's start · the line before it was over {(x['told'] - max(b)) if b else float('nan'):6.0f} ms before this one was told · called {x['called']}")
if __name__ == '__main__': main()
