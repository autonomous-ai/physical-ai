"""Of one played list: every line the lamp took for itself, beside what was played; what nobody played, and whether it was answered aloud."""
import sys,gzip,json,datetime,re,os,difflib
r=sys.argv[1].rstrip('/')
op=lambda n:gzip.open(r+'/'+n+'.gz','rt') if os.path.exists(r+'/'+n+'.gz') else open(r+'/'+n)
cs=[json.loads(l) for l in op('cases.jsonl')]
S=[(s['from']/1000,s.get('to',s['from'])/1000,s['words'],c['id']) for c in cs for s in c['said']]
D=lambda t:datetime.datetime.fromtimestamp(t)
sec=lambda t:D(t).hour*3600+D(t).minute*60+D(t).second+D(t).microsecond/1e6
W={};A={}
for l in op('bus.jsonl'):
    if '"heard"' not in l and '"said"' not in l: continue
    d=json.loads(l); h=(d.get('b') or {}).get('happened')
    if not isinstance(h,dict): continue
    for x in h['entries']:
        if x['kind']=='heard': W[x['ref']]=x['heard']
        elif x['kind']=='said' and x['said'].get('answers'): A.setdefault(x['said']['answers'],{})[x['n']]=x['said']['text']
b,e=sec(S[0][0])-2,sec(S[-1][1])+15
used={};extra=[];gone=0
last={}
for l in op('journal.txt'):
    m=re.search(r'(\d\d):(\d\d):(\d\d\.\d+).*line (\S+) settled: (called by (\w+)|not called)',l)
    if not m: continue
    t=int(m[1])*3600+int(m[2])*60+float(m[3])
    if b<=t<=e: last[m[4]]=(t,m[6])
likes=lambda one,two:difflib.SequenceMatcher(None,*(re.sub(r'\W+',' ',x.lower()).split() for x in (one,two))).ratio()
# Each played line has the one it was written down as most alike, in the seconds behind it; what is left nobody played.
pairs=sorted(((likes(w,W.get(k,{}).get('words') or ''),k,i) for k,(t,by) in last.items() for i,(a,z,w,c) in enumerate(S)
              if sec(a)<=t<=sec(z)+9),reverse=True)
its={}
for like,k,i in pairs:
    if like>=0.3 and k not in its and i not in its.values(): its[k]=i
for k,(t,by) in last.items():
    if by and k in its: used[its[k]]=by
    elif by: extra.append((t,k,by))
    elif k not in its: gone+=1
print(os.path.basename(r),'played',len(S),'taken',len(used),'| nobody played, let go',gone,'| taken, not played',len(extra))
for i,s in enumerate(S):
    if i not in used: print('   NOT TAKEN',D(s[0]).strftime('%H:%M:%S'),s[3],s[2][:70],'| written:',[W.get(k,{}).get('words') for k in its if its[k]==i])
for t,k,by in extra: print('   NOT PLAYED %02d:%02d:%02d'%(t//3600,t%3600//60,t%60),k[-8:],by,W.get(k,{}).get('words'),{a:v for a,v in (W.get(k,{}).get('sound') or {}).items() if a!='heard_by'},'ALOUD:',[x[:60] for x in A.get(k,{}).values()])
