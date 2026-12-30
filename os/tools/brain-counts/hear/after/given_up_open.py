"""given_up_open.py RUN…: lines `pai-call` gave up as not called 60 s after they began, though the ears still said they were open (`hearing/turn`). How long each stood open, whether its last words opened with a greeting and the name, how it was settled. Counts and times, no word."""
import sys, os
from bare_greeting import find, LAMP, T
from lines import messages
for r in sys.argv[1:]:
    B, E, N, V, G = {}, {}, {}, {}, {}
    for at, t, b in messages(find(os.path.expanduser(r.rstrip('/'))), ('hearing/turn', 'call/verdict', 'hearing/line')):
        i = b.get('line')
        if t == 'hearing/turn': B.setdefault(i, at); E[i] = max(E.get(i, 0), at) if b.get('state') != 'ended' else E.get(i, at)
        elif t == 'hearing/line' and b.get('final'): N[i] = bool(LAMP.search((b.get('words') or '')[:18]))
        elif t == 'call/verdict':
            if b.get('settled'): V[i] = b['called']
            elif not b['called'].get('open') and 60000 <= (b.get('waited_ms') or 0) < 60200: G[i] = at
    g = [i for i, at in G.items() if E.get(i, 0) > at]
    print(f"{os.path.basename(r.rstrip('/')):22} lines {len(B):4} | given up while open {len(g)}", [(i[-3:], f"open {(E[i] - B[i]) / 1000:.0f} s", 'name in front' if N.get(i) else 'no name in front', 'called' if (V.get(i) or {}).get('open') else 'not called' if i in V else 'not settled in the record') for i in g])
