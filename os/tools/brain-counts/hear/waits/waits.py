"""Somebody called the lamp, and before its first sound another line began. Whose was it, whom was it for, and how long did the answer wait? waits.py SESSION… [-v]. Numbers only.
A line's end, its judge's word and its voice's number are the lamp's own; "the caller" = the same number, "another" = another number, "too short" = no number (under 1.5 s or unclear)."""
import sys,os,collections,bisect
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__))+'/../night'); from nobody import rows
from concurrent.futures import ProcessPoolExecutor
def one(s):
    L={}; V={}; T=[]
    for h,b in rows(s+'/hearing_line.jsonl'):
        d=L.setdefault(b['line'],{}); d['start']=b['start_us']/1e6; d['open']=b.get('opened')
        if b.get('sound'): d['len']=b['sound'].get('for_ms',0)/1000; d['db']=b['sound'].get('over_room_db'); d['voice']=b['sound'].get('voice') or d.get('voice')
        if b.get('words') is not None: d['words']=bool(b['words'].strip())
    for h,b in rows(s+'/call_verdict.jsonl'):
        if b.get('again') or not b.get('line'): continue
        d=V.setdefault(b['line'],{}); d['open']=b['called']['open']; d['at']=b['at_us']/1e6; d['why']=b['called'].get('why'); d['kind']=b.get('kind'); d['end']=(b.get('ended_us') or 0)/1e6 or d.get('end'); d['set']=b.get('settled') or d.get('set')
        if d['open'] and 'first' not in d: d['first']=d['at']
    for h,b in rows(s+'/voice_state.jsonl'): T.append((h['at_us']/1e6,b.get('state'),b.get('holds'),b.get('remark')))
    A=sorted((d['start'],k) for k,d in L.items()); S=[x[0] for x in A]; ts=[t[0] for t in T]; out=[]
    for k,v in V.items():
        if not v['open'] or k not in L or v['kind'] in('stop','pause') or not v.get('end'): continue
        e=v['end']; i=bisect.bisect_left(ts,e); sound=next((t for t,st,ho,re in T[i:] if st=='speaking' and not ho and not re),None)
        if not sound or sound>e+20: sound=None
        lim=sound or e+12; N=[n for st,n in A[bisect.bisect_right(S,L[k]['start']+.05):] if st<lim and n!=k]
        out.append((k,e,sound and sound-e,[(n,L[n]['start']-e,L[n].get('len') or 0,L[n].get('voice'),V.get(n,{}).get('open'),(V.get(n,{}).get('at') or 0)-e,L[n].get('words')) for n in N],L[k].get('voice'),any(st=='speaking' and ho for t,st,ho,re in T[i:] if t<lim)))
    return s,out
if __name__=='__main__':
    a=[x for x in sys.argv[1:] if x[0]!='-']
    with ProcessPoolExecutor(6) as p: R=list(p.map(one,a))
    Q=[o for _,r in R for o in r]; md=lambda x:sorted(x)[len(x)//2] if x else None
    print(len(a),'recordings,',len(Q),'calls to answer'); 
    for n,q in(('nothing began before the answer',[o for o in Q if not o[3]]),('another line began before it',[o for o in Q if o[3]])):
        t=[o[2] for o in q if o[2]]; print(f'{n}: {len(q)}, answered in 20 s {len(t)}, middle {md(t) or 0:.1f} s, within 4 s {sum(x<=4 for x in t)}, held aloud {sum(o[5] for o in q)}')
    C=collections.defaultdict(list)
    for o in Q:
        if o[3]:
            m=o[3][0]; who='nobody knows' if not o[4] or not m[3] else 'the caller' if m[3]==o[4] else 'another'; C[who,'for the lamp' if m[4] else 'not for it'].append((m,o))
    for k,v in sorted(C.items()): print(*k,len(v),'| starts after the end, middle',f"{md([m[1] for m,o in v]):.1f} s | long {md([m[2] for m,o in v]):.1f} s, 1.5 s and more {sum(m[2]>=1.5 for m,o in v)} | judged {md([m[5]-m[1] for m,o in v]):.1f} s after its start | answer {md([o[2] or 99 for m,o in v]):.1f} s, none {sum(not o[2] for m,o in v)} | the caller's voice has a number {sum(bool(o[4]) for m,o in v)}")
