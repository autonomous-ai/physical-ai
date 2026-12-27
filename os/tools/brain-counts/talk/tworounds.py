"""Which deeds make the talk ask its model twice, and whether it had said something before. Names of calls only.
tworounds.py NAME... (journals ~/lamp-tools/journals/NAME-mind.txt with ~/lamp-camera/NAME)"""
import sys,os,gzip,json,re,collections
def op(p): return gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
q=lambda v,p: sorted(v)[min(len(v)-1,int(len(v)*p))] if v else None
T=collections.defaultdict(lambda:[0,0,0,[]])
for n in sys.argv[1:]:
    D={}
    for l in op(n+'/bus.jsonl'):
        if 'mind/decision' in l[:60]:
            b=json.loads(l)['b'] or {}
            m=re.search(r'line-(\d+)$',b.get('cause_id') or '')
            if m and b.get('acts'): D[m.group(1)]=[x.get('verb') for x in b['acts'] if x.get('actor') in('schedule','light','settings','voice','search','tasks','body','actions','skills')]
    for l in open(os.path.expanduser('~/lamp-tools/journals/%s-mind.txt'%n),errors='replace'):
        m=re.search(r'line \S*line-(\d+): \w+; first words (\d+) ms, the end (\d+) ms after it came; (\d+) acts;? ?(.*)$',l)
        if not m: continue
        R=[tuple(map(int,r)) for r in re.findall(r'model \d: asked at (-?\d+) ms, begun at (-?\d+) ms, done at (-?\d+) ms',m.group(5))]
        k=(D.get(m.group(1)) or ['no deed on the bus'])
        k=k[0] if len(set(k))==1 else '+'.join(sorted(set(k)))[:46]
        t=T[k]; t[0]+=1
        if len(R)>1:
            t[1]+=1
            if int(m.group(2))>=R[1][1]: t[2]+=1; t[3].append(int(m.group(2))-R[0][2])
print('%-48s %7s %7s %14s %s'%('deed','answers','twice','silent before','from the call to the first words, middle'))
for k,t in sorted(T.items(),key=lambda x:-x[1][0])[:24]: print('%-48s %7d %7d %14d %s'%(k,t[0],t[1],t[2],q(t[3],.5)))
