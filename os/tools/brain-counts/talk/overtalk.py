"""A person speaks over a long answer: is the line heard, taken, and how long until the lamp's voice stops? usage: overtalk.py RUN [-v]"""
import json,sys,time
R=sys.argv[1]; T=lambda ms:time.strftime('%H:%M:%S',time.localtime(ms/1000))+'.%d'%(ms%1000//100)
C=[]
for l in open(R+'/cases.jsonl'):
    if l.strip():
        try: C.append(json.loads(l))
        except Exception: pass
L={}; S=[]; D=[]; P=[]
for l in open(R+'/bus.jsonl',errors='replace'):
    h=l[:100]
    if '"hearing/line"' in h:
        d=json.loads(l); b=d['b']; x=L.setdefault(b['line'],{'o':d['at'],'id':b['line']})
        if b.get('final'): x.update(w=b.get('words'),z=d['at'])
    elif '"call/verdict"' in h:
        d=json.loads(l); b=d['b']
        x=L.setdefault(b.get('line'),{'o':d['at'],'id':b.get('line')})
        if (b.get('called') or {}).get('open') and 'taken' not in x: x['taken']=d['at']
        if b.get('settled'): x['v']=(b.get('called') or {}).get('open')
    elif '"speaker/played"' in h:
        d=json.loads(l); b=d['b']
        if (b.get('to') or 0)>(b.get('from') or 0) and b.get('of'): P.append((d['at'],b['of']))
    elif '"mind/decision"' in h:
        d=json.loads(l); b=d['b']; D.append((d['at'],b))
P.sort()
def silent(after):
    last=None
    for t,o in P:
        if t<after-300: continue
        if last is None:
            if t>after+700: return after,None
            last=t; of=o; continue
        if t-last>400 : return last,of
        last=t
    return last or after,None
for c in C:
    if len(c['said'])<2: continue
    b=c['said'][1]; f=b['from']+1000     # `say` begins about a second late
    ls=[x for x in L.values() if x.get('o') and f-400<=x['o']<=b['to']+1500 and x.get('w')]
    x=ls[0] if ls else {}
    on=any(f-1500<=t<=f for t,_ in P)
    s,_=silent(f)
    print(c['id'],repr(b['words'][:42]),'| lamp was speaking' if on else '| lamp was silent already','| heard:',repr((x.get('w') or 'NOTHING')[:44]),'| taken' if x.get('v') else '| left','%.1f s after the line began'%((x['taken']-x['o'])/1000) if x.get('taken') else '','| voice stopped %.1f s after they began, %.1f s after they ended'%((s-f)/1000,(s-b['to'])/1000) if on else '')
