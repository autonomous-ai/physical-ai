#!/usr/bin/env python3
"""What our Qwen was asked in a stretch of a recording, by kind, in seconds of a card: from the service's own count of tokens, which the lamp writes into its journal behind each ask.

    python3 -B seconds_of_a_card.py FOLDER "2027-01-01 16:36:39" "2027-01-01 17:06:39"      FOLDER has journal/; no model, no word of anybody's is read

Counted from letters it comes out too low: an answer's hidden thinking has no letters (the skill question writes 238 tokens for "none"), and a text has more tokens than a quarter of its letters.
A card reads some 11,000 tokens a second or writes some 900, and 2,520 s of an hour can be used. Three ways: nothing known from before (the lowest, and the one to tell) · as it was · always known what is alike for all lamps,
as with many of them on one card: the beginning that was known most often."""
import re,sys,collections,pathlib,gzip,time
P=re.compile(r'^(\d+\.\d+) \S+ ([\w-]+)\[\d+\]: .*?an ask: (.*?), told (\d+) bytes, functions (\d+), lines (\d+); (\d+) tokens, (\d+) known from before, (\d+) in the answer;.*?whole at (\d+) ms; by ([\w/.-]+)')
READS,WRITES,USED=11000,900,2520
def read(folder,lo,hi):
    for f in sorted(pathlib.Path(folder).glob('journal/*')):
        for l in (gzip.open(f,'rt',errors='replace') if f.suffix=='.gz' else open(f,errors='replace')):
            m='an ask: ' in l and P.match(l)
            if m and lo<=float(m[1])<hi: yield m[2],m[3],int(m[7]),int(m[8]),int(m[9]),m[11]
if __name__=='__main__':
    lo,hi=[time.mktime(time.strptime(x,'%Y-%m-%d %H:%M:%S')) for x in sys.argv[2:4]]; h=3600/(hi-lo); K=collections.defaultdict(list)
    for p,k,rd,kn,wr,by in read(sys.argv[1],lo,hi):
        if 'qwen' in by: K[p.replace('pai-',''),k].append((rd,kn,wr))
    rows=[]
    for (p,k),L in K.items():
        C=collections.Counter(kn for _,kn,_ in L if kn); al=C.most_common(1)[0][0] if C else 0; s=lambda known:sum((r-min(known(kn),r))/READS+w/WRITES for r,kn,w in L)
        rows.append((s(lambda kn:0),s(lambda kn:kn),s(lambda kn:al),p,k,len(L),sum(r for r,_,_ in L)/len(L),sum(w for *_,w in L)/len(L)))
    print('| who asks | what | asked | an hour | tokens read | written | s, nothing known | s, as it was | s, alike known |\n|---|---|---:|---:|---:|---:|---:|---:|---:|')
    for a,b,c,p,k,n,r,w in sorted(rows,reverse=True): print(f'| {p} | {k} | {n} | {n*h:.0f} | {r:.0f} | {w:.0f} | {a:.1f} | {b:.1f} | {c:.1f} |')
    for name,keep in (('all',lambda k:True),('without the skill question, as homes have it',lambda k:k!='whether a skill fits')):
        v=[sum(r[i] for r in rows if keep(r[4])) for i in (0,1,2)]; print(f'\n**{name}:** {v[0]:.0f} · {v[1]:.0f} · {v[2]:.0f} s in this stretch; lamps on a card, if every hour were like it: '+' · '.join(f'{USED/(x*h):.1f}' for x in v if x))
