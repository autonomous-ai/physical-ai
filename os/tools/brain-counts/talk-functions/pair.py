"""Today's functions and the shorter ones beside each other: the 100 lines, ROUNDS times each, in turn, neither with run_skill
(it isn't offered on a lamp that has program skills). URL=.. KEY=.. [MODEL=.. EXTRA='{..}'] [SLOT=HHMM-HHMM] python3 -B pair.py OUT ROUNDS
MODEL: another one than our Qwen, with EXTRA for its own fields (its way not to think). OUT goes beside this file.

The bar, written before any run: over all rounds the shorter ones have more right than today's, and not one unasked call more."""
import sys,json,collections; name,R=sys.argv[1],int(sys.argv[2]); sys.argv=['x']
import count,run_lib as L
SET={k:json.load(open(L.H/f'{k}8.json')) for k in('today','short')}
SOFT=["Softer.","A touch softer, please.","Softer, please, that's too bright.","Speak softer, please.","A bit softer, you're loud."]
def rows():
    for n in range(R):
        for i,c in enumerate(count.A):
            for k in (('today','short') if (i+n)%2 else ('short','today')): yield dict(part='all',n=n,i=i,set=k,line=c[0]),count.body(c,SET[k])
    for n in range(3):
        for i,l in enumerate(SOFT): yield dict(part='soft',n=n,i=i,set='short',line=l),count.body((l,[],''),SET['short'])
if __name__=='__main__':
    out=open(L.H/name,'a'); T=collections.Counter()
    for row,a in L.each(rows()):
        m=a['choices'][0]['message']; row.update(said=m.get('content'),calls=[(c['function']['name'],c['function']['arguments']) for c in m.get('tool_calls') or []])
        if row['part']=='all': ok,o,_=count.judge(count.A[row['i']],m); row.update(right=ok,unasked=o); T[row['set'],row['n'],'right']+=ok; T[row['set'],row['n'],'unasked']+=o; print(*([] if ok and not o else [('UNASKED' if o else 'wrong'),row['set'],row['n']+1,row['line'],row['calls'],(row['said'] or '')[:90]]),flush=True) if o or not ok else None
        else: print(row['line'],row['calls'],(row['said'] or '')[:80])
        out.write(json.dumps(row,ensure_ascii=False)+'\n'); out.flush()
    for k in ('today','short'):
        print(k,*(f"round {n+1}: {T[k,n,'right']} right, {T[k,n,'unasked']} unasked;" for n in range(R)))
    print(dict(L.USED))
