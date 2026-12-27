"""Of each played line meant for the lamp and not taken: what was said, what was written, the name's sound, which reader, whom the judge took it for."""
import json,os,re,sys,glob,collections
sys.path.insert(0,__import__('os').environ['HEAR_TOOLS']); import gzopen
W=lambda t:set(re.findall(r"[a-z0-9']+",(t or '').lower())); NAME=re.compile(r'\b(lamp|lamb|lam)\b',re.I)
for pat in sys.argv[1:]:
    for d in sorted(glob.glob(os.path.expanduser(f'~/lamp-camera/{pat}/'))):
        run=d.split('/')[-2]
        if 'persons' in run or not os.path.exists(d+'cases.jsonl'): continue
        L=collections.OrderedDict(); V=collections.defaultdict(list); H=[]; C=[json.loads(l) for l in open(d+'cases.jsonl')]
        for c in C:
            for e in c['events']:
                b=e['b'] or {}
                if e['t']=='hearing/line' and b.get('line'): L.setdefault(b['line'],[]).append((e['at'],b))
                if e['t']=='call/verdict' and b.get('line'): V[b['line']].append((e['at'],b))
                if e['t']=='name/heard': H.append((b.get('hearing') or 0,b.get('score') or 0))
        M=0
        for c in C:
            for s in c['said']:
                if not isinstance(s,dict) or not s.get('from') or not s.get('to'): continue
                M+=1; w=W(s['words']); near=[(len(w&W(' '.join(b.get('words') or '' for _,b in v)))/max(1,len(w)),k) for k,v in L.items() if v[-1][0]>=s['from']-500 and v[0][0]<=s['to']+4000]
                took=[k for _,k in near if (lambda v:([x for x in v if x.get('settled')] or [dict(called={'open':any((x.get('called') or {}).get('open') for x in v)})])[-1]['called'].get('open'))([b for _,b in V.get(k,[])])]
                if took: continue
                q,k=max(near,default=(0,None)); v=[b for _,b in L.get(k,[]) if b.get('final')]; u=[b for _,b in V.get(k,[]) if b.get('settled')]
                st=L[k][0][1].get('start_us',0) if k else 0; sc=[x for a,x in H if st-1e6<=a<=st+1.5e7] if k else []
                print(run,c['id'],'|',s['words'][:70],'| named' if NAME.search(s['words']) else '| no name','| written:',(v[-1].get('words') or '')[-90:] if v else '-','|',(v[-1].get('sound') or {}).get('heard_by') if v else '','| sound',round(max(sc,default=0),2),'|',u[-1].get('said_to') if u else 'no verdict','| match',round(q,2))
        print(run,'lines:',M)
