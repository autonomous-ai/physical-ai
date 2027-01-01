"""The requests of `request_cut.py` in the rows "never asked" and "asked, no answer", one by one: the gap before the others, when the line was over, when a pause stood, what was asked and told, and when the lamp's voice first sounded. Numbers and marks."""
import sys,os,json,collections,statistics as st; sys.path.insert(0,'.'); import request_cut as q
import concurrent.futures as cf
def one(r):
    O=[]
    src=list(q.requests_of(r)); 
    req=[]
    with q.opened(r,'cases.jsonl') as f:
        for t in f:
            x=q.request_of(json.loads(t).get('said') or [])
            if x and any(o['to']>x[1] and o['from']<x[1]+q.BEHIND_MS for o in x[2]): req.append(x)
    if not src or len(src)!=len(req): return [(os.path.basename(r),'mismatch',len(src),len(req))]
    E=[];off=[];pl=[]
    with q.opened(r,'bus.jsonl') as f:
        for l in f:
            h=l[:60]
            if '"speaker/played"' in h:
                b=json.loads(l)['b']
                if (b.get('level') or 0)>.001: pl.append(b['start_us']/1e3)
                continue
            if not any(t in h for t in q.TOPICS) and '"voice/line"' not in h: continue
            x=json.loads(l); E.append((x['at'],x['t'],x['b']))
            if x['t'].startswith('call/') and x['b'].get('at_us'): off.append(x['at']-x['b']['at_us']/1e3)
    o=st.median(off)
    beg={};end={}
    for a,t,b in E:
        if t=='hearing/line' and b.get('start_us') is not None: beg.setdefault(b['line'],b['start_us']/1e3+o)
        if t=='hearing/turn' and b.get('state')=='ended': end.setdefault(b['line'],(a,b['since_us']/1e3+o))
    for s,(since,last,oth) in zip(src,req):
        if s['row']!='never cut' : continue
        sh={n:min(last,end[n][1])-max(since,g) for n,g in beg.items() if n in end}; n=max(sh,key=sh.get)
        gap=min(x['from']-last for x in oth if x['to']>last)
        ev=[]
        for a,t,b in E:
            if b.get('line')!=n or not last-1200<a<last+8000: continue
            d=round((a-last)/1e3,2)
            if t=='hearing/turn' and b['state'] in('pausing','resumed','ended','goes_on') and (not ev or ev[-1][1]!=b['state']): ev.append((d,b['state']))
            elif t=='call/pause': ev.append((d,'P:'+str(b.get('finished')),round((b.get('until_us',0)/1e3+o-last)/1e3,2)))
            elif t=='call/verdict': ev.append((d,'V'+('+' if (b.get('called')or{}).get('open') else '-')+('s' if b.get('settled') else '')))
        v=[round((p+o-last)/1e3,1) for p in pl if p+o>last]; O.append((os.path.basename(r)[:16],s['way'],round(gap/1e3,2),round(s['after']/1e3,1),min(v) if v else None,ev[:14]))
    return O
if __name__=='__main__':
    with cf.ProcessPoolExecutor(6) as e: R=[x for s in e.map(one,sys.argv[1:]) for x in s]
    for w in q.WAYS:
        its=[x for x in R if x[1]==w]
        if its: print('##',w,len(its),'| voice first heard, s: ',sorted(x[4] for x in its if x[4] is not None)); [print('  ',x[0],'gap',x[2],'over',x[3],'voice',x[4],x[5]) for x in its[:30]]
    for x in R:
        if len(x)==4: print(x)
