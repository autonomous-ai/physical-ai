"""For every played line of a run that was read with a wrong word in the end: did an earlier reading of the same line hold the right one?
   And how often do the two readings differ where the last one is right?  tworeads.py RUN... [-v]     (words stay local)"""
import json,gzip,os,re,sys
V='-v' in sys.argv; R=[a for a in sys.argv[1:] if a!='-v']
def op(p): return gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
N={'one':'1','two':'2','three':'3','four':'4','five':'5','six':'6','seven':'7','eight':'8','nine':'9','ten':'10','twelve':'12','fifteen':'15','twenty':'20','thirty':'30','forty':'40','fifty':'50','colour':'color','coloured':'colored','okay':'ok','favourite':'favorite'}
def W(s):
    s=re.sub(r"[’`]","'",s.lower()); s=s.replace('%',' percent').replace("what's","what is").replace("it's","it is").replace("that's","that is").replace("i'll","i will").replace("i'm","i am").replace("'","")
    return [N.get(w,w) for w in re.findall(r"[a-z0-9]+",s)]
SMALL=set('hey lamp a an the and to of in on is it i me my you your for that this please yeah yes oh so with at be do'.split())
tot=wrong=had=diff=0; rows=[]
for r in R:
    C=[json.loads(l) for l in op(r+'/cases.jsonl')]
    L={}
    for l in op(r+'/bus.jsonl'):
        if '"hearing/line"' not in l[:60]: continue
        e=json.loads(l); b=e['b'] or {}; w=(b.get('words') or '').strip()
        if w: L.setdefault(b['line'],[]).append((e['at'],w,bool(b.get('final'))))
    for c in C:
        for s in c.get('said',[]):
            said=[w for w in W(s['words'])]; key=[w for w in said if w not in SMALL]
            best=None
            for i,v in L.items():
                if not (s['from']-500<=v[0][0]<=s['to']+4000): continue
                f=W(v[-1][1]); n=len(set(f)&set(said))
                if n and (best is None or n>best[0]): best=(n,i,v)
            if not best or best[0]<max(2,len(set(said))*0.4): continue
            v=best[2]; f=W(v[-1][1]); tot+=1
            miss=[w for w in key if w not in f]
            early=[W(x[1]) for x in v[:-1]]
            if miss:
                wrong+=1
                got=[w for w in miss if any(w in e for e in early)]
                had+=bool(got)
                rows.append((r,c['id'],miss,got,s['words'],v[-1][1]))
            else:
                # the last word of an early reading is often cut, so only readings of at least the final's length count
                if any(len(e)>=len(f)-1 and [w for w in e if w not in SMALL and w not in f] for e in early): diff+=1
print('lines',tot,'· a word wrong in the end',wrong,'· an earlier reading had the right word',had,'· right in the end though an earlier whole reading differed',diff)
if V:
    for x in rows: print(x[0],x[1],'| missing',x[2],'| earlier had',x[3],'|',x[4][:90],'|',x[5][:90])
