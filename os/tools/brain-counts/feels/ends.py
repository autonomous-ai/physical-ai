"""Each time a feeling goes while the lamp's own words sound: whether a new line had begun or a calm was asked for, and whether
the lamp says on.

    python3 -I ends.py LIST...     names of folders in ~/lamp-camera
Asks no model, prints nobody's words.
"""
import json,gzip,os,glob,collections,sys
from concurrent.futures import ProcessPoolExecutor
def judged(v):
    en=((v.get('happened') or {}).get('entries')) or []
    for e in reversed(en):
        if e.get('judged') is not None:
            j=e['judged']; h=[o.get('heard') for o in en if o.get('ref')==e.get('ref') and o.get('heard') is not None]
            if not h: continue
            ln=h[-1]
        elif e.get('heard') is not None:
            ln=e['heard']; j=ln.get('called')
            if j is None: continue
        else: continue
        if ln.get('words') is None: continue
        return j.get('open')
def call(v):
    s=v.get('signals') or {}; t=s.get('turn'); vd=s.get('verdict')
    may=t is not None and t.get('state') not in ('ended','goes_on') if t else False
    said=t['line'] if may else None; out=None
    if vd:
        c=vd.get('called') or {}
        another=t is not None and t['line']!=vd.get('line')
        being=said is not None and said==vd.get('line') or another and not vd.get('settled')
        if being and (vd.get('seems_for_it') or c.get('open') and c.get('why')!='window'): out=vd.get('line')
    of=(v.get('turn') or {}).get('of_a_talk') and judged(v) is not False
    return out or (said if of else None)
def forit(v):
    l=(v.get('focus') or {}).get('line')
    if not l: return None
    vd=(v.get('signals') or {}).get('verdict') or {}
    if vd.get('line')==l and (vd.get('called') or {}).get('open') or judged(v) is True: return l
def go(d):
    p=(glob.glob(d+'/bus.jsonl')+glob.glob(d+'/bus.jsonl.gz'))[0]; op=gzip.open if p.endswith('.gz') else open
    last=None;lastf=None;line=None;vs=[];asks=[];ends={};cur=None;open_=[];lastrep=None;seen=[];sp=None;C=collections.Counter();st=collections.Counter();C2=collections.Counter();quiet=0;recent=[]
    for l in op(p,'rt',errors='replace'):
        h=l[:56]
        if '"speaker/played"' in h:
            r0=json.loads(l); sp=r0['at']
            if r0['b'].get('of'): ends[r0['b']['of']]=sp; cur=r0['b']['of']
            continue
        if '"act/request"' in h:
            q=json.loads(l)
            if q['b']['action'].get('kind')=='feel': asks.append((q['at'],q['b'].get('from'),q['b']['action'].get('what')))
            continue
        if '"voice/state"' in h:
            v=json.loads(l); x=v['b']; s0=x.get('state'); face='speaking' if s0=='thinking' and x.get('holds') else 'resting' if s0 in('listening','thinking') and x.get('remark') else s0
            vs.append((v['at'],face,x.get('holds'),x.get('remark')))
            if face not in('thinking','speaking'): quiet=v['at']
            continue
        if '"world/state"' not in h: continue
        try: r=json.loads(l)
        except Exception: continue
        b,at=r['b'],r['at']; f=((b.get('self') or {}).get('mood') or {}).get('felt'); k=f and f['kind']
        t=(b.get('signals') or {}).get('turn')
        if t: st[str(t.get('state') or sorted(t))]+=1
        now=call(b) or forit(b)
        if now and now!=line:
            recent.append((at,'back to an older one' if now in seen else 'a new one')); seen.append(now); line=now
        if last and not k and sp and at-sp<150:
            by='call' if call(b) else 'focus' if forit(b) else '-'
            vd=(b.get('signals') or {}).get('verdict') or {}
            fresh=any(a>=at-900 for a,_ in recent)
            until=(lastf or {}).get('until_us'); now_us=b.get('at_us') or b.get('at_ms')
            near=[(w0,x) for a,w0,x in asks if at-900<=a<=at+100]
            open_.append(('new line' if fresh else 'no new line',at,cur,near[-1] if near else None,(lastf or {}).get('by_talk')))
            w=[x for a,x in recent if at-900<=a<=at+300]; C[(w[-1] if w else 'no change of line')+(', and the voice was said to rest within 14 s' if at-quiet<14000 else '')]+=1
        last=k; lastf=f
    for w,at,cur,near,bt in open_:
        left=ends.get(cur,at)-at
        C2[(w,'a calm asked by the '+near[0] if near and near[1]=='calm' else 'another feeling asked' if near else 'nothing asked','says on for more than 1 s' if left>1000 else 'ends within 1 s') if w=='no new line' else (w,'says on for more than 1 s' if left>1000 else 'ends within 1 s')]+=1
    return C2,st
if __name__=='__main__':
    D=[os.path.expanduser('~/lamp-camera/'+x) for x in sys.argv[1:]]
    with ProcessPoolExecutor(5) as x: Q=list(x.map(go,D))
    a=collections.Counter();s=collections.Counter()
    for c,t in Q: a+=c; s+=t
    print(sum(a.values())); [print(v,k) for k,v in a.most_common()]; print(dict(s.most_common(6)))
