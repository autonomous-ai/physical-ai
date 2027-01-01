"""line_story.py RUN CASE…   a case's second sentence over the lamp's voice: when the lamp sounded, when the line paused, what was asked and answered. Seconds from the last word; marks alone."""
import sys,os,json,gzip,statistics as st
r=os.path.expanduser(sys.argv[1]); op=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p)
E=[];off=[]
for l in op(r+'/bus.jsonl'):
    if not any(t in l[:70] for t in('"hearing/line"','"hearing/turn"','"call/','"speaker/played"','"voice/state"','"stop/','"name/heard"')): continue
    x=json.loads(l); E.append((x['at'],x['t'],x['b']))
    if x['t'].startswith('call/') and x['b'].get('at_us'): off.append(x['at']-x['b']['at_us']/1e3)
o=st.median(off)
for c in map(json.loads,op(r+'/cases.jsonl')):
    if not(len(sys.argv)<3 or c.get('id') in sys.argv[2:]): continue
    s=[q for q in c['said'] if q.get('to')]; z=max(q['to'] for q in s); a=max(s,key=lambda q:q['to'])['from']; out=[];last={}
    for at,t,b in E:
        if not a-300<at<z+9000: continue
        d=(at-z)/1e3; k=None
        if t=='hearing/turn': k=b['state']+(' words' if b.get('words') else '')
        elif t=='hearing/line': k=f"{len((b.get('words')or'').split())}w{'!' if b.get('final') else ''}"
        elif t=='call/pause': k=f"finished {b.get('finished')}{' others' if b.get('to_others') else ''} till {(b.get('until_us',0)/1e3+o-z)/1e3:.1f}"
        elif t=='call/verdict': k=('OPEN' if (b.get('called')or{}).get('open') else 'no')+('*' if b.get('settled') else '')
        elif t=='voice/state': k=b.get('state')
        elif t=='speaker/played': k='sounds' if (b.get('level')or 0)>.001 else 'still'
        else: k=''
        if t!='call/pause' and last.get((t,b.get('line')))==k: continue
        last[(t,b.get('line'))]=k; out.append(f"{d:+.2f} {t.split('/')[1]}{' '+b['line'][-3:] if b.get('line') else ''} {k}")
    print('##',c.get('id'),f"second sentence from {(a-z)/1e3:.1f}"); print('   '+' | '.join(out))
