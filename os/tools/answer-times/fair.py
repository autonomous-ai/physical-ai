import sys,json,os,glob,gzip,difflib,re,statistics as st
from steps import lines,answers
n=lambda s:re.sub(r'[^a-z0-9 ]','',s.lower().replace('hey lamp','')).strip()
def said(run):
    o=[]
    for f in glob.glob(os.path.expanduser(f'~/lamp-camera/{run}/cases.jsonl*')):
        for l in (gzip.open(f,'rt') if f.endswith('gz') else open(f)): o+=[n(s['words']) for s in json.loads(l)['said']]
    return o
def rows(run):
    S=said(run); T=[]
    for l in lines(run):
        if '"hearing/turn"' in l:
            try:r=json.loads(l)
            except: continue
            T.append((r['b']['since_us'],r['b']['line'],r['b']['state']))
    for a in answers(run):
        if not a['given']: continue
        w=n(a['words']); w=re.sub(r'^(hey )?(lynn|maam|man|land|lam|lab)\b ?','',w)
        ours=max((difflib.SequenceMatcher(None,w,s).ratio() for s in S),default=0)>.72
        o=any(x[1]!=a['line'] and x[2] in('speaking','resumed') and a['judged']-3e5<=x[0]<=a['sound'] for x in T)
        yield ours,o,(a['sound']-a['last'])/1e6,a
def tell(name,runs):
    R=[r for x in runs for r in rows(x)]
    print('##',name,len(R),'answers; to a line played',sum(r[0] for r in R))
    for t,k in (('played, nobody between',(1,0)),('played, another device between',(1,1)),('to another device',(0,None))):
        v=sorted(r[2] for r in R if r[0]==k[0] and (k[1] is None or r[1]==k[1]))
        if v: print(f'  {t:32} {len(v):3}  middle {st.median(v):.2f}  nine in ten {v[int(len(v)*.9)]:.2f}  <=3 {sum(x<=3 for x in v)}  <=4 {sum(x<=4 for x in v)}')
    return R
if __name__=='__main__':
    tell('last build',['f1-first18s','f1-timers12','f1-names48']); R=tell('tonight, the same lists',['g1-first18s','g1-timers12','g1-names48'])
    R=tell('tonight, all six',['g1-first18s','g1-tv10','g1-askskills28','g1-timers12','g1-names48','g1-skillswitch18'])
    for r in R:
        if r[0] and not r[1] and r[2]>4: print('   ',round(r[2],2),r[3]['run'],r[3]['words'][:60])
