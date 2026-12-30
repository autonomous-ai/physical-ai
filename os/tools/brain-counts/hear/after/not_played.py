"""not_played.py ASKED.json… OUT: the lines of what_they_ask.py with no played list within a minute and a half. Quick: only the times are read out of each cases file."""
import sys, re, json, glob, gzip, os, datetime, collections
P = []; R = re.compile(rb'"from": ?(\d{13}), ?"to": ?(\d{13})|"to": ?(\d{13})[^{}]*?"from": ?(\d{13})'); A = re.compile(rb'"a": ?(\d{13}), ?"e": ?\d{13}, ?"z": ?(\d{13})')
for p in glob.glob(os.path.expanduser('~/lamp-camera/*/cases.jsonl*')) + glob.glob(os.path.expanduser('~/lamp-sessions/*/cases.jsonl*')):
    if os.path.getmtime(p) < datetime.datetime(2026, 12, 28).timestamp(): continue
    try: P += [(int(m[1]), int(m[2])) for m in A.finditer((gzip.open if p.endswith('.gz') else open)(p, 'rb').read())]
    except (OSError, EOFError): pass
P.sort(); S = lambda t: datetime.datetime.strptime('2026-12-' + t, '%Y-%m-%d %H:%M:%S').timestamp() * 1000; O = []
for f in sys.argv[1:-1]:
    X = json.load(open(f)); k = [x for x in X if not any(a - 60000 <= S(x['t']) <= z + 90000 for a, z in P)]; O += k; print(os.path.basename(f), len(X), 'taken,', len(k), 'with no list near')
json.dump(O, open(sys.argv[-1], 'w'), ensure_ascii=False, indent=0); os.chmod(sys.argv[-1], 0o600)
print(len(P), 'played cases;', sorted(collections.Counter(x['t'][:5] for x in O).items())); print(collections.Counter(e[0] for x in O for e in x['did']))
