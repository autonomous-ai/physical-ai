#!/usr/bin/env python3
"""How many short pieces with the name were sent to the reader, and how many came back within the second they have? From `pai-hear`'s journal alone, numbers and no words.
    came_in_time.py JOURNAL…      a text file, plain or gzip, or a list's folder"""
import sys,os,re,gzip,collections,statistics as st
def lines(p):
    if os.path.isdir(p): p=next(q for q in (p+'/journal.txt.gz',p+'/journal.txt') if os.path.exists(q))
    with open(p,'rb') as f: way=gzip.open if f.read(2)==b'\x1f\x8b' else open
    with way(p,'rt',errors='replace') as f: yield from f
if __name__=='__main__':
    print('| | awaited: sent | failed | came, ms, middle and most | on trial, silent: sent | failed | whole lines: the nearer server too late |\n|---|---:|---:|---|---:|---:|---:|')
    for p in sys.argv[1:]:
        C=collections.Counter(); ms=[]; seen=set()
        for l in lines(p):
            if 'nearer server failed' in l: C['near']+=1
            if "the name's piece" not in l or l in seen: continue
            seen.add(l); way='silent' if 'piece, silent' in l else 'acting'; m=re.search(r'read in (\d+) ms',l); bad='the reading failed' in l
            if bad or m: C[way]+=1; C[way,'bad']+=bad
            if m and not bad and way=='acting': ms.append(int(m[1]))
        print(f"| {os.path.basename(p.rstrip('/'))} | {C['acting']} | {C['acting','bad']} | {f'{st.median(ms):.0f} · {max(ms)}' if ms else '-'} | {C['silent']} | {C['silent','bad']} | {C['near']} |")
