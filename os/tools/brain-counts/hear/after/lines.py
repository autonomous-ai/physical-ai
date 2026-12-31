"""What became of lines that the judge first took for somebody else's: which it was asked about once more, as nobody had answered them, and which it
then took for the lamp's. Reads the lamp's messages (bus.jsonl or cases.jsonl, packed or not), sends nothing. Prints numbers; with -v the words, for this Mac alone.

lines.py [-v] [--json OUT] FILE...

A line was asked about again when `call/pause` said that it is for others and it was settled, by the judge, SINCE seconds or more after its last sound (3.4 on the lamp)."""
import json,sys,gzip,lzma,collections,os,re,base64,heapq
from concurrent.futures import ProcessPoolExecutor
SINCE=3.35
KEEP=('hearing/line','call/pause','call/verdict','world/state','name/heard','voice/saying','speaker/played','voice/now')
W=lambda t:set(re.findall(r"[a-z0-9']+",(t or '').lower()))
# Both: a line that was only paused in at that time was no longer than that after it either.
asked=lambda x:x['later']>=SINCE and x['closed']>=1.5
def unpacked(p):
    """A file as text, plain or packed; packed in a way this doesn't know is an error, and never an empty hour."""
    if not p.endswith(('.gz','.xz','.jsonl','.json','.txt')): raise SystemExit('packed in a way this can\'t read: '+os.path.basename(p))
    return gzip.open(p,'rt') if p.endswith('.gz') else lzma.open(p,'rt') if p.endswith('.xz') else open(p)
def folder(path,keep):
    """One file for each topic, as the lamp's recorder writes a day of its own; the last line may still be half written."""
    def one(t):
        p=os.path.join(path,t.replace('/','_')+'.jsonl'); p=next((p+e for e in ('','.gz','.xz') if os.path.exists(p+e)),p)
        if not os.path.exists(p): print('no',t,'in this record',file=sys.stderr); return
        try:
            for l in unpacked(p):
                try: e=json.loads(l); b=json.loads(base64.b64decode(e['payload_b64']))
                except (ValueError,KeyError): continue
                if b: yield e['header']['at_unix_ms'],t,b
        except EOFError: pass
    yield from heapq.merge(*map(one,keep),key=lambda m:m[0])
def messages(path,keep=KEEP):
    """A verdict can come without a line (two in an hour of 30 Dec, core-loop-m2, 8205345849): it belongs to none, and is passed over."""
    seen=set()
    for m in (folder if os.path.isdir(path) else every)(path,keep):
        seen.add(m[1])
        if m[1] not in ('call/verdict','hearing/line') or m[2].get('line'): yield m
    # a list's own bus file leaves some topics out that the lamp's files beside it have: then a count of them is no nought
    beside=os.path.join(os.path.dirname(path),'lamp')
    if not os.path.isdir(path) and keep is not KEEP and os.path.isdir(beside):
        for t in keep:
            if t not in seen and any(os.path.exists(os.path.join(beside,t.replace('/','_')+'.jsonl'+e)) for e in ('','.gz','.xz')): print('NOT IN THIS FILE, so not counted:',t,'(it lies in the lamp folder beside it)',file=sys.stderr)
def every(path,keep):
    if not os.path.exists(path): path=next((path+e for e in ('.gz','.xz') if os.path.exists(path+e)),path)
    f=unpacked(path); want=tuple('"topic":"%s"'%k for k in keep); D=json.JSONDecoder()
    for l in f:
        if 'cases.jsonl' in path:
            for e in json.loads(l)['events']:
                if e['t'] in keep and e['b']: yield e['at'],e['t'],e['b']
        else:
            if l[0]=='{':  # the lists' own form: one object with at, t and b
                if any('"%s"'%k in l[:140] for k in keep):
                    e=json.loads(l)
                    if e['t'] in keep and e['b']: yield e['at'],e['t'],e['b']
                continue
            i=l.find('{')
            if not any(w in l[i:i+60] for w in want): continue
            h,n=D.raw_decode(l,i)
            try: yield h.get('at_unix_ms') or int(l[:i]),h['topic'],json.loads(l[n:])
            except ValueError: pass
def collect(path):
    L=collections.OrderedDict()
    for at,t,b in messages(path,('hearing/line','call/pause','call/verdict')):
        k=b.get('line')
        if not k: continue
        x=L.setdefault(k,dict(at=at,words=[],others=None,until=None,settled=None,sound={},start=None))
        if t=='hearing/line':
            x['start']=x['start'] or b.get('start_us'); x['sound']=b.get('sound') or x['sound']
            if b.get('words') and (not x['words'] or x['words'][-1][1]!=b['words']): x['words'].append((at,b['words'],bool(b.get('final'))))
        if t=='call/pause' and b.get('to_others'): x['others']=x['others'] or b['at_us']; x['until']=b['until_us']
        if t=='call/verdict' and b.get('settled') and x['settled'] is None: x['settled']=b; x['settled_at']=at
    return L
def of(path):
    try: L=collect(path)
    except Exception as e: return path,None,f'{type(e).__name__} {e}'
    said=[]
    c=os.path.join(os.path.dirname(path),'cases.jsonl'); c=c if os.path.exists(c) else c+'.gz'
    if 'hour-people' not in path and os.path.exists(c):
        for l in (gzip.open(c,'rt') if c.endswith('.gz') else open(c)):
            z=json.loads(l); said+=[(s['from'],s['to'],s['words'],z.get('id'),z.get('kind'),z.get('want'),s.get('voice')) for s in z.get('said') or [] if isinstance(s,dict) and s.get('from') and s.get('to')]
    out=[]
    for k,x in L.items():
        v=x['settled']
        if not x['others'] or not v: continue
        end=x['until']; later=(v['at_us']-end)/1e6; w=x['words'][-1][1] if x['words'] else ''
        near=[(len(W(w)&W(s[2]))/max(1,len(W(w)|W(s[2]))),s) for s in said if s[0]-600<=x['at']<=s[1]+3000]; q,s=max(near,key=lambda n:n[0],default=(0,None))
        out.append(dict(run=path.split('/')[-2],line=k,later=round(later,2),closed=round((v['at_us']-(v.get('ended_us') or end))/1e6,2),yes=bool(v['called'].get('open')),why=v['called'].get('why'),said_to=v.get('said_to'),dB=x['sound'].get('over_room_db'),ms=x['sound'].get('for_ms'),
            words=w,first=x['words'][0][1] if x['words'] else '',like=round(q,2),played=s and dict(words=s[2],id=s[3],kind=s[4],want=s[5],voice=s[6])))
    return path,len(L),out
if __name__=='__main__':
    a=sys.argv[1:]; v='-v' in a; js=a[a.index('--json')+1] if '--json' in a else None; F=[x for x in a if x not in('-v','--json',js)]; ALL=[]
    with ProcessPoolExecutor(5) as e: R=list(e.map(of,F))
    for p,n,o in R:
        if n is None: print('!',p.split('/')[-2],o); continue
        ALL+=o; again=[x for x in o if asked(x)]
        if o: print(f"{p.split('/')[-2]:24} {n:5} lines | first somebody else's {len(o):4} | asked again {len(again):4} | then the lamp's {sum(x['yes'] for x in again)}")
        if v:
            for x in again:
                if x['yes']: print('   ',x['line'].split('-line-')[-1],x['later'],'s',x['dB'],'dB',x['why'],'|',x['words'][:90],'| PLAYED',x['like'],(x['played'] or {}).get('words','-')[:80])
    A=[x for x in ALL if asked(x)]; print('all:',len(ALL),'first somebody else\'s,',len(A),'asked again,',sum(x['yes'] for x in A),'then the lamp\'s')
    if js: json.dump(ALL,open(js,'w'),indent=1)
