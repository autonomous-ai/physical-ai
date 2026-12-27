"""Lines whose words never came: how long the ear waited after the person's last sound, and which reader. mute.py PATTERN..."""
import json,os,sys,glob,gzip,collections,time
from concurrent.futures import ProcessPoolExecutor
def one(d):
    f=d+'bus.jsonl'; L={}; out=[]; n=0; words={}; said={}; near=[]
    try:
        for l in (open(f,errors='replace') if os.path.exists(f) else gzip.open(f+'.gz','rt',errors='replace')):
            h=l[:60]
            if '"hearing/turn"' in h:
                e=json.loads(l); b=e['b']
                if b.get('state')=='ended': L.setdefault(b['line'],e['at'])
            elif '"hearing/line"' in h:
                e=json.loads(l); b=e['b']; k=b.get('line')
                if b.get('words'): words[k]=b['words']
                if b.get('final') and not b.get('again') and k not in said: said[k]=1; n+=1; s=b.get('sound') or {}; near.append((e['at'],(e['at']-L.get(k,e['at']))/1000,k,bool(b.get('words_unknown')),s.get('for_ms'),s.get('heard_by'),s.get('over_room_db'),bool(words.get(k))))
    except Exception as e: return d.split('/')[-2],0,[]
    return d.split('/')[-2],n,near
if __name__=='__main__':
    D=sorted({d for p in sys.argv[1:] for d in glob.glob(os.path.expanduser(f'~/lamp-camera/{p}/')) if glob.glob(d+'bus.jsonl*')}); T=collections.Counter()
    with ProcessPoolExecutor(6) as e: R=list(e.map(one,D))
    for r,n,v in R:
        T['lines']+=n; u=[x for x in v if x[3]]; late=[x for x in v if x[1]>=5]; T['no words']+=len(u); T['waited 5 s or more']+=len(late); T['of these without words']+=sum(x[3] for x in late); T['of these, speech of 0.8 s or more']+=sum((x[4] or 0)>=800 for x in late)
        if late: print(r,'lines',n,[(time.strftime('%H:%M:%S',time.localtime(x[0]/1000)),round(x[1],1),x[4],x[5],'no words' if x[3] else 'words', 'had some before' if x[7] else '') for x in late])
    print(len(D),'lists',dict(T)); w=sorted(x[1] for _,_,v in R for x in v); print('wait after its end, middle',round(w[len(w)//2],2),'nine in ten',round(w[int(len(w)*.9)],2),'99 of 100',round(w[int(len(w)*.99)],2))
