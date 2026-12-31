"""Where the words at the pause weren't the reader's last: only shorter (the end still missing), or really different? And had they come right 0.05/0.1/0.15 s later? Numbers alone."""
import json,sys,re,collections,statistics as st
W=lambda t:re.findall(r"[^\W_]+",(t or '').lower())
for p in sys.argv[1:]:
    R=[json.loads(l) for l in open(p)]; R=[r for r in R if r.get('answered') and W(r['came'][-1][1])]; C=collections.Counter(); later=collections.Counter(); miss=[]
    for r in R:
        end=W(r['came'][-1][1]); b=[c for c in r['came'] if not c[2]]; at=lambda t:W(next((x[1] for x in reversed(b) if x[0]<=t),''))
        a=at(r['asked']); k='same' if a==end else 'none yet' if not a else 'only shorter' if end[:len(a)]==a else 'last word another' if len(a)<=len(end) and end[:len(a)-1]==a[:-1] else 'differs before the last word'
        C[k]+=1
        if k=='only shorter': miss.append(len(end)-len(a))
        for d in(0,.05,.1,.15): later[d]+=at(r['asked']+d)==end
    print(p,len(R),dict(C),'words missing',dict(collections.Counter(miss)),'| the same by then:',{f'+{int(d*1000)} ms':n for d,n in later.items()})
