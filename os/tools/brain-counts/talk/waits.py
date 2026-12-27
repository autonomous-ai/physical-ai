"""One row per answered line of a list: where its seconds went, by the bus and by the mind's own journal. No words.
waits.py RUN…   (journals: ~/lamp-tools/journals/RUN-mind.txt)"""
import sys,re,os,collections
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import steps2
J=os.path.expanduser('~/lamp-tools/journals/')
def journal(run):
    L=collections.defaultdict(lambda: dict(begun='',thrown=[],fin=[],seems=[],first='',end='',models=''))
    try: f=open(J+run+'-mind.txt',errors='replace')
    except OSError: return L
    for l in f:
        m=re.search(r'([0-9a-f]{16}-line-\d+)',l)
        if not m: continue
        d=L[m.group(1)]
        m=re.search(r'begun beside the question, (\d+) ms ago',l)
        if m: d['begun']=m.group(1)
        m=re.search(r'thrown away: (\w+)',l)
        if m: d['thrown'].append(m.group(1))
        m=re.search(r'quiet for (\d+) ms, finished: (\w+) \((\w+)[^,)]*,? ?(\d*)',l)
        if m: d['fin'].append(f'{m.group(1)}:{m.group(2)}:{m.group(4)}')
        m=re.search(r'seems for the lamp: (\w+) \(asked, (\d+) ms\)',l)
        if m: d['seems'].append(m.group(2))
        m=re.search(r'whole; first words (\d+) ms, the end (\d+) ms',l)
        if m:
            d['first'],d['end']=m.group(1),m.group(2)
            d['models']=' '.join(f'{a}-{b}-{c}' for a,b,c in re.findall(r'asked at (\d+) ms, begun at (\d+) ms, done at (\d+) ms',l))
    return L
print('\t'.join('list line by_name closed_s judged_s first_words_s first_sound_s all_s early_begun_ms_before thrown_away finished_asked(quiet:answer:ms) seems_asked_ms first_words_ms end_ms models(asked-begun-done_ms)'.split()))
for run in sys.argv[1:]:
    L=journal(run)
    for a in steps2.answers(run):
        d=L[a['line']]; s=lambda x: '' if x is None else f'{x/1e6:.2f}'
        g=a['given']
        print('\t'.join([run,a['line'].split('-line-')[1],'y' if a['name'] else 'n',s(a['closed']-a['last']),s(a['judged']-a['closed']),s(g-a['judged'] if g else None),s(a['sound']-g if g else None),s(a['sound']-a['last']),d['begun'],','.join(d['thrown']),','.join(d['fin']),','.join(d['seems']),d['first'],d['end'],d['models']]))
