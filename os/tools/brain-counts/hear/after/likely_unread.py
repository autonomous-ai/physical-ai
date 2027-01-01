"""likely_unread.py DIR…: a sleeping lamp, a likely name (0.6 to under 0.9) in a line our own reader could make nothing of (`words_unknown`, or over without a word). Nobody reads those again today. How many an hour, so how often the better reader would be asked if it did. Numbers only.
DIR holds packed topics name_heard, hearing_line, gate_senses, call_verdict (.jsonl.gz), at any depth of one."""
import sys,os,json,gzip,base64,glob,bisect,collections
def rows(d,t):
    for p in sorted(glob.glob(f'{d}/{t}.jsonl*')+glob.glob(f'{d}/*/{t}.jsonl*')):
        try:
            for l in (gzip.open if p.endswith('.gz') else open)(p,'rt'):
                m=json.loads(l)
                if 'payload_b64' in m: yield m['header'],json.loads(base64.b64decode(m['payload_b64']))
        except EOFError: print('cut off:',os.path.basename(p))
for d in map(os.path.expanduser,sys.argv[1:]):
    N=sorted((h['at_us'],b.get('score') or 0) for h,b in rows(d,'name_heard')); G=sorted((h['at_us'],bool(b.get('open'))) for h,b in rows(d,'gate_senses')); L={}; Y=set()
    for h,b in rows(d,'hearing_line'):
        x=L.setdefault(b['line'],{'a':b['start_us'],'w':0,'again':0}); x['w']|=bool((b.get('words')or'').strip()); x['again']|=bool(b.get('again')); x['z']=h['at_us'] if b.get('final') else x.get('z'); x['u']=b.get('words_unknown')
    for h,b in rows(d,'call_verdict'):
        if b.get('settled') and b['called'].get('open'): Y.add(b['line'])
    gt=[t for t,_ in G]; nt=[t for t,_ in N]
    asleep=sum(min(t2-t1,5e6) for (t1,o),(t2,_) in zip(G,G[1:]) if not o)/3.6e9
    shut=lambda t:(lambda i:i>=0 and not G[i][1])(bisect.bisect(gt,t)-1)
    C=collections.Counter()
    for k,x in L.items():
        if not x.get('z') or not shut(x['a']): continue
        s=max([v for _,v in N[bisect.bisect(nt,x['a']-3e5):bisect.bisect(nt,x['z'])]] or [0]); C['name '+('<0.6' if s<.6 else '0.6-0.9' if s<.9 else '>=0.9'),'words' if x['w'] else 'none','read again' if x['again'] else '-','called' if k in Y else '-']+=1
    print('##',os.path.basename(d.rstrip('/')),'hours with the ears shut %.2f'%asleep,'lines then',sum(C.values()))
    for k,v in sorted(C.items()): print('  ',v,*k)
