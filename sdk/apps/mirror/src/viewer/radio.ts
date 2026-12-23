import type { LiveLamp } from './lamp';
import type { Stage } from './people';

/** What a program puts on `radio/now`: `{"state":"playing","title":…,"url":"https://…"}` plays the episode at `url`
 * through this page's speakers; `{"state":"stopped"}` stops it. */
type Now = { state?: string; title?: string; url?: string };

/** The longest link taken: an episode's play link, never a page's worth of data. */
const MOST_URL = 2048;

/** An https (or this page's own) link, else undefined: a program never makes the page fetch anything else. */
function playable(url: unknown): string | undefined {
  if (typeof url !== 'string' || url.length > MOST_URL) return undefined;
  try {
    const link = new URL(url, window.location.href);
    return link.protocol === 'https:' || link.origin === window.location.origin ? link.href : undefined;
  } catch {
    return undefined;
  }
}

// A radio episode the program plays, heard in the room as the lamp's own sound. An <audio> element streams it
// (a half-hour MP3 is never held decoded) and needs no CORS. It follows the run: paused with it, stopped when it
// ends, and silent while the page's Sound is off.
export function connectRadio({ link }: {
  lamp: LiveLamp;
  link: { subscribe(topic: string, on: (message: unknown) => void): () => void };
}) {
  let audio: HTMLAudioElement | undefined, now: Now | undefined;
  // Free practice (no run started: the person talks to the lamp, a program runs on its own) plays too. Once a run
  // has started, the episode follows it and stops when it ends.
  let running = true, paused = false, ran = false;
  const enabled = () => {
    try { return localStorage.getItem('pg-sound') !== 'off'; } catch { return true; }  // (private window)
  };
  const stop = () => {
    if (!audio) return;
    audio.pause();
    audio.removeAttribute('src');
    audio.load();
    audio = undefined;
  };
  const follow = () => {
    const url = now?.state === 'playing' ? playable(now.url) : undefined;
    if (!url || !running) return stop();
    if (!audio || audio.src !== url) {
      stop();
      audio = new Audio(url);
      audio.preload = 'auto';
    }
    audio.muted = !enabled();
    if (paused) audio.pause();
    else void audio.play().catch(() => {});  // (before the page was pressed: wake() plays it)
  };
  const wake = () => { if (audio?.paused && !paused && running) void audio.play().catch(() => {}); };
  const sound = () => { if (audio) audio.muted = !enabled(); };
  const offs = [
    link.subscribe('sim/stage', message => {
      const stage = message as Stage;
      if (typeof stage?.elapsed_s !== 'number') return;
      if (stage.playing) ran = true;
      const ended = ran && !stage.playing;
      running = !!stage.playing || !ran;
      paused = !!stage.playing && !!stage.paused;
      if (ended) { now = undefined; ran = false; running = true; }
      follow();
    }),
    link.subscribe('radio/now', message => {
      const next = message as Now;
      if (!next?.state) return;
      now = next;
      follow();
    }),
  ];
  window.addEventListener('pg-sound', sound);
  window.addEventListener('pointerdown', wake, true);
  window.addEventListener('keydown', wake, true);
  return () => {
    for (const off of offs) off();
    window.removeEventListener('pg-sound', sound);
    window.removeEventListener('pointerdown', wake, true);
    window.removeEventListener('keydown', wake, true);
    stop();
  };
}
