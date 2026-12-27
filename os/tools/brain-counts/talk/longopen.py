"""How long a line said to the lamp stays open after its last word: longopen.py RUN... [-v] (words only with -v, local)
Each played line is matched to the line of the ear that opened during it and shares most words; its end is the judge's settled verdict."""
import sys,os,gzip,json,re,statistics as st,collections
def op(p): return gzip.open(p+'.gz','rt',errors='replace') if os.path.exists(p+'.gz') else open(p,errors='replace')
def ws(s): return re.findall(r"[a-z0-9']+",(s or '').lower())
v='-v' in sys.argv; tot=[]
for r in [a for a in sys.argv[1:] if a!='-v']:
    if not (os.path.exists(r+'/bus.jsonl') or os.path.exists(r+'/bus.jsonl.gz')): print(r,'-'); continue
    C=[]
    for l in op(r+'/cases.jsonl'):
        a=re.search(r'"id": ?"([^"]+)"',l); s=re.search(r'"said": ?(\[.*?\]), ?"',l)
        if a and s:
            try: C.append((a.group(1),json.loads(s.group(1))))
            except ValueError: pass
    RES=collections.defaultdict(list); LW={}; first={}; words=collections.defaultdict(str); end={}; called={}; N=collections.defaultdict(list); V=[]
    for l in op(r+'/bus.jsonl'):
        h=l[:90]
        if '"hearing/line"' in h or '"hearing/turn"' in h or '"call/verdict"' in h or '"call/pause"' in h:
            e=json.loads(l); b=e['b'] or {}; i=b.get('line'); at=e['at']
            if not i: continue
            first.setdefault(i,at)
            if '"hearing/turn"' in h and b.get('state')=='resumed': RES[i].append(at)
            if '"hearing/line"' in h and not b.get('final') and (b.get('words') or '').strip() and ws(b['words'])!=ws(LW.get(i,(0,''))[1]): LW[i]=(at,b['words'])
            if '"hearing/line"' in h and (b.get('words') or '').strip(): words[i]=b['words'] if len(b['words'])>=len(words[i])*.6 else words[i]
            elif '"call/verdict"' in h and b.get('settled') and i not in end: end[i]=at; called[i]=(b.get('called') or {}).get('why') or (b.get('called') or {}).get('open')
            elif '"call/pause"' in h and b.get('finished')=='no': N[i].append(at)
        elif '"voice/state"' in h:
            e=json.loads(l); V.append((e['at'],(e['b'] or {}).get('state')))
    W=[]
    for cid,said in C:
        for k,s in enumerate(said):
            to=s.get('to') or 0; fr=s.get('from') or 0
            if not to: continue
            want=set(ws(s['words'])); best=None
            for i,a in first.items():
                if not (fr-6000<=a<=to+2500) or i not in end or end[i]<to-1500: continue
                o=len(want&set(ws(words[i])))
                if o and (best is None or o>best[0]): best=(o,i)
            if not best: continue
            i=best[1]; w=(end[i]-to)/1000; no=sum(1 for a in N[i] if to-500<a<=end[i])
            sp=[q for a,q in V if a<=to]; over=bool(sp) and sp[-1]=='speaking'
            nx=said[k+1]['from'] if k+1<len(said) else None
            W.append((w,no,over,cid,k,s['words'],words[i],bool(nx and nx<end[i]),called[i],i[-9:],sum(1 for a in RES[i] if LW.get(i) and a>LW[i][0] and a<end[i]),(end[i]-LW[i][0])/1000 if i in LW else 0))
    tot+=W; w=sorted(x[0] for x in W)
    if w: print('%-16s lines %3d  middle %5.2f  nine in ten %5.2f  over 4 s %2d  over 8 s %2d (in quiet %d)'%(r[:16],len(w),st.median(w),w[int(.9*(len(w)-1))],sum(x>4 for x in w),sum(x>8 for x in w),sum(1 for x in W if x[0]>8 and not x[2])))
    if v:
        for x in sorted(W,key=lambda x:-x[0]):
            if x[0]>4: print('   %5.1f s, %2d noes, %2d sounds without a word, last word %4.1f s before, %s, %s%s, called %s, %s.%d | %s | %s'%(x[0],x[1],x[10],x[11],x[9],'over its voice' if x[2] else 'in quiet','; ran into the next line' if x[7] else '',x[8],x[3],x[4],x[5][:110],x[6][:150]))
big=[x for x in tot if x[0]>4 and x[1]>=3]
print('open over 4 s with three noes: %d; with a sound without a word in between: %d (in quiet %d, over its voice %d); without: %d'%(len(big),sum(1 for x in big if x[10]),sum(1 for x in big if x[10] and not x[2]),sum(1 for x in big if x[10] and x[2]),sum(1 for x in big if not x[10])))
w=sorted(x[0] for x in tot)
if w: print('ALL lines %d, middle %.2f, nine in ten %.2f, over 4 s %d, over 8 s %d; of those over 4 s with three noes or more %d, in quiet %d'%(len(w),st.median(w),w[int(.9*(len(w)-1))],sum(x>4 for x in w),sum(x>8 for x in w),sum(1 for x in tot if x[0]>4 and x[1]>=3),sum(1 for x in tot if x[0]>4 and x[1]>=3 and not x[2])))
