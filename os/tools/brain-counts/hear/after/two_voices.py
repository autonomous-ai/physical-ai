"""Of answers among people who talk on (a played list): (1) how long are the caller's piece and the newer one before it, each one voice alone, by the list? (2) where an answer came in pieces, whose line was open as it stood still?   two_voices.py RUN      ids and seconds alone"""
import sys,os,json,gzip,collections,statistics as st
run=sys.argv[1]
def rows(n):
    p=os.path.join(run,n); p=p if os.path.exists(p) else p+'.gz'
    with (gzip.open if p.endswith('gz') else open)(p,'rt') as f:
        for l in f:
            try: yield json.loads(l)
            except ValueError: pass
C=list(rows('cases.jsonl')); off=st.median(e['at']-e['b']['at_us']/1000 for c in C for e in c.get('events') or [] if e['t'] in('call/verdict','act/progress','call/pause') and e['b'].get('at_us'))
B=[r for r in rows('bus.jsonl') if isinstance(r.get('b'),dict)]; own=st.median(r['at']-r['b']['at_us']/1000 for r in B if r['t'] in('call/verdict','act/progress','call/pause') and r['b'].get('at_us'))
P,T,L,V=[],[],{},{}
for r in B:
    b,t=r['b'],r['at']-own
    if r['t']=='speaker/played' and (b.get('level') or 0)>.001 and b.get('of'): P.append((t,b['of']))
    elif r['t']=='hearing/turn' and b.get('line'): T.append((t,b['line'],b.get('state'),bool(b.get('words') or b.get('has_words'))))
    elif r['t']=='hearing/line' and b.get('line'): L[b['line']]=b.get('start_us',0)/1000
    elif r['t']=='call/verdict' and b.get('line') and b.get('settled'): V[b['line']]=bool((b.get('called') or {}).get('open'))
print('sounding rows',len(P),'turn rows',len(T)); A=[];N=collections.Counter();W=collections.Counter();H=[]
for c in C:
    S=sorted(c['said'],key=lambda s:s['from']); k=next((s for s in S if 'lamp' in (s.get('words') or '').lower()),None)
    if not k: continue
    z=k['to']; a=k['from']; o=[s for s in S if s is not k and s['voice']!=k['voice']]; same=[s for s in S if s is not k and s['voice']==k['voice'] and s['from']>a]
    over=sum(max(0,min(s['to'],z)-max(s['from'],a)) for s in o)/1000
    nx=next((s for s in o if s['to']>z),None); mix=sum(max(0,min(s['to'],nx['to'])-max(s['from'],nx['from'])) for s in S if s is not nx)/1000 if nx else None
    A.append((c['id'][-3:],round((z-a)/1000,1),round(over,1),round((nx['to']-nx['from'])/1000,1) if nx else None,round(mix,1) if nx else None,round((nx['from']-z)/1000,1) if nx else None,len(same)))
    zz=z-off; q=[x for x in P if zz-300<=x[0]<=zz+15000]
    if not q: N['none']+=1; continue
    who=q[0][1]; t=sorted(x[0] for x in P if x[1]==who and x[0]<zz+45000); g=[(x,y) for x,y in zip(t,t[1:]) if y-x>=700]; N['in one go' if not g else 'in pieces']+=1
    for x,y in g:
        st_={}
        for m in T:
            if m[0]<=x+400: st_[m[1]]=m[2]
        openl=[l for l,s in st_.items() if s not in('ended',) and L.get(l,0)>x-15000]
        new=[l for l in {m[1] for m in T if x-1500<=m[0]<=y} if L.get(l,0)>zz+100 or l in openl]
        talk=any(s['from']-off<=x<=s['to']-off+300 for s in o); H.append(y-x)
        W[('others by the list' if talk else 'nobody by the list',"another's line open, not for it" if any(V.get(l) is False for l in new) else 'a line for it' if any(V.get(l) for l in new) else 'no line')]+=1
print('call: piece of the caller, others over it, the next voice, others over that, begins after, more of the caller'); [print('  ',*x) for x in A]
print(dict(N),'holes',len(H),'middle',round(st.median(H)/1000,1) if H else '','longest',round(max(H)/1000,1) if H else ''); [print('  ',k,v) for k,v in W.items()]
# (3) the trial of (2): each line that got its first word while an answer sounded: did the voice stand still within 1.2 s? And each hole: how long after such a first word?
first={}
for r in B:
    b=r['b']; l=b.get('line')
    if r['t'] in('hearing/turn','hearing/line') and l and l not in first and (b.get('words') and (not isinstance(b['words'],str) or b['words'].strip()) or b.get('has_words') or b.get('worded')): first[l]=r['at']-own
byof=collections.defaultdict(list)
for t,o in P: byof[o].append(t)
holes=[(x,y,o) for o,t in byof.items() for x,y in zip(sorted(t),sorted(t)[1:]) if 700<=y-x<=20000]
segs=[]
for o,t in byof.items():
    t=sorted(t); s=t[0]
    for x,y in zip(t,t[1:]+[10**15]):
        if y-x>=700: segs.append((s,x,o,y)); s=y
R=collections.Counter(); near=[]
for l,f in first.items():
    s=next((s for s in segs if s[0]+300<=f<=s[1]+200),None)
    if s: R[('line for it' if V.get(l) else 'not for it' if l in V else 'not judged','sound went on over 1.2 s' if s[1]-f>1200 else 'stood still, went on later' if s[3]<10**14 else 'ended within 1.2 s')]+=1
for x,y,o in holes:
    d=[x-f for f in first.values() if -200<=x-f<=5000]; near.append(round(min(d)/1000,1) if d else None)
print('first words heard in a new line while it spoke:'); [print('  ',k,v) for k,v in sorted(R.items())]
print('each hole in the whole list begins so long after such a word, s:',near)
