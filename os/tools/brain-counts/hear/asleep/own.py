"""The night's false hearings (00 to 06 h, nothing of ours played within 1.5 s) for the count of the others: with only our lamp's own voice in them, or the other lamp's. own.py SESSION... > times and counts; own.json for this Mac."""
import sys,os,json,datetime,collections
from cut import rows
from others import said
def first(s,t):
    for h,b in rows(s+'/'+t+'.jsonl'): return b
if __name__=='__main__':
    P=said(); A=[]; T=collections.Counter(); shown=0
    for s in sys.argv[1:]:
        H=[]; off=None
        N={}
        for h,b in rows(s+'/name_heard.jsonl'):
            off=h['at_unix_ms']-h['at_us']/1000
            if b['score']>=.9 and b['hearing'] not in N: N[b['hearing']]=(h['at_us'],h['at_us']-b.get('ago_ms',0)*1000)
        cand=[]
        for k,(at,end) in N.items():
            ms=k/1000+off; t=datetime.datetime.fromtimestamp(ms/1000)
            if t.hour>5 or any(p[0]-1500<=ms+0<=p[1]+1500 or p[0]-1500<=end/1000+off<=p[1]+1500 for p in P): continue
            cand.append((k,end,t))
        if not cand: continue
        if not shown:
            shown=1; print({t:{k:(type(v).__name__,v if not isinstance(v,str) else len(v)) for k,v in (first(s,t) or {}).items()} for t in('voice_now','voice_saying','voice_state','speaker_played')})
        V=[(h['at_us'],b) for h,b in rows(s+'/voice_state.jsonl')]; S=[(h['at_us'],b) for h,b in rows(s+'/voice_saying.jsonl')]
        L=[b for h,b in rows(s+'/hearing_line.jsonl') if b.get('start_us')]
        for k,end,t in cand:
            st=[b for a,b in V if a<=end][-1:]; sy=[a for a,b in S if k-8e6<=a<=end+.5e6]
            ws={b['words'] for b in L if b.get('words') and b['start_us']-1.5e6<=k<=max(b.get('until_us') or 0,b['start_us']+3e6)}
            A.append(dict(session=s,hearing=k,end=end,at=str(t)[5:19],speaks=st,saying=len(sy),words=sorted(ws)[-1:] ))
    json.dump(A,open('own.json','w')); print(len(A),'in the deep of the night')
    for a in A: print(a['at'],'| says',a['saying'],'|',json.dumps(a['speaks'])[:110],'|',(a['words'] or ['-'])[0][:110])
