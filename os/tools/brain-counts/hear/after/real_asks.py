"""real_asks.py MARKED.json MARKS.json OUT.json RECORD…: for each marked line the talk's whole first ask as the lamp made it (`by: talker`, what: asked, round 1), put together again out of the lamp's own day record. Several asks for a line: the one whose answer was said, else the last. People's words: OUT stays on this Mac, mode 600."""
import sys, os, json, gzip, glob, collections
def rows(p):
    with open(p, 'rb') as f: packed = f.read(2) == b'\x1f\x8b'
    with (gzip.open(p, 'rt', errors='replace') if packed else open(p, errors='replace')) as f:
        try:
            for l in f:
                if '"talker"' not in l and '"part"' not in l: continue
                try: yield json.loads(l)
                except ValueError: pass
        except EOFError: pass   # copied while it was written
def main():
    O = {x['line']: x for x in json.load(open(sys.argv[1]))}; M = json.load(open(sys.argv[2])); part, A, E, ans, why = {}, {}, {}, {}, collections.Counter()
    for p in sorted({f for a in sys.argv[4:] for f in (glob.glob(os.path.expanduser(a)))}):
        for r in rows(p):
            w = r.get('what')
            if w == 'part': part[r['is']] = r['text']
            elif r.get('by') != 'talker': continue
            elif w == 'asked' and r['facts'].get('round') == 1: A[r['id']] = r
            elif w == 'answered' and r['facts'].get('round') == 1: ans[r['id']] = r
            elif w == 'ended': E[r['id']] = r
    by = collections.defaultdict(list)
    for i, r in A.items():
        f = r['facts']; also = f.get('also') or []
        for l in {f.get('cause_id'), *(also if isinstance(also, list) else [also])}:
            if l in M: by[l].append(r)
    out = []
    def text(c):
        if isinstance(c, list): return ''.join(part[x['is'] if 'is' in x else x['part']] if isinstance(x, dict) else x for x in c)
        return c
    shape = set()
    for l, (kind, mark) in M.items():
        rs = sorted(by.get(l, []), key=lambda r: r['at_us'] + 0 * r['at_ms'])
        if not rs: why['no ask in the record'] += 1; continue
        said = [r for r in rs if (E.get(r['id']) or {}).get('facts', {}).get('said')]; r = (said or rs)[-1]
        try:
            ms = [dict(m, content=text(m['content'])) for m in r['words']['messages']]; o = r['words'].get('offered'); tools = json.loads(part[o['is'] if 'is' in o else o['part']]) if o else []
        except KeyError as e: why['a part is missing'] += 1; shape.add(str(e)[:40]); continue
        a = (ans.get(r['id']) or {}).get('words', {}); e = E.get(r['id']) or {}
        out.append(dict(line=l, kind=kind, mark=mark, t=O[l]['t'], words=O[l]['words'], why=O[l]['why'], messages=ms, tools=tools, lamp=dict(text=a.get('text'), calls=[c.get('name') for c in a.get('calls') or []], said=e.get('facts', {}).get('said'), quiet=e.get('facts', {}).get('quiet'))))
    json.dump(out, open(sys.argv[3], 'w'), ensure_ascii=False); os.chmod(sys.argv[3], 0o600)
    print(len(A), 'first asks;', len(out), 'of', len(M), 'lines have theirs;', dict(why), shape)
    print(collections.Counter('for it' if x['kind'] not in 'SO' and x['mark'] != 'w' else 'nothing asked' for x in out), 'roles', collections.Counter(tuple(m['role'] for m in x['messages'][-3:]) for x in out).most_common(5), 'chars', sorted(sum(len(str(m['content'])) for m in x['messages']) for x in out)[::50])
if __name__ == '__main__': main()
