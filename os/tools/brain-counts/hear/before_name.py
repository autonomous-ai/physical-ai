# Calls by name with a whole question behind it: does "have they finished?" say No more often where other words stand before the name in the same line?
import gzip,json,glob,os,re,datetime,bisect,collections,sys
NAME=re.compile(r"\b(hey|hi|hello|okay|ok)[ ,]+(lamp|lamb|lam|land|lance|glam|lab)\b",re.I)
V=re.compile(r"line (\S+), quiet for (\d+) ms, finished: (Yes|No)")
S=re.compile(r"line (\S+) was said to|line (\S+) (?:not called|called by \w+) after (\d+) ms")
rows=[]
for d in sorted(glob.glob(os.path.expanduser('~/lamp-camera/t12[23]*'))):
    b,j=d+'/bus.jsonl.gz',d+'/journal.txt.gz'
    if not(os.path.exists(b) and os.path.exists(j)): continue
    off=None
    try: off=json.load(open(d+'/run.json')).get('offset_ms')
    except Exception: pass
    said=collections.defaultdict(list)
    try:
        for l in gzip.open(b,'rt'):
            if '"hearing/line"' not in l: continue
            r=json.loads(l); w=r['b'].get('words')
            if w: said[r['b'].get('line')].append((r['at'],w))
    except EOFError: pass
    yr=2026
    seen=set()
    for l in gzip.open(j,'rt',errors='replace'):
        m=V.search(l)
        if not m: continue
        line,q,v=m.group(1),int(m.group(2)),m.group(3)
        t=datetime.datetime.strptime(f"{yr} "+l[:22],"%Y %b %d %H:%M:%S.%f").timestamp()*1000
        t-=(off or 0)
        ws=said.get(line)
        if not ws: continue
        i=bisect.bisect_right([a for a,_ in ws],t-250)-1
        if i<0: continue
        w=ws[i][1]; ms=list(NAME.finditer(w))
        if len(ms)!=1 or not w.rstrip().endswith('?'): continue
        before=len(w[:ms[0].start()].split()); after=len(w[ms[0].end():].split())
        if after<3: continue
        key=(d,line,w)
        first=key not in seen; seen.add(key)
        rows.append((os.path.basename(d),line,before,after,q,v,first))
print('verdicts',len(rows))
def show(name,sel):
    for lo,hi,l in((0,0,'nothing before'),(1,3,'1-3 words'),(4,999,'4 and more')):
        x=[r for r in rows if lo<=r[2]<=hi and sel(r)]
        n=sum(r[5]=='No' for r in x)
        print(f"{name:26} {l:15} No {n:4} of {len(x):4}  {100*n/max(1,len(x)):4.0f} %")
show('first verdict on the words',lambda r:r[6])
show('first, quiet over 0.4 s',lambda r:r[6] and r[4]>=400)
show('every verdict',lambda r:True)
