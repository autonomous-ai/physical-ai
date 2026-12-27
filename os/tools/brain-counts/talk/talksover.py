"""Does the lamp go on speaking while a person goes on speaking after a pause that had no words? (0.413, hearing/turn.words)
From ~/lamp-camera: talksover.py RUN... : for each line whose turn went speaking -> pausing (words false/none) -> resumed/speaking,
how long the lamp's sound went on after that (speaker/played)."""
import json,sys,os
from collections import defaultdict
tot=0; over=[]
for run in sys.argv[1:]:
    turns=defaultdict(list); play=[]
    try:
        for l in open(os.path.join(run,'bus.jsonl'),errors='replace'):
            if '"hearing/turn"' in l or '"speaker/played"' in l:
                try: e=json.loads(l)
                except Exception: continue
                b=e.get('b') or {}
                if e['t']=='hearing/turn': turns[b.get('line')].append((e['at'],b.get('state'),b.get('words')))
                elif b.get('from') is not None and (b.get('end_us') or 0)>(b.get('start_us') or 0): play.append(e['at'])
    except Exception as x: print(run,x); continue
    n=0
    for k,T in turns.items():
        for i in range(1,len(T)):
            a,s,w=T[i-1]; b,s2,w2=T[i]
            if w is False and s in('pausing','ended') and s2 in('resumed','speaking'):
                n+=1; tot+=1
                after=[p for p in play if b<=p<=b+4000]
                if after:
                    end=b
                    for p in after:
                        if p-end>400: break
                        end=p
                    if end-b>300: over.append(((end-b)/1000,run,k[-8:],b))
    print(run,'wordless pauses after which somebody went on:',n)
print('all',tot,'the lamp spoke on longer than 0.3 s in',len(over)); [print('  %.1f s %s %s'%(x[0],x[1],x[2])) for x in sorted(over,reverse=True)[:12]]
