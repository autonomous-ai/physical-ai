#!/usr/bin/env python3
# saidto.py RUN... [-v]: the thinking repeats the words of a line the judge had settled as NOT for the lamp: does it say "for me", "not for me" or nothing?
# Counts steps, not lines. A step counts when it comes within 30 s after such a line's verdict and its answer about listening holds three words in a row of it.
import json,os,re,sys,collections
V='-v' in sys.argv; tot=collections.Counter()
w=lambda s:re.findall(r"[a-z0-9']+",(s or '').lower())
def shares(a,b,n=3):
    A=w(a);B=w(b)
    if len(B)<n: n=max(1,len(B))
    G={tuple(B[i:i+n]) for i in range(len(B)-n+1)}
    return any(tuple(A[i:i+n]) in G for i in range(len(A)-n+1))
for run in [a for a in sys.argv[1:] if not a.startswith('-')]:
    L={};not_mine=[];mine=[];c=collections.Counter()
    for l in open(os.path.expanduser('~/lamp-camera/'+run+'/bus.jsonl'),errors='replace'):
        h=l[:90]
        if '"hearing/line"' in h:
            x=json.loads(l); b=x['b']
            if b.get('words'): L[b.get('line')]=b['words']
        elif '"call/verdict"' in h:
            x=json.loads(l); b=x['b']
            if b.get('settled') and b.get('line') in L: (mine if (b.get('called') or {}).get('open') else not_mine).append((x['at'],b['line'],b.get('said_to')))
        elif '"thought/step"' in h:
            x=json.loads(l); a=str((x['b'].get('answers') or {}).get('listening') or '')
            if not a: continue
            near=[(at,i,s) for at,i,s in not_mine if 0<=x['at']-at<=30000 and shares(a,L[i])]
            if not near or any(0<=x['at']-at<=30000 and shares(a,L[i]) for at,i,_ in mine): continue
            k='not for me' if a.lower().startswith('not for me') else ('for me' if a.lower().startswith('for me') else 'other')
            c[k]+=1; tot[k]+=1
            if V: print(run,k,near[-1][2],'|',a[:110],'|',L[near[-1][1]][:80])
    print(run,dict(c))
print('ALL',dict(tot),'of',sum(tot.values()))
