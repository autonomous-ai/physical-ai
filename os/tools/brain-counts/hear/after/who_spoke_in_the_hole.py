import base64,gzip,json,os,re,sys,glob
def rows(p):
    for l in (gzip.open if p.endswith('gz') else open)(p,'rt',errors='replace'):
        try: d=json.loads(l); yield (d.get('at_us') or d['header']['at_us'])/1e6, json.loads(base64.b64decode(d['payload_b64']))
        except Exception: continue
G=lambda r,n: next(iter(glob.glob(f'{r}/lamp/{n}.jsonl*')),None)
for r in sys.argv[1:]:
    r=os.path.expanduser(r); print('==',os.path.basename(r)); last={}; H=[]
    for t,b in rows(G(r,'speaker_played')):
        if (b.get('level') or 0)>.001 and b.get('of'):
            o=b['of'] if isinstance(b['of'],str) else json.dumps(b['of'])
            if o in last and .7<=t-last[o]: H.append((o,last[o],t))
            last[o]=t
    p=next(r+x for x in('/cases.jsonl','/cases.jsonl.gz') if os.path.exists(r+x)); C=[json.loads(l) for l in (gzip.open if p.endswith('gz') else open)(p,'rt')]
    # clocks: the same final line in the cases' events (ms, this Mac) and in the lamp's record
    F={b['line']:t for t,b in rows(G(r,'hearing_line')) if b.get('final')}; off=sorted(e['at']/1000-F[e['b']['line']] for c in C for e in c['events'] if e['t']=='hearing/line' and e['b'].get('final') and e['b'].get('line') in F)
    if not off:
        B=[json.loads(l) for l in (gzip.open(r+'/bus.jsonl.gz','rt') if os.path.exists(r+'/bus.jsonl.gz') else open(r+'/bus.jsonl')) if '"hearing/line"' in l]; off=sorted(e['at']/1000-F[e['b']['line']] for e in B if e['b'].get('final') and e['b'].get('line') in F)
    off=off[len(off)//2]
    lines={}
    for t,b in rows(G(r,'hearing_line')):
        x=lines.setdefault(b['line'],{'a':b.get('start_us',0)/1e6,'w':'','end':t}); x['end']=t; x['w']=(b.get('words') or x['w'])
    V={b['line']:b for t,b in rows(G(r,'call_verdict')) if b.get('line') and b.get('settled')}
    for o,a,z in H:
        said=[(c['id'],s['words'][:60],round(s['from']/1000-off-a,1),round(s['to']/1000-off-a,1)) for c in C for s in c['said'] if s.get('from') and s['from']/1000-off<z and s['to']/1000-off>a-1.5]
        L=[(k[-3:],round(x['a']-a,1),x['w'][-70:],(V.get(k)or{}).get('said_to') or (V.get(k)or{}).get('called')) for k,x in lines.items() if x['a']<z and x['end']>a and x['a']>a-20]
        print(' hole',round(z-a,1),'| we said',said,'| lines',L[:3])
