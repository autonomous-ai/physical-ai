# on the lamp: every topic with the programs really connected to it, by process id. Names only, no message.
import subprocess,re,os,json
B=os.environ.get('PAI_BUS_TOOL','pai-bus')   # the bus tool on this lamp
def run(*a,t=8):
    try: return subprocess.run([B]+list(a),capture_output=True,text=True,timeout=t).stdout
    except Exception as e: return ''
def prog(pid):
    try: return os.path.basename(open('/proc/%s/cmdline'%pid,'rb').read().split(b'\0')[0].decode())
    except Exception: return '?'
P={}
out={}
for l in run('topics',t=20).split('\n'):
    t=l.split(' ')[0].strip()
    if not t or t.startswith('('): continue
    p=set();s=set();st=0
    for x in run('info',t).split('\n'):
        if x.startswith('publisher ') and 'pid=' in x:
            pid=re.search(r'pid=(\d+)',x).group(1); P.setdefault(pid,prog(pid)); p.add(P[pid] if P[pid]!='?' else '?:'+x.split()[1]); continue
        if x.startswith('subscriber') and ' stale' in x: st+=1; continue
        m=re.match(r'(publisher|subscriber) ([^\s]+)',x)
        if m and m.group(2)!='none':
            q=re.match(r'(.+?)\.(\d+)(?:\.\d+)?$',m.group(2))
            if q:
                pid=q.group(2); P.setdefault(pid,prog(pid)); (p if m.group(1)=='publisher' else s).add(P[pid]+('' if P[pid]!='?' else ':'+q.group(1)))
    if t.startswith('memory/people/') and t.count('/')==2: t='memory/people/<id>'
    o=out.setdefault(t,{'pub':[],'sub':[],'stale':0}); o['stale']=max(o['stale'],st); o['pub']=sorted(set(o['pub'])|p); o['sub']=sorted(set(o['sub'])|s)
print(json.dumps(out))
