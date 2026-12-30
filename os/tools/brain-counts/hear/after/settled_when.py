"""settled_when.py RUN…: for each played call with a question, by how many seconds after its last word was the line that has it (a) told as called for the first time, (b) settled as called? Its own line: one that began after the call before it ended, or has at least half of its question's own words. A line called earlier by another counts apart. Times, no word."""
import sys, os, re, gzip, json
from bare_greeting import find, LAMP, T
from lines import messages
ST = set('the a an is are to of in on it what how who which do does did with me you i and for hey lamp'.split()); W = lambda s: {{'17': 'seventeen', '4': 'four', '25': 'twenty'}.get(w, w) for w in re.findall(r'[a-z0-9]+', s.lower())} - ST
for r in sys.argv[1:]:
    d = os.path.expanduser(r.rstrip('/')); p = next(d + n for n in ('/cases.jsonl', '/cases.jsonl.gz') if os.path.exists(d + n)); L = {}
    S = [(s['from'], s['to'], s['words'], c['id']) for c in map(json.loads, filter(str.strip, gzip.open(p, 'rt') if p.endswith('.gz') else open(p))) for s in c.get('said') or [] if s.get('from') and LAMP.search(s['words']) and len(s['words'].split()) > 3]
    for at, t, b in messages(find(d), ('hearing/line', 'call/verdict')):
        x = L.setdefault(b['line'], dict(a=at, z=None, w=set(), first=None, settled=None))
        if t == 'hearing/line':
            if b.get('words') and not b.get('final') or b.get('words'): x['w'] |= W(b['words'])
            if b.get('final') and not x['z']: x['z'] = at
        elif b['called'].get('open'):
            x['first'] = x['first'] or at
            if b.get('settled'): x['settled'] = x['settled'] or at
    first, late, before, none, rows = 0, 0, 0, 0, []
    for a, z, w, i in S:
        q = W(w); on = [x for x in L.values() if (x['z'] or 9e15) >= a + 300 and x['a'] <= z + 12000 and x['settled'] and q and len(q & x['w']) / len(q) >= .5]
        if not on: none += 1; rows.append((i[-2:], '-')); continue
        x = min(on, key=lambda x: x['settled']); s = (x['settled'] - z) / 1000; first += s <= 5; late += s > 5; before += x['first'] < a; rows.append((i[-2:], round(s, 1)))
    print(f"{os.path.basename(d):22} calls {len(S)} | its question in a line settled as called: within 5 s {first} · later {late} · not {none} | of these in a line already called before it {before}", rows)
