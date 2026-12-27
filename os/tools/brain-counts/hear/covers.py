"""Words::add/covers of words.rs, played with every order of a reader that lags: is it ever 'covering' while a word said before `spoke` is missing?"""
import itertools
def run(msgs,spoke):
    settled=[];open_='';through=0
    for w,f,to in msgs:
        if not f: open_=w
        else:
            open_=''
            if to<=through and w: pass
            else:
                through=max(through,to)
                if w: settled.append(w)
        yield open_=='' and through+.05>=spoke, list(settled)
# speech: a 0-1, b 1-2 (spoke=2.0), quiet after. A result ending at `to` was read from all sound up to `to`.
said=[('a',1.0),('b',2.0)]; bad=set(); n=0
ends=[.5,1.0,1.5,1.94,1.96,2.0,2.3,3.0]
for k in (1,2,3,4):
    for tos in itertools.combinations_with_replacement(ends,k):
        for fin in itertools.product((0,1),repeat=k):
            msgs=[];last=0
            for to,f in zip(tos,fin):
                w=' '.join(x for x,e in said if last<e<=to+.05); msgs.append((w,f,to))
                if f: last=max(last,to+.05 if w else to)
            for cov,s in run(msgs,2.0):
                n+=1
                if cov and ' '.join(s)!='a b': bad.add((tuple(msgs),' '.join(s)))
print(n,'states;','covering with a word missing:',len(bad)); print(*list(bad)[:6],sep='\n')
