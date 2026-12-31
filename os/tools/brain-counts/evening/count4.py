#!/usr/bin/env python3
"""The evening's two lists (soft20, over-talk20), counted from the lamp's own journal and the player's times. No word of anybody is printed.

    journalctl -u pai-name -u pai-mind -o short-unix --since "..." --until "..." > night.txt      # once over each play, on the lamp's side
    python3 count4.py new=night.txt,RUN old=night-old.txt,RUN-OLD [-v]                           # --test: a made night with known faults

The journal stays where it was made. RUN: the player's run folder, or its cases.jsonl[.gz]; taken from it: each case's id and when each line
was said (a "Lamp" in a line marks the call). One argument per ear's play; both lists of one ear: join their cases.jsonl into one file.
Per ear: calls answered within 15 s, two answers to one call, answers when nobody called, over the time played, and which ear heard each call.
A line is the call's if the two overlap; a line began 'after N ms' before its settled verdict. The journal has no side the lamp looked to.
The clocks of the player's times and of the journal must agree.
"""
import sys, os, re, gzip, json, collections

J = dict(
    settled=re.compile(r'pai-call: line (\S+) settled: .* after (\d+) ms'),
    said=re.compile(r'pai-mind: decision (\S+) for (\S+): said true'),
    name=re.compile(r'pai-name: heard its name: score=[\d.]+ began_ms_ago=(\d+)(?: by=(pair|ear))?'),
    rests=re.compile(r'pai-name: the ear hears the name by itself again'),
    hears=re.compile(r'pai-name: the pair hears the name from here on'),
)

def journal(lines):
    begun, said, heard, rest = {}, {}, {'pair': [], 'ear': []}, []
    for l in lines:
        m = re.match(r'\s*(\d{9,}\.\d+)\s', l)
        if not m: continue
        t = float(m[1])
        if x := J['settled'].search(l): begun.setdefault(x[1], (t - int(x[2]) / 1000, t))
        elif x := J['said'].search(l): said.setdefault(x[1], (t, x[2]))
        elif x := J['name'].search(l): heard[x[2] or 'ear'].append(t - int(x[1]) / 1000)
        elif J['rests'].search(l): rest.append([t, 9e12])
        elif J['hears'].search(l) and rest: rest[-1][1] = min(rest[-1][1], t)
    return begun, said, heard, rest

def opened(p):
    if os.path.isdir(p): p = next(p + '/' + n for n in ('cases.jsonl', 'cases.jsonl.gz') if os.path.exists(p + '/' + n))
    return gzip.open(p, 'rt') if p.endswith('.gz') else open(p)

def cases(rows):
    calls, played, unplayed = [], [], 0
    for r in rows:
        if not r.strip(): continue
        c = json.loads(r); S = [s for s in c.get('said') or [] if s.get('from') and s.get('to')]
        q = next((s for s in S if re.search(r'\blamp\b', s['words'], re.I)), None)
        if not q: unplayed += 1; continue
        calls.append((c['id'], q['from'] / 1000, q['to'] / 1000))
        played.append((min(s['from'] for s in S) / 1000, max(s['to'] for s in S) / 1000))
    return calls, played, unplayed

def count(j, calls, played):
    begun, said, heard, rest = j
    rows, used = [], set()
    for i, a, z in calls:
        ans, long_line = [], False
        for d, (t, line) in said.items():
            b = begun.get(line)
            if b and b[0] < z and b[1] > a + 0.3:
                used.add(d); ans.append(t - z); long_line |= b[0] < a - 2
        ans.sort()
        rows.append(dict(id=i, answered=any(x <= 15 for x in ans), late=bool(ans) and ans[0] > 15, two=len(ans) > 1, long=long_line,
                         pair=any(a - 1 <= h <= z + 0.5 for h in heard['pair']), ear=any(a - 1 <= h <= z + 0.5 for h in heard['ear']),
                         rested=any(s <= z and e >= a for s, e in rest)))
    lo, hi = min(p[0] for p in played), max(p[1] for p in played) + 30
    false, unplaced = [], 0
    for d, (t, line) in said.items():
        if d in used or not lo <= t <= hi: continue
        if line in begun: false.append(t)
        else: unplaced += 1
    return rows, false, unplaced, (hi - lo) / 60

def test():
    T = 1000000000
    def case(n, at): return json.dumps({'id': n, 'said': [{'from': (T + at - 5) * 1000, 'to': (T + at - .5) * 1000, 'words': 'the beans came through'}, {'from': (T + at) * 1000, 'to': (T + at + 2) * 1000, 'words': 'Hey Lamp, what is seven times eight?'}]})
    def v(t, line, ms): return f'{T + t:.3f} h pai-mind[1]: pai-call: line {line} settled: called by Name after {ms} ms (best hearing 0.950)'
    def s(t, d, line): return f'{T + t:.3f} h pai-mind[1]: pai-mind: decision {d} for {line}: said true, quiet -'
    def n(t, by): return f'{T + t:.3f} h pai-name[2]: pai-name: heard its name: score=0.950 began_ms_ago=500 {by}'
    log = [n(10.6, 'by=pair'), n(10.9, 'by=ear told=no'), v(13, 'A', 3000), s(14, 'd1', 'A'), s(14.1, 'd1', 'A'),   # answered, once
           v(53, 'B', 3000),                                                                                          # missed
           v(93, 'C', 3000), s(94, 'd2', 'C'), s(95, 'd3', 'C'),                                                      # two answers
           v(133, 'D', 3000), s(155, 'd4', 'D'),                                                                      # late
           v(128, 'E', 3000), s(129, 'd5', 'E'),                                                                      # the others' talk answered
           f'{T + 160:.3f} h pai-name[2]: pai-name: the ear hears the name by itself again', n(172.6, 'by=ear told=yes'), v(176, 'F', 9000), s(177, 'd6', 'F'),   # in a long line, pair resting
           s(171, 'd7', 'nowhere')]
    C, P, u = cases([case('one', 10), case('two', 50), case('three', 90), case('four', 130), case('five', 170)])
    rows, false, unplaced, _ = count(journal(log), C, P)
    got = [(r['answered'], r['late'], r['two'], r['long'], r['pair'], r['ear'], r['rested']) for r in rows]
    want = [(True, False, False, False, True, True, False), (False,) * 7, (True, False, True, False, False, False, False),
            (False, True, False, False, False, False, False), (True, False, False, True, False, True, True)]
    assert got == want, got
    assert len(false) == 1 and unplaced == 1, (false, unplaced)
    print('ok: a miss, a double, a late one, the others\' talk answered, a long line, a rest, and a line with no verdict all told')

def main(argv):
    if argv == ['--test']: return test()
    for a in [x for x in argv if x != '-v']:
        label, rest_ = a.split('=', 1); jp, rp = rest_.split(',', 1)
        calls, played, unplayed = cases(opened(os.path.expanduser(rp)))
        j = journal(open(os.path.expanduser(jp), errors='replace'))
        rows, false, unplaced, minutes = count(j, calls, played)
        N = len(rows); c = lambda k: sum(r[k] for r in rows)
        print(f'{label}: calls played {N} (not played {unplayed}) | answered in 15 s {c("answered")} (later {c("late")})'
              f' | two answers {c("two")} | falsely answered {len(false)} in {minutes:.1f} min played' + (f' (+{unplaced} answers whose line has no verdict)' if unplaced else ''))
        K = collections.defaultdict(list)
        for r in rows: K[r['id'].rsplit('-', 1)[0]].append(r['answered'])
        print('    answered by kind: ' + ', '.join(f'{k} {sum(v)} of {len(v)}' for k, v in sorted(K.items())))
        print(f'    heard: new ear {c("pair")}, today\'s {c("ear")}, both {sum(r["pair"] and r["ear"] for r in rows)}, neither {sum(not r["pair"] and not r["ear"] for r in rows)}; calls while the new ear rested {c("rested")}')
        print(f'    limit: a line that runs on from others\' talk into the call counts as the call\'s; {c("long")} of the answered here began 2 s or more before their call')
        print('    limit: a line is measured to its verdict, the judge\'s time included: others\' talk just before a call, settled 0.3 s or more into it, counts as the call\'s answer, not as a false one')
        if not j[2]['pair']: print('    NO "by=pair" line in this journal: the new ear did not act here, or this program does not say whose; "new ear" is not known, not nought')
        print('    looked to the wrong side: not counted, the journal gives no side')
        if not j[0]: print('    NO settled verdicts in this journal: answered and false answers are NOT counted, not nought')
        if '-v' in argv:
            for r in rows: print('     ', r['id'], ' '.join(k for k, val in r.items() if val is True) or 'nothing')

if __name__ == '__main__': main(sys.argv[1:])
