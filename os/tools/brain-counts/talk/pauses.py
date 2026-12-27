"""How long people pause inside a line before they go on, and how many such pauses each moment of asking would meet.
Times and states only, no words. pauses.py RUN…   (~/lamp-camera/RUN/bus.jsonl, `hearing/turn`)

What is asked at a pause and thrown away because they speak on: asked at 0.20 s of quiet (the ear says "pausing"),
or at 0.46 s, as today, when the words are here."""
import collections, gzip, json, os, sys

AT = (200, 300, 460, 600)
D = os.path.expanduser('~/lamp-camera/')


def rows(run):
    path = D + run + '/bus.jsonl'
    with (gzip.open(path + '.gz', 'rt', errors='replace') if os.path.exists(path + '.gz') else open(path, errors='replace')) as bus:
        for row in bus:
            if '"hearing/turn"' in row[:90]:
                try:
                    yield json.loads(row)
                except ValueError:
                    pass


def pauses(told):
    """Each pause as (its length in ms, whether they went on), by line."""
    since, out = {}, collections.defaultdict(list)
    for row in told:
        turn = row['b'] or {}
        line, state = turn.get('line'), turn.get('state')
        if state == 'pausing':
            since.setdefault(line, turn.get('since_us') or row['at'] - 200_000)
        elif line in since:
            # They went on when that state began, which is said up to 0.1 s later.
            until = turn.get('since_us') if state != 'ended' else None
            out[line].append((((until or row['at']) - since.pop(line)) / 1000, state != 'ended'))
    return out


def told(name, lines):
    # A radio or people talking in one line for minutes would be all there is to see.
    short = {line: these for line, these in lines.items() if len(these) <= 6}
    every = [one for these in short.values() for one in these]
    print(f'{name:14} lines {len(short):4} (left out, over 6 pauses: {len(lines) - len(short)}), pauses {len(every):4}', end='')
    for at in AT:
        met = [went_on for ms, went_on in every if ms >= at]
        print(f' | at {at} ms: asked {len(met):4}, thrown away {sum(met):4}', end='')
    print()


if __name__ == '__main__':
    everything = {}
    for run in sys.argv[1:]:
        lines = pauses(rows(run))
        everything.update({(run, line): these for line, these in lines.items()})
        told(run, lines)
    told('all', everything)
