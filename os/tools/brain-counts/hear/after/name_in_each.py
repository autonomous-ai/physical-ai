"""name_in_each.py RUN…: how sure the ear was of its name in each played call of a list, play beside play. Numbers alone."""
import sys,os,json,gzip,glob

from lines import messages
from bare_greeting import find, LAMP
for d in sys.argv[1:]:
    if os.path.exists(d+'/stop'): continue
    try:
        p=next(d+n for n in ('/cases.jsonl','/cases.jsonl.gz') if os.path.exists(d+n)); S=[(s['from'],s['to']) for c in map(json.loads,filter(str.strip,(gzip.open if p.endswith('gz') else open)(p,'rt'))) for s in c.get('said') or [] if s.get('from') and LAMP.search(s['words']) and len(s['words'].split())>3]
        N=[(at,b.get('score') or 0) for at,t,b in messages(find(d),('name/heard',))]; v=[max([q for at,q in N if a<=at<=z+2000],default=0) for a,z in S]
        print(f"{os.path.basename(d):26} >=0.9 {sum(x>=.9 for x in v):2} of {len(v)}  middle {sorted(v)[len(v)//2]:.2f} ",[round(x,2) for x in v])
    except Exception as e: print(os.path.basename(d),type(e).__name__,e)
