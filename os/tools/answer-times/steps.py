"""Where the seconds of an answer go, on the lamp's own clock. steps2.py RUN…
last word (the ear's last 'pausing' before the line closed) -> line closed -> judged -> the model's first words given to the voice -> first sound"""
import json,os,sys,statistics as st,collections
D='g/'
T={'hearing/turn','hearing/line','call/verdict','call/pause','act/turns','speaker/played','voice/line','mind/decision','search/ask/done','camera/look/done'}
def lines(run):
    import gzip
    d=os.path.expanduser('~/lamp-camera/')+run+'/bus.jsonl'
    return open(d) if os.path.exists(d) else gzip.open(d+'.gz','rt')
def answers(run):
    paus={};verd={};given={};snd={};fin={};pz=collections.defaultdict(list);name=set();ans={}
    for l in lines(run):
        l=l.strip()
        if not l: continue
        try: r=json.loads(l)
        except Exception: continue
        t,b=r['t'],r['b']
        if t not in T: continue
        if t=='hearing/turn' and b.get('state')=='pausing': paus.setdefault(b['line'],[]).append((r['at'],b.get('since_us'),b['state']))
        elif t=='hearing/line' and b.get('final') and b['line'] not in fin: fin[b['line']]=b
        elif t=='call/verdict' and b.get('settled') and b['line'] not in verd and (b.get('called') or {}).get('open'): verd[b['line']]=b; name|={b['line']} if b['called'].get('why')=='name' else set()
        elif t=='call/pause': pz[b['line']].append(b)
        elif t=='act/turns' and b.get('kind')=='talk' and b.get('turn')=='given': given[b['id']]=b['at_us']
        elif t=='speaker/played' and b.get('level',0)>.02: snd.setdefault(b['of'],b['start_us'])
        elif t=='voice/line' and b.get('source')=='reply' and b.get('answers'): ans.setdefault(b['answers'],b['ask'])
    out=[]
    for l,ask in ans.items():
        v=verd.get(l); p=paus.get(l)
        if not v or not p or ask not in snd: continue
        since=[s for a,s,_ in p if s and s<=v['ended_us']+1000]
        if not since: continue
        yes=[x['at_us'] for x in pz.get(l,[]) if x.get('finished')=='yes']
        out.append(dict(run=run,line=l,ask=ask,name=l in name,last=since[-1],closed=v['ended_us'],judged=v['at_us'],yes=yes[0] if yes else None,given=given.get(ask),sound=snd[ask],words=(fin.get(l) or {}).get('words') or ''))
    return out
def q(v,p): v=sorted(v); return v[min(len(v)-1,int(len(v)*p))]
if __name__=='__main__':
    A=[]
    for r in sys.argv[1:]: A+=answers(r)
    S=[('last word -> the line is closed',lambda a:a['closed']-a['last']),('closed -> judged',lambda a:a['judged']-a['closed']),
       ('judged -> the model\'s first words',lambda a:a['given'] and a['given']-a['judged']),('first words -> first sound',lambda a:a['given'] and a['sound']-a['given']),('ALL',lambda a:a['sound']-a['last'])]
    print('answers',len(A),' with a "finished" at the pause',sum(a['yes'] is not None for a in A))
    for n,f in S:
        v=[f(a)/1e6 for a in A if f(a) is not None and a['given']]
        if v: print(f"  {n:36} n {len(v):3}  middle {st.median(v):5.2f}  nine in ten {q(v,.9):5.2f}  most {max(v):5.2f}")
    for k in (True,False):
        B=[a for a in A if (a['yes'] is not None)==k and a['given']]
        if B: print('   ','finished at the pause' if k else 'no word at the pause  ',len(B),*(f"{st.median([f(a)/1e6 for a in B]):.2f}" for _,f in S))
    json.dump(A,open(os.path.dirname(os.path.abspath(__file__))+'/last2.json','w'))
