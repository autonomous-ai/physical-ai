"""AudioSet's names, and which of them count as each sound played."""
from pathlib import Path
N = (Path(__file__).resolve().parents[2] / 'crates/ears/src/named_kinds.txt').read_text().splitlines()
PLACE = {494, 520, *range(500, 507)}; ix = {n: i for i, n in enumerate(N)}
few = lambda *w: {i for i, n in enumerate(N) if any(k in n.lower() for k in w)}; own = lambda *n: {ix[x] for x in n}
G = {'music': set(range(132, 277)), 'knock': own('Knock', 'Tap', 'Thump, thud', 'Thunk'), 'door': own('Door', 'Sliding door', 'Slam', 'Cupboard open or close', 'Drawer open or close', 'Squeak', 'Creak'), 'cough': own('Cough', 'Throat clearing', 'Sneeze'), 'laughter': set(range(13, 19)),
     'keys': own('Keys jangling', 'Coin (dropping)', 'Jingle, tinkle'), 'cups': own('Dishes, pots, and pans', 'Cutlery, silverware', 'Chink, clink', 'Glass', 'Clang', 'Ding'), 'alarm': few('alarm', 'siren', 'buzzer', 'beep', 'bleep', 'ringtone', 'telephone', 'bell'),
     'dog': own('Dog', 'Bark', 'Yip', 'Howl', 'Bow-wow', 'Growling', 'Whimper (dog)', 'Domestic animals, pets', 'Animal'), 'speech': set(range(13)), 'typing': own('Typing', 'Typewriter', 'Computer keyboard'), 'steps': own('Walk, footsteps', 'Run')}
