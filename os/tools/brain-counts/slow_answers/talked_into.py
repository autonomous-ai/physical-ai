"""How often and how long does the lamp's voice lie over the voices a list played? Counts and seconds only, no word.
   python3 -I talked_into.py RUN...      python3 -I talked_into.py --test
Truth for the others: the list's own `from`/`to`. For the lamp: act/progress of kind speech, started to its end."""
import sys,json,gzip,statistics as S
def spans(events):
    out,open_={},{}
    for e in sorted(events,key=lambda e:e['at']):
        b=e['b'] or {}
        if e['t']!='act/progress' or b.get('kind')!='speech': continue
        i=b.get('id')
        if b.get('status')=='started': open_.setdefault(i,e['at'])
        elif i in open_: out[i]=(open_.pop(i),e['at'],b.get('status'))
    for i,a in open_.items(): out[i]=(a,None,'no end')
    return sorted(out.values())
def over(a,z,said): return sum(max(0,min(z,s['to'])-max(a,s['from'])) for s in said)
def case(c):
    said=[s for s in c['said'] if s.get('from') is not None and s.get('to') is not None]; me=max((s for s in said if 'lamp' in s.get('words','').lower()),key=lambda s:s['to'],default=said[0]); others=[s for s in said if s is not me]; row=[]
    for a,z,how in spans(c['events']):
        if a<me['from']: continue
        z2=z or c['z']
        into=next((s for s in others if s['from']<=a<s['to']-150),None)
        row.append(dict(ms=a-me['to'],gap=into is None and any(0<=s['from']-a<700 for s in others),len=z2-a,into=into is not None,left=(into['to']-a) if into else 0,over=over(a,z2,others),how=how,
                        still=any(s['to']>a for s in others)))
    return row
def runs(d):
    for l in gzip.open(d+'/cases.jsonl.gz','rt'): yield json.loads(l)
def tell(name,cases):
    rows=[(c['id'],c['kind'],case(c)) for c in cases]; al=[r for _,_,x in rows for r in x]
    into=[r for r in al if r['into']]; first=[x[0] for _,_,x in rows if x]
    print(f"{name}: {len(rows)} cases, {len(first)} with the lamp's voice, {len(al)} utterances")
    print(f"  begins inside somebody's sentence: first voice {sum(r['into'] for r in first)} of {len(first)}; all {len(into)} of {len(al)}")
    print(f"  begins in a gap under 0.7 s before the next sentence: {sum(r['gap'] for r in al)}; with nobody to come: {sum(not r['still'] for r in al)}")
    print(f"  of those that begin while talk is still to come: {sum(r['into'] for r in al if r['still'])} of {sum(r['still'] for r in al)}")
    print(f"  seconds over others: {sum(r['over'] for r in al)/1000:.1f} of {sum(r['len'] for r in al)/1000:.1f} spoken; middle per utterance begun inside {S.median([r['over'] for r in into])/1000 if into else 0:.1f}")
    print(f"  how they ended: { {h:sum(r['how']==h for r in al) for h in {r['how'] for r in al}} }")
    k={}
    for _,kind,x in rows:
        if x: k.setdefault(kind,[]).append(x[0])
    for kind,x in sorted(k.items()): print(f"    {kind}: first voice inside {sum(r['into'] for r in x)} of {len(x)}, middle start {S.median([r['ms'] for r in x])/1000:.1f} s")
    return rows
if sys.argv[1:]==['--test']:
    e=lambda at,i,st:{'at':at,'t':'act/progress','b':{'kind':'speech','id':i,'status':st}}
    c=dict(id='x',kind='k',z=9000,said=[{'from':0,'to':1000},{'from':2000,'to':4000},{'from':5000,'to':6000}],events=[e(3000,'a','started'),e(5500,'a','done'),e(7000,'b','started'),e(8000,'b','done')])
    r=case(c); assert [x['into'] for x in r]==[True,False] and r[0]['over']==1500 and r[1]['over']==0; print('ok')
else:
    for d in sys.argv[1:]: tell(d.rstrip('/').split('/')[-1],list(runs(d)))
