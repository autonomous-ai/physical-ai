#!/usr/bin/env python3
"""Why no line opened at a word, and how late one begins (a run-up of 300 ms before that is kept and read). python3 count.py <out.tsv> <word begins, s> [<word ends, s>] ...  (times from the start of the recording). Numbers only."""
import sys, numpy as np
rows=[l.split() for l in open(sys.argv[1])]
own=np.array([r[0] for r in rows]); vad=np.array([float(r[1]) for r in rows]); over=np.array([float(r[2]) for r in rows])
most=lambda x,a,z: max((int(x[max(0,i-29):i+1].sum()) for i in range(a,min(z,len(x)))),default=0)
t=[float(v) for v in sys.argv[2:]]
for b,e in zip(t[::2],t[1::2]):
    a,z=int(b*100),int(e*100)+60
    both=most((own=='0')&(vad>=.35),a,z); score=most(vad>=.35,a,z); mine=most(own=='0',a,z)
    why='opens' if both>=6 else 'score never' if score<6 and mine>=6 else 'own says lamp or unknown' if mine<6<=score else 'neither' if score<6 else 'both, never together'
    w=slice(a,z)
    # When the line would begin: the first block from the word's on with 6 of the last 30. The sound kept with it reaches 300 ms back.
    def late(x):
        for i in range(a, min(z, len(x))):
            if x[max(0, i-29):i+1].sum() >= 6: return f'{(i+1)*10 - b*1000:.0f}'
        return 'never'
    print(f'{b:9.2f}  line begins after the word does, ms: today {late((own=="0")&(vad>=.35))}, on over_voice {late((own=="0")&(over>=.35))}, without own {late(vad>=.35)}, over_voice without own {late(over>=.35)}')
    print(f'{b:9.2f}  {why:26} blocks of 30: score {score:2} not-own {mine:2} both {both:2} | share of word: lamp {(own[w]=="1").mean():.2f} unknown {(own[w]=="n").mean():.2f} | on over_voice: {most((own=="0")&(over>=.35),a,z):2}, its score alone {most(over>=.35,a,z):2}')
