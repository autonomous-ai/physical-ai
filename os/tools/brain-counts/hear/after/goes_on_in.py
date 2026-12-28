"""How often a caller goes on in a line that somebody else began, and how often the answered line itself was begun by somebody else and never parted: by when our Mac played what.
goes_on_in.py FILES.txt [-v]   A line counts while `voice/now` answers the call. Reads the lists' messages, sends nothing; numbers, words with -v for this Mac alone."""
import json,sys,gzip,os,collections,statistics
from concurrent.futures import ProcessPoolExecutor
from lines import messages
EDGE=500  # ms: how far a played piece's own silence reaches
def of(path):
    d=os.path.dirname(path); c=d+'/cases.jsonl'; c=c if os.path.exists(c) else c+'.gz'; S=[]
    if not os.path.exists(c): return []
    for l in (gzip.open(c,'rt') if c.endswith('.gz') else open(c)):
        S+=[(s['from'],s['to'],s.get('voice'),s['words']) for s in json.loads(l).get('said') or [] if isinstance(s,dict) and s.get('from') and s.get('to')]
    S.sort(key=lambda s:s[0]); L={}; now=[]; off=[]; pl=[]
    for at,t,b in messages(path,('hearing/line','voice/now','call/verdict','speaker/played')):
        if t=='voice/now': now.append((b['at_us'],b.get('answers'),bool(b.get('owed')))); off.append(at-b['at_us']/1000)
        elif t=='speaker/played':
            if b.get('level',0)>0: pl.append((b['start_us'],b['end_us']))
        elif t=='hearing/line':
            x=L.setdefault(b['line'],dict(start=None,end=None,words='',voice=None)); x['start']=x['start'] or b.get('start_us')
            if b.get('until_us'): x['end']=max(x['end'] or 0,b['until_us'])
            if b.get('words'): x['words']=b['words']
            if b.get('sound'): x['end']=max(x['end'] or 0,(b.get('start_us') or 0)+b['sound'].get('for_ms',0)*1000); x['voice']=b['sound'].get('voice') or x['voice']
        elif b.get('settled'): L.setdefault(b['line'],dict(start=None,end=None,words='',voice=None))['yes']=b['called'].get('open')
    if not off: return []
    o=statistics.median(off); ms=lambda us:us/1000+o; A={}
    for i,(us,k,owed) in enumerate(now):
        if k: a=A.setdefault(k,[us,us]); a[1]=now[i+1][0] if i+1<len(now) else us
    def pieces(x):
        if not x.get('start') or not x.get('end'): return []
        a,z=ms(x['start']),ms(x['end']); return [s for s in S if min(z,s[1]-EDGE/2)-max(a,s[0]+EDGE/2)>200]
    out=[]
    for k,(a,z) in A.items():
        c=L.get(k)
        if not c or not c.get('start') or not c.get('end'): continue
        p=pieces(c); 
        if not p: out.append(dict(run=d.split('/')[-1],call=k,kind='call not played')); continue
        caller=p[-1][2]; before=p[0][2]!=caller or ms(c['start'])<p[0][0]-700
        r=dict(run=d.split('/')[-1],call=k,kind='call',others_first=before,long=(c['end']-c['start'])/1e6,next=[])
        for n,x in L.items():
            if n==k or not x.get('start') or not x.get('end') or not c['end']-200_000<x['start'] or x['start']>z or x['end']<a: continue
            q=pieces(x); v=[s[2] for s in q]
            w='nothing played' if not v else 'the caller alone' if set(v)=={caller} and ms(x['start'])>=q[0][0]-700 else 'somebody else, then the caller' if caller in v and (v[0]!=caller or ms(x['start'])<q[0][0]-700) else 'the caller, then another' if caller in v else 'somebody else'
            if w=='somebody else, then the caller':
                i=next(i for i,s in enumerate(q) if s[2]==caller); w+=' (played)' if v[0]!=caller else ' (not played: the office, a lamp)'; 
            if any(e>c['end'] and b<x['start']+1_800_000 for b,e in pl): w='[the lamp already sounded] '+w
            r['next'].append((w,x['words'][:80],round((x['start']-c['end'])/1e6,1),round((x['end']-x['start'])/1e6,1),[s[3][:40] for s in q]))
        out.append(r)
    return out
if __name__=='__main__':
    with ProcessPoolExecutor(5) as e: R=[x for v in e.map(of,open(sys.argv[1]).read().split()) for x in v]
    C=[x for x in R if x['kind']=='call']; print(len(R),'answered lines,',len(C),'of them played by us | somebody else spoke first in the answered line:',sum(x['others_first'] for x in C))
    N=collections.Counter(n[0] for x in C for n in x['next']); print('lines begun while the call was answered:'); [print('  ',k,v) for k,v in N.most_common()]
    print('others first in the call AND the caller alone in a later line:',sum(x['others_first'] and any(n[0]=='the caller alone' for n in x['next']) for x in C))
    if '-v' in sys.argv:
        for x in C:
            for n in x['next']:
                if n[0].startswith('somebody else, then') or n[0]=='the caller alone' and x['others_first']: print(x['run'],x['call'][-9:],x['others_first'],*n,sep=' | ')
