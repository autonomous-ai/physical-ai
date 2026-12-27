"""How many of the lines in four-ways-1226.tsv are read right, by how far they rise over the quiet and by voice.

    curve.py four-ways-1226.tsv

Numbers only."""
import csv,sys,random,statistics as st
R=[r for r in csv.DictReader(open(sys.argv[1]),delimiter='\t')]
print(len(R),{k:sum(r['kind']==k for r in R) for k in dict.fromkeys(r['kind'] for r in R)})
S=[r for r in R if r['kind'] in('loud','softer','soft')]
f=lambda r,k:float(r[k])
def row(X): 
    n=len(X); w=sum(int(r['words']) for r in X)
    return f"{n:3d} lines | Nova {sum(r['nova_head_wrong']=='0' for r in X):3d} right, {100*sum(int(r['nova_head_wrong'].split('+')[0]) for r in X)/w:4.1f}% words wrong | Parakeet {sum(r['parakeet_head_wrong']=='0' for r in X):3d}, {100*sum(int(r['parakeet_head_wrong'].split('+')[0]) for r in X)/w:4.1f}% | lamp {sum(r['lamp_all_right']=='1' for r in X):3d}"
print('by rise in the base (what ears/level calls over the room)')
for a,b in((-99,2),(2,4),(4,6),(6,8),(8,10),(10,99)):
    X=[r for r in S if a<=f(r,'rise_base_db')<b]
    if X: print(f'{a:4d}..{b:3d}',row(X))
print('by rise in the head')
for a,b in((0,45),(45,50),(50,55),(55,60),(60,99)):
    X=[r for r in S if a<=f(r,'rise_head_db')<b]
    if X: print(f'{a:4d}..{b:3d}',row(X))
print('by voice')
for v in dict.fromkeys(r['voice'] for r in S):
    for k in('loud','softer','soft'):
        X=[r for r in S if r['voice']==v and r['kind']==k]
        print(f"{v:9s}{k:7s} base {st.median(f(r,'rise_base_db') for r in X):5.1f} head {st.median(f(r,'rise_head_db') for r in X):5.1f} ",row(X))
# the same line at three loudnesses: does softness alone lose it?
L=[r for r in S if r['kind']=='loud']; so=[r for r in S if r['kind']=='soft']
print('order same?',all((a['voice'],a['words'])==(b['voice'],b['words']) for a,b in zip(L,so)))
for k in('nova_head_wrong','parakeet_head_wrong','lamp_all_right'):
    ok=(lambda r:r[k]=='1') if k.startswith('lamp') else (lambda r:r[k]=='0')
    print(k,'right loud and lost soft',sum(ok(a) and not ok(b) for a,b in zip(L,so)),'won soft',sum(not ok(a) and ok(b) for a,b in zip(L,so)))
W=[r for r in R if r['kind'] not in('loud','softer','soft')]
for k in dict.fromkeys(r['kind'] for r in W): print(k,row([r for r in W if r['kind']==k]))
short=[r for r in S if int(r['words'])<=4]; long=[r for r in S if int(r['words'])>4]
print('up to 4 words, soft:',row([r for r in short if r['kind']=='soft'])); print('longer, soft:     ',row([r for r in long if r['kind']=='soft']))
print('softest rise', sorted(f(r,'rise_base_db') for r in S)[:5], sorted(f(r,'rise_head_db') for r in S)[:5])
