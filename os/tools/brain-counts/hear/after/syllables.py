"""Syllables a second of what the reader wrote, by the speech the detector was sure of (`for_ms`) and by the sound the reader was given (0.3 s before and 0.6 s after it, Hear 2 8139230804). syllables.py FILES.txt HOUR.jsonl"""
import sys,re,json,statistics
from concurrent.futures import ProcessPoolExecutor
from lines import messages
def syl(t):
    n=0
    for w in re.findall(r"[a-z']+",t.lower()):
        v=len(re.findall(r'[aeiouy]+',w)); n+=max(1,v-(w.endswith('e') and not w.endswith(('le','ee','ie')) and v>1)-(w.endswith('ed') and v>1 and w[-3] not in 'td'))
    return n+2*len(re.findall(r'\d',t))
def of(path):
    L={}
    for at,t,b in messages(path,('hearing/line','call/verdict')):
        if t=='hearing/line':
            x=L.setdefault(b['line'],dict(ms=None,w='',p=None,v=None,dB=None))
            if x['v'] is None: s=b.get('sound') or {}; x['ms']=s.get('for_ms',x['ms']); x['dB']=s.get('over_room_db',x['dB']); x['w']=b.get('words') or x['w']; x['p']=b.get('person_sure',x['p'])
        elif b.get('settled') and b.get('line') in L and L[b['line']]['v'] is None: L[b['line']]['v']=(b['called'].get('open'),b['called'].get('why'))
    return [dict(x,line=k,office='hour-people' in path) for k,x in L.items() if x['v'] and x['w'] and x['ms'] is not None]
if __name__=='__main__':
    with ProcessPoolExecutor(5) as e: X=[x for v in e.map(of,open(sys.argv[1]).read().split()+[sys.argv[2]]) for x in v]
    G={x['line']:x for x in json.load(open('gives.json'))}; right={k for k,x in G.items() if x['t']=='lamp'}
    for x in X: n=syl(x['w']); x['n']=n; x['sure']=n/max(.02,x['ms']/1000); x['given']=n/(x['ms']/1000+.9)
    sc=[x for x in X if x['ms']<300]; g=[x for x in sc if x['line'] in G]
    def row(n,Z):
        if not Z: return
        q=lambda k:sorted(x[k] for x in Z); a,b=q('sure'),q('given'); f=lambda v,p:v[min(len(v)-1,int(p*len(v)))]
        d=[x['dB'] for x in Z if x['dB'] is not None]; p=[x['p'] for x in Z if x['p'] is not None]
        print(f"{n:44} {len(Z):4} | by sure speech: middle {f(a,.5):.1f}, 9 in 10 {f(a,.9):.1f}, over 10 a second {sum(v>10 for v in a)} | by the sound given: middle {f(b,.5):.1f}, 9 in 10 {f(b,.9):.1f}, over 7 {sum(v>7 for v in b)} | dB middle {statistics.median(d) if d else '-'} | sure of a person: middle {statistics.median(p) if p else '-'}, under 50 {sum(v<50 for v in p)} of {len(p)}")
    row('meant for the lamp (lists)',[x for x in X if x['line'] in right]); row('all lines of the office',[x for x in X if x['office']]); row('scraps, all',sc); row('  the office',[x for x in sc if x['office']]); row('  the lists',[x for x in sc if not x['office']])
    row('  given to the lamp',g); row('    rightly',[x for x in g if x['line'] in right]); row('    the office',[x for x in g if x['office']]); row('scraps the ears take for no person',[x for x in sc if (x['p'] or 0)<50]); row('scraps the ears take for a person',[x for x in sc if (x['p'] or 0)>=50])
    json.dump(sc,open('scraps.json','w'))
