#!/usr/bin/env python3
"""case_story.py RUN CASE…: what the journal says of the lines that lay on a case's last asked sentence, and the connection's failures in that time. Our own played words alone."""
import sys,json,gzip,os,re,statistics as st
op=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
r=os.path.expanduser(sys.argv[1]); C={c['id']:c for c in map(json.loads,op(r+'/cases.jsonl'))}; L={};off=[];V={};N=[]
for l in op(r+'/bus.jsonl'):
    h=l[:70]
    if '"hearing/line"' in h:
        x=json.loads(l);b=x['b'];y=L.setdefault(b['line'],{'s':x['at'],'w':[]});y['e']=x['at'];y['u']=b.get('words_unknown')
        if (b.get('words')or'') and (not y['w'] or y['w'][-1]!=b['words']): y['w'].append(b['words'])
    elif '"call/verdict"' in h:
        b=json.loads(l)['b']
        if b.get('settled'): V[b['line']]=((b.get('called')or{}).get('open'),(b.get('called')or{}).get('why'),b.get('score'))
    elif '"name/heard"' in h: x=json.loads(l);N.append((x['at'],x['b'].get('score')))
J=[l for l in op(r+'.journal') if 'pai-call' in l or 'pai-hear' in l or 'finished' in l]
for i in sys.argv[2:]:
    c=C[i]; S=[x for x in c['said'] if x.get('to')]; print('==',os.path.basename(r)[5:],i,[x['words'][:60] for x in S])
    for x in S[:1] if 'stop' in i or 'yes' in i else S[-1:]:
        for k,y in L.items():
            if y['s']<x['to']+3000 and y['e']>x['from']:
                print('   line',k.split('-')[-1],'+%.1f..%.1f s'%((y['s']-x['from'])/1e3,(y['e']-x['from'])/1e3),'unknown' if y['u'] else '',V.get(k),'name',max([s for a,s in N if y['s']-1500<a<y['e'] and s]or[0]),[w[-75:] for w in y['w'][-1:]])
                for l in J:
                    if re.search(re.escape(k)+r'\b',l) and re.search('said to|speech to text|settled|words, a stop',l): print('        ',l.split(']: ',1)[-1].strip()[:170])
