"""Once a sure sound calls only with the name written, how is each line of hear-m2's two lists settled? By its readings, no model, no word printed.

    how_settled.py played.jsonl RUNS_DIR | how_settled.py people.jsonl DAY.bus.jsonl[.gz]

`written`: a call by its words with that sound (`Opening` in mind/src/call/asked.rs) · `judge`: asked whom it's for · `nothing`: no word, so no answer."""
import collections,gzip,json,os,re,sys
G={'hey','hi','hello'};N={'lamp','lamb','lam'};S={'um','uh','oh','ah','okay','ok'}
P=lambda t:[w.lower() for w in re.findall(r"[^\W_](?:[\w']*)",t.replace('\u2019',"'"))]
def judged(t,before):
    m=before;g=False;o=not before
    for x in re.finditer(r'[^\W_]+',t):
        w=x[0].lower();tail=t[x.end():].lstrip()
        if w=='lamp':
            if g or o and (not tail or tail[0] in ',.!?，。！？'): return False
            m=True
        g=w in G;o=o and w in S
    return m
def opens(t,before=False):
    w=P(t);k=0
    while k<len(w) and w[k] in S:k+=1
    v=w[k:]
    if len(v)>2 and v[0] in G and v[1] in G and v[2]=='lamp': v=v[1:]
    gr=bool(v) and v[0] in G;n=v[1] if len(v)>1 else None;men=judged(t,before)
    within=sum(a in G and b in N for a,b in zip(w,w[1:]))==1 and any(a in G and b=='lamp' for a,b in zip(w,w[1:]))
    return men,gr and (n is None or n.startswith('la')) or within,gr and n in N,not men and 'lamp' in re.findall(r'[^\W_]+',t.lower())
def how(bodies):
    written=False;last=None
    for b in bodies:
        t=b.get('words') or ''
        if b.get('since_name') or b.get('final') and last and last[0]: continue
        o=opens(t,b.get('words_before_name',False)); other=(b.get('other_reading') or {}).get('words')
        near,names,wr=o[1:]
        if other: near|=opens(other)[1];wr|=opens(other)[3]
        names|=bool((b.get('sound') or {}).get('named')) and not b.get('words_before_name') and 'lamp' not in t.lower()
        written|=names or wr and not o[0]
        if b.get('final'): last=(not o[0] and (near or names or written),o[0],bool(t),b.get('words_unknown'))
    if not last: return 'no final line'
    return 'written' if last[0] else 'nobody could read it' if last[3] else 'judge' if last[2] else 'nothing'
def read(listed,where):
    op=lambda p:gzip.open(p+'.gz','rt') if not os.path.exists(p) else gzip.open(p,'rt') if p.endswith('.gz') else open(p)
    rows=[json.loads(l) for l in open(listed)];want=collections.defaultdict(set);got=collections.defaultdict(list);tell=collections.defaultdict(list)
    for r in rows: want[r.get('run')].add(r['line'])
    for run,ids in want.items():
        for l in op(os.path.join(where,run,'bus.jsonl') if run else where):
            if not re.search('"(hearing/line|call/verdict|name/heard|world/state)"',l[:160]): continue
            if '"world/state"' in l[:160]: tell[run].append(l);continue
            r=json.loads(l);tell[run].append(r)
            if r['t']=='hearing/line' and r['b']['line'] in ids: got[run,r['b']['line']].append(r['b'])
    return rows,got,tell
if __name__=='__main__':
    rows,got,_=read(*sys.argv[1:3]);T=collections.Counter()
    for r in rows:
        h=how(got[r.get('run'),r['line']]);T[h]+=1
        if h!='written' and r.get('run'): print(h,r['run'],r['id'])
    print(len(rows),dict(T))
