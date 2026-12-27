"""Which of the two does the lamp compute? Its journal's likeness of each line to the likest voice it held, against both prints."""
import json,re,collections,numpy as np
J={}
for l in open('journal.txt'):
    m=re.search(r'pai-same-voice: (\S+): (a number|no number), (?:(\d+) of 100 like the likest of (\d+)|nobody|too short)',l)
    if m: J.setdefault(re.sub(r'-\d+$','',m[1]),(m[2]=='a number',int(m[3]) if m[3] else None,int(m[4]) if m[4] else 0))
print(len(J),'lines in the journal')
for f in('prints6.json','prints7.json'):
    A=[r for r in json.load(open(f)) if r['first'] and r['own']<=4]; ids={r['line']:i for i,r in enumerate(A)}; P=np.array([r['first'] for r in A]); P/=np.linalg.norm(P,axis=1,keepdims=True); D=[]
    for k,(num,like,held) in J.items():
        if k not in ids or like is None: continue
        i=ids[k]; V=collections.defaultdict(list)
        for j in range(max(0,i-64),i):
            n=A[j]['lamp_number']
            if n and A[i]['start']-A[j]['start']<3600e6: V[n].append(float(P[i]@P[j]))
        if V: D.append((like/100,max(sum(x)/len(x) for x in V.values()),A[i]['secs']))
    D=np.array(D); print(f,len(D),'together',np.corrcoef(D[:,0],D[:,1])[0,1].round(3),'median distance',np.median(abs(D[:,0]-D[:,1])).round(3),'here minus there 10/50/90',np.percentile(D[:,1]-D[:,0],[10,50,90]).round(2))
    # the lamp's own numbers: do lines it gave one number look alike in this print?
    S=P@P.T; n=np.array([r['lamp_number'] or -i for i,r in enumerate(A)]); v=np.array([r['voice'] for r in A]); t=np.array([r['start'] for r in A]); near=np.triu(abs(t[:,None]-t[None])<45*60e6,1); same=n[:,None]==n[None]
    m=near&same&(v[:,None]!=v[None]); print('   lines of two voices under one number of the lamp:',m.sum(),'alike here',np.percentile(S[m],[10,50,90]).round(2)); c=collections.Counter((str(v[i])[:3],str(v[j])[:3]) for i,j in zip(*np.where(m))); print('  ',c.most_common(6))
