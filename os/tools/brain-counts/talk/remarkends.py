# how the thinking's wishes to speak end, by reason, over lists (counts only)
import json,sys,collections,os
tot=collections.Counter()
for R in sys.argv[1:]:
    ids={}; c=collections.Counter()
    for l in open(R+'/bus.jsonl',errors='replace'):
        t=l[:100]
        if '"act/request"' in t:
            d=json.loads(l); b=d['b']
            if b.get('from')=='thought' and (b.get('action') or {}).get('kind') in ('talk','say','speech'): ids[b.get('id')]=None
        elif '"act/progress"' in t:
            d=json.loads(l); b=d['b']; i=b.get('id')
            if i in ids and b.get('status') in ('done','stopped','cut','dropped','failed','passed','expired'): ids[i]=(b.get('status'),b.get('why'))
    for v in ids.values(): c[v]+=1; tot[v]+=1
    print(os.path.basename(R),len(ids),dict((str(k),v) for k,v in c.most_common(6)))
n=sum(tot.values()); print('all',n)
for k,v in tot.most_common(): print('  %4d  %3d %%  %s'%(v,100*v/n,k))
