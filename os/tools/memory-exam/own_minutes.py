"""Does a night's line point to what it was made of by its own minutes alone? Asks nobody, prints numbers alone.  own_minutes.py TABLE TABLE5 NIGHTS FOUND PROOFS"""
import bisect,collections,sys,math
import at_that_time as t, all_that_was as a
T,T5,N,F,P=sys.argv[1:]
T,T5,N,F,P=(t.rows_of(x) for x in (T,T5,N,F,P)); M=60000
at=[x["at"] for x in T]; at5=[x["at"] for x in T5]; nat=[x["at"] for x in N]; nw=[t.words(x["text"]) for x in N]
def span(x,w): return x["at"]//M*M-w*M, x["end"]//M*M+M+w*M
def count(A,x,w): b,e=span(x,w); return bisect.bisect_left(A,e)-bisect.bisect_left(A,b)
mid=lambda L:(lambda s:(s[len(s)//2],s[int(len(s)*.9)],s[-1]))(sorted(L))
for w in (0,1,5):
    print("either side",w,"min | entries a line, middle, 9 in 10, most: today's table",mid([count(at,x,w) for x in N]),"| with seeing",mid([count(at5,x,w) for x in N]),"| lines with none",sum(count(at,x,w)==0 for x in N))
at_of={}
for x in T:
    for r in x["rows"]: at_of.setdefault(r,x)
df=collections.Counter(w for s in nw for w in s); big=len(N); idf=lambda w: math.log(big/(1+df[w]))
laid={f["id"]:"\n".join(f["thinking_back"]) for f in F if "failed" not in f}
res=collections.Counter(); lag=[]; n=0; weak=0
for p in P:
    its={id(at_of[r]):at_of[r] for r in p["rows"] if r in at_of}
    if not its: continue
    n+=1; ok=collections.Counter(); best_all=None
    for x in its.values():
        ws=t.words(x["text"]); lo,hi=bisect.bisect_left(nat,x["at"]-45*M),bisect.bisect_left(nat,x["at"]+45*M)
        for w in (0,1,5):
            if any(span(N[j],w)[0]<=x["at"]<span(N[j],w)[1] for j in range(lo,hi)): ok["some",w]=1
            if any(span(N[j],w)[0]<=x["at"]<span(N[j],w)[1] and a.line(N[j]) in laid[p["id"]] for j in range(lo,hi)): ok["laid",w]=1
        sc=[(sum(idf(w) for w in ws&nw[j]),-max(span(N[j],0)[0]-x["at"],x["at"]-span(N[j],0)[1],0),j) for j in range(lo,hi)]
        if sc:
            s,_,j=max(sc); whole=sum(idf(w) for w in ws) or 1
            if best_all is None or s/whole>best_all[0]: best_all=(s/whole,x,N[j])
    if best_all and best_all[0]>=.3:
        _,x,y=best_all; res["has a line of its words"]+=1; res["words "+("60+" if best_all[0]>=.6 else "30-60"),"in" if max(span(y,0)[0]-x["at"],x["at"]-span(y,0)[1],0)==0 else "within 1" if max(span(y,0)[0]-x["at"],x["at"]-span(y,0)[1],0)<=M else "off"]+=1; b,e=span(y,0); d=max(b-x["at"],x["at"]-e,0)/M; lag.append(d)
        for w in (0,1,5): res["best",w]+=d<=w
    for k in ok: res[k]+=1
print("questions whose proof is in the table",n,dict(res)); lag.sort(); print("that line's minutes lie off the proof, min: middle",lag[len(lag)//2],"9 in 10",round(lag[int(len(lag)*.9)],1),"most",round(lag[-1],1))
print("--- the other way: each line of a night, the entry near it (45 min) that shares most of its words")
import random; tw=[t.words(x["text"]) for x in T]; rnd=random.Random(2); pick=rnd.sample(range(len(N)),3000)
def go(shift):
    out=collections.defaultdict(collections.Counter)
    for j in pick:
        y=N[j]; W=sum(idf(w) for w in nw[j]) or 1; c=y["at"]+shift*M; lo,hi=bisect.bisect_left(at,c-45*M),bisect.bisect_left(at,c+45*M)
        if hi<=lo: continue
        b,e=span(y,0); b+=shift*M; e+=shift*M
        sc=[sum(idf(w) for w in tw[k]&nw[j])/W for k in range(lo,hi)]; top=max(sc)
        if top<=0: continue
        # of those that share as much, the nearest
        d=min(max(b-at[k],at[k]-e,0)/M for k,s in zip(range(lo,hi),sc) if s>=top-1e-9)
        k="80+" if top>=.8 else "60-80" if top>=.6 else "40-60" if top>=.4 else "under 40"; o=out[k]; o["n"]+=1
        for w in (0,1,5): o[w]+=d<=w
    return out
for s in (0,180): 
    print("as it is" if not s else "by chance, 3 h later"); r=go(s)
    print("  all", {w: f"{100*sum(r[k][w] for k in r)/sum(r[k]["n"] for k in r):.1f}%" for w in (0,1,5)}, "of", sum(r[k]["n"] for k in r))
    for k in ("80+","60-80","40-60","under 40"): print("  words shared",k,{("lines" if q=="n" else f"within {q} min"):(v if q=="n" else f"{100*v//max(1,r[k]['n'])}%") for q,v in sorted(r[k].items(),key=str)})
