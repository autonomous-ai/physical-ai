"""The callers' sentences of three lists, one a file, by the voices they were played with. Silent: `say -o`."""
import json,gzip,os,subprocess,collections
seen=set(); n=collections.Counter()
for r in('t1231u-among-30','t1231r-asks-21','t1231u-friend24-near'):
    for l in gzip.open(os.path.expanduser(f'~/lamp-camera/{r}/cases.jsonl.gz'),'rt'):
        c=json.loads(l); callers={s['voice'] for s in c['said'] if 'lamp' in s['words'].lower()} if 'among' in r else None
        for s in c['said']:
            if callers is not None and s['voice'] not in callers: continue
            if (s['voice'],s['words']) in seen or len(s['words'].split())<2: continue
            seen.add((s['voice'],s['words'])); f=f"{r.split('-',1)[1]}-{n[r]:03d}.wav"; n[r]+=1
            if not os.path.exists(f): subprocess.run(['say','-v',s['voice'],'-o',f,'--data-format=LEI16@16000','--file-format=WAVE',s['words']],check=True)
print(dict(n))
