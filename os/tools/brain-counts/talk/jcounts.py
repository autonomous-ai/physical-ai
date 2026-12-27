"""What the mind tried again in these lists, from its own journal: counts only."""
import re,glob,collections,sys,os
def T(l):
    m=re.search(r'(\d\d):(\d\d):(\d\d\.\d+)',l); return int(m.group(1))*3600+int(m.group(2))*60+float(m.group(3)) if m else None
C=collections.Counter(); pause=collections.Counter(); secs=0
for f in sorted(glob.glob(os.path.expanduser('~/lamp-tools/journals/[ac][12]-*mind.txt'))):
    ts=[]
    for l in open(f,errors='replace'):
        t=T(l); 
        if t: ts.append(t)
        for k,p in (('small asks (no functions)',r'an ask: told \d+ bytes, functions 0'),('whole-talk asks',r'an ask: told \d+ bytes, functions [1-9]'),
                    ('its remark: left unsaid, said before','it has brought this up before.*left unsaid'),('its remark: said, though said before','it has brought this up before.*it is said'),
                    ("not known: whether said before","whether it brought this up before isn't known"),("not known: whether done already","whether it is done already isn't known"),
                    ('a remark wished for','it wishes to bring up'),('model failed','the model failed'),('no answer, next model','gave no answer')):
            if re.search(p,l): C[k]+=1
        m=re.search(r'told (\d+) bytes, functions 0',l)
        if m: C['ask of '+m.group(1)+' bytes']+=1
        m=re.search(r'(line-\d+), quiet for (\d+) ms, finished: (\w+)',l)
        if m: pause[(f,m.group(1))]+=1
    if ts: secs+=max(ts)-min(ts)
print('minutes',round(secs/60)); 
for k,v in C.most_common(26): print(f'{v:5d}  {k}')
d=collections.Counter(pause.values()); print('times a line was asked "have they finished?":',sorted(d.items()))
