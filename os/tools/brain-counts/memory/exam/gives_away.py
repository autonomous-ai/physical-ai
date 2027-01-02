"""What in an answer could give its system away to who marks it?   gives_away.py SHEET_FOLDER     Numbers alone, no answer printed.
 1 each habit of writing, by system: of a hundred of its answers how many have it
 2 a plain guesser (words and habits, each question held out in turn): how often does it name the right system, and how often would chance?"""
import sys,os,re,json,csv,collections,math
D=sys.argv[1]; W=json.load(open(D+'/whose-KEEP-SHUT.json')); T={r['mark']:r for r in csv.DictReader(open(D+'/judge.tsv'),delimiter='\t',quoting=csv.QUOTE_NONE)}
H={'date 2026-12-30':r'\b202\d-\d\d-\d\d','date 30 December':r'\b\d{1,2}(st|nd|rd|th)?( of)? (Dec|Jan)|\b(Dec|Jan)\w* \d','a weekday':r'day\b(?<!today)(?<!yesterday)','clock 15:24':r'\b\d{1,2}:\d\d(?!:)','clock with seconds':r'\d:\d\d:\d\d','am/pm':r'\d ?[ap]\.?m\b','names its memory':r'\b(memor|record|log\b|logs\b|notes?\b|according to|found|entries|entry)','the lamp, the robot':r'\b[Tt]he (lamp|robot|assistant)\b','the user, unknown':r'\b(user|unknown)\b','I, my':r"\b(I|I'm|my|My)\b",'a list or marks':r'[*#`]|^\s*[-•]|\b1\. ','brackets':r'[\[(]','a quote':r'["“]',"doesn't know":r"don't know|do not know|no record|not sure",'over 200 letters':r'^.{201,}','under 25 letters':r'^.{0,24}$','no full stop':r'[^.!?"”)]$'}
S=sorted({w[0] for w in W.values()}); R=[(n,i,T[m.split('/')[0]]) for m,(n,i,f) in W.items() if not f]
of={n:[r['answer'] for x,i,r in R if x==n] for n in S}; print(f"{'of 100 answers':22}",*(f'{n:>10}' for n in S))
for h,p in H.items(): print(f'{h:22}',*(f"{100*sum(bool(re.search(p,a)) for a in of[n])/len(of[n]):10.0f}" for n in S))
print(f"{'letters, middle':22}",*(f'{sorted(map(len,of[n]))[len(of[n])//2]:10}' for n in S))
def feats(r): known=set(re.findall(r'\w+',(r['question']+' '+r['key']).lower())); return {w for w in re.findall(r"[a-z']+",r['answer'].lower()) if w not in known}|{'#'+h for h,p in H.items() if re.search(p,r['answer'])}
X=[(n,i,feats(r)) for n,i,r in R]; C={n:collections.Counter() for n in S}; N=collections.Counter()
for n,i,f in X: C[n].update(f); N[n]+=1
V=[w for w,c in sum(C.values(),collections.Counter()).items() if c>=5]; by=collections.defaultdict(list)
for x in X: by[x[1]].append(x)
hit=collections.Counter(); P=collections.defaultdict(list)
for i,rows in by.items():
    c={n:C[n].copy() for n in S}; m=N.copy()
    for n,_,f in rows: c[n].subtract(f); m[n]-=1
    for n,_,f in rows:
        s={k:math.log(m[k])+sum(math.log(((c[k][w] if w in f else m[k]-c[k][w])+1)/(m[k]+2)) for w in V) for k in S}; g=max(s,key=s.get); hit[n]+=g==n; P[g].append(g==n)
n=len(X); print(f"\nthe guesser is right in {sum(hit.values())} of {n}, {100*sum(hit.values())/n:.0f} of 100; always saying the commonest {100*max(N.values())/n:.0f}, by lot {100*sum((v/n)**2 for v in N.values()):.0f}")
for k in S: print(f'  {k:10} known {hit[k]} of {N[k]}; where it says so, right {sum(P[k])} of {len(P[k])}')
