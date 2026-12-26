"""ends.py RUN...: for each run of the 29 replies, how long a feeling's move goes on after the last word, and the model's own moves made and lost."""
import collections, os, re, statistics, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fetch import small
for run in sys.argv[1:]:
    late = collections.defaultdict(list); kept = lost = same = n = 0; why = collections.Counter()
    P = small(run)
    for p in P:
        d = p['did']; f = re.match(r'\[feel (\w+)\]', p['reply']); said = [e[0] for e in d if e[2] == 'said']; acts = [e for e in d if e[2] == 'act']
        if not (f and f[1] not in ('calm', 'warm') and acts and said): continue
        n += 1; own = acts[0][3]; ends = [e for e in d if e[1] == 'end']
        late[f[1]] += [round(e[0] - said[0], 1) for e in ends if e[2] == 'act.' + own and e[3].startswith('did')][:1]
        for a in acts[1:]:
            got = [x[3] for x in ends if x[2] == 'act.' + a[3]]
            if a[3] == own: same += 1
            elif any(x.startswith('did') for x in got): kept += 1
            else: lost += 1; why[(got or ['no end'])[-1]] += 1
    print(run, len(P), 'replies played,', n, 'with a feeling that moves; own marked moves made', kept, 'lost', lost, dict(why), 'own move named again', same)
    print('  s after the last word:', {k: (len(v), round(statistics.median(v), 1)) for k, v in late.items() if v}, 'all, middle', round(statistics.median(sum(late.values(), [])), 1))
