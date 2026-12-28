# read.py : of what `own_speech_wav` (o/NAME.json) and `lines_of` (e/NAME.txt) print of make.py's files: how many voices were marked, how near the
# true beginning, and how many noises were taken for a voice.
import json,collections,statistics as s,random
k=collections.OrderedDict()
for l in open('truth.tsv'):
    n,kind,at=l.rstrip('\n').split('\t')
    if kind.startswith('over: '): continue
    d=json.load(open(f'o/{n}.json'))
    if at: at=float(at)
    e=[(a,1e9 if b is None else b) for a,b in d['spans']]
    h=[(int(x[0])/1000,int(x[1])/1000) for x in (y.split() for y in open(f'e/{n}.txt'))]
    k.setdefault(kind,[]).append((at,e,d['opened'],h,d['audio_s']))
q=lambda x,p: sorted(x)[min(len(x)-1,int(p*len(x)))]
def row(v,w):
    e=[];kn=[];b4=0
    for at,sp,op,h,_ in v:
        x=sp if w=='eyes' else h; t=op if w=='eyes' else [a for a,_ in h]
        c=[(a,t[i]) for i,(a,b) in enumerate(x) if b>at]; b4+=any(b<at for a,b in x)
        if c: e.append(c[0][0]-at); kn.append(c[0][1]-at)
    return f"{len(e)} | {sum(abs(x)<=.1 for x in e)} | {sum(abs(x)<=.2 for x in e)} | {s.median(e):+.2f}, {q([abs(x) for x in e],.9):.2f} | "+(f"{s.median(kn):.2f}, {q(kn,.9):.2f}" if w=='eyes' else '-')+f" | {b4} | {min(e):+.2f}, {sum(x<-.5 for x in e)}" if e else "0"
for w in ('eyes','ear'):
    print(f"\n{w}: kind | n | marked | begin within 0.1 s | within 0.2 | error middle, 9 of 10 | known after | something marked before | the earliest, and how many more than 0.5 s too early")
    for kind,v in k.items():
        if v[0][0]!='': print(kind,'|',len(v),'|',row(v,w))
    for kind,v in k.items():
        if v[0][0]=='':
            x=[t[1] if w=='eyes' else t[3] for t in v]; print(kind,'|',len(v),'| opened in',sum(map(bool,x)),'|','%.0f s of %.0f'%(sum(min(b,t[4])-a for y,t in zip(x,v) for a,b in y),sum(t[4] for t in v)))
