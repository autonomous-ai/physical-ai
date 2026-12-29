"""sound_day.py FOLDER…: what pai-sound and pai-ears say of themselves once a second, over a sorted day: how each number moved, holes in the telling, restarts; minutes the lamp sounded; lines begun over its own voice, with and without a word. No words are printed."""
import sys,json,collections,time
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from record import op, rd, rows
for d in sys.argv[1:]:
    S={};last={};gaps=collections.defaultdict(list);boots=collections.defaultdict(set);ch=collections.defaultdict(list);first={}
    for H,b in rd(d,'diagnostics'):
        src=(H.get('source'),b.get('name'));t=H['at_us'];boots[src].add(H.get('boot'))
        if src in last and t-last[src]>3e6: gaps[src].append((round((t-last[src])/1e6,1),time.strftime('%H:%M:%S',time.localtime(H['at_unix_ms']/1000))))
        last[src]=t;first.setdefault(src,t)
        for v in b.get('values',[]):
            k=src+(v['key'],);o=S.get(k)
            if o!=v['value']: ch[k].append((time.strftime('%H:%M:%S',time.localtime(H['at_unix_ms']/1000)),v['value']))
            S[k]=v['value']
    for src in last:
        if src[0] not in('sound','ears','speak','hear','stop'): continue
        print(d.split('/')[-1],src,'told over %.0f min'%((last[src]-first[src])/6e7),'boots',len(boots[src]),'silent over 3 s:',gaps[src][:4])
        for k,c in ch.items():
            if k[:2]==src: print('    %-32s changes %4d  first %s  last %s'%(k[2],len(c)-1,str(c[0][1])[:40],str(c[-1][1])[:40]),(c[1:4] if 1<len(c)<6 else ''))
    A={};F={};L={}
    for H,b in rd(d,'speaker_played'): A.setdefault(b.get('of'),[]).append((b.get('start_us') or H['at_us'],b.get('level') or 0,b.get('end_us') or 0))
    for H,b in rd(d,'hearing_turn'): F.setdefault(b['line'],(b.get('since_us') or H['at_us'],b['state']))
    for H,b in rd(d,'hearing_line'): L[b['line']]=len((b.get('words')or'').split())
    m=0;o=[]
    for of,p in A.items():
        lo=[x for x in sorted(p) if x[1]>.02]
        if not lo: continue
        m+=(lo[-1][0]-lo[0][0])/6e7;o+=[L.get(l,0) for l,(s,st) in F.items() if lo[0][0]<=s<=lo[-1][0]]
    print('  asks that sounded',sum(any(x[1]>.02 for x in p) for p in A.values()),'minutes',round(m,2),'| lines begun over it',len(o),'without a word',o.count(0),'| all lines',len(F),'without a word',sum(L.get(l,0)==0 for l in F))
