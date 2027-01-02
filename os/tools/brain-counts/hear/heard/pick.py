"""pick.py: twelve pieces of the AMI meetings by lot, each from another group of people, 8 to 12 minutes, from where a subject begins to where one ends (the corpus' own topics). Left out: every group one of our films came from. -> pieces.json"""
import glob,json,os,random,re
import xml.etree.ElementTree as E
A='/Users/autonomous/harnesses/hear-m2/keep/quietdesk/ann/'; N='{http://nite.sourceforge.net/}'; USED={'IB4011','IB4002','IS1004','EN2005'}; W={}
def words(f):
    if f not in W:
        r=E.parse(A+'words/'+f).getroot(); W[f]=({x.get(N+'id'):i for i,x in enumerate(r)},[(x.get('starttime'),x.get('endtime')) for x in r])
    return W[f]
def span(t):
    s,e=[],[]
    for c in t.iter(N+'child'):
        f,i=c.get('href').split('#'); k=re.findall(r'id\(([^)]*)\)',i); ix,tm=words(f); a,b=ix[k[0]],ix[k[-1]]
        for x,y in tm[a:b+1]:
            if x and y: s.append(float(x)); e.append(float(y))
    return (min(s),max(e)) if s else None
def options(m):
    T=sorted(x for x in(span(t) for t in E.parse(f'{A}topics/{m}.topic.xml').getroot().findall('topic')) if x)
    return [(a[0],b[1]) for i,a in enumerate(T) for b in T[i:] if 480<=b[1]-a[0]<=720]
if __name__=='__main__':
    rnd=random.Random(20270102); G={}
    for f in sorted(glob.glob(A+'topics/*.xml')):
        m=os.path.basename(f).split('.')[0]; g=re.sub(r'[a-z]$','',m)
        if g not in USED: G.setdefault(g,[]).append(m)
    out=[]; g=sorted(G); rnd.shuffle(g)
    for k in g:
        m=rnd.choice(G[k]); o=options(m)
        if o: a,b=rnd.choice(o); out.append(dict(piece=f'{m}-{int(a)//60}',meeting=m,from_s=round(a,2),to_s=round(b+.5,2)))
        if len(out)==12: break
    json.dump(out,open('pieces.json','w'),indent=1)
    for x in out: print(x['piece'],x['from_s'],x['to_s'],round((x['to_s']-x['from_s'])/60,1))
