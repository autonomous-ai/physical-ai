"""nobodys_rate.py FOLDER…: lines begun with no test voice near, per minute: while the lamp is silent (1.5 s or more behind its last sound), in the pauses of its talk (60 ms or more, up to 200 ms behind), and while it sounds. No words."""
import glob, json
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from record import op, rd, rows
G={'silent':[0,0.0],'just behind its talk, 1.5 s':[0,0.0],'pause':[0,0.0],'sounding':[0,0.0]};W={k:[] for k in G};per=[]
for d in sys.argv[1:]:
    first={};off=None;wd={}
    for H,b in rd(d,'hearing_turn'):
        first.setdefault(b['line'],b.get('since_us') or H['at_us']);o=H['at_unix_ms']*1000-H['at_us'];off=o if off is None else min(o,off)
    for H,b in rd(d,'hearing_line'): wd[b['line']]=len((b.get('words')or'').split())
    C=[json.loads(l) for l in op(glob.glob(d+'/cases.jsonl*')[0])];run=json.load(open(d+'/run.json')).get('offset_ms',0)*1000
    play=sorted((s['from']*1000-off-max(run,0)-300000,s['to']*1000-off+1500000) for c in C for s in c['said'])
    A={}
    for H,b in rd(d,'speaker_played'): A.setdefault(b['of'],[]).append((b.get('start_us') or H['at_us'],b['level'],b.get('end_us') or 0))
    t0,t1=play[0][0],play[-1][1]+5000000;N=int((t1-t0)/10000);z=bytearray(N)  # 10 ms grid: 0 silent
    def fill(a,b,v):
        i=max(0,int((a-t0)/10000));j=min(N,int((b-t0)/10000))
        if j>i: z[i:j]=bytes([v])*(j-i)
    ans=[]
    for p in A.values():
        p.sort();lo=[i for i,x in enumerate(p) if x[1]>.02]
        if lo: ans.append((p,lo))
    for p,lo in ans: fill(p[lo[-1]][0],p[lo[-1]][0]+1500000,3)
    for p,lo in ans:
        fill(p[lo[0]][0],p[lo[-1]][0]+20000,1)
        for i,j in zip(lo,lo[1:]):
            if p[j][0]-p[i][2]>=60000: fill(p[i][2],p[j][0]+200000,2)
    for a,b in play: fill(a,b,9)
    names={0:'silent',3:'just behind its talk, 1.5 s',2:'pause',1:'sounding'};row={}
    for k,n in names.items(): m=z.count(k)/6000;G[n][1]+=m;row[n]=[0,m]
    for l,s in first.items():
        i=int((s-t0)/10000)
        if 0<=i<N and z[i] in names: n=names[z[i]];G[n][0]+=1;row[n][0]+=1;W[n].append(wd.get(l,0))
    print(d.split('/')[-1],{k:'%d in %.1f'%tuple(v) for k,v in row.items()})
for k,(n,m) in G.items(): print('%-28s %3d in %6.1f min = %.2f a minute | without a word %d'%(k,n,m,n/m if m else 0,sum(w==0 for w in W[k])))
