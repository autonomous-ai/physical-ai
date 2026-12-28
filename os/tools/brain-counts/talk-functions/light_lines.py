"""The shorter functions with `light` in today's text, on the lines about light and "softer", beside today's set.
URL=.. KEY=.. python3 -B light_lines.py OUT  (78 calls; it prints every answer that isn't right)

The bar, written before any run: on these lines at least as many right as today, and "be a candle" right each time."""
import sys,json,collections; name=sys.argv[1]; sys.argv=['x']
import count,run_lib as L
SET={k:json.load(open(L.H/f'{k}8.json')) for k in('today','short')}; own=next(t for t in SET['today'] if t['function']['name']=='light')
SET['mixed']=[own if t['function']['name']=='light' else t for t in SET.pop('short')]
AT=[count.A[i] for i in(8,33,34,35,36,37,39,40)]
V,B=[("set_setting",lambda a:a.get('name')=='volume')],[("light",lambda a:a.get('to')=='dimmer')]
SOFT=[("Softer.",V+B),("A touch softer, please.",V+B),("Too bright, a bit softer.",B),("Speak softer, please.",V),("A bit softer, you're loud.",V)]
def rows():
    for n in range(3):
        for i,c in enumerate(AT+SOFT):
            for k in (('today','mixed') if (i+n)%2 else ('mixed','today')): yield dict(n=n,i=i,set=k,line=c[0]),count.body(c if i<len(AT) else (c[0],[],''),SET[k])
if __name__=='__main__':
    out=open(L.H/name,'a'); T=collections.Counter()
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; calls=[(c['function']['name'],c['function']['arguments']) for c in m.get('tool_calls') or []]
        if row['i']<len(AT): ok,o,_=count.judge(AT[row['i']],m)
        else:
            may=SOFT[row['i']-len(AT)][1]; hit=[any(f==g and t(json.loads(a or '{}')) for g,t in may) for f,a in calls]; ok,o=any(hit),hit.count(False)
        row.update(said=m.get('content'),calls=calls,right=bool(ok),unasked=o); T[row['set'],'right']+=bool(ok); T[row['set'],'unasked']+=o; T[row['set'],'asked']+=1
        if not ok or o: print('UNASKED' if o else 'wrong',row['set'],row['n']+1,row['line'],calls,(row['said'] or '')[:90].replace('\n',' '),flush=True)
        out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
    print({k:{w:T[k,w] for w in('asked','right','unasked')} for k in('today','mixed')},dict(L.USED))
