"""The real pairs of real53.py and real30s.py once more, by the numbers that stand in `lately.rs` (Radio's alone_or_both.py `as-the-lamp`). Prints as saved then. real_stands.py FOLDER-WITH-os"""
import sys,json,collections,numpy as np
V=__file__.rsplit('/',1)[0]+'/'; f=sys.argv[1]+'/os/tools/brain-counts/two-voices/alone_or_both.py'
ns={'__name__':'radio','__file__':f}; exec(compile(open(f).read(),f,'exec'),ns); LR=ns['lamp'](); print('numbers',LR)
for name in('real53','real30s'):
    T=np.load(V+name+'_prints.npy',allow_pickle=True)[0]; K=collections.defaultdict(collections.Counter)
    for p in json.load(open(V+name+'_pairs.json')):
        s=p['sess']; X=sorted(T.get(s) or [],key=lambda x:x[1]); ix={x[0]:i for i,x in enumerate(X)}; w='one voice' if p['va']==p['vb'] else 'really two'
        if p['a'] not in ix or p['b'] not in ix: K[w]['no sound or no print']+=1; continue
        i,j=ix[p['a']],ix[p['b']]; H=X[max(0,i-61):i]+[X[i],X[j]]; t=ns['told'](np.array([x[2] for x in H]),np.array([x[3] for x in H]),LR); K[w]['asked']+=1; K[w]['lamp then: another']+=not p['same']
        for q in('today','both'): K[w][q+': '+t[q]]+=1
        if w=='one voice' and t['both']=='another': print('  wrong:',p['run'],p['b'][-9:],p['va'],round(p['gap'],1),'s')
    for w,c in K.items(): print(name,w,dict(c))
