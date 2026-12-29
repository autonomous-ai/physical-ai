"""two_lines_one_name.py BUS… : lines opened by a name whose sound lies before the line began; whose sound it was, what that line was judged, and whether the opened one had words. No words printed."""
import gzip,json,sys,time,re
f=lambda t:time.strftime('%H:%M:%S',time.localtime(t/1000))
for p in sys.argv[1:]:
    L={};N={};stops=[];ans={};R=[]
    for l in gzip.open(p,'rt'):
        i=l.find('"t": "');t=l[i+6:l.find('"',i+6)]
        if t in('name/heard','hearing/line','call/verdict','stop/heard','voice/line'):
            try:R.append(json.loads(l))
            except ValueError:pass
    R.sort(key=lambda x:x['at'])
    for x in R:
        b=x['b'];t=x['t']
        if t=='name/heard':
            k=b['hearing'];o=N.setdefault(k,[x['at'],0,0]);
            if b['score']>=o[1]: o[1]=b['score']
        elif t=='hearing/line':
            o=L.setdefault(b['line'],{'s':b['start_us'],'e':None,'n':0,'at':x['at'],'v':None})
            o['n']=max(o['n'],len((b.get('words') or '').split()))
            if b.get('final'): o['last']=len((b.get('words') or '').split());o['e']=o['e'] or b['start_us']+((b.get('sound') or {}).get('for_ms') or 0)*1000
        elif t=='call/verdict' and b.get('line'):
            o=L.setdefault(b['line'],{'s':None,'e':None,'n':0,'at':x['at'],'v':None})
            if b['called'].get('open') and b['called'].get('why')=='name' and not o.get('first'): o['first']=x['at']
            if b.get('settled'): o['v']=b; o['e']=b.get('ended_us') or o['e']
        elif t=='voice/line' and b.get('answers'): ans.setdefault(b['answers'],x['at'])
    order=sorted((k for k in L if L[k]['s']),key=lambda k:L[k]['s'])
    named=[k for k in order if L[k]['v'] and L[k]['v']['called'].get('open') and L[k]['v']['called'].get('why')=='name']
    rows=[]
    for k in named:
        o=L[k];sc=o['v'].get('score')
        c=[(h,n) for h,n in N.items() if sc and abs(n[1]-sc)<1e-5 and h<=o['s']+60e6 and h>=o['s']-10e6]
        if not c: rows.append((k,None));continue
        h=min(c,key=lambda q:abs(q[0]-o['s']))[0]
        if h<o['s']-300000:
            j=order.index(k);pre=next((q for q in reversed(order[:j]) if L[q]['s']-300000<=h<=(L[q]['e'] or 0)+300000),None)
            rows.append((k,(o['s']-h)/1e6,pre))
        else: rows.append((k,0))
    b4=[r for r in rows if len(r)==3]
    print(p.split('/')[-2],'| settled as called by name',len(named),'| the sound not found',sum(r[1] is None for r in rows),'| its sound over 0.3 s before the line',len(b4))
    from collections import Counter;c=Counter()
    for k,d,pre in b4:
        o=L[k];q=L.get(pre) or {};v=q.get('v') or {}
        j=(v.get('said_to'),v.get('called',{}).get('open')) if pre else 'in no line'
        c[(str(j),'words' if o.get('last') else 'no words','answered' if k in ans else 'silent')]+=1
        print('  ',f(o['at']),k[-8:],'s before',round(d,1),'| the line it lay in',pre and pre[-8:],'words',q.get('last'),'judged',j,'| this one words',o.get('last'),'| said something',k in ans)
    for a,n in c.most_common(): print('     ',n,a)
