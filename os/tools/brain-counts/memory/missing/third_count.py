"""The third reader's marks beside the two.   third_count.py OUT marksA marksB THIRD"""
import json,collections,sys,importlib.util
s=importlib.util.spec_from_file_location('j','judge_sheet.py'); src=open('judge_sheet.py').read(); i=src.index('\nif __name__') if '\nif __name__' in src else src.rindex('\nif '); g={'__file__':'judge_sheet.py'}; exec(src[:i],g)
W,F,R=g['load'](*sys.argv[1:4]); Q=g['Q']; T=dict(l.split()[:2] for l in open(sys.argv[4]) if len(l.split())==2); k=lambda m:m.split('/')[0]
C=collections.defaultdict(collections.Counter); K=collections.defaultdict(collections.Counter)
for m,(n,q,f) in W.items():
    a,b,c=R[0][m],R[1][m],T.get(k(m)); C[n]['both']+=a==b=='right'; C[n]['all who read it']+=a==b=='right' and c in(None,'right'); C[n]['most of them']+=(a==b=='right') if c is None else [a,b,c].count('right')>=2; C[n]['third read']+=c is not None
    K[n][Q[q]['kind']]+=a==b=='right' and c in(None,'right')
for n in C: print(n,dict(C[n]),dict(K[n]))
U={k(m):(R[0][m],R[1][m],T[k(m)],W[m][1]) for m in W if k(m) in T}
print(len(U),'rows; right or not as both:',sum(len({x=='right' for x in v[:3]})==1 for v in U.values()),'; the two alike, third otherwise:',sum(v[0]==v[1] and (v[2]=='right')!=(v[0]=='right') for v in U.values()))
L={l.split('\t')[0]:l.rstrip('\n').split('\t') for l in list(open(sys.argv[1]+'/judge.tsv'))[1:]}
if '-v' in sys.argv:
    for m,v in U.items():
        if v[0]==v[1] and (v[2]=='right')!=(v[0]=='right'): print(m,v,[x[:260] for x in L[m][1:]],[n for w,(n,q,f) in W.items() if k(w)==m])
