"""Rebuilds what the judge was told of each called line that was lost: the question as pai-mind tells it (for_me.rs told()), from cases.jsonl. Writes built.json"""
import json,os,sys,re
from concurrent.futures import ProcessPoolExecutor
K=os.environ.get('KEEP','./')  # holds who/behind.json; a packed cases.jsonl is unpacked first
q=lambda w:'"'+' '.join(w.split()).replace('"',"'")+'"'
OPENS=re.compile(r"^\W*(hey|hi|hello)\W+(lamp|lamb|lam)\b",re.I)
def run(a):
    r,want=a; d=os.path.expanduser(f'~/lamp-camera/{r}/'); E=[]; 
    for l in open(d+'cases.jsonl'): E+=[(e['at'],e['t'],e['b']) for e in json.loads(l)['events'] if e['t'] in('hearing/line','world/state','name/heard','voice/saying','speaker/played','call/verdict') and e['b']]
    E.sort(key=lambda x:x[0]); st=[a-b['start_us']/1000 for a,t,b in E if t=='hearing/line' and b.get('start_us')]; off=min(st); out=[]
    say={}; pl=[]
    for a,t,b in E:
        if t=='voice/saying': say.setdefault(b['of'],{})[b.get('at',0)]=b['words']
        if t=='speaker/played' and b.get('of') and b.get('level',0)>0: pl.append((b['start_us'],b['end_us'],b['of']))
    for k in want:
        L=[(a,b) for a,t,b in E if t=='hearing/line' and b.get('line')==k]; fin=[(a,b) for a,b in L if b.get('final') and b.get('words')]
        if not fin: out.append(dict(run=r,line=k,none=True)); continue
        at,F=fin[-1]; us=(at-off)*1000; w=[b for a,t,b in E if t=='world/state' and a<=at]; w=w[-1] if w else {}; end=max([b.get('until_us') or 0 for _,b in L]+[F['start_us']+((F.get('sound') or {}).get('for_ms') or 0)*1000])
        ents=[e for e in (w.get('happened') or {}).get('entries') or [] if e['at_us']<=us]; ppl={p['track']:p['track'] for p in w.get('people') or []}
        names={}
        def who(face,voice):
            if not face and voice is not None: face=next((e['heard'].get('face') for e in reversed(ents) if e.get('heard') and (e['heard'].get('sound') or {}).get('voice')==voice and e['heard'].get('face')),None)
            i=face or (voice and f'voice {voice}')
            return 'voice '+names.setdefault(i,'ABCDEFGHIJ'[min(len(names),9)]) if i else 'somebody'
        view=((w.get('signals') or {}).get('faces')); sig=w.get('signals') or {}; n=len((((view or {}).get('it') or {}).get('faces') or {}).get('faces') or []) if view else None
        T='Your camera is shut, so you can\'t see who is here.\n' if sig.get('camera') is False else '' if n is None else {0:'In view: nobody.\n',1:'In view: one person.\n',2:'In view: two people.\n'}.get(n,f'In view: {n} people.\n')
        T+='Said before, oldest first:\n'; bef=[]
        for e in ents:
            ago=int((us-e['at_us'])/1e6)
            if e.get('heard') and e.get('ref')!=k and e['heard'].get('words'): bef.append((ago,who(e['heard'].get('face'),(e['heard'].get('sound') or {}).get('voice')),e['heard']['words']))
            elif e.get('said') is not None: bef.append((ago,'you',e['said'].get('text') or ''))
        for b in sorted(bef,key=lambda x:-x[0]): T+=f'- {b[0]} s ago, {b[1]} said: {q(b[2])}\n'
        text=lambda of:' '.join(x.strip() for _,x in sorted(say.get(of,{}).items()))
        over=list(dict.fromkeys(o for a,b,o in pl if a<end and b>F['start_us'])); late=list(dict.fromkeys(o for a,b,o in pl if a<F['start_us'] and b>F['start_us']-20e6)); told=' '.join(b[2] for b in bef if b[1]=='you')
        sofar=' '.join(t for t in map(text,late) if t and t[:25] not in told); saying=' '.join(t for t in map(text,over) if t)
        if sofar: T+=f'- just now, you said: {q(sofar)}\n'
        elif not bef: T+='- nothing\n'
        N=[(b['hearing'],b['score']) for a,t,b in E if t=='name/heard' and F['start_us']-1.5e6<=b.get('hearing',0)<=end+3e5]; nm=max(N,key=lambda x:x[1]) if N else None
        me=who(F.get('face'),(F.get('sound') or {}).get('voice')); V=[b for a,t,b in E if t=='call/verdict' and b.get('line')==k]
        early=[b['words'] for a,b in L if b.get('words') and (a,b)!=(at,F)]; first=[x for x in early if re.search(r'\b(lamp|lamb|lam)\b',x,re.I)]
        out.append(dict(run=r,line=k,words=F['words'],head=T,name=nm and [round((nm[0]-F['start_us'])/1000),round(nm[1]*100)],tail=(f'Just now, while you yourself were saying {q(saying)}, '+('your microphone heard: ' if me=='somebody' else f'{me} said: ') if saying else f'Just now, {me} said: ')+q(F['words']),first=first[-1] if first and not re.search(r'\b(lamp|lamb|lam)\b',F['words'],re.I) else None,dur=round((end-F['start_us'])/1000),before=bool(F.get('words_before_name')),to=[b.get('said_to') for b in V if b.get('settled')][-1:],sound_first=any(b.get('since_name') for _,b in L)))
    return out
if __name__=='__main__':
    W={}
    for r,k,x in json.load(open('takenall.json')):
        if x: W.setdefault(r,[]).append(x['line'])
    for x in json.load(open(K+'who/behind.json')):
        if not x['taken'] and not x['cut'] and x['line'] not in W.get(x['run'],[]): W.setdefault(x['run'],[]).append(x['line'])
    with ProcessPoolExecutor(6) as e: Z=[x for v in e.map(run,W.items()) for x in v]
    json.dump(Z,open('built.json','w'),indent=1); T={(r,x['line']):(k,x) for r,k,x in json.load(open('takenall.json')) if x}
    for i,z in enumerate(Z):
        k,x=T.get((z['run'],z['line']),('behind',{}))
        if z.get('none'): print(i,k,z['run'],'NO WORDS'); continue
        if k!='taken again': print(i,k,z['run'],z['name'],z['dur'],'before' if z['before'] else '-',z['to'],'|',z['words'][:110],'| FIRST',(z['first'] or '')[:60],'| SAID',(x.get('said') or [])[-1:],'| OVER' if 'while you' in z['tail'] else '')
