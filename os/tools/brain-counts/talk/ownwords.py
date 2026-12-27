"""Lines whose words are the lamp's own words of that very moment: how many, and what the judge said. usage: ownwords.py RUN…  (prints no words, but the count of words)"""
import json,gzip,os,re,sys
NUM={'0':'zero','1':'one','2':'two','3':'three','4':'four','5':'five','6':'six','7':'seven','8':'eight','9':'nine','10':'ten','12':'twelve','20':'twenty','30':'thirty','40':'forty','15':'fifteen'}
norm=lambda s:[NUM.get(w,w) for w in re.findall(r"[a-z0-9']+",(s or '').lower())]
tot=0;own=0;taken=0;rows=[]
for run in sys.argv[1:]:
    p=os.path.join(run,'bus.jsonl'); f=open(p,errors='replace') if os.path.exists(p) else gzip.open(p+'.gz','rt',errors='replace')
    said=[];L={};V={}
    for l in f:
        if '"voice/saying"' in l[:60]:
            d=json.loads(l); b=d['b']; said.append((d['at'],b.get('words') or ''))
        elif '"hearing/line"' in l[:60]:
            d=json.loads(l); b=d['b']; r=L.setdefault(b['line'],{'at':d['at'],'w':'','ms':None,'sure':None}); r['w']=b.get('words') or r['w']; r['end']=d['at']
            r['ms']=(b.get('sound') or {}).get('for_ms') or r['ms']; r['sure']=b.get('person_sure') or r['sure']
        elif '"call/verdict"' in l[:60]:
            d=json.loads(l); b=d['b']
            if b.get('settled'): V[b.get('line')]=(b.get('called') or {}).get('open')
    for k,r in L.items():
        if not r['w']: continue
        tot+=1; w=norm(r['w'])
        near=[norm(s) for at,s in said if r['at']-6000<=at<=r['end']+300]
        mine=[x for s in near for x in s]
        if w and len(w)<=6 and all(x in mine for x in w):
            own+=1; taken+=bool(V.get(k)); rows.append((run,k[-8:],len(w),r['ms'],r['sure'],V.get(k)))
print('lines with words',tot,'| all their words stand in what it was saying itself just then',own,'| taken for the lamp',taken)
for r in rows: print(r)
