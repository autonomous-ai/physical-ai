"""Of each answer of the lamp's that a person's line ended, in the played lists: did that line begin before the answer's first sound? (31 December, #13270)

    nice -n 15 python3 -I begun_before.py      # the lists of 28 to 31 December in ~/lamp-camera, some ten seconds, four at a time

Codes, times and lengths only. The line that ended it is the last one settled as the lamp's, from 4 s before the cut to 1.5 s behind it, by the
journal; its beginning is the ears' (`hearing/line`), the answer's the voice's (`act/progress`). It can't show whose line it was."""
import gzip,json,os,re,sys,glob
from multiprocessing import Pool
B=os.path.expanduser('~/lamp-camera/')
def lines(p):
    try:
        for l in gzip.open(p,'rt',errors='replace'): yield l
    except (EOFError,OSError): return
def one(d):
    p=B+d+'/bus.jsonl.gz'
    if not os.path.exists(p) or not os.path.exists(B+d+'/journal.txt.gz'): return d,None
    start={};began={};cuts=[];off=json.load(open(B+d+'/run.json')).get('offset_ms',0) if os.path.exists(B+d+'/run.json') else 0
    of={}
    for l in lines(p):
        if '"hearing/line"' in l[:60] or '"act/progress"' in l[:60] or '"voice/line"' in l[:60]:
            try:r=json.loads(l)
            except ValueError: continue
            b=r['b'];t=r['t']
            if t=='hearing/line' and 'start_us' in b: start.setdefault(b['line'],b['start_us'])
            elif t=='voice/line' and b.get('ask'): of[b['ask']]=b.get('answers')
            elif t=='act/progress' and b.get('kind')=='speech':
                if b.get('status')=='started': began[b['id']]=b.get('at_us')
                elif b.get('status')=='stopped' and b.get('why')=='user_interrupted': cuts.append((r['at'],b['id'],b.get('at_us'),b.get('heard')))
    if not cuts: return d,[]
    calls=[]
    for l in lines(B+d+'/journal.txt.gz'):
        m=re.search(r'line (\S+) settled: called by (\w+)',l)
        if m:
            h,mi,s=l[7:22].split(':'); calls.append(((int(h)*3600+int(mi)*60+float(s))*1000-off,m[1],m[2]))
    out=[]
    for at,i,us,heard in cuts:
        day=((at+7*3600000)%86400000)
        a=of.get(i)
        if not a or i not in began: continue
        near=[c for c in calls if c[1]!=a and -4000<=c[0]-day<=1500]
        if not near: out.append((i,heard,None,None,None)); continue
        c=max(near); st=start.get(c[1])
        out.append((i,heard,c[2],None if st is None else round((st-began[i])/1e6,1),round((us-began[i])/1e6,1)))
    return d,out
if __name__=='__main__':
    ds=sorted(x for x in os.listdir(B) if re.match(r't12(28|29|30|31)',x) and not re.match(r't1230[dep]-(?!among|loud|short|yes|asks|older|talk|open|once|two|far|soft|timers)',x))
    with Pool(4) as p: res=p.map(one,ds,chunksize=2)
    rows=[(d,)+r for d,o in res if o for r in o]
    print(len(ds),'lists; read',sum(o is not None for _,o in res),'; cut answers',len(rows))
    from collections import Counter
    c=Counter()
    for d,i,h,by,s,ran in rows: c[(by, 'no start' if s is None else 'began before' if s<0 else 'began into it', 'to 25' if (h or 0)<=25 else 'more')]+=1
    for k,v in sorted(c.items(),key=str): print(v,k)
