"""name_false.py LABEL=RECORD[,HH:MM-HH:MM] …: the other side of an ear for its name: how many separate hearings (name/heard, by `hearing`) reached 0.6, 0.8 and 0.9, and in how many of their lines a reader wrote "lamp". RECORD: a bus file, or a list folder's lamp/. Numbers only."""
import sys, os, re, gzip, json, glob, base64, datetime
def msgs(p):
    if os.path.isdir(p) and not os.path.exists(p + '/bus.jsonl.gz'):
        for t in ('name_heard', 'hearing_line'):
            for q in glob.glob(p + '/lamp/' + t + '.jsonl*'):
                for l in (gzip.open(q, 'rt') if q.endswith('.gz') else open(q)):
                    x = json.loads(l)
                    if x.get('header') and 'payload_b64' in x:
                        try: yield x['header']['at_unix_ms'], t.replace('_', '/'), json.loads(base64.b64decode(x['payload_b64']))
                        except ValueError: pass
    else:
        from lines import messages
        yield from messages(p + '/bus.jsonl.gz' if os.path.isdir(p) else p, ('name/heard', 'hearing/line'))
for a in sys.argv[1:]:
    lab, p = a.split('='); p, _, w = p.partition(','); F, U = w.split('-') if w else ('00:00', '24:00'); H = {}; L = {}; lo = hi = None
    for at, t, b in msgs(os.path.expanduser(p)):
        if not F <= datetime.datetime.fromtimestamp(at / 1e3).strftime('%H:%M') < U: continue
        lo = min(lo or at, at); hi = max(hi or at, at)
        if t == 'name/heard': h = H.setdefault(b['hearing'], [at, 0]); h[1] = max(h[1], b.get('score') or 0)
        elif b.get('line') and b.get('start_us'):
            x = L.setdefault(b['line'], [b['start_us'], b['start_us'], False]); x[1] = max(x[1], b['start_us'] + 1000 * ((b.get('sound') or {}).get('for_ms') or 0)); x[2] |= bool(re.search(r'\blamp\b', b.get('words') or '', re.I))
    W = [x for x in L.values() if x[2]]; hrs = (hi - lo) / 3.6e6; o = [f'{lab:10} {hrs:.2f} h']
    for s in (.6, .8, .9):
        q = [h for h, (at, c) in H.items() if c >= s]; n = sum(any(x[0] - 1.5e6 <= h <= x[1] + 1.5e6 for x in W) for h in q); o.append(f'>={s}: {len(q)}, of them "lamp" written {n}, not {len(q) - n} = {(len(q) - n) / hrs:.1f}/h')
    print(' | '.join(o))
