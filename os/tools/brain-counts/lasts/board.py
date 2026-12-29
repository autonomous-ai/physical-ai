"""The board over lists: how full its memory and disk are, how warm, and what stood red or yellow. Counts and times."""
import gzip,json,base64,sys,time,glob,collections
lev=collections.Counter()
for f in sys.argv[1:]:
    R=[]
    for L in gzip.open(f+'/lamp/diagnostics.jsonl.gz'):
        d=json.loads(L); h=d.get('header')
        if not h or 'payload_b64' not in d: continue
        try: b=json.loads(base64.b64decode(d['payload_b64']))
        except ValueError: continue
        if b.get('level') not in ('ok',None): lev[h['source'],b.get('name'),b['level']]+=1
        if h['source']=='health' and b.get('name')=='board':
            v={x['key']:x['value'] for x in b['values']}; R.append((h['at_unix_ms'],v))
    if R:
        a,z=R[0],R[-1]; c=lambda t:time.strftime('%H:%M',time.gmtime(t/1000+25200)); g=lambda k:[float(r[1][k]) for r in R]
        print(f.ljust(22),c(a[0]),c(z[0]),'memory %s to %s, most %.3f'%(a[1]['memory_used'],z[1]['memory_used'],max(g('memory_used'))),'| disk free',a[1]['disk_free'],z[1]['disk_free'],'| hottest %.0f'%max(g('hottest_c')),'| up',a[1]['uptime_s'],z[1]['uptime_s'])
print(lev.most_common(12))
