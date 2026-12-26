"""The thinking's own remarks: how long each waited from the step that chose it to its words, and whether somebody had spoken (and been answered) in between. usage: stale.py RUN… [-v]"""
import json,sys,time,statistics
runs=[a for a in sys.argv[1:] if a!='-v']; V='-v' in sys.argv; T=lambda ms:time.strftime('%H:%M:%S',time.localtime(ms/1000))
import collections
tot=collections.Counter(); allw=[]
for R in runs:
    step={}; req={}; dec={}; lines={}; said=[]; prog={}
    for l in open(R+'/bus.jsonl',errors='replace'):
        h=l[:100]
        if '"thought/step"' in h:
            d=json.loads(l); b=d['b']
            for i,a in enumerate(b.get('actions') or []):
                if a.get('kind')=='talk': step[f"{b['id']}-{i}"]=(d['at'],a.get('what'))
        elif '"mind/decision"' in h:
            d=json.loads(l); b=d['b']
            if b.get('cause')=='moment' and b.get('cause_id') not in dec: dec[b['cause_id']]=(d['at'],b.get('said'),b.get('quiet'),b.get('id'))
            if b.get('cause')=='line' and b.get('said'): said.append((d['at'],b.get('cause_id')))
        elif '"hearing/line"' in h:
            d=json.loads(l); b=d['b']; x=lines.setdefault(b['line'],{'o':d['at']})
            if b.get('final'): x['w']=b.get('words'); x['z']=d['at']
        elif '"voice/line"' in h:
            d=json.loads(l); b=d['b']; prog.setdefault(b.get('ask','').rsplit('-s',1)[0],[]).append((d['at'],b.get('text')))
    n=collections.Counter(); w=[]
    for i,(t,what) in step.items():
        n['chosen']+=1
        d=dec.get(i)
        if not d: n['no decision']+=1; continue
        if not d[1]: n['left unsaid: '+str(d[2])]+=1; continue
        n['said']+=1; w.append((d[0]-t)/1000)
        an=[k for a,k in said if t<a<d[0]]
        sp=[x for x in lines.values() if x.get('w') and t<x['o']<d[0]]
        if an: n['said after another line had been answered']+=1
        if sp: n['said after somebody had spoken since']+=1
        if V and (an or sp): print('  ',R,T(d[0]),'waited %.1f s'%((d[0]-t)/1000),'| chosen:',repr((what or '')[:80]),'| since then:',[x['w'][:50] for x in sp],'| said:',repr(' '.join((a[1] or '') for a in prog.get(d[3],[]))[:90]))
    allw+=w
    for k,v in n.items(): tot[k]+=v
    print(R,dict(n),'waited (s) middle %.1f, longest %.1f'%(statistics.median(w),max(w)) if w else '')
print('ALL',dict(tot),'middle %.1f, longest %.1f'%(statistics.median(allw),max(allw)) if allw else '')
