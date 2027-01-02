"""A sentence the lamp says twice in one answer, before or behind its look?   think_back.py RUN…   RUN: a folder with cases.jsonl.gz and journal.txt.gz. Times alone.
For each answer: when each "think back" began to be made into sound (voice/saying), against the first recall in the mind's journal and the first word of each round of the talk ("an ask: the talk … begun at")."""
import sys,json,gzip,re,datetime as D,collections
N=collections.Counter(); out=[]
for run in sys.argv[1:]:
    off=json.load(open(run+'/run.json'))['offset_ms']; J=[]
    for l in gzip.open(run+'/journal.txt.gz','rt',errors='replace'):
        m=re.match(r'(\w+ \d+ [\d:]+\.\d+) .*?pai-mind: (.*)',l)
        if not m: continue
        t=D.datetime.strptime('2027 '+m[1],'%Y %b %d %H:%M:%S.%f').timestamp()*1000; s=m[2]
        if re.search(r': recall, days',s): J.append((t,'recall'))
        k=re.match(r'an ask: the talk,.*begun at (\d+) ms, whole at (\d+) ms',s)
        if k: J.append((t-int(k[2])+int(k[1]),'round begins')); J.append((t,'round ends'))
    for l in gzip.open(run+'/cases.jsonl.gz','rt'):
        c=json.loads(l); a=c['said'][0]['from']; z=c['z']
        T=[e['at'] for e in c['events'] if e['t']=='voice/saying' and e['at']>=a and e['b'].get('to') is None and 'think back' in e['b']['words'].lower()]
        L=sorted(x for x in J if a-500<=x[0]-off<=z+500 or a-500<=x[0]<=z+500)
        out.append((c['id'],T,L,a))
# the journal's clock against the run's: the first round begins before the first sentence
best=min(((sum(1 for i,T,L,a in out if T and [x for x in L if x[1]=='round begins'] and T[0]<min(x[0] for x in L if x[1]=='round begins')-s),s) for s in(0,)),default=None)
for i,T,L,a in out:
    if len(T)<2: continue
    R=[x[0] for x in L if x[1]=='recall']; B=sorted(x[0] for x in L if x[1]=='round begins'); E=sorted(x[0] for x in L if x[1]=='round ends')
    r=lambda v:[round((x-a)/1000,1) for x in v]
    w='no look' if not R else 'behind the second round\'s first word' if len(B)>1 and T[1]>=B[1] else 'before it'
    N[w]+=1; print(i,'said',r(T),'look',r(R)[:5],'rounds begin',r(B)[:5],'end',r(E)[:4],'|',w)
print(dict(N),'first sentence before the first round:',best)
