"""Of each line whose words were asked "whose are they?": came the answer before or after its first verdict behind the line's end, and was the line called? Journals of pai-mind."""
import time,re,sys,gzip,collections
L=collections.OrderedDict()
def t(s):
    if ':' not in s: return float(s)
    h,m,x=s.split(':'); return int(h)*3600+int(m)*60+float(x)
for f in sys.argv[1:]:
    op=gzip.open if f.endswith('.gz') else open
    with op(f,'rt',errors='replace') as fh:
        for r in fh:
            if 'line ' not in r: continue
            m=re.search(r'(\d\d:\d\d:\d\d\.\d+|\d{10}\.\d+) .*?line ([0-9a-f]+-line-\d+)[:,]? (.*)',r)
            if not m: continue
            at,l,x=m.groups(); d=L.setdefault((f.split('/')[-2],l),{})
            if 'called by Name' in x: d.setdefault('named',at)
            k=re.search(r'(\d+) words in the line beside others: (.*?) \(asked, (\d+) ms',x)
            if k: d.setdefault('whose',[]).append((at,k[2],int(k[1]),int(k[3])))
            if x.startswith('not called after') or x.startswith('settled') or 'called by' in x and 'settled' in x: d.setdefault('ends',[]).append((at,re.sub(r'after.*?ms','',x)[:40]))
            q=re.search(r'finished: Yes',x)
            if q: d['yes']=at
n=collections.Counter()
for (f,l),d in L.items():
    w=[a for a in d.get('whose',[]) if 'are theirs' in a[1]]
    if not w: n['asked, never told theirs' if d.get('whose') else 'not asked']+=1; continue
    n['told theirs']+=1
    end=d.get('ends') or []
    if end and end[0][0]<w[-1][0] and t(w[-1][0])-t(end[0][0])<3:
        n['told after the line was over']+=1
        lost='not called' in end[-1][1]; n['  and it stayed uncalled']+=lost; n['  … by name before']+=lost and 'named' in d
        print(f,l.split('-line-')[-1],time.strftime('%H:%M:%S',time.localtime(t(w[-1][0]))) if ':' not in w[-1][0] else '','named','named' in d,'theirs',w[-1],'ends',end)
print(dict(n))
