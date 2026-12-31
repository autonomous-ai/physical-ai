#!/usr/bin/env python3
"""What the longer way costs `pai-hear`: the last words', the whole lines' and the pieces' time by nearer and longer way, by the hour. Numbers alone.
    near_far.py PATH…    one lamp's: folders of records (`hearing_turn`, `hearing_line`, `relay_near` where recorded) and its journals
A time is "far" from a "nearer server failed" line until `relay/near` was read anew: by the record of it where there is one, else
600 s later (what an answer holds that doesn't say). "none" where the relay named no nearer reader."""
import sys,os,re,json,gzip,base64,collections,statistics as st,datetime as D
def op(p):
    with open(p,'rb') as f: g=f.read(2)==b'\x1f\x8b'
    return (gzip.open if g else open)(p,'rt',errors='replace')
def topic(d,t):
    p=next((q for q in (f'{d}/{t}.jsonl',f'{d}/{t}.jsonl.gz',f'{d}/lamp/{t}.jsonl',f'{d}/lamp/{t}.jsonl.gz') if os.path.exists(q)),None)
    if p:
        for l in op(p):
            try: m=json.loads(l)
            except ValueError: continue
            if 'payload_b64' in m: yield m['header'],json.loads(base64.b64decode(m['payload_b64']))
def when(l):
    m=re.match(r'(\d{10}(?:\.\d+)?)[ \t]',l)
    if m: return float(m[1])
    n=re.match(r'(\w{3}) +(\d+) (\d\d:\d\d:\d\d)',l)
    if n: return D.datetime.strptime(f"{2026 if n[1]=='Dec' else 2027} {n[1]} {n[2]} {n[3]}",'%Y %b %d %H:%M:%S').timestamp()
def count(paths):
    folders,journals=[],[]
    for p in map(os.path.expanduser,paths):
        if os.path.isdir(p):
            for root,_,names in os.walk(p):
                if any(n.startswith(('hearing_turn.jsonl','hearing_line.jsonl','relay_near.jsonl')) for n in names): folders.append(root)
                journals+=[os.path.join(root,n) for n in names if re.search(r'journal|\.log(\.gz)?$|\.txt(\.gz)?$',n)]
        else: journals.append(p)
    failed,reads,named,asks=[],set(),[],set()
    for p in journals:
        for l in op(p):
            t=when(l)
            if t is None: continue
            if 'pai-hear' in l:
                if "nearer server failed" in l: failed.append(t)
                m=re.search(r"a whole line of [\d.]+ s(, [\w ]+)?: (.*); (\d+) ms in all",l)
                if m:
                    c=re.search(r'connected (\d+) ms',m[2]); asks.add((t,'whole line, ms in all',int(m[3])))
                    if c: asks.add((t,'whole line, ms to connect',int(c[1])))
                    if m[1]: asks.add((t,'whole line not read',None))
                if "the name's piece" in l and 'silent' not in l:
                    m=re.search(r'read in (\d+) ms',l)
                    if m: asks.add((t,'piece failed' if 'the reading failed' in l else 'piece read, ms',None if 'the reading failed' in l else int(m[1])))
            m=re.search(r"the relay's servers:.*listening (near|normal)",l)
            if m: named.append((t,m[1]=='near'))
    for d in folders:
        for h,b in topic(d,'relay_near'):
            t=h['at_unix_ms']/1000; named.append((t,bool(b.get('listening'))))
            if b.get('read_us'): 
                if b['read_us'] not in {r for r,_ in reads}: reads.add((b['read_us'],t))
        end={}
        for h,b in topic(d,'hearing_turn'):
            if b.get('line') and b.get('state')=='pausing': end.setdefault(b['line'],[]).append(b['since_us'])
        seen=set()
        for h,b in topic(d,'hearing_line'):
            if not b.get('final') or not b.get('words') or b['line'] in seen or b['line'] not in end: continue
            seen.add(b['line']); e=[x for x in end[b['line']] if x<=h['at_us']]
            if e: asks.add((h['at_unix_ms']/1000,'last sound to the written line, ms',(h['at_us']-max(e))//1000))
    failed=sorted(set(failed)); named.sort(); anew=sorted(t for _,t in reads)
    def way(t):
        before=[n for at,n in named if at<=t]
        if before and not before[-1]: return 'none'
        f=[x for x in failed if x<t]
        if f:
            back=next((a for a in anew if a>f[-1]),f[-1]+600) if anew else f[-1]+600
            if t<back: return 'far'
        return 'near'
    G=collections.defaultdict(list)
    for t,what,ms in asks:
        h=D.datetime.fromtimestamp(t).strftime('%d %H')
        for k in (h,'all'): G[what,k,way(t)].append(ms)
    return failed,anew,named,G
def told(failed,anew,named,G):
    print('misses of the nearer server',len(failed),'| relay/near read anew, recorded',len(anew),'| times it was named or not',len(named))
    for what in sorted({k[0] for k in G}):
        print('\n'+what,'| hour | way | n | middle | nine in ten')
        for h in sorted({k[1] for k in G if k[0]==what}):
            for w in ('near','far','none'):
                v=G.get((what,h,w))
                if not v: continue
                s=sorted(x for x in v if x is not None)
                print(h,w,len(v),int(st.median(s)) if s else '-',s[min(len(s)-1,int(.9*len(s)))] if s else '-',sep=' | ')
if __name__=='__main__':
    if not sys.argv[1:]: sys.exit(__doc__)
    told(*count(sys.argv[1:]))
