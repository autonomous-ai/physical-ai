"""The caller's lines that stayed open after a first "finished: Yes": was "done at a pause before" there, and what stood in the line at each pause? real_late_lines.py OUT.jsonl RUN...   Our own played lists only: no words of people."""
import gzip,json,os,re,sys,datetime as D
out=open(sys.argv[1],'w'); N=0; F=[]
for run in sys.argv[2:]:
    C=[json.loads(l) for l in gzip.open(run+'/cases.jsonl.gz','rt')]; off=json.load(open(run+'/run.json'))['offset_ms']; J=[]; H={}
    day=D.datetime.fromtimestamp(C[0]['said'][0]['from']/1000)
    for l in gzip.open(run+'/journal.txt.gz','rt'):
        m=re.match(r'\w+ (\d\d) (\d\d):(\d\d):(\d\d\.\d+)',l)
        if m and 'pai-call' in l: J.append((day.replace(day=int(m[1]),hour=int(m[2]),minute=int(m[3]),second=0,microsecond=0).timestamp()+float(m[4]),l))
    f=run+'/bus.jsonl'; f=open(f) if os.path.exists(f) else gzip.open(f+'.gz','rt')
    for l in f:
        if '"hearing/line"' in l[:70]:
            r=json.loads(l); b=r['b']
            if b.get('words'): H.setdefault(b['line'],[]).append((r['at']/1000,b['words']))
    for n,c in enumerate(C):
        k=next((s for s in c['said'] if re.search(r'\blamp\b',s['words'],re.I)),None)
        if not k: continue
        e=k['to']/1000; near=[(t-e,l) for t,l in J if -5<t-e<16]
        ids=[m[1] for t,l in near if 'settled: called by' in l and (m:=re.search(r'line (\S+?-line-\d+)',l))]
        if not ids: continue
        L=[(t,l) for t,l in near if re.search(re.escape(ids[0])+r'\b',l)]; s=next(t for t,l in L if 'settled: called by' in l)
        P=[(round(t,1),re.search(r'finished: (\w+)',l)[1],'done at a pause before' in l,"another's" in l) for t,l in L if 'finished:' in l and .3<t<=s]; y=[p for p in P if p[1]=='Yes']
        if not y or s-y[0][0]<=1.2: continue
        N+=1; W=[[round(t-e,1),w] for t,w in H.get(ids[0],[])]; then=[w for w in W if w[0]<=y[0][0]]
        row=dict(run=os.path.basename(run.rstrip('/')),scene=n+1,call=k['words'],others=[s['words'] for s in c['said'] if s['from']>k['from']],pauses=P,settled=round(s,1),whole_up_to=then[-1][1] if then else None,line_at_the_end=[w for w in W if w[0]<=s+.5][-1][1],readings=W); out.write(json.dumps(row)+'\n')
        later=[p for p in P if p[0]>y[0][0]]; F.append(any(p[2] for p in later)); print(row['run'],n+1,'yes',y[0][0],'settled',round(s,1),'| pauses behind it',[(p[0],p[1],'DONE BEFORE' if p[2] else '-',"ANOTHER'S" if p[3] else '') for p in later],'|',row['whole_up_to'],'=>',row['line_at_the_end'][:150])
print(N,'lines; "done at a pause before" stood at a later pause in',sum(F))
