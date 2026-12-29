"""name_true.py LABEL=RUN[,RUN…] …: the ear for its name over played calls: how many sounded 0.6, 0.8 and 0.9 sure, by kind and by voice. The calls and their windows are ear_and_reader.py's."""
import sys, io, contextlib, collections
src = open('ear_and_reader.py').read(); a = "V[(lab if lab in ('quiet','asleep') else 'other', vo)].append((sc >= .9, wr, tk));"; assert a in src
Y = []
with contextlib.redirect_stdout(io.StringIO()): exec(src.replace(a, a + " Y.append((lab, vo, sc, tk));"))
for by in (0, 1):
    for k in dict.fromkeys(y[by] for y in Y):
        q = [y for y in Y if y[by] == k]; print(f'{k:10} {len(q):4} | ' + ' | '.join(f'{sum(y[2] >= s for y in q):4}' for s in (.6, .8, .9)) + f' | taken {sum(y[3] for y in q)}')
q = Y; print(f'all        {len(q):4} | ' + ' | '.join(f'{sum(y[2] >= s for y in q):4}' for s in (.6, .8, .9)) + f' | taken {sum(y[3] for y in q)}')
