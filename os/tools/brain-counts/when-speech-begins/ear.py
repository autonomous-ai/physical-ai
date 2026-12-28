# ear.py : the ear's lines by the older detector alone (e/NAME.old) and with Silero beside it (e/NAME.new), as `lines_of NAME.raw NO.tsv [SILERO.onnx]`
# prints them of make.py's files; NO.tsv is a "no" for each 20 ms: the lamp is silent. How many voices began a line and how near their
# true beginning, how many noises did, and how long after the last word the line was over.
import collections,statistics as s
q=lambda x,p: sorted(x)[min(len(x)-1,int(p*len(x)))]
def load(over):
    K=collections.OrderedDict()
    for l in open('truth.tsv'):
        n,k,at=l.rstrip('\n').split('\t')
        if k.startswith('over: ')==over: K.setdefault(k,[]).append((at and float(at),{w:[[float(v)/1000 for v in y.split()] for y in open(f'e/{n}.{w}')] for w in ('old','new')}))
    return K
for k,v in load(False).items():
    if v[0][0]=='': print(f"{k:55} opens a line: "+' -> '.join(f"{sum(bool(x[w]) for _,x in v)}" for w in ('old','new')),'of',len(v)); continue
    o=[]
    for w in ('old','new'):
        e=[min((l[0]-at for l in x[w] if l[1]>at+.1),default=None) for at,x in v]; g=[x for x in e if x is not None]
        own=[x for x in g if x>-1]; o.append(f"heard {len(g)}, begin .1 {sum(abs(x)<=.1 for x in g)}, .2 {sum(abs(x)<=.2 for x in g)}, middle {s.median(g):+.2f}, line open >1 s before {sum(x<-1 for x in g)}")
    print(f"{k:55}",len(v),'|',o[0],'|',o[1])
print('\nthe line is over after the last word')
for k,v in load(True).items():
    o=[]
    for w in ('old','new'):
        e=[min([l[2]-at for l in x[w] if l[0]<at and l[1]>at-1],default=9) for at,x in v]
        cut=sum(not any(l[0]<at and l[1]>at-.15 for l in x[w]) for at,x in v)
        o.append(f"middle {s.median(e):.2f}, 9 of 10 {q(e,.9):.2f}, 1 s and more {sum(x>1 for x in e)}, last speech marked >0.15 s early {cut}")
    print(f"{k:40}",len(v),'|',o[0],'|',o[1])
