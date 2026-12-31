// What the robot knows of the moment, by parts, with "unknown" where it can't tell: pai.world of the
// Python library (pai/_world.py), with the same names and the same answers.
import { NotConnected } from "./errors.js";

export const UNKNOWN = "unknown";
// world/state is said at least every second and is good for 3 (its declaration on the robot).
const GOOD_FOR = 3000;
// The robot says its lists of apps at least every 10 s, each good for 30.
const LISTS_GOOD_FOR = 30_000;
// An app's line lasts 10 minutes at most (apps/context's for_ms): once listened to for that long, "no line" is true.
const LINES_MOST = 600_000;
const FIELDS = [
  "people_in_view", "known_in_view", "facing_lamp", "someone_talking", "talking_to", "voices_recent",
  "lamp_last_spoke_ms_ago", "lamp_last_spoke_kind", "conversation_open", "window_left_ms", "tasks_running",
  "privacy", "muted", "quiet_hours", "room", "at_ms", "seq",
];
const GROUPS = ["here", "people", "turn", "touch", "heard", "seen", "air", "hold", "focus", "self"];
const BESIDE = ["news", "zone", "air_unavailable", "watching_s"];
const NONE_WHEN_ABSENT = ["lamp_last_spoke_ms_ago", "lamp_last_spoke_kind", "news", "zone", "air_unavailable"];
// world/state's list of the names whose value only stands in just now: the robot can't tell them.
const CANT_TELL = "unknown";
const clock = () => performance.now();
const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);

/** `world/state` as now() gives it; anything but an object, as a robot that says nothing. */
export function told(state) {
  const now = Object.fromEntries([...FIELDS, ...GROUPS, ...BESIDE, CANT_TELL].map((name) => [name, UNKNOWN]));
  if (!isObject(state)) return now;
  Object.assign(now, structuredClone(state)); // the program may change its own
  for (const field of NONE_WHEN_ABSENT) if (!(field in state)) now[field] = null;
  if (Array.isArray(state[CANT_TELL])) {
    // This robot says what it can't tell, so a group it leaves out is one with nothing in it.
    for (const group of GROUPS) if (!(group in state)) now[group] = group === "people" || group === "hold" ? [] : null;
    for (const name of state[CANT_TELL]) if (typeof name === "string" && name !== CANT_TELL) now[name] = UNKNOWN;
  }
  return now;
}

// What one topic said last and when, listened to from the first use until the connection ends.
class Newest {
  constructor(robot, topic, size, each) {
    this.value = undefined;
    this.at = null;
    this.count = 0;
    this.since = clock();
    this.wakes = new Set();
    // A robot without the topic is no fault: it is waited for, and nothing is said.
    const inbox = robot._attach(topic, size);
    (async () => {
      for (;;) {
        const value = await inbox.take();
        each?.(value);
        this.value = value;
        // When it came, not when it is taken: the first use can meet one that a listener of the program's got long ago.
        this.at = robot._lastAt(topic);
        this.count += 1;
        this.wake();
      }
    })().catch(() => this.wake());
  }

  wake() {
    for (const wake of [...this.wakes]) wake();
  }

  fresh() {
    return this.at !== null && clock() - this.at < GOOD_FOR ? this.value : undefined;
  }

  /** Until something new, the connection's end, or `ms`. */
  changed(ms) {
    return new Promise((resolve) => {
      const done = () => {
        clearTimeout(timer);
        this.wakes.delete(done);
        resolve();
      };
      const timer = setTimeout(done, Math.max(0, Math.min(ms, 2 ** 31 - 1)));
      this.wakes.add(done);
    });
  }
}

const kept = new WeakMap(); // robot -> {state, lines, heard}

function keeps(robot) {
  let own = kept.get(robot);
  if (own === undefined) kept.set(robot, (own = { state: null, lines: null, heard: new Map() }));
  return own;
}

function stateOf(robot) {
  return (keeps(robot).state ??= new Newest(robot, "world/state", 1));
}

function linesOf(robot) {
  const own = keeps(robot);
  return (own.lines ??= new Newest(robot, "apps/context", 100, (said) => {
    if (!isObject(said) || typeof said.app !== "string") return;
    if (typeof said.line === "string" && said.line && said.for_ms > 0) {
      own.heard.set(said.app, { title: String(said.name || said.app), line: said.line, until: clock() + said.for_ms });
    } else own.heard.delete(said.app);
  }));
}

// A list the robot repeats; null when it has none, or stopped saying it while the program listened.
async function listed(robot, topic) {
  const said = await keptValue(robot, topic), came = robot._lastAt(topic);
  return came !== null && clock() - came >= LISTS_GOOD_FOR ? null : structuredClone(said);
}

// A kept topic's value; null, at once, on a robot without the topic.
async function keptValue(robot, topic) {
  return robot._channelOf.has(topic) ? robot.latest(topic) : null;
}

async function field(robot, topic, name) {
  const said = await keptValue(robot, topic);
  return isObject(said) ? said[name] ?? null : UNKNOWN;
}

function appsOf(installed, running) {
  if (!Array.isArray(installed?.apps)) return UNKNOWN;
  const tools = Array.isArray(running?.apps) ? new Map(running.apps.filter(isObject).map((each) => [each.app, each.tools ?? []])) : null;
  return installed.apps.filter(isObject).map((each) => ({
    app: each.app ?? null, title: each.title ?? null, summary: each.summary ?? null,
    tools: tools === null ? UNKNOWN : tools.get(each.app) ?? [],
  }));
}

export function world(connection) {
  const open = () => {
    const robot = connection();
    robot._checkOpen();
    return robot;
  };
  const closed = async () => {
    open();
    return UNKNOWN;
  };
  const parts = {
    async now({ timeout = 1 } = {}) {
      const robot = open();
      const state = stateOf(robot);
      const by = clock() + timeout * 1000;
      while (state.count === 0 && clock() < by && !robot.closed) await state.changed(by - clock());
      robot._checkOpen();
      return told(state.fresh());
    },
    async *listen({ seconds } = {}) {
      const robot = open();
      const state = stateOf(robot);
      const began = clock();
      const until = seconds === undefined ? Infinity : began + seconds * 1000;
      let seen = -1, silent = false;
      for (;;) {
        if (clock() >= until) return;
        if (robot.closed) {
          if (robot._closed === robot._closedHere) return;
          throw robot._closed ?? new NotConnected("the connection closed");
        }
        const value = state.fresh();
        if (value !== undefined && state.count !== seen) {
          seen = state.count;
          silent = false;
          yield told(value);
        } else if (value === undefined && !silent && clock() - began >= GOOD_FOR) {
          silent = true;
          yield told(undefined);
        } else {
          // The next word, or when the last one stops being good.
          const good = silent ? Infinity : (value === undefined ? began : state.at) + GOOD_FOR;
          await state.changed(Math.min(good, until) - clock() + 1);
        }
      }
    },
    async me() {
      const robot = open();
      const [language, zone, voice] = await Promise.all([
        field(robot, "setup/language", "language"), field(robot, "setup/zone", "zone"), field(robot, "setup/voice", "voice"),
      ]);
      return { name: UNKNOWN, character: UNKNOWN, language, zone, voice, has: UNKNOWN };
    },
    async can() {
      const robot = open();
      const [installed, running] = await Promise.all([listed(robot, "apps/installed"), listed(robot, "apps/tools")]);
      return { apps: appsOf(installed, running), skills: UNKNOWN };
    },
    async apps() {
      const robot = open();
      const lines = linesOf(robot), { heard } = keeps(robot), now = clock();
      for (const [app, { until }] of heard) if (until <= now) heard.delete(app);
      const since = robot._listenedSince("apps/context");
      if (!heard.size && (since === null || now - Math.max(since, lines.since) < LINES_MOST)) return UNKNOWN;
      return Object.fromEntries([...heard].map(([app, { title, line, until }]) => [app, { title, line, for_ms: Math.trunc(until - now) }]));
    },
    known: closed,
    today: closed,
    happened: closed,
    async get() {
      const [me, can, known, today, happened, apps, now] = await Promise.all([
        parts.me(), parts.can(), parts.known(), parts.today(), parts.happened(), parts.apps(), parts.now(),
      ]);
      return { me, can, known, today, happened, apps, now };
    },
  };
  return parts;
}
