# The thinking's own calls of a function (from: thought, kind: call): how many come after a person's request for the same thing
import json,gzip,os,sys,re
V='-v' in sys.argv; runs=[a for a in sys.argv[1:] if not a.startswith('-')]
def op(r,n):
    p=f'{r}/{n}'
    return open(p,errors='replace') if os.path.exists(p) else gzip.open(p+'.gz','rt',errors='replace')
LIGHT=re.compile(r"\b(light|dim|dimmer|darker|brighter|bright|green|blue|red|warm|warmer|colour|color|glow|candle)\b",re.I)
S={'calls':0,'for a wish about the light':0,'the same call again':0,'by itself':0,'talk did it too':0}
for r in runs:
    lines=[]; mine=[]; talk=[]
    for l in op(r,'bus.jsonl'):
        h=l[:70]
        if '"hearing/line"' in h:
            x=json.loads(l); b=x['b']
            if b.get('final') and b.get('words'): lines.append((x['at'],b['words']))
        elif '"act/request"' in h:
            x=json.loads(l); b=x['b']; a=b.get('action')or{}
            if a.get('kind')=='call' and a.get('what')=='light':
                (mine if b.get('from')=='thought' else talk if b.get('from')=='talk' else []).append((x['at'],json.dumps(a.get('args'),sort_keys=True)))
    last=None
    for at,args in mine:
        S['calls']+=1
        w=[(t,s) for t,s in lines if at-20000<=t<=at]
        wish=[(t,s) for t,s in w if LIGHT.search(s)]
        t2=[t for t,_ in talk if abs(t-at)<15000]
        k='for a wish about the light' if wish else 'by itself'
        S[k]+=1
        if wish and t2: S['talk did it too']+=1
        if last and args==last[1] and at-last[0]<20000: S['the same call again']+=1
        if V: print(r,args[:60],k,round((at-wish[-1][0])/1000,1) if wish else '',(wish[-1][1] if wish else (w[-1][1] if w else '-'))[:70],'| talk too' if t2 else '')
        last=(at,args)
print(S)
