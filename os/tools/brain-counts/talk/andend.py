"""Lines whose words at a pause end open ("…, and") though the person was done: how late does the line end? usage: andend.py RUN… [-v]"""
import json,sys,re,time,collections,statistics
runs=[a for a in sys.argv[1:] if a!='-v']; V='-v' in sys.argv; T=lambda ms:time.strftime('%H:%M:%S',time.localtime(ms/1000))
OPEN=re.compile(r"\b(and|or|but|so|the|a|an|to|of|in|at|for|with|that|because|if|when|my|your|i|is|are|was)[\s,.…-]*$",re.I)
G=collections.defaultdict(list)
for R in runs:
    L={}
    for l in open(R+'/bus.jsonl',errors='replace'):
        h=l[:100]
        if '"hearing/line"' in h:
            d=json.loads(l); b=d['b']; x=L.setdefault(b['line'],{'o':d['at'],'p':[],'asks':0,'no':0,'cut':[]})
            if b.get('final'):
                x.setdefault('z',d['at']); x['w']=b.get('words') or x.get('w') or ''
            else: x['now']=b.get('words') or ''
        elif '"hearing/turn"' in h:
            d=json.loads(l); b=d['b']; x=L.get(b.get('line'))
            if not x: continue
            s=b.get('state')
            if s!=x.get('s'):
                if s=='pausing': x['q']=d['at']
                if s=='resumed': x['q']=None
                x['s']=s
        elif '"call/pause"' in h:
            d=json.loads(l); b=d['b']; x=L.get(b.get('line'))
            if x and b.get('finished')=='no': x['no']+=1; x['cut'].append(x.get('now',''))
            if x and b.get('finished')=='asked': x['cut'].append(x.get('now',''))
    for k,x in L.items():
        if not x.get('w') or not x.get('z') or not x.get('q'): continue
        w=(x['z']-x['q'])/1000; last=x['cut'][-1] if x['cut'] else x.get('now','')
        # the words the judge saw in the last silence
        kind='the judge saw an open end that the line has not' if OPEN.search(last) and not OPEN.search(x['w']) else 'both open' if OPEN.search(last) else 'ends whole'
        G[kind].append(w)
        if V and w>4: print('  ',R,T(x['o']),'end %.1f s after the last sound'%w,'| no x',x['no'],'| judge saw:',repr(last[-60:]),'| in the end:',repr(x['w'][-60:]),'|',kind)
for k,v in G.items():
    v.sort(); print(f"{k:48s} lines {len(v):4d}, end after the last sound: middle {statistics.median(v):.1f} s, over 4 s: {sum(1 for a in v if a>4)}")
