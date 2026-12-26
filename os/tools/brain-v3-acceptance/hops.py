"""Where the time goes: for each real call, the time from the end of the words to each message of the chain, and what each hop costs.
hops.py OUTDIR...   Reads the runs' cases.jsonl. Prints no words."""
import json,sys,os,statistics as st,collections
NAMES=['final line','judged: for me','first sound']
def one(c):
    ev=sorted(c['events'],key=lambda x:x['at']); e=c['e']; z=c['z']; s0=(c['said'][0].get('from') or c['a']) if c['said'] else c['a']
    F=[x for x in ev if x['t']=='hearing/line' and x['b'].get('final') and (x['b'].get('words') or '').strip() and s0-500<=x['at']<=e+6000]
    ids={x['b'].get('line') for x in F}
    V=[x for x in ev if x['t']=='call/verdict' and x['b'].get('line') in ids and x['b'].get('settled') and (x['b'].get('called') or {}).get('open')]
    A=[x for x in ev if x['t']=='act/request' and x['b'].get('from')=='talk' and x['b'].get('action',{}).get('kind') in('talk','say','speech') and x['at']>=e-300]
    P=[x for x in ev if x['t']=='act/progress' and x['b'].get('kind')=='speech' and x['b'].get('status')=='started' and x['at']>e-300]
    S=[x for x in ev if x['t']=='voice/state' and x['b'].get('state')=='speaking' and x['at']>e-300]
    g=lambda L:(L[0]['at']-e) if L else None
    return [g(F[-1:]) if F else None,g(V),g(S) if S else g(P)]
def main():
    R=[]
    for d in sys.argv[1:]:
        for l in open(os.path.join(os.path.expanduser(d),'cases.jsonl')):
            c=json.loads(l)
            if len(c['said'])!=1 or not c.get('e'): continue
            R.append((os.path.basename(d),c['id'],one(c)))
    full=[r for r in R if all(x is not None for x in r[2])]
    print(len(R),'talks with one line,',len(full),'with every message'); prev=[0]*len(full)
    for i,n in enumerate(NAMES):
        v=[r[2][i] for r in full]; h=[a-b for a,b in zip(v,prev)]; prev=v
        if v: q=sorted(h); print('%-42s after the words %5.0f ms (middle)   this hop %5.0f ms, slowest tenth %5.0f'%(n,st.median(v),st.median(h),q[int(len(q)*.9)]))
    late=[r for r in full if r[2][2]>4000]; print(len(late),'later than 4 s; the hop that cost them most:',collections.Counter(NAMES[max(range(3),key=lambda i:r[2][i]-(r[2][i-1] if i else 0))] for r in late).most_common())
main()
