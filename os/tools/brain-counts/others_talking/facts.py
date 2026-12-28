"""What did the eyes and the voice say of a day's lines, apart for those the judge took for the lamp, those called by name and those let go? Counts only.

    facts.py BUS.jsonl.gz      no model, no words; about 15 s for a day; topics: world/state, hearing/line, call/verdict"""
import gzip,json,sys,collections
f={}; verdict={}; final={}
for l in gzip.open(sys.argv[1],'rt'):
    t=l[:60]
    if '"call/verdict"' in t:
        b=json.loads(l)['b']
        if b.get('settled'): verdict[b['line']]=b
    elif '"hearing/line"' in t:
        b=json.loads(l)['b']
        if b.get('final') and b.get('words'): final[b['line']]=b
    elif '"world/state"' in t:
        for x in ((json.loads(l)['b'].get('happened') or {}).get('entries') or []):
            if x['kind'] in('heard','said'): f[(x['kind'],x.get('ref'),x.get('n'))]=x
ev=sorted(f.values(),key=lambda x:x['since_us'])
rows=collections.defaultdict(collections.Counter)
last_voice=None; prev=None; talked=set(); seen=set(); own_us=0
for x in ev:
    if x['kind']=='said': own_us=x['at_us']; continue
    r=x.get('ref'); h=x['heard']; v=verdict.get(r)
    if r in seen or not h.get('words') or not v: continue
    seen.add(r)
    s=h.get('sound') or {}; voice=s.get('voice')
    c=v.get('called') or {}; to=v.get('said_to')
    end=x['since_us']+1000*(s.get('for_ms') or 0)
    why=c.get('why')
    kind='by judge: lamp' if c.get('open') and why=='for_me' else ('called: '+str(why) if c.get('open') else 'let go')
    if to in('own','nobody'): kind=None
    if kind:
        n=rows[kind]; n['lines']+=1
        n['face']+=bool(h.get('face')); n['turned known']+=h.get('faced') is True
        n['nobody in view']+=h.get('seen_by')=='nobody_in_view'; n['not looked']+=h.get('seen_by')=='not_looked'
        n['voice']+=voice is not None
        n['voice that called it <10 min']+= voice is not None and any(voice==a and x['since_us']-t<600e6 for a,t in talked)
        n['others 0..1 s before']+= prev is not None and 0<=x['since_us']-prev[0]<1e6
        n['... of another known voice']+= prev is not None and 0<=x['since_us']-prev[0]<1e6 and voice is not None and prev[1] is not None and voice!=prev[1]
        n['both voices known']+= prev is not None and 0<=x['since_us']-prev[0]<1e6 and voice is not None and prev[1] is not None
        db=s.get('over_room_db'); ms=s.get('for_ms') or 0
        n['12 dB and more over the room']+= db is not None and db>=12
        n['6 to 11 dB']+= db is not None and 6<=db<12
        n['shorter than 2 s']+= ms<2000
        g=None if prev is None else x['since_us']-prev[0]
        n['others -5..2 s']+= g is not None and -5e6<=g<2e6
        n['others -5..5 s']+= g is not None and -5e6<=g<5e6
        n['others <30 s']+= g is not None and g<30e6
        n['own <15 s before']+= 0<=x['since_us']-own_us<15e6
    if c.get('open') and voice is not None: talked.add((voice,x['since_us']))
    prev=(end,voice)
ks=['lines','face','turned known','nobody in view','not looked','voice','voice that called it <10 min','others 0..1 s before','both voices known','... of another known voice','own <15 s before','others -5..2 s','others -5..5 s','others <30 s','12 dB and more over the room','6 to 11 dB','shorter than 2 s']
print('| |',' | '.join(rows)); 
for k in ks: print('|',k,'|',' | '.join(str(rows[c][k]) for c in rows))
