"""The rest of an answer that was cut, said later: does it begin in the middle of a sentence, and how much of that sentence was still to come at the cut?
From the voice's own record: `voice/line` (what it said), `voice/saying` (where each sentence lies in the sound), `speaker/played` (the last sound that went out).
No word is printed.
usage: python3 -I torn.py FOLDER...       each with lamp/*.jsonl[.gz], or a day's whole record in one .gz
       python3 -I torn.py --test"""
import sys,json,gzip,base64,glob,re,os,time
RATE=24000
DAY={}
def rows(d,t):
    if d.endswith('.gz'):    # a day in one file: {"t","at","b"} a line
        if d not in DAY:
            e=DAY[d]={k:[] for k in ('voice_line','voice_saying','speaker_played')}
            for L in gzip.open(d,'rb'):
                h=L[:40]
                for k in e:
                    if k.replace('_','/').encode()+b'"' in h:
                        try: x=json.loads(L)
                        except ValueError: break
                        e[k].append((x.get('at_us',0),int(x['at']),x['b'])); break
        yield from DAY[d][t]; return
    for p in glob.glob(f'{d}/lamp/{t}.jsonl*'):
        for L in (gzip.open if p.endswith('.gz') else open)(p,'rb'):
            try: x=json.loads(L)
            except ValueError: continue
            if 'payload_b64' in x: yield x['header']['at_us'],x['header']['at_unix_ms'],json.loads(base64.b64decode(x['payload_b64']))
norm=lambda s:' '.join(re.sub(r"[^\w' ]",' ',s.lower()).split())
def sentences(t): return [s for s in re.split(r'(?<=[.!?…])["”’)]*\s+',t.strip()) if norm(s)]
def rests(lines):
    """[(at, ask, text, cut)] in order -> (at, ask of the cut one, sentence of it, whole or torn), one for each line that has a rest."""
    out=[]
    for i,(at,ask,text,_) in enumerate(lines):
        mine=[norm(s) for s in sentences(text)]; found=None
        for was,old,had,cut in reversed(lines[max(0,i-12):i]):
            if not cut: continue
            S=[norm(s) for s in sentences(had)]
            if S and S[0] in mine: continue     # told anew from its beginning
            for m in mine:
                if len(m.split())<3: continue
                for k,s in enumerate(S):
                    if s==m and k: found=(at,old,k,False); break     # from its first sentence on it is told anew
                    if s.endswith(' '+m): found=(at,old,k,True); break
                if found: break
            if found: break
        if found: out.append(found)
    return out
def test():
    a='The sea was dark. It turned, and the beam went round once more. Then it slept.'
    L=[(1,'a',a,True),(2,'b','Louder now. and the beam went round once more. Then it slept.',False),(3,'c',a,True),(4,'d','It turned, and the beam went round once more.',False),(5,'e','Something else is said here.',False)]
    assert rests(L)==[(2,'a',1,True),(4,'c',1,False)],rests(L); print('ok')
if sys.argv[1:]==['--test']: test(); sys.exit()
allr=[]; seen={}
for d in sys.argv[1:]:
    lines=[]; 
    for at,ms,b in rows(d,'voice_line'):
        if b.get('by')=='lamp' and b.get('source')=='reply' and b.get('text'): lines.append((ms,b.get('ask'),b['text'],bool(b.get('cut'))))
    say={}
    for at,ms,b in rows(d,'voice_saying'):
        e=say.setdefault(b['of'],{}).setdefault(b['at'],{}); e['words']=b['words']; e['from']=b['from']; 
        if 'to' in b: e['to']=b['to']
    R=rests(lines); need={r[1] for r in R}; last={}
    if need:
        for at,ms,b in rows(d,'speaker_played'):
            if b.get('of') in need: last[b['of']]=max(last.get(b['of'],0),b['to'])
    for ms,ask,k,torn in R:
        chunk=None; cut=last.get(ask)
        c=sorted(say.get(ask,{}).items())
        for at0,e in c:
            if cut is not None and e['from']<=cut and (e.get('to') is None or cut<e['to']): chunk=e
        gone=left=None
        if chunk and chunk.get('to'): gone=(cut-chunk['from'])/RATE; left=(chunk['to']-cut)/RATE
        key=(norm(chunk['words']),round(gone,1)) if gone is not None else (ask,k); seen[key]=seen.get(key,0)+1
        allr.append((os.path.basename(d.rstrip('/')),time.strftime('%H:%M:%S',time.gmtime(ms/1000+25200)),torn,gone,left,key))
T=[r for r in allr if r[2]]
print(len(allr),'rests said,',len(T),'of them begin in the middle of a sentence')
for r in T: print('  %-24s %s  %s'%(r[0],r[1],'the cut sentence had sounded %.1f s, %.1f s were to come'%r[3:5] if r[4] is not None else 'its end was not made yet'))
U={r[5]:r[4] for r in T}; K=[v for v in U.values() if v is not None]
print('the same sentence cut at the same place counted once:',len(U))
for s in (1,2,3,5): print('  within %d s more it was whole: %d of %d'%(s,sum(k<=s for k in K),len(K)))
