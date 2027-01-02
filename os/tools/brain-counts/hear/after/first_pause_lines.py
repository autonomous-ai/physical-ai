"""Real lines begun over the lamp's voice, as they stood at their first pause, for own_words/at_the_first_pause.py --lines.   first_pause_lines.py DAY WHOSE.jsonl OUT
OUT-today.jsonl: saying = its words that sounded from the line's beginning to that pause, as the mind is given them (mind/src/call/run.rs said_from, saying.rs). OUT-further.jsonl: the same from BACK before it, as a line over its voice may be read from further in front ("back"). heard: what had been read at that pause.
person: our own played sentence, by the played lists (WHOSE), nobody of the room. own: not played, and the judge said so in the end, or 2 and more words, 6 in 10 at least, are in what it was saying by then or within BACK before.
OUT holds words: made readable for its owner alone, stays here. Printed are numbers."""
import sys,os,re,json,bisect,collections; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from who_was_it_for import rows
BACK=int(float(os.environ.get('BACK_S','4'))*1e6); os.umask(0o077); D,WH,OUT=sys.argv[1:4]; f=lambda n:next(D+'/'+n+x for x in('.jsonl','.jsonl.gz','.jsonl.xz') if os.path.exists(D+'/'+n+x))
W={r['line']:r['whose'] for r in map(json.loads,open(WH))}; w=lambda s:re.findall(r"[a-z0-9']+",str(s).lower())
S=collections.defaultdict(dict); P=[]; L={}; FIN={}; V={}
for h,b in rows(f('voice_saying')): S[b['of']].setdefault(b['at'],[]).append((h['at_us'],b))   # said again after a stop, a piece is told anew: the one known at the time counts
for h,b in rows(f('speaker_played')):
    if b.get('of') and b['to']>b['from'] and b['end_us']>b['start_us']: P.append((b['start_us'],b['end_us'],b['of'],b['from'],b['to'],b.get('level') or 0))
P.sort(); T=[p[0] for p in P]
for h,b in rows(f('hearing_line')):
    l=b['line']
    if b.get('until_us') and not b.get('final') and (b.get('words') or '').strip() and l not in L: L[l]=(b['start_us'],b['until_us'],b['words'],h['at_us'])
    if b.get('final'): FIN[l]=b.get('words') or ''
for h,b in rows(f('call_verdict')):
    if b.get('settled') and b.get('line'): V[b['line']]=b.get('said_to')
def said(a,z,now):
    pos={}
    for s,e,of,x,y,_ in P[max(0,bisect.bisect(T,a)-5):bisect.bisect(T,z)]:
        if e>a and s<z:
            k=lambda u:x+(y-x)*(min(max(u,s),e)-s)/(e-s); o=pos.setdefault(of,[k(a),k(z)]); o[0]=min(o[0],k(a)); o[1]=max(o[1],k(z))
    out=[]
    for of,(x,y) in pos.items():
        for at,v in sorted(S.get(of,{}).items()):
            v=[b for t,b in v if t<=now]
            if not v: continue
            p=v[-1]
            t=p.get('words') or ''; end=p.get('to'); i=0
            for m in re.findall(r'\S+\s*',t):
                b,e=i/len(t),(i+len(m))/len(t); i+=len(m)
                b=p['from']+((end-p['from'])*b if end else 0); e=p['from']+(end-p['from'])*e if end else 1e18
                if x<e and y>b: out.append(m.strip())
    return ' '.join(out)
N=collections.Counter(); R=[]; A={}
for h,b in rows(f('hearing_line')):
    l=b['line']; x=A.setdefault(l,[b['start_us'],None,'',0])
    if (b.get('words') or '').strip():
        x[3]=h['at_us']; x[2]=b['words']; d=(b.get('sound') or {}).get('for_ms'); x[1]=b.get('until_us') or (b['start_us']+d*1000 if d is not None else x[1])
for l,(a,z,h,now) in A.items():
    at_pause=l in L
    if at_pause: a,z,h,now=L[l]
    if not z or not h.strip(): continue
    i=bisect.bisect(T,a)
    if not any(p[0]-50000<=a<=p[1]+50000 and p[5]>.001 for p in P[max(0,i-3):i+3]): continue
    hw=w(h); far=said(a-BACK,z,now); share=sum(x in w(far) for x in hw)/max(1,len(hw)); who=W.get(l)
    if who=='played': k='person'
    elif V.get(l)=='own' or len(hw)>=2 and share>=.6: k='own'
    else: N['left out: '+str(who)]+=1; continue
    if k=='person' and not at_pause: N['person, no reading at a pause']+=1; continue
    near=said(a,z,now); R.append((near,far,h,k)); N[k]+=1; N[k+', read at the first pause' if at_pause else k+', read only at the end']+=1
    N[k+', nothing of the lamp in the line\'s own stretch']+=not near
for name,at in(('today',0),('further',1)):
    with open(OUT+'-'+name+'.jsonl','w') as o: o.writelines(json.dumps({'saying':r[at],'heard':r[2],'asking':False,'whose':r[3]})+'\n' for r in R)
for k,v in sorted(N.items()): print(v,k)
