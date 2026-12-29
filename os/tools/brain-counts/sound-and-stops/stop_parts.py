"""stop_parts.py FOLDER : each stop said over the lamp's voice, by its links, ms from the END of the stop said:
sound = stop/heard; word = first line with a stop word in it (of anybody but the lamp); judged = first call/verdict or mind/decision that names a stop;
asked = the gate's request; quiet = the last sounding block of the answer. No words are printed."""
import gzip,json,os,re,sys
W=re.compile(r"\b(stop|enough|quiet|hush|shush|silence|wait|shut up)\b",re.I)
from collections import Counter
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from record import op, rd, rows
for d in sys.argv[1:]:
    B=list(rows(d,'bus'));tot=Counter()
    print(os.path.basename(d.rstrip('/')),'topics',len(B),'| id, where it broke, sound word judged asked quiet')
    for c in rows(d,'cases'):
        if len(c['said'])<2: print(c['id'],'no stop played');continue
        s=c['said'][-1];a,e,z=s['from'],s['to'],c['z']
        N=[x for x in B if a<=x['at']<=e+4000]
        f=lambda q:next((x['at']-e for x in N if q(x)),None)
        sound=f(lambda x:x['t']=='stop/heard')
        word=f(lambda x:x['t']=='hearing/line' and W.search(json.dumps(x['b'])))
        judged=f(lambda x:x['t']=='call/verdict' and x['b'].get('kind') in('stop','wait'))
        asked=f(lambda x:x['t']=='act/request' and x['by']=='gate' or x['t']=='act/progress' and x['by']=='speak' and x['b'].get('status')=='stopped' and x['b'].get('why')=='stopped')
        snd=[x['at'] for x in B if x['t']=='speaker/played' and x['b']['level']>.02 and a-1500<=x['at']<=z]
        last=max(snd)-e if snd else None
        ok=last is not None and last<=200
        where='SILENT' if ok else 'late' if last<=2000 else 'no word' if word is None and sound is None else 'sound only' if word is None else 'not judged' if judged is None and asked is None else 'not asked' if asked is None else 'went on after'
        tot[where]+=1
        print(' ',c['id'],s['voice'][:8].ljust(8),where.ljust(13),sound,word,judged,asked,last)
    print(' ',dict(tot))
