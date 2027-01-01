# Each line heard: how late it stands in the world, and whether under its own time; how often; and how old it was as the thinking was first told it as news.
import json,sys,base64,glob,re
t=lambda x: x if isinstance(x,str) else '\n'.join(p.get('text','') for p in x)
for P in sorted(p for a in sys.argv[1:] for p in glob.glob(a)):
    L={};E={};W=[]
    for l in open(P+'/rec.jsonl'):
        r=json.loads(l)
        if 'recv_us' not in r: continue
        tp=r.get('header',{}).get('topic'); at=r['recv_us']/1e6
        if tp=='hearing/line':
            b=json.loads(base64.b64decode(r['payload_b64']))
            if b.get('final') and b.get('words'): L.setdefault(b['line'],(at,b['words']))
        elif tp=='world/state':
            W.append(at)
            for e in (json.loads(base64.b64decode(r['payload_b64'])).get('happened') or {}).get('entries') or []:
                if e.get('heard') is not None: E.setdefault(e['ref'],{}).setdefault(e['n'],(at,e['at_us']/1e6))
    T=[]
    for l in open(P+'/brain/thought.asked.jsonl'):
        r=json.loads(l); m=[t(x['content']) for x in r['body']['messages']]
        if 'You think all day in short steps' in m[0]: T.append((r['scene_us']/1e6,m[-1]))
    gaps=[(a,b) for a,b in zip(W,W[1:]) if b-a>1.5]; z=W[0]
    late=[(w,round(min(x[0] for x in E[k].values())-at,1)) for k,(at,w) in L.items() if k in E and min(x[0] for x in E[k].values())-at>1]
    wrong=[(w,round(x[1]-at,1)) for k,(at,w) in L.items() for x in E.get(k,{}).values() if abs(x[1]-at)>1.5]
    first=[(w,round(at-z),round(next((a for a,m in T if a>=at and w in m),0)-at)) for k,(at,w) in L.items() if any(a-1<=at<=b for a,b in gaps)]
    print(P.split('/')[4],'silent',[(round(a-z),round(b-a,1)) for a,b in gaps],'| lines',len(L),'never in',sum(k not in E for k in L),'twice in',sum(len(v)>1 for v in E.values()),'| late over 1 s',late,'| under another time',wrong,'| said in a gap: (at, told to the thinking s later)',first)
