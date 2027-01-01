"""where_lost.py RUN…: a call to the sleeping lamp, by what today's ear gave it and whether it woke (the settled verdict; a first yes by the sound alone isn't one): and of those that had its sign (0.6 and more) and woke nobody, what the reader had: no line, a line without a word, words without the name, the name. Played lines alone."""
import sys,os,json,gzip,re,collections,statistics as st
op=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
T=collections.Counter(); by=collections.Counter(); V=collections.Counter()
for r in sys.argv[1:]:
    R=os.path.expanduser('~/lamp-camera/'+r); C=[json.loads(l) for l in op(R+'/cases.jsonl')]; N=[];L=collections.OrderedDict();D=[];o=[]
    for l in op(R+'/bus.jsonl'):
        if not re.search(r'"(name/heard|hearing/line|call/verdict)"',l[:80]): continue
        x=json.loads(l); b=x['b']
        if x['t']=='name/heard': N.append((x['at'],b.get('score') or 0))
        elif x['t']=='call/verdict': D.append((x['at'],b)); o.append(x['at']-b['at_us']/1e3)
        else: L.setdefault(b['line'],[]).append((x['at'],b))
    o=st.median(o); w=0
    for c in C:
        q=next((x for x in c['said'] if x.get('from') and 'lamp' in x['words'].lower()),None)
        if not q: continue
        a,z=q['from']-500,q['to']+3000
        m=max([s for t,s in N if a<t<z] or [0]); mine=[k for k,v in L.items() if a<v[0][1].get('start_us',0)/1e3+o<z or a<v[0][0]<z]
        woke=any(b.get('settled') and b['called'].get('open') and b['line'] in mine for _,b in D); sign=any(b['called'].get('open') and b['line'] in mine for _,b in D); w+=woke
        k='under 0.6' if m<.6 else '0.6-0.9' if m<.9 else '0.9 and more'; by[k,woke]+=1
        if woke or m<.6: continue
        said=[v[-1][1].get('words') or '' for kk in mine for v in [L[kk]]]; ever=[b.get('words') or '' for kk in mine for _,b in L[kk]]
        name=lambda s: bool(re.search(r'\blamp\b',s.lower()))
        g='no line' if not mine else 'the name' if any(map(name,said)) else 'the name, and then not any more' if any(map(name,ever)) else 'words without the name' if any(s.strip() for s in said) else 'no word'
        T[g]+=1; V[g,k,'ears open a moment' if sign else 'never open']+=1; print(r[:6],c['id'],round(m,2),'|',q['words'],'|',g,'|',said)
    print(r,'woke',w)
print(dict(by)); print(dict(T)); print(dict(V))
