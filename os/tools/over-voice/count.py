"""Which of the clips said over the lamp's voice have a line at them, on mic2/audio and on mic2/over_voice (Hear 2, 26 Dec).
OUT holds NAME.clean.lines and NAME.over.lines: pai-sound's example own, then pai-hear's lines_of FILE OWN."""
import json,os
H=os.path.expanduser('~/lamp-voice-data/echo/pairs/'); S='/private/tmp/claude-501/s/538142655035/scratchpad/over/'
def unix0(n): return [float(l.split('\t')[2]) for l in open(H+n+'/times.tsv') if l.startswith('recording')][0]
def lines(f): return [tuple(int(x)/1000 for x in l.split()) for l in open(S+f)]
def clips(n): return [(r['start']-unix0(n),r['end']-unix0(n),r['kind']) for r in map(json.loads,open(H+n+'/lines.jsonl')) if 'start' in r]
def hits(cl,L): return [any(b<e+.3 and s>a for b,s,_ in L) for a,e,k in cl]
C=clips('own71-stops'); print('stops',len(C),'middle length %.2f'%sorted(e-a for a,e,_ in C)[len(C)//2])
for k in ('clean','over'):
    A=lines(f'own71-stops.{k}.lines'); B=lines(f'own71-alone.{k}.lines'); h=hits(C,A); 
    print(k,'stops with a line',sum(h),'| by chance (same times, nobody there)',sum(hits(C,B)),'| lines at no stop',sum(not any(b<e+.3 and s>a for a,e,_ in C) for b,s,_ in A),'of',len(A),'| nobody there',len(B),'lines, lengths',sorted(round(s-b,2) for b,s,_ in B))
C=clips('night71')
import collections
for n in ('night71','night35'):
    C=clips(n); 
    for k in ('clean','over'):
        A=lines(f'{n}.{k}.lines'); h=hits(C,A); D=collections.Counter(); 
        for (a,e,kd),x in zip(C,h): D[kd]+=x
        print(n,k,'with a line',dict(D),'of',dict(collections.Counter(c[2] for c in C)),'at none',sum(not any(b<e+.3 and s>a for a,e,_ in C) for b,s,_ in A),'of',len(A))
