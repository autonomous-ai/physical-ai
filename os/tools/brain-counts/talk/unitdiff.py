"""Start options of each program: as it runs on a lamp, against the unit file in a build.
On the lamp: sh units-lamp.sh > units.txt (names and options, no keys). Then, in the repository: python3 -I unitdiff.py HEAD units.txt
Prints only what differs. What we test must start as the version starts by itself."""
import subprocess,sys,re,shlex
H=sys.argv[1]; S=sys.argv[2]
def git(*a): return subprocess.run(['git']+list(a),capture_output=True,text=True).stdout
files={}
for l in git('ls-tree','-r','--name-only',H,'os/deploy').split('\n'):
    b=l.rsplit('/',1)[-1]
    if b.endswith('.service'): files.setdefault(b,[]).append(l)
    if b.endswith('.conf') and '.service.d/' in l: files.setdefault('D:'+l.split('/')[-2][:-2],[]).append(l)
def words(s): return [w for w in re.split(r'\s+',s.strip()) if w]
for l in open(S):
    p=l.rstrip('\n').split('|')
    if len(p)<5 or p[0]!='U': continue
    u,cmd,dr,env=p[1],p[2],p[3],p[4]
    fs=files.get(u) or files.get(re.sub(r'@.*\.service','@.service',u)) or []
    if not fs: print('--',u,'no unit file in the build;',dr); continue
    f=[x for x in fs if 'product' in x] or fs
    t=git('show',f'{H}:{f[0]}')
    t=re.sub(r'\\\n',' ',t)
    ex=[x for x in re.findall(r'^ExecStart=(.*)$',t,re.M) if x.strip()]
    en=dict(x.split('=',1) for x in re.findall(r'^Environment="?([A-Z_0-9]+=[^"\n]*)"?$',t,re.M))
    for d in files.get('D:'+u,[]):
        c=re.sub(r'\\\n',' ',git('show',f'{H}:{d}'))
        e2=[x for x in re.findall(r'^ExecStart=(.*)$',c,re.M) if x.strip()]
        if e2: ex=e2
        for x in re.findall(r'^Environment="?([A-Z_0-9]+=[^"\n]*)"?$',c,re.M): k,v=x.split('=',1); en[k]=v
    A=set(w for w in words(cmd) if w.startswith('--')); B=set(w for w in words(ex[-1] if ex else '') if w.startswith('--'))
    # options with their value
    def opts(s):
        w=words(s); o={}
        for i,x in enumerate(w):
            if x.startswith('--'): o[x]=w[i+1] if i+1<len(w) and not w[i+1].startswith('--') else ''
        return o
    oa,ob=opts(cmd),opts(ex[-1] if ex else '')
    only=[(k,oa[k]) for k in oa if k not in ob]; miss=[(k,ob[k]) for k in ob if k not in oa]
    dif=[(k,ob[k],oa[k]) for k in oa if k in ob and oa[k]!=ob[k] and '%d' not in ob[k] and '/run/credentials' not in oa[k] and 'HOST' not in oa[k] and '$' not in ob[k]]
    ea=dict(x.split('=',1) for x in env.split(';') if '=' in x)
    eo=[(k,v,en.get(k)) for k,v in ea.items() if en.get(k)!=v and '%' not in str(en.get(k))]
    em=[(k,v) for k,v in en.items() if k not in ea and (k.startswith('PAI_') or k.startswith('LAMP')) and not re.search('KEY|TOKEN|SECRET|PASS',k)]
    if only or miss or dif or eo or em: print(u,'\n   only on the lamp:',only,'\n   only in the build:',miss,'\n   other value (build, lamp):',dif,'\n   env on the lamp (value, build):',eo[:12],'\n   env only in the build:',em[:12])
