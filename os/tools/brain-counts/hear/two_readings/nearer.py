"""Which of two readings of a line lies nearer to the words its list played, from collect.py's FILE. Prints played words
and what was heard of them: for this Mac's screen alone.

    python3 -B nearer.py FILE
"""
import sys,json,os,re,difflib,collections,glob
B=os.path.expanduser('~/lamp-camera/')
R=json.load(open(sys.argv[1]))
def norm(t): return re.sub(r"[^a-z0-9 ]"," ",t.lower().replace("'","").replace("’","")).split()
def played(d):
    out=[]
    for p in (B+d+'/happened.jsonl',):
        if os.path.exists(p):
            for l in open(p,errors='replace'):
                try:j=json.loads(l)
                except: continue
                for v in j.values():
                    if isinstance(v,str) and len(v.split())>1: out.append(v)
    try: pl=json.load(open(json.load(open(B+d+'/run.json'))['plan']))
    except Exception: pl=[]
    def says(x):
        if isinstance(x,dict):
            for k,v in x.items():
                if k in('say','words','first','then','next'): strs(v)
                elif not isinstance(v,str): says(v)
        elif isinstance(x,list): [says(v) for v in x]
    def strs(v):
        if isinstance(v,str):
            if len(v.split())>1: out.append(v)
        elif isinstance(v,list): [strs(w) for w in v]
        elif isinstance(v,dict): [strs(w) for w in v.values()]
    out.clear(); says(pl)
    p=B+d+'/play.log'
    if os.path.exists(p):
        out+=[l.split('you: ',1)[1].strip() for l in open(p) if '    you: ' in l]
    return [(o,norm(o)) for o in set(out)]
def dist(a,b):
    m=difflib.SequenceMatcher(None,a,b,autojunk=False); return 1-m.ratio()
C=collections.Counter(); rows=[]
for f,L in R:
    d=f.split('/')[0]; P=played(d)
    for i,e in L.items():
        if not('coming' in e and 'better' in e): continue
        a,b=norm(e['coming'][0]),norm(e['better'][0]); C['pairs']+=1
        if a==b: C['same']+=1; continue
        C['differ']+=1
        best=min(((min(dist(a,p),dist(b,p)),o,p) for o,p in P if p),default=None)
        if not best or best[0]>0.35: C['no script']+=1; continue
        da,db=dist(a,best[2]),dist(b,best[2])
        k='first nearer' if da<db else 'second nearer' if db<da else 'alike'
        C[k]+=1; C[k+(' and exact' if min(da,db)==0 else '')]+=min(da,db)==0
        rows.append((k,d,i,best[1],e['coming'][0],e['better'][0],e['coming'][1],e['better'][1],round(da,2),round(db,2)))
print(C); 

W=lambda r:(set(norm(r[4])),set(norm(r[5])),set(norm(r[3])))
import random
F=[r for r in rows if r[0]=='first nearer']
print(collections.Counter((r[6],r[7],r[0]) for r in rows))
hey={'hey','lamp','okay','ok','a','the'}
def content(r):
    a,b,p=W(r); return (p&a)-b-hey
G=[r for r in F if content(r)]
print('first alone holds a played word the second lost:',len(G)); H=[r for r in rows if ((W(r)[2]&W(r)[1])-W(r)[0]-hey)]; print('second alone holds one the first lost:',len(H)); print('both ways:',len([r for r in H if content(r)]))
for r in G: print(r[1][:14],'|',r[3][:80],'|',r[4][:90],'|',r[5][:90],'|',sorted(content(r)))
