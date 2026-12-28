"""Hearing's two bars (how_sure.py, b45d0784d3) over words read and kept on 27 Dec (180 played lines, the talk's reader). No call. again.py HOW_SURE.py SURE.jsonl"""
import sys,json,re,importlib.util,difflib,collections
sp=importlib.util.spec_from_file_location('h',sys.argv[1]); h=importlib.util.module_from_spec(sp); sp.loader.exec_module(h)
R=[json.loads(l) for l in open(sys.argv[2])]; D=collections.defaultdict(lambda:dict(right=[],wrong=[],good=[],bad=[],hits=0,chance=0.,n=0))
for r in R:
    ws=r.get('w') or []; cs=r['conf']
    if ws and isinstance(ws[0],(list,tuple)): read=[(p,w[-1] if isinstance(w[-1],float) else w[1]) for w in ws for p in str(w[0]).split()]
    else: read=list(zip(ws,cs))
    read=[(w,c) for w,c in read if h.bare(w) and h.bare(w) not in h.NAME]; said=[w for w in map(h.bare,re.sub(r'\[\[.*?\]\]','',r['said']).split()) if w and w not in h.NAME]; heard=[h.bare(w) for w,_ in read]
    fits={b.a+k for b in difflib.SequenceMatcher(None,heard,said,autojunk=False).get_matching_blocks() for k in range(b.size)}
    if not read or not said or len(fits)<len(said)/2: continue
    s=[c for _,c in read]
    for key in('all',r['where']):
        d=D[key]; d['n']+=1; d['right']+=[c for k,c in enumerate(s) if k in fits]; d['wrong']+=[c for k,c in enumerate(s) if k not in fits]
        if len(fits)==len(read): d['good'].append(min(s))
        else: d['bad'].append(min(s)); d['hits']+=s.index(min(s)) not in fits; d['chance']+=1-len(fits)/len(read)
for k,d in D.items():
    print(k,d['n'],'lines,',len(d['bad']),'with a wrong word; least sure word is a wrong one',d['hits'],'of',len(d['bad']),f"(chance {d['chance']:.1f}); words {h.parted(d['wrong'],d['right']):.2f}; lines {h.parted(d['bad'],d['good']):.2f}")
    for b in(.5,.6,.7,.8,.9): print('   under',b,'wrong',sum(x<b for x in d['bad']),'of',len(d['bad']),'right',sum(x<b for x in d['good']),'of',len(d['good']))
