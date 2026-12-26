"""Lines the lamp opened that nobody of my list said and that began while its own speaker was silent: a third voice in the room (the lamp by the window answers each "Hey Lamp"). usage: othervoice.py RUN… [-v]"""
import json,sys,time,statistics as st
v='-v' in sys.argv
for run in [a for a in sys.argv[1:] if a!='-v']:
    C=[json.loads(l) for l in open(f'{run}/cases.jsonl') if l.strip()]
    mine=sorted((s['from'],s['to'],s['words'],c['id']) for c in C for s in (c.get('said') or []))
    first={}; fin={}; played=[]; verd={}; voice={}
    for l in open(f'{run}/bus.jsonl',errors='replace'):
        h=l[:80]
        if '"hearing/line"' in h:
            d=json.loads(l); b=d['b']; ln=b.get('line'); first.setdefault(ln,d['at'])
            if b.get('final'): fin[ln]=(d['at'],b.get('words'),(b.get('sound') or {}).get('voice'),(b.get('sound') or {}).get('over_room_db'))
        elif '"speaker/played"' in h:
            d=json.loads(l); b=d['b']
            if (b.get('to') or 0)>(b.get('from') or 0): played.append(d['at'])
        elif '"call/verdict"' in h:
            d=json.loads(l); b=d['b']
            if b.get('settled'): verd[b.get('line')]=(b.get('called') or {}).get('open') if isinstance(b.get('called'),dict) else b.get('called')
    played.sort(); import bisect
    def quiet(a,z):
        i=bisect.bisect_left(played,a); return not(i<len(played) and played[i]<=z)
    n=t=0; gap=[]
    for ln,(at,w,vo,db) in sorted(fin.items(),key=lambda x:x[1][0]):
        f=first.get(ln,at)
        if not (w or '').strip(): continue
        if any(a-600<=f<=b+900 for a,b,_,_ in mine): continue
        if not quiet(f-700,f+300): continue
        prev=[x for x in mine if x[1]<=f]; g=(f-prev[-1][1])/1000 if prev else None
        n+=1; t+=1 if verd.get(ln) else 0; gap.append(g)
        if v: print('  ',time.strftime('%H:%M:%S',time.localtime(f/1000)),f'{g:5.1f} s after',prev[-1][3] if prev else '','| voice',vo,'| db',db,'| taken' if verd.get(ln) else '| left',(w or '')[:60])
    print(f'{run:16s} lines nobody of mine said, its own speaker silent: {n}, taken as said to it: {t}')
