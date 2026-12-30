"""called_by_what.py ASKED.json MARKS.json TOPICS_DIR…: lines settled as called by the name though they asked nothing (and those that did): was a name written in any reading of them, or a "hey la…", or neither; how sure the sound; and by which run of the mind. Numbers alone."""
import sys, os, json, re, gzip, glob, collections
from lines import messages
A = {x['line']: x for x in json.load(open(sys.argv[1]))}; M = json.load(open(sys.argv[2])); want = {l for l in M if A[l]['why'] == 'name'}
LAMP = re.compile(r'\blam[pb]?s?\b', re.I); LA = re.compile(r'\b(hey|hi|hello)\W+la', re.I); W = collections.defaultdict(list); V = {}; N = []
for d in sys.argv[3:]:
    for at, t, b in messages(os.path.expanduser(d), ('hearing/line', 'call/verdict')):
        if b.get('line') in want:
            if t == 'call/verdict': V.setdefault(b['line'], []).append(b)
            elif b.get('words'): W[b['line']].append(b['words'])
T = collections.defaultdict(collections.Counter); S = collections.defaultdict(list); seen = 0
for l in want:
    w = W.get(l) or ([A[l]['words']] if A[l]['words'].strip() else []); seen += l in W
    k = 'no word' if not w else 'the name written' if any(LAMP.search(x) for x in w) else 'hey la…' if any(LA.search(x) for x in w) else 'no name in any reading'
    g = 'asked nothing' if M[l][0] in 'SO' else 'said to it'; T[g, A[l]['t'][:2], l[:4]][k] += 1
    v = V.get(l) or [{}]; S[g, k].append((A[l]['t'], v[-1].get('score') or (v[-1].get('called') or {}).get('score'), [((x.get('called') or {}).get('why'), bool(x.get('settled'))) for x in v]))
print(len(want), 'lines, readings found for', seen)
for k in sorted(T): print(k, dict(T[k]))
for k in sorted(S): print(k, [(t, s) for t, s, _ in sorted(S[k], key=lambda x: x[0])][:40])
x = next(iter(V.values()), None); print({k: (v if len(str(v)) < 60 else '…') for k, v in (x[-1] if x else {}).items()})
