"""In the caller's own line: when did the mind say "finished: Yes", when was it settled, did it ever say that the last words are another's, was it asked which words are theirs?   yes_then_open.py [-v] RUN...   No words printed."""
import gzip,json,os,re,sys,datetime as D,statistics as st
for run in [a for a in sys.argv[1:] if a!='-v']:
    C=[json.loads(l) for l in gzip.open(run+'/cases.jsonl.gz','rt')]; J=[]
    day=D.datetime.fromtimestamp(C[0]['said'][0]['from']/1000)
    for l in gzip.open(run+'/journal.txt.gz','rt'):
        m=re.match(r'\w+ (\d\d) (\d\d):(\d\d):(\d\d\.\d+)',l)
        if m and 'pai-call' in l: J.append((day.replace(day=int(m[1]),hour=int(m[2]),minute=int(m[3]),second=0,microsecond=0).timestamp()+float(m[4]),l))
    R=[]
    for n,c in enumerate(C):
        k=next((s for s in c['said'] if re.search(r'\blamp\b',s['words'],re.I)),None)
        if not k: continue
        e=k['to']/1000; near=[(t-e,l) for t,l in J if -5<t-e<16]
        ids=[m[1] for t,l in near if 'settled: called by' in l and (m:=re.search(r'line (\S+?-line-\d+)',l))]
        if not ids: R.append((n+1,None)); continue
        L=[(t,l) for t,l in near if re.search(re.escape(ids[0])+r'\b',l)]; s=next(t for t,l in L if 'settled: called by' in l)
        yes=[t for t,l in L if 'finished: Yes' in l and t>.3 and t<=s]; R.append((n+1,s,yes[0] if yes else None,sum("another's" in l for t,l in L if t<=s),sum('are theirs' in l for t,l in L if t<=s),'done at a pause before' in ''.join(l for t,l in L if t<=s)))
    G=[r for r in R if r[1] is not None]; late=[r for r in G if r[2] is not None and r[1]-r[2]>1.2]
    print(os.path.basename(run.rstrip('/')),'settled as called',len(G),'of',len(R),'| yes and settled within 1.2 s:',sum(r[2] is not None and r[1]-r[2]<=1.2 for r in G),'| yes, and settled later:',[(r[0],round(r[2],1),round(r[1],1)) for r in late],'| never yes:',[r[0] for r in G if r[2] is None],"| another's said in",sum(r[3]>0 for r in G),'| which asked in',[r[0] for r in G if r[4]])
    print('   first yes, s behind the last word: middle',round(st.median(r[2] for r in G if r[2]),1),'in the late ones',[round(r[2],1) for r in late])
    if '-v' in sys.argv: print(R)
