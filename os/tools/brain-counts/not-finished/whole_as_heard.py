"""Our own played lists only: a played sentence is over, and pai-mind says "not finished". Were the words whole as heard?"""
import base64,gzip,json,os,sys,re,collections,statistics,bisect,difflib
R=os.environ.get('RECORDS','')+'/'
def rows(d,name):
    for p in (d+'/lamp/'+name+'.jsonl',d+'/lamp/'+name+'.jsonl.gz'):
        if os.path.exists(p):
            o=gzip.open(p,'rt',errors='replace') if p.endswith('gz') else open(p,errors='replace')
            try:
                for l in o:
                    try:
                        e=json.loads(l)
                        if 'header' not in e: continue
                        b=json.loads(base64.b64decode(e['payload_b64'])) if 'payload_b64' in e else e.get('payload')
                        yield {'at':e['header']['at_unix_ms']-OFF[d],'b':dict(b,at_us=e['header']['at_us'])}
                    except (ValueError,KeyError): pass
            except EOFError: pass
            return
def said(d):
    for p in (d+'/cases.jsonl',d+'/cases.jsonl.gz'):
        if os.path.exists(p):
            o=gzip.open(p,'rt') if p.endswith('gz') else open(p)
            try:
                for l in o:
                    m=re.search(r'"said": ?(\[)',l)
                    if m:
                        try: v,_=json.JSONDecoder().raw_decode(l[m.start(1):])
                        except ValueError: continue
                        i=re.match(r'\{"id": ?"([^"]+)"',l)
                        for s in v:
                            if s.get('words') and s.get('to'): yield i and i[1],s
            except EOFError: pass
            return
OFF={}
W=lambda t:re.findall(r"[\w']+",t.lower())
out=[];n=0;asked=0
for d in sys.argv[1:]:
    d=R+d
    try: OFF[d]=json.load(open(d+'/run.json')).get('offset_ms') or 0
    except (OSError,ValueError): continue
    P=list(rows(d,'call_pause'));L=list(rows(d,'hearing_line'));S=list(said(d))
    if not(P and L and S): continue
    ck=sorted((r['at'],r['at']-r['b']['at_us']/1000) for r in P if r['b'].get('at_us'))
    if not ck: continue
    ks=[c[0] for c in ck]
    wall=lambda us,at: us/1000+ck[min(bisect.bisect_left(ks,at),len(ck)-1)][1]
    words={}
    for r in L:
        b=r['b']
        if b.get('until_us') and b.get('words'): words[b['line'],b['until_us']]=b['words']
    byp=collections.OrderedDict()
    for r in P:
        b=r['b']
        if b.get('finished') in('yes','no','not_known') and b.get('until_us'): byp.setdefault((b['line'],b['until_us']),[]).append((r['at'],b['finished']))
    done=set()
    for (line,us),a in byp.items():
        u=wall(us,a[0][0])
        near=[(i,s) for i,s in S if -900<=u-s['to']<=1200]
        if not near or (line,us) not in words: continue
        i,s=min(near,key=lambda x:abs(u-x[1]['to'])); n+=1
        if a[0][1]!='no': continue
        end=next((t for t,f in a if f!='no'),None)
        w=((end or a[-1][0])-a[0][0])/1000
        h,p=W(words[line,us]),W(s['words'])
        whole=len(p)>1 and h[-2:]==p[-2:] or len(p)==1 and h[-1:]==p[-1:]
        tail=bool(re.search(r'(\.\.\.|…|,|-|—)\s*$',s['words']))
        ratio=difflib.SequenceMatcher(None,h,p).ratio()
        out.append((os.path.basename(d),i,round(w,1),len(a),end is None,tail,whole,round(ratio,2),s['words'],words[line,us]))
print('pauses at the end of a played sentence',n,'· first answer "not finished"',len(out))
C=collections.Counter()
def kind(o): return 'meant to trail off' if o[5] else 'whole as heard' if o[6] and o[7]>=.75 else 'end heard, else wrong' if o[6] else 'its end wrong or missing'
for o in out: C[kind(o)]+=1
for k,v in C.items():
    z=[o[2] for o in out if kind(o)==k]; print(f'{k}: {v}, held {statistics.median(z)} s in the middle, 1.5 s and more: {sum(x>=1.5 for x in z)}, never yes: {sum(o[4] for o in out if kind(o)==k)}')
for o in sorted(out,key=lambda o:-o[2])[:int(os.environ.get("N","45"))]: print(kind(o)[:9],'|',o[0][5:],o[1],'|',o[2],'s',o[3],'|',o[8][:75],'|',o[9][:75])
