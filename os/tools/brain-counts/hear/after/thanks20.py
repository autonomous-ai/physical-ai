"""thanks20.py            writes thanks20.json beside itself
thanks20.py [-v] RUN…  reads it: folders with cases.jsonl and bus.jsonl (or .gz). Topics: hearing/line, call/verdict, voice/line, voice/state, world/state
thanks20.py --test
Greetings and thank-yous without its name: ten said to the lamp, ten between two others. By the words alone nobody can tell the two apart, so whatever is built against murmurs may cost these (Builder 4, #13196 8214789281).
 thanks-lamp  whoever has been answered says thanks, three 9 s and two 40 s behind the question     greet-lamp   a voice says hello into a room that has been still for 40 s
 thanks-other one of two thanks the other, half a minute behind the lamp's last word      greet-other  two greet each other, the same
A thanks said before the lamp has begun to answer is named "too early" and left out.
Taken: the LAST settled `call/verdict` of a line in which the clip lay is open (one let go again is not taken), or the lamp answered it. By the words: the kind of the target, never what the lamp said.
Bars, against the same list on the build without the change: to the lamp no fewer taken, to others no more. The build without takes under four of the ten to the lamp: the list says nothing about them. Fewer than eight usable of either: no verdict. Prints ids, times and counts."""
import sys, os, json, gzip, collections, pathlib, tempfile
HERE = pathlib.Path(__file__).resolve().parent
CHAT = [("The lift is stuck again.", "Since when?", "Since this morning, I think."), ("They changed the menu downstairs.", "Is it any good?", "The soup was cold."), ("The bus was late again.", "Mine as well.", "I waited twenty minutes."),
        ("We painted the kitchen at the weekend.", "Which colour?", "A sort of yellow."), ("My brother is moving to Berlin.", "When does he leave?", "In the spring.")]
ASK = ["Hey Lamp, how many legs does a spider have?", "Hey Lamp, what is the capital of Norway?", "Hey Lamp, what is seven times eight?", "Hey Lamp, who painted the Mona Lisa?", "Hey Lamp, what comes after Thursday?"]
TO_LAMP = ["Thank you.", "Thanks.", "Great, thanks.", "Okay, thank you.", "Thanks a lot."]; HELLO = ["Hello?", "Hey.", "Hello.", "Hi.", "Good morning."]
GIVES = ["Here is your coffee.", "I brought your umbrella.", "I kept a seat for you.", "Your parcel is on the shelf.", "I left the door open for you."]; COMES = ["Look who is back.", "There she is.", "Oh, you are early.", "Look, he made it.", "Come in, sit down."]
A, B, C = "Daniel", "Samantha", "Karen"
def plan():
    base = {"row": "It lets others talk, and takes what is meant for it", "max": 60, "quiet": 6, "begin": 6, "rest": True}
    for i in range(5):
        chat = [[0.3, CHAT[i][0]], [1.2, CHAT[i][1]], [1.2, CHAT[i][2]]]; j = (i + 2) % 5; other = [[1.2, x] for x in CHAT[j]]; other[0][0] = 12
        yield dict(base, id=f"thanks-lamp-{i + 1:02}", kind="thanks, to the lamp", want="taken", target=4, say=chat + [[2.0, ASK[i]], [9 if i < 3 else 40, TO_LAMP[i]]], voices=[A, B, A, C, C], **({} if i < 3 else {"max": 90}))
        yield dict(base, id=f"thanks-other-{i + 1:02}", kind="thanks, to somebody else", want="let go", target=5, say=[[0.3, ASK[j]]] + other + [[1.5, GIVES[i]], [0.8, TO_LAMP[i]]], voices=[C, A, B, A, A, B])
        yield dict(base, id=f"greet-lamp-{i + 1:02}", kind="a greeting, to the lamp", want="taken", target=0, say=[[40, HELLO[i]]], voices=[C])
        yield dict(base, id=f"greet-other-{i + 1:02}", kind="a greeting, to somebody else", want="let go", target=5, say=[[0.3, ASK[i]]] + other + [[1.5, COMES[i]], [0.8, HELLO[i]]], voices=[C, A, B, A, A, B])
def opened(d, n): p = os.path.join(d, n); return open(p) if os.path.exists(p) else gzip.open(p + '.gz', 'rt')
def judge(d, msgs=None):
    if msgs is None:
        from bare_greeting import find
        from lines import messages
        msgs = messages(find(d), ('hearing/line', 'call/verdict', 'voice/line', 'voice/state', 'world/state'))
    P = {c['id']: c for c in plan()}; L, V, N, W, spoke, out = {}, {}, {}, [], [], []
    with opened(d, 'cases.jsonl') as f: cases = [c for c in map(json.loads, filter(str.strip, f)) if c.get('id') in P]
    for at, t, b in msgs:
        if t == 'hearing/line':
            x = L.setdefault(b['line'], [at, None, at]); x[2] = at; x[1] = x[1] or (at if b.get('final') else None)
        elif t == 'call/verdict':
            if b.get('settled'): V[b['line']] = (b.get('called') or {}).get('open')
        elif t == 'voice/line':
            if b.get('answers'): N.setdefault(b['answers'], at)
        elif t == 'voice/state':
            if b.get('state') == 'speaking': spoke.append(at)
        else: W.append((at, bool(b.get('conversation_open'))))
    for c in cases:
        p = P[c['id']]; said = c.get('said') or []
        if len(said) <= p['target'] or not all(s.get('from') for s in said): out.append((c['id'], p['kind'], 'void', None, None)); continue
        s = said[p['target']]; a, z = s['from'], s['to']; before = said[p['target'] - 1]['to'] if p['target'] else 0
        near = [l for l, x in L.items() if x[0] < z + 1500 and (x[1] or x[2]) > a + 200]
        # A line that still holds the question to the lamp is taken for that one, and says nothing of the thanks.
        ask = next((k['to'] for k, q in zip(said, p['say']) if q[1].startswith('Hey Lamp')), 0); mixed = any(L[l][0] < ask for l in near) if ask else False
        early = c['id'].startswith('thanks-lamp') and not any(ask <= at <= a for at in spoke)
        op = [l for l in near if V.get(l)]; w = [o for at, o in W if at <= a]; heard = bool(near)
        out.append((c['id'], p['kind'], 'void' if mixed else 'too early' if early else 'not heard' if not heard else 'taken' if op else 'let go', bool(w and w[-1]), any(l in N for l in op)))
    return out
def tell(d, msgs=None, v=False):
    R = judge(d, msgs); n = collections.defaultdict(collections.Counter)
    print(os.path.basename(str(d).rstrip('/')))
    for i, k, got, talk, spoke in R:
        n[k][got] += 1; n[k]['answered aloud'] += bool(spoke); n[k]['a talk was open'] += bool(talk)
        if v: print(f"  {i:16} {got:9} {'talk open' if talk else ''} {'answered' if spoke else ''}")
    for k in sorted(n): print(f"  {k:30} {dict(n[k])}")
    sums = {w: (sum(m['taken'] for k, m in n.items() if ('to the lamp' in k) == (w == 'to the lamp')), sum(m['taken'] + m['let go'] + m['not heard'] for k, m in n.items() if ('to the lamp' in k) == (w == 'to the lamp'))) for w in ('to the lamp', 'to somebody else')}
    print('  ' + ' · '.join(f"{w}: taken {g} of {u} usable{'' if u >= 8 else ', NO VERDICT'}" for w, (g, u) in sums.items())); return sums
def test():
    each = list(plan()); assert len(each) == 20 and len({c['id'] for c in each}) == 20 and all(len(c['say']) == len(c['voices']) and not (c['say'][c['target']][1].lower().count('lamp')) for c in each)
    def played(takes, again=(), count=20, mute=()):
        cases, m, t0 = [], [], 1_798_000_000_000
        for n, c in enumerate(each[:count]):
            at = t0 + n * 90_000; said = []
            for k, (gap, w) in enumerate(c['say']):
                at += int(gap * 1000); said.append({'from': at, 'to': at + 1000, 'words': w}); l = f'{n}-{k}'; at += 1000
                m += [(at - 900, 'hearing/line', {'line': l}), (at + 300, 'hearing/line', {'line': l, 'final': True}), (at + 400, 'call/verdict', {'line': l, 'settled': True, 'called': {'open': w.startswith('Hey Lamp') or k == c['target'] and c['id'] in takes}})]
                if w.startswith('Hey Lamp') and c['id'] not in mute: m.append((at + 1500, 'voice/state', {'state': 'speaking'}))
                if k == c['target'] and c['id'] in again: m.append((at + 2000, 'call/verdict', {'line': l, 'settled': True, 'again': 'had', 'called': {'open': False}}))
            cases.append({'id': c['id'], 'said': said})
        with tempfile.TemporaryDirectory() as d:
            (pathlib.Path(d) / 'cases.jsonl').write_text('\n'.join(map(json.dumps, cases))); return tell(d, sorted(m, key=lambda x: x[0]))
    L = {c['id'] for c in each if c['want'] == 'taken'}
    assert played(L) == {'to the lamp': (10, 10), 'to somebody else': (0, 10)}
    assert played({c['id'] for c in each}) == {'to the lamp': (10, 10), 'to somebody else': (10, 10)}
    assert played(L, again={'greet-lamp-01'})['to the lamp'] == (9, 10) and played(L, count=8)['to the lamp'][1] < 8
    assert played(L, mute={'thanks-lamp-02'})['to the lamp'] == (9, 9)
    assert [c['say'][-1][0] for c in each if c['id'].startswith('thanks-lamp')] == [9, 9, 9, 40, 40]
    print('ok')
if __name__ == '__main__':
    A_ = [x for x in sys.argv[1:] if x != '-v']
    if A_ == ['--test']: test()
    elif A_: [tell(os.path.expanduser(r.rstrip('/')), v='-v' in sys.argv) for r in A_]
    else: (HERE / 'thanks20.json').write_text('[\n' + ',\n'.join(json.dumps(c) for c in plan()) + '\n]\n')
