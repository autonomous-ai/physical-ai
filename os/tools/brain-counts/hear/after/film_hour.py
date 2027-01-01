"""film_hour.py SAID.tsv START_MS RUN [SECONDS] [-v]   A film of people plays to the lamp; nobody speaks to it. START_MS: the film's first picture, on the clock of the run's bus.jsonl. By the record alone, rows 1, 2 and 6:
 how many of the film's lines the lamp heard at all (a line of the lamp's open during it), how many got words, how many of the words are there;
 which lines it took for itself (settled `called.open`), which of those it answered aloud: each is one for nothing, as nobody says "lamp";
 what it said of itself, with no line before it; name/heard by mark; lines of the lamp's at no sentence; the world's `heard` against the ear's lines.
-v prints the places (film second and the film's own words, CC BY 4.0), never the lamp's."""
import sys,os,re,json,gzip,bisect,collections,statistics as st
v='-v' in sys.argv; a=[x for x in sys.argv[1:] if x!='-v']; S=[l.rstrip('\n').split('\t') for l in open(a[0]) if l[0] in '0123456789']
S=[(float(x[0]),float(x[1]),x[2],x[3]) for x in S]; t0=float(a[1]); R=os.path.expanduser(a[2]); D=float(a[3]) if len(a)>3 else 1800
op=lambda p: gzip.open(p+'.gz','rt') if os.path.exists(p+'.gz') else open(p); w=lambda s: re.findall(r"[a-z0-9']+",(s or '').lower())
L={};Y={};N=[];V={};W={};o=[];J=[]
for l in op(R+'/bus.jsonl'):
    m=re.match(r'\{"t": ?"([a-z_/]+)"',l); t=m[1] if m else ''
    if t not in('hearing/line','call/verdict','name/heard','voice/line','mind/decision','world/state'): continue
    x=json.loads(l); b=x['b']; s=(x['at']-t0)/1e3
    if t=='world/state':
        if -5<=s<=D+20:
            for e in b.get('happened',{}).get('entries',[]):
                if e['kind']=='heard': W[e.get('ref')]=e['heard'].get('words')
        continue
    if t=='call/verdict': o.append(x['at']-b['at_us']/1e3)
    if not -3<=s<=D+15: continue
    if t=='hearing/line': y=L.setdefault(b['line'],{'a':b['start_us'],'w':''}); y['w']=b.get('words') or y['w']; y['last']=b.get('words'); y['z']=b.get('until_us',y.get('z')); y['f']=b.get('final')
    elif t=='call/verdict' and b.get('settled'): Y[b['line']]=(b['called'].get('open'),b['called'].get('why'),s)
    elif t=='name/heard': N.append((b.get('hearing'),b.get('score') or 0,s))
    elif t=='voice/line' and b.get('by')=='lamp': V[b.get('ask') or s]=(s,b.get('answers'),b.get('source'),len(w(b.get('text'))))
    elif t=='mind/decision': J.append((s,b.get('cause_id') if b.get('cause')=='line' else None,b.get('said')))
o=st.median(o); f=lambda us:(us/1e3+o-t0)/1e3
sp=sorted((f(y['a']),f(y['z']) if y.get('z') else f(y['a'])+1,k) for k,y in L.items()); S=[x for x in S if x[0]<D]
def over(a,b): return [k for c,d,k in sp if c<b+1.2 and d>a-.3]
H=collections.Counter()
for a_,b_,who,txt in S:
    n=w(txt); g='3 words and more' if len(n)>2 else 'shorter'; k=over(a_,b_); got=collections.Counter(z for q in k for z in w(L[q]['w'])); hit=sum(min(c,got[z]) for z,c in collections.Counter(n).items())
    for h in(who.split()[0],):
        H[h,g,'said']+=1; H[h,g,'a line open']+=bool(k); H[h,g,'half its words there']+=2*hit>=len(n)>0; H[h,g,'words']+=len(n); H[h,g,'words there']+=hit
print('##',os.path.basename(R.rstrip('/')),'film',round(D),'s; the film\'s lines',len(S))
for h in('in','other'):
    for g in('3 words and more','shorter'): print('  ',{'in':'in view','other':'others'}[h],g+':',' · '.join(f'{q} {H[h,g,q]}' for q in('said','a line open','half its words there','words','words there')))
took=[k for k in L if Y.get(k,(0,))[0]]; ans={x[1] for x in V.values()}|{c for _,c,d in J if d}   # the decision too: voice/line is empty since pai-speak has the voice
print('lines of the lamp\'s ear',len(L),'with words',sum(bool((y['last'] or '').strip()) for y in L.values()),'| judged at the end',sum(k in Y for k in L),'| taken for itself',len(took),collections.Counter(str(Y[k][1]) for k in took),'| answered aloud',sum(k in ans for k in took))
print('decided to speak',sum(bool(d) for _,_,d in J),'| by voice/line: said by itself, answering no line',sum(1 for x in V.values() if x[1] not in L),'| all it said',len(V),'things,',sum(x[3] for x in V.values()),'words')
m={}; 
for h,s_,_ in N: m[h]=max(m.get(h,0),s_)
print('the name\'s ear:',collections.Counter('0.9 and more' if s_>=.9 else '0.6-0.9' if s_>=.6 else 'under 0.6' for s_ in m.values()))
ww={k for k,y in L.items() if (y['last'] or '').strip() and y.get('f')}; print('in the world\'s state: of',len(ww),'lines with words missing',sum(k not in W for k in ww),'other words',sum(k in W and w(W[k])!=w(L[k]['last']) for k in ww))
if v:
    for k in took:
        s_=f(L[k]['a']); print('   taken at %d:%02d'%divmod(int(s_),60),Y[k][1],'| answered' if k in ans else '| silent','| the film:',' / '.join(x[3] for x in S if x[0]<f(L[k].get('z') or L[k]['a'])+.5 and x[1]>s_-.5)[:160])
