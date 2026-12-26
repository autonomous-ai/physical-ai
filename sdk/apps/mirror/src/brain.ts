// Brain: one panel that shows why the lamp did what it did, live from the bus (Brain v3 contract 0.1,
// os/docs/brain-v3-contract.md). It reads six topics and keeps nothing of them past this page:
//   world/state        `self` (what it is doing, its last acts, mood, needs, posture, what waits), `here` (whether someone is there) and `turn`
//                      (the line they are saying); `open` only from a lamp before contract 0.35
//   skills/impulses    what the lamp would start by itself, held until the choice lets it through
//   act/turns          what became of each asked act: given, waiting or passed over, its kind and who asked
//   policy/decisions   the same turn as an impulse's verdict, until 10 January 2027; from an older lamp, the choice's own
//   mind/decision      what the mind decided to do or keep quiet about, with its reason
//   act/progress       how each act went (did, dropped, failed, cut), from its last word: that it waits or started isn't shown
// No topic here carries a person's words or a name, so neither does this panel. Times on the bus are the
// host's monotonic clock and mean nothing to a page, so every age here is counted from when this page heard it.

export const BRAIN_TOPICS = ['world/state', 'skills/impulses', 'act/turns', 'policy/decisions', 'mind/decision', 'act/progress'] as const;

/** How long a kept topic may stay quiet before the page stops showing it as current: the impulses are renewed
 *  each second while any is true (and not said at all when none is), the world view each second. */
export const IMPULSES_STALE_MS = 3000;
export const WORLD_STALE_MS = 5000;
/** The longest trace kept, newest first. */
export const TRACE_LONGEST = 40;

type Obj = Record<string, unknown>;
const obj = (value: unknown): Obj | undefined => (value && typeof value === 'object' && !Array.isArray(value) ? value as Obj : undefined);
const list = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);
const text = (value: unknown): string | undefined => (typeof value === 'string' && value ? value : undefined);
const scalar = (value: unknown): string | undefined => (typeof value === 'string' && value ? value : typeof value === 'number' || typeof value === 'boolean' ? String(value) : undefined);
const num = (value: unknown): number | undefined => (typeof value === 'number' && Number.isFinite(value) ? value : undefined);

export type Self = {
  posture?: string; share?: number; doing: string[]; mood: [string, string][]; needs: [string, string][];
  health?: string; waiting: string[]; last: LastAct[];
};
export type LastAct = { ask: string; cause?: string; act: string; outcome: string; why?: string };
export type Held = { current: boolean; id: string; skill: string; kind: string; words: boolean; plain: boolean; heldMs: number; facts: string };
export type Entry = {
  at: number; kind: 'decision' | 'mind' | 'outcome'; label: string; verdict: string; why?: string;
  /** The ask or impulse this is about: an outcome whose `cause` names it is joined here. */
  ref?: string; cause?: string; followed: string[];
};
export type View = {
  world: { heard: boolean; stale: boolean; open?: string; here?: boolean; turn?: string; holds: string[]; self?: Self; grown: boolean };
  held: Held[];
  /** Whether any impulse message was ever heard (a lamp whose loop does not publish them says so). */
  impulsesHeard: boolean;
  trace: Entry[];
};

const pct = (value: unknown) => { const n = num(value); return n === undefined ? undefined : Math.round(n <= 1 ? n * 100 : n) + '%'; };
const plainFacts = (value: unknown) => Object.entries(obj(value) ?? {})
  .filter(([, v]) => typeof v === 'number' || typeof v === 'boolean' || typeof v === 'string')
  .map(([k, v]) => k + ' ' + v).join(', ');

function readSelf(raw: unknown): Self | undefined {
  const self = obj(raw);
  if (!self) return undefined;
  const mood = obj(self.mood) ?? {};
  const needs = obj(self.needs) ?? {};
  const posture = obj(self.posture) ?? {};
  const share = num(posture.share);
  return {
    posture: text(posture.stand),
    share: share === undefined ? undefined : Math.round(share),
    doing: list(self.doing).map(item => text(item) ?? text(obj(item)?.act) ?? '').filter(Boolean),
    // `felt` never leaves the lamp (os/crates/msgs FIELDS_STAY_ON_THE_LAMP): not shown even if a build sends it.
    mood: (['awake', 'energy', 'warmth'] as const).flatMap((key): [string, string][] => {
      const value = mood[key];
      const shown = typeof value === 'boolean' ? (value ? 'yes' : 'no') : pct(value);
      return shown === undefined ? [] : [[key, shown]];
    }),
    needs: (['company', 'rest', 'curiosity'] as const).flatMap((key): [string, string][] => {
      const shown = pct(needs[key]);
      return shown === undefined ? [] : [[key, shown]];
    }),
    health: text(self.health),
    waiting: list(self.waiting).map(item => text(obj(item)?.kind)).filter((kind): kind is string => !!kind),
    last: list(self.last).flatMap((item): LastAct[] => {
      const row = obj(item);
      const ask = text(row?.ask), act = text(row?.act), outcome = text(row?.outcome);
      return row && ask && act && outcome ? [{ ask, cause: text(row.cause), act, outcome, why: text(row.why) }] : [];
    }).slice(0, 8),
  };
}

/** An entry as kept: which of the two topics that tell one turn it has heard from. */
type Row = Entry & { turned?: boolean; decided?: boolean };
/** `act/turns`' turns in `policy/decisions`' words, as pai-act itself says them there. */
const VERDICTS = new Map([['given', 'go'], ['follows', 'wait'], ['waits', 'wait'], ['passed', 'dropped']]);

/** How an act went, by its last word on `act/progress`; none while it waits or goes on (`pai_msgs::ActProgress::end`). */
const went = (body: Obj): string | undefined => {
  if (body.status === 'done') return 'did';
  if (body.status === 'failed') return 'failed';
  return body.status === 'stopped' ? (body.began === false ? 'dropped' : 'cut') : undefined;
};
/** Who does each kind of act. */
const DOERS = new Map([['speech', 'voice'], ['move', 'body'], ['light', 'light'], ['timer', 'schedule'], ['setting', 'actions'],
  ['skill', 'skills'], ['work', 'tasks']]);

/** The panel's memory: feed it the six topics, ask it for a view. `now` is the page's clock in ms. */
export class BrainModel {
  private world?: { at: number; message: Obj };
  private impulses?: { at: number; seen: Map<string, number>; message: Obj };
  private entries: Row[] = [];
  private firstSeen = new Map<string, number>();

  private readonly now: () => number;

  constructor(now: () => number = Date.now) { this.now = now; }

  hear(topic: string, message: unknown): void {
    const body = obj(message);
    if (!body) return;
    const at = this.now();
    if (topic === 'world/state') this.world = { at, message: body };
    else if (topic === 'skills/impulses') this.takeImpulses(body, at);
    else if (topic === 'act/turns') this.takeTurn(body, at);
    else if (topic === 'policy/decisions') this.takeDecision(body, at);
    else if (topic === 'mind/decision') this.takeMind(body, at);
    else if (topic === 'act/progress') this.takeEnd(body, at);
  }

  private takeImpulses(body: Obj, at: number) {
    const now = new Set(list(body.impulses).map(item => text(obj(item)?.id)).filter((id): id is string => !!id));
    for (const id of [...this.firstSeen.keys()]) if (!now.has(id)) this.firstSeen.delete(id);
    for (const id of now) if (!this.firstSeen.has(id)) this.firstSeen.set(id, at);
    this.impulses = { at, seen: new Map(this.firstSeen), message: body };
  }

  private push(entry: Omit<Row, 'followed'>) {
    // An outcome is told under the decision on its own ask, or else the one its cause names.
    if (entry.kind === 'outcome') {
      const named = (id?: string) => id ? this.entries.find(e => e.kind !== 'outcome' && e.ref === id) : undefined;
      const parent = named(entry.ref) ?? named(entry.cause);
      if (parent) { parent.followed.push(entry.label + ' ' + entry.verdict + (entry.why ? ' (' + entry.why + ')' : '')); return; }
    }
    this.entries.unshift({ ...entry, followed: [] });
    if (this.entries.length > TRACE_LONGEST) this.entries.length = TRACE_LONGEST;
  }

  private takeTurn(body: Obj, at: number) {
    const id = text(body.id), verdict = VERDICTS.get(text(body.turn) ?? '');
    if (!id || !verdict) return;
    const kind = text(body.kind) ?? 'act', from = text(body.from);
    const label = kind + (from ? ', asked by ' + from : '');
    // The two topics arrive in either order: the oldest record of this act still without its turn is this one.
    const told = this.entries.findLast(e => e.kind === 'decision' && e.ref === id && e.verdict === verdict && !e.turned);
    if (told) {
      const bare = 'impulse ' + id;  // a skill's name, where one was known, says more: kept
      if (told.label.startsWith(bare)) told.label = label + told.label.slice(bare.length);
      told.turned = true;
      return;
    }
    this.push({ at, kind: 'decision', ref: id, verdict, label, why: text(body.why) ?? text(body.turn), turned: true });
  }

  private takeDecision(body: Obj, at: number) {
    const impulse = text(body.impulse), verdict = text(body.verdict);
    if (impulse && verdict) {  // the contract's shape (brain-v3-contract.md, policy/decisions)
      const to = text(body.to), opening = text(body.opening);
      const more = (to ? ' → ' + to : '') + (opening ? ' · opening ' + opening : '');
      const turn = this.entries.findLast(e => e.ref === impulse && e.verdict === verdict && e.turned && !e.decided);
      if (turn) { turn.label += more; turn.decided = true; return; }
      this.push({ at, kind: 'decision', ref: impulse, verdict, label: this.skillOf(impulse) + more, why: text(body.why), decided: true });
      return;
    }
    // Today's shape of the same topic (pai_msgs/Decision v1): what it was about, what it chose, how sure.
    const about = text(body.about);
    const choice = scalar(body.choice);
    if (!about || choice === undefined) return;
    const probability = num(body.probability), by = text(body.by);
    this.push({ at, kind: 'decision', ref: about, verdict: choice, label: about + (body.shadow === true ? ' · shadow' : ''),
      why: [probability === undefined ? undefined : 'p ' + Math.round(probability * 100) + '%', by ? 'by ' + by : undefined].filter(Boolean).join(', ') || undefined });
  }

  private takeMind(body: Obj, at: number) {
    const id = text(body.id);
    if (!id) return;
    const acts = list(body.acts).map(item => { const a = obj(item); return [text(a?.actor), text(a?.verb), text(a?.setting)].filter(Boolean).join(' '); }).filter(Boolean);
    const quiet = text(body.quiet);
    const said = body.said === true;
    this.push({ at, kind: 'mind', ref: id, verdict: quiet ? 'quiet' : said ? 'said' : acts.length ? 'did' : 'decided',
      label: 'mind, for a ' + (text(body.cause) ?? 'cause') + (acts.length ? ': ' + acts.join('; ') : ''), why: quiet });
  }

  private takeEnd(body: Obj, at: number) {
    const what = text(body.what), outcome = went(body);
    if (!what || !outcome) return;
    const by = text(body.by);
    const took = num(body.took_ms);
    const entry = { at, kind: 'outcome' as const, ref: text(body.id), cause: text(body.cause), verdict: outcome,
      label: (DOERS.get(text(body.kind) ?? '') ?? 'actor') + ' ' + what + (took !== undefined ? ' · ' + Math.round(took) + ' ms' : ''),
      why: [text(body.why), by ? 'by ' + by : undefined].filter(Boolean).join(', ') || undefined };
    this.push(entry);
  }

  private skillOf(impulse: string): string {
    const held = list(this.impulses?.message.impulses).map(obj).find(item => text(item?.id) === impulse);
    return text(held?.skill) ?? 'impulse ' + impulse;
  }

  view(): View {
    const now = this.now();
    const world = this.world;
    const here = obj(world?.message.here)?.someone;
    const stale = !!world && now - world.at > WORLD_STALE_MS;
    // A kept topic that goes quiet is not forgotten: its last word is shown as the last one, not as current.
    const impulses = this.impulses;
    const current = !!impulses && now - impulses.at <= IMPULSES_STALE_MS;
    return {
      world: {
        heard: !!world, stale,
        open: text(world?.message.open),
        here: typeof here === 'boolean' ? here : undefined,
        turn: text(obj(world?.message.turn)?.state),
        holds: list(world?.message.hold).map(item => { const h = obj(item); return [text(h?.scope), text(h?.why)].filter(Boolean).join(': '); }).filter(Boolean),
        self: readSelf(world?.message.self),
        // Today's world view has neither: the panel says this lamp's does not carry them yet.
        grown: !!world && (obj(world.message.self) !== undefined || here !== undefined || text(world.message.open) !== undefined),
      },
      impulsesHeard: !!impulses,
      held: list(impulses?.message.impulses).flatMap((item): Held[] => {
        const row = obj(item);
        const id = text(row?.id), skill = text(row?.skill);
        if (!row || !id || !skill) return [];
        return [{ current, id, skill, kind: text(row.kind) ?? 'own', words: row.words === true, plain: row.plain === true || text(row.plain) !== undefined,
          heldMs: Math.max(0, now - (impulses!.seen.get(id) ?? impulses!.at)), facts: plainFacts(row.facts) }];
      }),
      trace: this.entries.map(({ turned: _turned, decided: _decided, ...entry }) => ({ ...entry, followed: [...entry.followed] })),
    };
  }
}

export const seconds = (ms: number) => ms < 1000 ? '<1 s' : ms < 60_000 ? Math.floor(ms / 1000) + ' s' : Math.floor(ms / 60_000) + ' min';

const make = (tag: string, className = '', words = '') => {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (words) node.textContent = words;
  return node;
};

/** Draws a view into `root`, replacing what was there. Only text nodes are made, never markup from a topic. */
export function renderBrain(root: HTMLElement, view: View): void {
  const { world, held, trace } = view;
  const out: HTMLElement[] = [];
  const self = world.self;
  const head = make('p', 'brain-head');
  head.append(make('span', 'chip', !world.heard ? 'world view not heard yet' : world.stale ? 'world view quiet' : 'world view live'));
  if (world.here !== undefined) head.append(make('span', 'chip', world.here ? 'someone here' : 'nobody here'));
  if (world.turn) head.append(make('span', 'chip', 'their line: ' + world.turn));
  if (world.open) head.append(make('span', 'chip', 'opening: ' + world.open));
  for (const hold of world.holds) head.append(make('span', 'chip brain-hold', 'hold ' + hold));
  out.push(head);
  const rows = (title: string, pairs: [string, string][]) => {
    if (!pairs.length) return;
    const dl = make('dl', 'brain-self');
    dl.append(make('dt', 'brain-title', title), make('dd'));
    for (const [k, v] of pairs) dl.append(make('dt', '', k), make('dd', '', v));
    out.push(dl);
  };
  if (world.heard && !world.grown) out.push(make('p', 'muted', 'Its world view does not hold the lamp itself or who is here on this lamp'));
  if (self) {
    rows('Itself', [
      ...(self.posture ? [['posture', self.posture + (self.share === undefined ? '' : ' ' + self.share + '%')] as [string, string]] : []),
      ['doing', self.doing.join(', ') || 'nothing'],
      ...(self.health ? [['health', self.health] as [string, string]] : []),
      ...(self.waiting.length ? [['waiting', self.waiting.join(', ')] as [string, string]] : []),
      ...self.mood, ...self.needs.map(([k, v]): [string, string] => ['needs ' + k, v]),
    ]);
    if (self.last.length) {
      const ul = make('ul', 'brain-last');
      for (const act of self.last) ul.append(make('li', 'brain-' + act.outcome, act.act + ' ' + act.outcome + (act.why ? ' (' + act.why + ')' : '')));
      out.push(make('h4', 'brain-title', 'Its last acts'), ul);
    }
  }
  const quiet = held.length > 0 && !held[0].current;
  out.push(make('h4', 'brain-title', quiet ? 'Held, last heard (quiet now)' : 'Held now'));
  if (!held.length) out.push(make('p', 'muted', view.impulsesHeard ? 'No impulse is held' : 'Impulses are not on this lamp yet'));
  else {
    const ul = make('ul', 'brain-held');
    for (const item of held) {
      const li = make('li', '', item.skill + ' · ' + item.kind + (item.words ? ' · needs words' : '') + ' · held ' + seconds(item.heldMs));
      if (item.facts) li.append(make('span', 'muted', ' · ' + item.facts));
      if (item.plain) li.append(make('span', 'muted', ' · its skill can say it plainly if the mind is late'));
      ul.append(li);
    }
    out.push(ul);
  }
  out.push(make('h4', 'brain-title', 'Why, newest first'));
  if (!trace.length) out.push(make('p', 'muted', 'No decision or outcome heard yet (a lamp that does not publish them yet shows none)'));
  else {
    const ul = make('ul', 'brain-trace');
    for (const entry of trace) {
      const li = make('li', 'brain-' + entry.kind);
      li.append(make('span', 'chip brain-verdict brain-' + entry.verdict, entry.verdict), make('span', '', ' ' + entry.label));
      if (entry.why) li.append(make('span', 'muted', ' · ' + entry.why));
      for (const after of entry.followed) li.append(make('div', 'muted brain-followed', '→ ' + after));
      ul.append(li);
    }
    out.push(ul);
  }
  root.replaceChildren(...out);
}
