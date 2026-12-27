import json,sys,time,re
T=lambda ms:time.strftime('%H:%M:%S',time.localtime(ms/1000))
tot={'called lines':0,'superseded':0,'taken along':0,'lost':0}
for r in [a for a in sys.argv[1:] if not a.startswith('-')]:
    words={};called={};dec={};also=set()
    for l in open(r+'/bus.jsonl',errors='replace'):
        h=l[:90]
        if '"hearing/line"' in h:
            x=json.loads(l);b=x['b']
            if b.get('words'): words[b['line']]=(x['at'],b['words'])
        elif '"call/verdict"' in h:
            x=json.loads(l);b=x['b']
            if (b.get('called') or {}).get('open'): called[b['line']]=(x['at'],b['called'].get('why'))
        elif '"mind/decision"' in h:
            x=json.loads(l);b=x['b']
            if b.get('cause')=='line' or 'line' in str(b.get('cause_id')):
                dec.setdefault(str(b.get('cause_id')),[]).append((x['at'],b.get('said'),b.get('quiet'),b.get('over'),[(a.get('actor'),a.get('verb'),a.get('setting')) for a in b.get('acts') or []]))
            for a in b.get('also') or []: also.add(str(a if isinstance(a,str) else a.get('line') or a))
    n=dict.fromkeys(tot,0)
    for ln,(at,why) in called.items():
        n['called lines']+=1
        ds=[d for k,v in dec.items() if ln in k or k in ln for d in v]
        if ds and all(d[2]=='superseded' for d in ds) :
            n['superseded']+=1
            if any(ln in a for a in also): n['taken along']+=1
            else:
                n['lost']+=1; print(r,T(at),why,'|',words.get(ln,(0,''))[1][:110],'|',ds[-1][1:4])
        elif not ds and ln in words and '-v' in sys.argv: print(r,'no decision',T(at),why,words[ln][1][:80])
    for k in tot: tot[k]+=n[k]
print(tot)
