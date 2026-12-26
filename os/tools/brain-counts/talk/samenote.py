"""How often the thinking writes a note it has already on the day's page. usage: samenote.py RUN… (counts only)"""
import json,sys,re,collections
tot=collections.Counter()
W=lambda s:set(re.findall(r"[a-z']+",re.sub(r'\bat \d+:\d+ ?[ap]m\b','',s.lower())))-{'a','the','he','she','they','to','of','for','and','at','is','his','her','their','it','in','on','me','i'}
for R in sys.argv[1:]:
    notes=[]; n=collections.Counter(); pr=collections.Counter()
    for l in open(R+'/bus.jsonl',errors='replace'):
        if '"thought/step"' not in l[:60]: continue
        d=json.loads(l); 
        for a in d['b'].get('actions') or []:
            if a.get('kind')=='note' or 'note' in str(a.get('what')):
                s=str((a.get('args') or {}).get('text') or (a.get('args') or {}).get('words') or a.get('what') or ''); 
                if not s.strip(): continue
                n['notes']+=1; w=W(s)
                for p in re.findall(r'\b(he|she|they)\b',s.lower())[:1]: pr[p]+=1
                if any(len(w&o)>=.75*max(len(w),len(o),1) for o in notes): n['said before']+=1
                notes.append(w)
    print(f'{R:14s}',dict(n),dict(pr)); 
    for k,v in n.items(): tot[k]+=v
    for k,v in pr.items(): tot[k]+=v
print('ALL',dict(tot))
