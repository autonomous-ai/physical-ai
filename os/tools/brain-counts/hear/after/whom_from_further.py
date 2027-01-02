#!/usr/bin/env python3
"""Told more of what it was itself saying, whom does the judge take a line over its voice to be said to? The same lines as the mind is given them today (its words from `start_us` on) and from up to 3 s in front, as far as the ear keeps the sound a line may be read from ("back").

    whom_from_further.py build DAY WHOSE.jsonl WORLD.jsonl.xz[,WORLD…] QUESTION.md ASKS.json     our own played lines alone, over its voice, at their end; the question rebuilt as for_me.rs tells it
    (a third way, `once`: the same, and "just now, you said" ends where that stretch begins, so no word is told twice)
    whom_from_further.py ASKS.json --test                                               no model
    whom_from_further.py ASKS.json OUT.jsonl                                            names of the relay as in word_or_look.py, one call at a time, begun again it goes on

Each line twice each way. ASKS and OUT hold words and stay on this Mac; printed are numbers. A line counts as the lamp's if both answers say "lamp".
Bars, before any call: of the lines the judge gives the lamp as it's told today at most 1 in 30 lost from further in front · of the others at most 1 in 30 more given to it. With fewer than 20 in a half that half has no verdict.
Left out of the rebuilding: a line that sounded like "stop", a second reading, which way the speaker was turned. 3 s is the most there can be, the new build will often take less."""
import sys,os,re,json,bisect,collections
HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,HERE)
WAYS,TURNS=('today','further','once'),(0,1); FAR=3_030_000
quoted=lambda w:'"'+' '.join(w.split()).replace('"',"'")+'"'
def load(day,whose):
    """first_pause_lines' own reading of the record, its output thrown away"""
    src=open(HERE+'/first_pause_lines.py').read(); src=src[:src.index('N=collections.Counter(); R=[]')]; keep=sys.argv; sys.argv=['x',day,whose,'/dev/null']; g={'__file__':HERE+'/first_pause_lines.py'}
    exec(src,g); sys.argv=keep; return g
def rooms(path,when):
    """the last world/state at or before each time; only those are unpacked"""
    import lzma,base64
    got={}; i=0; last=None; un=lambda l:json.loads(base64.b64decode(json.loads(l)['payload_b64']))
    for l in lzma.open(path,'rt',errors='replace'):
        m=re.search(r'"at_us": ?(\d+)',l[:400])
        if not m or '"payload_b64"' not in l: continue
        t=int(m[1])
        while i<len(when) and t>when[i]:
            if last: got[i]=(last[0],un(last[1]))
            i+=1
        if i==len(when): break
        last=(t,l)
    return got
def build(day,whose,world,question,out):
    g=load(day,whose); rows,f,said,P,T,W,V=(g[k] for k in('rows','f','said','P','T','W','V')); q=open(question,encoding='utf-8').read().rstrip(); F={}; N=collections.Counter(); J=[]
    at={}
    for h,b in rows(f('hearing_line')):
        if b.get('final') and (b.get('words') or '').strip() and W.get(b['line'])=='played' and b['line'] not in F: F[b['line']]=(h,b)
    for h,b in rows(f('call_verdict')):
        if b.get('settled') and b['line'] not in at: at[b['line']]=(h['at_us'],b)
    for l,(h,b) in F.items():
        a=b['start_us']; i=bisect.bisect(T,a)
        if not any(p[0]-50000<=a<=p[1]+50000 and p[5]>.001 for p in P[max(0,i-3):i+3]): continue
        if l not in at: N['no verdict']+=1; continue
        t,v=at[l]; z=b.get('until_us') or a+((b.get('sound') or {}).get('for_ms') or 0)*1000
        why=(v.get('called') or {}).get('why')
        if why and why!='for_me': N['called without the judge: '+why]+=1; continue
        near,far=said(a,z,t),said(a-FAR,z,t)
        if not near and not far: N['nothing of its words']+=1; continue
        J.append((t,l,b,v,near,far,a))
    J.sort(key=lambda j:j[0]); i=0; last=None; X=[]
    def make(j,w):
        t,l,b,v,near,far,a=j; over=v.get('ended_us') or t; every=(w.get('happened') or {}).get('entries') or []; E=[e for e in every if e['at_us']<=over]; letters={}
        def face(voice): return next((e['heard']['face'] for e in reversed(every) if e.get('heard') and (e['heard'].get('sound') or {}).get('voice')==voice and e['heard'].get('face')),None)
        def who(x):
            voice=(x.get('sound') or {}).get('voice'); n=x.get('face') or (face(voice) if voice is not None else None) or (f'voice {voice}' if voice is not None else None)
            return 'somebody' if n is None else 'voice '+letters.setdefault(n,chr(65+len(letters)))
        s=w.get('signals') or {}; c=s.get('faces'); c=(c.get('it') or c).get('faces') if c else None; c=c.get('faces') if isinstance(c,dict) else c
        x="Your camera is shut, so you can't see who is here.\n" if s.get('camera') is False else '' if c is None else {0:'In view: nobody.\n',1:'In view: one person.\n',2:'In view: two people.\n'}.get(len(c),f'In view: {len(c)} people.\n')
        B=[]
        for e in E:
            ago=(over-e['at_us'])//1000000
            if e.get('heard') and e.get('ref')!=l and e['heard'].get('words'): B.append((ago,e['heard'],e['heard']['words']))
            elif e.get('said') is not None: B.append((ago,None,e['said'].get('text') or "(your words aren't told here)"))
        x+='Said before, oldest first:\n'+''.join(f"- {n} s ago, {'you' if h is None else who(h)} said: {quoted(o)}\n" for n,h,o in sorted(B,key=lambda b:-b[0]))
        told=max([e['at_us'] for e in E if e.get('said') is not None]+[every[0]['at_us'] if every else 0]); so=said(max(told,a-60_000_000),a,t)
        cut=said(max(told,a-60_000_000),a-FAR,t) if far!=near and told<a-FAR else '' if far!=near else so; just=lambda o:f'- just now, you said: {quoted(o)}\n' if o else '' if B else '- nothing\n'; once=x+just(cut); x+=just(so); who_=who(b)
        end=lambda own:(f"Just now, {who_} said: " if not own else f"Just now, while you yourself were saying {quoted(own)}, "+("your microphone heard: " if who_=='somebody' else f'{who_} said: '))+quoted(b['words'])
        return dict(line=l,system=q,head=x,today=end(near),further=end(far),head_once=once,lamp=(v.get('called') or {}).get('open') is True,said_to=v.get('said_to'))
    from concurrent.futures import ProcessPoolExecutor
    with ProcessPoolExecutor(3) as e: G=list(e.map(rooms,world.split(','),[[j[0] for j in J]]*9))
    for i,j in enumerate(J):
        x=max((g[i] for g in G if i in g),key=lambda y:y[0],default=None)
        if x and j[0]-x[0]<120_000_000: X.append(make(j,x[1]))
        else: N['no room known']+=1
    with os.fdopen(os.open(out,os.O_CREAT|os.O_WRONLY|os.O_TRUNC,0o600),'w') as o: json.dump(X,o,ensure_ascii=False)
    print(len(X),'lines,',sum(x['today']!=x['further'] for x in X),'told otherwise from further in front; taken on the lamp',sum(x['lamp'] for x in X),dict(collections.Counter(str(x['said_to']) for x in X)),dict(N))
def ask(x,w): return [dict(role='system',content=x['system']),dict(role='user',content=x['head_once']+x['further'] if w=='once' else x['head']+x[w])]
def word(t):
    m=re.search(r'[a-z]+',t.lower()); return m[0] if m else ''
def verdict(X,R):
    I=[i for i in range(len(X)) if all((i,w,t) in R for w in WAYS for t in TURNS)]; L=lambda i,w:all(word(R[i,w,t])=='lamp' for t in TURNS)
    yes=[i for i in I if L(i,'today')]; no=[i for i in I if not L(i,'today')]; wob=lambda w:sum(word(R[i,w,0])!=word(R[i,w,1]) for i in I); say=lambda n,of:'no verdict, too few' if of<20 else 'HELD' if 30*n<=of else 'MISSED'; out=['| | lines | further, some words twice | | further, each word once | |','|---|---:|---:|---|---:|---|']
    def row(name,I,f): out.append(f'| {name} | {len(I)} | '+' | '.join(f"{n} | {say(n,len(I))}" for w in WAYS[1:] for n in [sum(f(i,w) for i in I)])+' |')
    row('given to the lamp as told today: lost',yes,lambda i,w:not L(i,w)); row("given to somebody else, or not surely: now the lamp's",no,L)
    return out+[f"its two answers differ: {', '.join(w+' '+str(wob(w)) for w in WAYS)} (a change no bigger than that is none) | other words than asked for {sum(word(R[i,w,t]) not in('lamp','person','phone','self','pet','radio') for i in I for w in WAYS for t in TURNS)}"]
def test(X):
    assert all(x['system'] and 'Said before, oldest first:\n- ' in x['head'] and x['further'].startswith('Just now, while you yourself were saying') for x in X)
    R={(i,w,t):'lamp' if i<30 else 'person' for i in range(len(X)) for w in WAYS for t in TURNS}; v=verdict(X,R); assert '| 30 | 0 | HELD | 0 | HELD |' in v[2]
    R[0,'further',1]='person'; R[1,'further',0]='Radio.'; assert '| 30 | 2 | MISSED | 0 | HELD |' in verdict(X,R)[2]; R[40,'once',0]=R[40,'once',1]='Lamp'; assert '| 0 | HELD | 1 | HELD |' in verdict(X,R)[3]
    n=sorted(len(x['head']) for x in X); print('test: all as it should be;',len(X),'lines,',2*len(WAYS)*len(X),'calls, characters before the line: middle',n[len(n)//2],'most',n[-1])
def main():
    if sys.argv[1]=='build': return build(*sys.argv[2:7])
    X=json.load(open(sys.argv[1]))
    if '--test' in sys.argv: return test(X)
    from word_or_look import Lane
    out,R,lane=sys.argv[2],{},Lane()
    if os.path.exists(out): R={(r['n'],r['way'],r['turn']):r['text'] for r in map(json.loads,open(out))}
    os.close(os.open(out,os.O_CREAT|os.O_WRONLY,0o600)); lane.ask([dict(role='user',content='What day is it today?'),dict(role='assistant',content="It's Saturday."),dict(role='user',content='Thanks.')],[])
    for t in TURNS:
        for i,x in enumerate(X):
            for w in WAYS if t==0 else WAYS[::-1]:
                if (i,w,t) in R: continue
                got=lane.ask(ask(x,w),[])
                if got is None: continue
                R[i,w,t]=got[0]; open(out,'a').write(json.dumps(dict(n=i,way=w,turn=t,text=got[0]))+'\n')
    print('\n'.join(verdict(X,R)),dict(lane.used))
if __name__=='__main__': main()
