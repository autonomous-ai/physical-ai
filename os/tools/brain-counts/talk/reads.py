"""How long each thing read before the talk's question took, from pai-mind's own journal: one TSV row for each time it read, no words.
reads.py NAME=JOURNAL.txt …"""
import re,sys
print('\t'.join(('list','line','at','world_ms','time_ms','memory_ms','settings_ms','own_lines_ms','learned_ms')))
for a in sys.argv[1:]:
    n,p=a.split('=',1)
    for l in open(p,errors='replace'):
        m=re.search(r'reads for \S*line-(\d+): (.*)',l)
        if not m: continue
        t=re.search(r'\d\d:\d\d:\d\d\.\d{3}',l); d=dict((k.strip(),v) for k,v in re.findall(r'([a-z ]+?) (\d+) ms',m.group(2)))
        print('\t'.join([n,m.group(1),t.group(0) if t else '']+[d.get(k,'') for k in('world','time','memory','settings','own lines','learned')]))
