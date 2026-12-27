"""The history of one line: each reading, pause, verdict, and what the voice did. linehist.py RUN LINE_SUFFIX (words: local only)"""
import sys,os,gzip,json,re
def op(p): return gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
r,suf=sys.argv[1:3]; t0=None; lw=None; vs=None; rows=[]
for l in op(r+'/bus.jsonl'):
    if not re.search(r'"(hearing/line|hearing/turn|call/verdict|call/pause|voice/state)"',l[:90]): continue
    e=json.loads(l); b=e.get('b') or {}; T=e['t']; at=e['at']
    if T=='voice/state':
        if b.get('state')!=vs: vs=b.get('state'); rows.append((at,'voice '+str(vs)))
        continue
    if not str(b.get('line','')).endswith(suf): continue
    if t0 is None: t0=at
    if T=='hearing/line': rows.append((at,'%s%s | %s'%('FINAL ' if b.get('final') else '',b.get('again') or '',b.get('words'))))
    elif T=='hearing/turn': rows.append((at,'turn '+str(b.get('state'))))
    elif T=='call/pause': rows.append((at,'pause finished=%s others=%s'%(b.get('finished'),b.get('to_others'))))
    else: rows.append((at,'VERDICT settled %s called %s to %s'%(b.get('settled'),(b.get('called') or {}).get('why') or (b.get('called') or {}).get('open'),b.get('said_to'))))
last=max(a for a,x in rows if not x.startswith('voice')) if t0 else 0
for a,x in rows:
    if t0 and t0-3000<=a<=last+1500: print('%7.2f %s'%((a-t0)/1000,x[:230]))
