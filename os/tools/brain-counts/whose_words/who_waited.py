"""who_waited.py [--over 4] FOLDER...: each line our test voices said that got an answer: from the person's last word (the ear's own last pause that lies
within the line played) to the first sound of the answer, cut where the lamp itself says so:
 over = until the ear says that the line is over; meant = until it is settled that it was for the lamp; words = until the mind's first words are out
 (mind/decision, said); sound = until the voice sounds. For each over the limit: what pai-mind's journal says of these lines. Ids, times, codes; no words.
A line that was said into an answer still sounding waits for that one too: marked "into"."""
import gzip,json,os,re,sys,time
from statistics import median
hm=lambda a:time.strftime('%H:%M:%S',time.localtime(a/1000))
O=lambda p:gzip.open(p,'rt',errors='replace') if p.endswith('.gz') else open(p,errors='replace')
def cut(steps):
    out=[];t=steps[0]
    for s in steps[1:]:
        n=min(max(t,s),steps[-1]) if s is not None else t
        out.append(n-t);t=n
    return out
def one(d,sayit=True):
    # One answer to two lines counts once, from the later of them.
    name=os.path.basename(d.rstrip('/'))
    B=[json.loads(l) for l in O(d+'/bus.jsonl.gz')];C=[json.loads(l) for l in O(d+'/cases.jsonl.gz')]
    J=[]
    if os.path.exists(d+'/journal.txt.gz'):
        for l in O(d+'/journal.txt.gz'):
            m=re.match(r'\w+ +\d+ (\d\d:\d\d:\d\d\.\d+) \S+ pai-mind\[\d+\]: (.*)',l)
            if m: J.append((m[1],m[2]))
    off=median(x['at']-x['b']['at_us']/1000 for x in B if x['t']=='call/verdict' and x['b'].get('at_us'))
    line={};snd={};dec=[]
    for x in B:
        b=x['b'];t=x['t']
        if t=='hearing/turn':
            q=line.setdefault(b['line'],{'from':x['at'],'pause':[],'end':None,'yes':None})
            if b['state'] in('pausing','goes_on') and b.get('since_us'): q['pause'].append(b['since_us']/1000+off)
            if b['state']=='ended' and not q['end']: q['end']=x['at']
        elif t=='call/verdict' and b.get('line') in line and b.get('settled') and b['called'].get('open'): line[b['line']]['yes']=line[b['line']]['yes'] or x['at']
        elif t=='mind/decision' and b.get('cause')=='line': dec.append((x['at'],b['id'],[b['cause_id']]+(b.get('also') or []),b.get('said')))
        elif t=='speaker/played' and b['level']>.02: snd.setdefault(re.sub(r'(-p\d+)?-s\d+$','',b['of']),[]).append(x['at'])
    R=[];none=[]
    allsnd=sorted(a for v in snd.values() for a in v)
    for c in C:
        for i,s in enumerate(c['said']):
            a,z=s.get('from'),s.get('to')
            if not a or not z: continue
            stop=min([q['from'] for q in c['said'][i+1:] if q.get('from')]+[c.get('z') or z+30000])
            L=[k for k,q in line.items() if q['from']<z+400 and (q['end'] or z)>a]
            D=[(at,i_,k,sd) for at,i_,k,sd in dec if set(k)&set(L) and sd and i_ in snd]
            D=[(snd[i_][0],at,i_,k) for at,i_,k,sd in D if snd[i_][0]>a]
            if not D: none.append((c['id'],hm(z)));continue
            first,at,i_,k=min(D);own=[l for l in k if l in L]
            P=[p for l in L for p in line[l]['pause'] if a<p<=z+100]
            p0=max(P) if P else z
            end=[line[l]['end'] for l in own if line[l]['end']];yes=[line[l]['yes'] for l in own if line[l]['yes']]
            into=any(p0-200<=t<=p0+200 for t in allsnd)
            st=cut([p0,max(end) if end else None,max(yes) if yes else None,min(q[0] for q in dec if q[1]==i_ and q[3]),first])
            R.append((first-p0,c['id'],hm(p0),st,into,k,first,p0,not P,i_))
    last={}
    for r in R:
        if r[9] not in last or r[7]>last[r[9]][7]: last[r[9]]=r
    R=[r for r in R if last[r[9]] is r]
    return name,R,none,J,C
def why(J,ks,p0,first):
    a=time.strftime('%H:%M:%S',time.localtime(p0/1000-1));b=time.strftime('%H:%M:%S',time.localtime(first/1000+3));out=[]
    for t,m in J:
        if not a<=t<=b or not any(re.search(re.escape(k)+r'\b(?!\d)',m) for k in ks): continue
        for r,f in((r'quiet for (\d+) ms, finished: (\w+) \(asked, (\d+) ms','over? %s at %s ms, asked %s'),):
            g=re.search(r,m)
            if g: out.append('%s: finished? %s after %s ms quiet (asked %s ms)'%(t[3:10],g[2],g[1],g[3]))
        g=re.search(r'thrown away: (\w+)(?:, (\d+) ms)?',m)
        if g: out.append('%s: begun answer thrown away, %s%s'%(t[3:10],g[1],', '+g[2]+' ms old' if g[2] else ''))
        g=re.search(r'not to be heard: ([\w ]+), known after (\d+) ms',m)
        if g and int(g[2])>900: out.append('%s: "not to be heard?" took %s ms'%(t[3:10],g[2]))
        g=re.search(r'(waits for \S+: .*)',m)
        if g:
            n=[(w,int(v)) for w,v in re.findall(r'(the talk begun|the same request|their answer|the rest|not to be heard) (\d+) ms',g[1]) if int(v)>300]
            if n: out.append(t[3:10]+': waits '+', '.join('%s %d ms'%x for x in n))
        g=re.search(r'whole; first words (\d+) ms',m)
        if g and int(g[1])>1200: out.append('%s: first words %s ms after it came, models %s'%(t[3:10],g[1],re.findall(r'begun at (\d+) ms',m)))
        g=re.search(r'was said to: (\w+) \(asked, (\d+) ms',m)
        if g and int(g[2])>900: out.append('%s: "to whom?" %s took %s ms'%(t[3:10],g[1],g[2]))
        if re.search(r'web_search|see: a picture|recall|answered behind it|isn.t known: not in time|given up',m): out.append(t[3:10]+': '+re.sub(r'[0-9a-f]{8,}-line-','line ',re.sub(r'"[^"]*"','<>',m))[10:95])
    return out
if __name__=='__main__':
    A=sys.argv[1:];lim=4.
    if A[0]=='--over': lim=float(A[1]);A=A[2:]
    for d in A:
        name,R,none,J,C=one(d);T=sorted(r[0]/1000 for r in R)
        print('==',name,hm(C[0]['a']),'answers',len(R),'no answer',len(none),'| middle %.1f s'%(median(T) if T else 0),'| over %g s: %d'%(lim,sum(t>lim for t in T)),'| parts in the middle: over %.2f meant %.2f words %.2f sound %.2f'%tuple(median(r[3][i] for r in R)/1000 for i in range(4)) if R else '')
        for r in sorted(R,key=lambda r:-r[0]):
            if r[0]/1000<=lim: break
            print('  %s %s %.1f s = over %.1f + meant %.1f + words %.1f + sound %.1f%s%s'%((r[1],r[2],r[0]/1000)+tuple(x/1000 for x in r[3])+(' INTO' if r[4] else '',' (no pause told)' if r[8] else '')))
            for w in why(J,r[5],r[7],r[6]): print('       ',w)
