"""Which programs began anew over lists played one after another. Each topic a program tells carries a start of its own ("boot"), which stays as long as the
program runs, also between two lists: another one means that it began anew. Counts and times, no word.
usage: python3 -I anew.py FOLDER...   (each with lamp/*.jsonl[.gz])"""
import json,sys,gzip,glob,time,collections
D=collections.defaultdict(dict); n=0; lo=hi=None
for f in sys.argv[1:]:
    for p in glob.glob(f+'/lamp/*.jsonl*'):
        for L in (gzip.open if p.endswith('.gz') else open)(p,'rb'):
            try: h=json.loads(L).get('header')
            except ValueError: continue
            if not h or 'boot' not in h: continue
            t=h['at_unix_ms']; n+=1; lo=min(lo or t,t); hi=max(hi or t,t)
            e=D[h['source'],h['topic']].setdefault(h['boot'],[t,t]); e[0]=min(e[0],t); e[1]=max(e[1],t)
c=lambda t:time.strftime('%H:%M:%S',time.gmtime(t/1000+25200))
R=[k for k in D if k[0]=='ring']     # the part of pai-light that draws the ring ends at every falling asleep and begins at waking, by design
if R: print('the ring drawn anew, asleep and awake:',max(len(D[k]) for k in R)-1); [D.pop(k) for k in R]
S=sorted({k[0] for k in D}); anew=collections.defaultdict(list)
for k,v in D.items():
    if len(v)>1: anew[k[0]].append((k[1],[(c(a),c(b)) for a,b in sorted(v.values())]))
print(f"{n} messages, {c(lo)} to {c(hi)}, {len(S)} programs on {len(D)} topics; never anew: {len(S)-len(anew)}")
print(' '.join(s for s in S if s not in anew))
for s in sorted(anew):
    for t,v in sorted(anew[s]): print('  anew:',s,t,len(v)-1,v[:5])
