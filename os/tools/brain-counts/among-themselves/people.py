"""How soon do real people answer each other? python3 people.py WORDS, the `words` folder of the AMI Meeting Corpus' annotations (CC BY 4.0). No word is printed.

After each utterance of two words and more: when does somebody else begin to speak, from its last word's end, and by when is that over, with the pause that ends a line. One that begins in its last half
second counts as an answer too; where somebody else was speaking already, the utterance is left out."""
import glob, os, sys, collections, bisect
import xml.etree.ElementTree as ET
if len(sys.argv) != 2:
    sys.exit(__doc__)
W, PAUSE = sys.argv[1], 0.7
meet=collections.defaultdict(dict)
for f in glob.glob(W+'/*.words.xml'):
    m,s=os.path.basename(f).split('.')[:2]; utts=[]; cur=None
    for w in ET.parse(f).getroot():
        if not w.tag.endswith('w') or w.get('starttime') is None or w.get('endtime') is None: continue
        a,b=float(w.get('starttime')),float(w.get('endtime'))
        if w.get('punc')=='true':
            if cur: cur[3]=w.text
            continue
        if cur and a-cur[1]<PAUSE: cur[1]=max(cur[1],b); cur[2]+=1; cur[3]=None
        else:
            cur=[a,b,1,None]; utts.append(cur)
    meet[m][s]=utts
res=collections.defaultdict(list)
for m,sp in meet.items():
    for s,utts in sp.items():
        others=sorted((u for t,us in sp.items() if t!=s for u in us),key=lambda u:u[0])
        starts=[u[0] for u in others]
        for u in utts:
            if u[2]<2: continue
            a,b=u[0],u[1]
            # The first other utterance that begins in the last half second of it or after it.
            i=bisect.bisect_left(starts,max(a,b-0.5))
            nxt=others[i] if i<len(others) else None
            busy=any(o[0]<b-0.5<o[1] for o in others[max(0,i-12):i])
            if busy: continue
            res['question' if u[3]=='?' else 'other'].append((nxt[0]-b,nxt[1]-b,nxt[2]) if nxt else (1e9,1e9,0))
print(len(meet),'meetings')
for k,v in res.items():
    n=len(v); g=sorted(x[0] for x in v)
    print(k,n,'middle gap %.2f s'%g[n//2])
    for T in (1.0,1.5,2.0,2.5,3.4,4.3): print('  within %.1f s: begun %d%%, begun and over %d%%'%(T,100*sum(x[0]<=T for x in v)/n,100*sum(x[1]+PAUSE<=T for x in v)/n))
