"""When a reply's feeling is asked for, and when the voice says its word begins, both against the first sound.

    python3 -I phrase.py LIST...     names of folders in ~/lamp-camera
Asks no model, prints nobody's words.
"""
import json,os,sys,gzip,glob
from concurrent.futures import ProcessPoolExecutor
def go(d):
    p=(glob.glob(d+'/bus.jsonl.gz')+glob.glob(d+'/bus.jsonl'))[0]; op=gzip.open if p.endswith('.gz') else open
    talk={};feel={};play={};ph={}
    for l in op(p,'rt',errors='replace'):
        h=l[:56]
        if not any(x in h for x in('"act/turns"','"act/request"','"speaker/played"','"voice/phrase"')): continue
        try:r=json.loads(l)
        except Exception: continue
        t,b,at=r['t'],r['b'],r['at']
        if t=='act/request' and b['action'].get('kind')=='feel' and b.get('from')=='talk': feel[b['id']]=(at,b['action']['what'],b.get('at_us'))
        elif t=='act/turns' and b.get('kind')=='talk' and b.get('from')=='talk' and b['turn']=='given': talk.setdefault(b['id'],(b.get('cause'),b.get('of')))
        elif t=='speaker/played' and b.get('of'): play.setdefault(b['of'],at)
        elif t=='voice/phrase' and str(b.get('mark','')).startswith('f'): ph.setdefault((b['of'],b['mark']),[]).append((at,b.get('at_us')))
    out=[]
    for i,(c,of) in talk.items():
        if i not in play or not c or c+'-feel' not in feel: continue
        a=play[i]; f=feel[c+'-feel']
        near=[x for (o,m),v in ph.items() if m=='f1' and o in (of,c,i) for x in v if -1500<x[0]-a<4000]
        out.append((f[1],(f[0]-a)/1000,(near[0][0]-a)/1000 if near else None))
    return out,len(ph)
if __name__=='__main__':
    D=[os.path.expanduser('~/lamp-camera/'+x) for x in sys.argv[1:]]
    with ProcessPoolExecutor(5) as x: Q=list(x.map(go,D))
    R=[r for q,_ in Q for r in q]; q=lambda v,p:round(sorted(v)[int(p*(len(v)-1))],2) if v else None
    for name,S in(('calm',[r for r in R if r[0]=='calm']),('another',[r for r in R if r[0]!='calm'])):
        ask=[r[1] for r in S]; w=[r[2] for r in S if r[2] is not None]; both=[r[1]-r[2] for r in S if r[2] is not None]
        print(name,len(S),'asked, from the first sound: middle',q(ask,.5),'9/10',q(ask,.9),'| the voice says its word begins (',len(w),'): middle',q(w,.5),'1/10',q(w,.1),'9/10',q(w,.9),'| ask after that word: middle',q(both,.5),'9/10',q(both,.9))
    print('f phrases',sum(n for _,n in Q))
