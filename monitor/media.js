// media.js: the lamp's raw senses for the debugger's page (the PM's 14:09 on #12464, "Inside the lamp"): what the
// camera sees, with the faces drawn on it, and what the microphone hears: the level, the words heard and the lamp's own
// words said, with their times, who and why, the name and stop scores, touch and air.
//
//   Media.mount({camera: el, audio: el})   draws into those elements (either may be left out); each fills its width
//   Media.unmount()                         stops polling and empties them
//
// It reads /media/state.json four times a second and /media/frame.jpg when a new frame came (media.py), so the lamp
// session runs while it is mounted and ends 20 s after unmount. No page chrome: the page around it gives the headings.
(function () {
  "use strict";
  const DB_LO = -90, DB_HI = 0, SPAN_MS = 15000, POLL_MS = 250;
  const LATE_MS = 5000;          // a picture older than this has its age written on it
  const WHY = { name: "its name", window: "the open window", touch: "a touch", computer: "a computer" };
  const COL = { good: "#3fb950", warn: "#d29922", dim: "#8a93a3", text: "#d8dde6", name: "#58a6ff", rise: "#8ab4f8",
                stop: "#f0883e", own: "#a371f7", touch: "#56d4c0", line: "#2a2f3a" };
  const CSS = `
.mx { color: #d8dde6; font: 12px/1.4 ui-monospace, SFMono-Regular, Menlo, monospace; width: 100%; min-width: 0; }
.mx * { box-sizing: border-box; }
.mx .mx-conn { color: #8a93a3; margin-bottom: 4px; }
.mx .mx-conn.bad { color: #f85149; } .mx .mx-conn.live { color: #3fb950; }
.mx .mx-stage { position: relative; width: 100%; aspect-ratio: 4 / 3; background: #000; border-radius: 4px; overflow: hidden; }
.mx .mx-stage canvas, .mx .mx-meter canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
.mx .mx-veil { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; color: #8a93a3;
               text-align: center; padding: 16px; }
.mx .mx-facts, .mx .mx-key { margin-top: 6px; color: #8a93a3; display: flex; flex-wrap: wrap; gap: 4px 12px; }
.mx .mx-facts b { color: #d8dde6; font-weight: 500; }
.mx .mx-faces { margin-top: 6px; } .mx .mx-faces div { padding: 1px 0; }
.mx .mx-dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; margin-right: 6px; }
.mx .mx-meter { position: relative; width: 100%; height: 150px; background: #0b0d11; border-radius: 4px; }
.mx .mx-now { display: flex; gap: 16px; margin: 6px 0; flex-wrap: wrap; }
.mx .mx-big { font-size: 20px; color: #d8dde6; }
.mx .mx-events { max-height: 260px; overflow-y: auto; }
.mx table { width: 100%; border-collapse: collapse; margin-top: 6px; }
.mx th, .mx td { text-align: left; padding: 2px 6px 2px 0; border-bottom: 1px solid #2a2f3a; white-space: nowrap; }
.mx th { color: #8a93a3; font-weight: 500; } .mx td.mx-wide { white-space: normal; }`;

  const dot = c => `<span class="mx-dot" style="background:${c}"></span>`;
  const CAMERA = `
<div class="mx-conn" data-x="conn">…</div>
<div class="mx-stage"><canvas data-x="cam"></canvas><div class="mx-veil" data-x="veil">waiting for the lamp…</div></div>
<div class="mx-facts"><span>frames <b data-x="fps">–</b>/s</span><span>age <b data-x="age">–</b></span>
  <span>size <b data-x="size">–</b></span><span>faces <b data-x="nfaces">–</b></span></div>
<div class="mx-key"><span>${dot(COL.good)}looking at the lamp</span><span>${dot(COL.warn)}facing it</span>
  <span>${dot(COL.dim)}turned away</span><span>· a thick box is speaking</span></div>
<div class="mx-faces" data-x="faces"></div>`;
  const AUDIO = `
<div class="mx-conn" data-x="conn">…</div>
<div class="mx-now"><span>room <span class="mx-big" data-x="db">–</span> dBFS</span>
  <span>floor <span class="mx-big" data-x="floor">–</span></span>
  <span>last name <span class="mx-big" data-x="name">–</span></span>
  <span>last stop <span class="mx-big" data-x="stop">–</span></span></div>
<div class="mx-meter"><canvas data-x="lvl"></canvas></div>
<div class="mx-key"><span>${dot(COL.text)}room level (last 15 s)</span><span>${dot(COL.own)}the lamp's own voice</span>
  <span>${dot(COL.name)}name heard</span><span>${dot(COL.rise)}name rising</span><span>${dot(COL.stop)}stop heard</span>
  <span>${dot(COL.touch)}touch</span><span>│ a line heard</span></div>
<div class="mx-key" data-x="words">the words heard and said show on this computer alone, for at most 10 minutes, and go at once on a forget</div>
<div class="mx-facts" data-x="air"></div>
<div class="mx-events"><table><thead><tr><th>when</th><th>what</th><th>score</th><th class="mx-wide">details</th></tr></thead>
  <tbody data-x="events"></tbody></table></div>`;

  let cam = null, aud = null, st = null, img = null, lastSeq = 0, fetching = false, frameTimes = [];
  let timer = null, raf = null, mounted = false;

  function parts(el, html) {
    el.classList.add("mx");
    el.innerHTML = html;
    const out = { el };
    for (const x of el.querySelectorAll("[data-x]")) out[x.dataset.x] = x;
    return out;
  }
  function hms(t) {
    const d = new Date(t);
    return d.toTimeString().slice(0, 8) + "." + String(d.getMilliseconds()).padStart(3, "0");
  }
  function connText(c) {
    if (!c) return ["…", ""];
    const s = c.state;
    if (s === "live") return ["live", "live"];
    if (s === "locked") return ["the lamp is in use (lamp-lock): waiting", "bad"];
    if (s === "down") return ["down: " + (c.error || "?"), "bad"];
    if (s === "none") return [c.error || "no lamp", "bad"];
    return [s, ""];
  }
  function faceColour(f) { return f.looking ? COL.good : f.facing ? COL.warn : COL.dim; }
  function fit(canvas) {
    const r = canvas.getBoundingClientRect(), k = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.round(r.width * k)), h = Math.max(1, Math.round(r.height * k));
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
    return [w, h, k];
  }

  // -- camera -------------------------------------------------------------------------------------------------
  function drawCamera() {
    if (!cam) return;
    const [w, h, k] = fit(cam.cam), g = cam.cam.getContext("2d");
    g.clearRect(0, 0, w, h);
    const fr = st && st.frame, live = st && st.conn && st.conn.state === "live";
    let veil = "";
    if (!st) veil = "waiting for the lamp…";
    else if (!live) veil = connText(st.conn)[0];
    else if (st.cam === false) veil = "the camera is shut (muted, privacy, or the eyes are off): nothing is sent";
    else if (!fr || !img) veil = "the camera is open: waiting for its first picture";
    cam.veil.textContent = veil;
    cam.veil.style.display = veil ? "flex" : "none";
    if (veil) return;
    const iw = img.naturalWidth || fr.w || 4, ih = img.naturalHeight || fr.h || 3;
    const s = Math.min(w / iw, h / ih), dw = iw * s, dh = ih * s, ox = (w - dw) / 2, oy = (h - dh) / 2;
    g.drawImage(img, ox, oy, dw, dh);
    const late = st.now - fr.t;
    if (late > LATE_MS) {
      const text = "this picture is " + (late / 1000).toFixed(0) + " s old: a slow link, or the eyes stopped";
      g.font = (12 * k) + "px ui-monospace, Menlo, monospace"; g.textBaseline = "bottom";
      g.fillStyle = "rgba(0,0,0,.7)"; g.fillRect(0, h - 20 * k, w, 20 * k);
      g.fillStyle = COL.warn; g.fillText(text, 6 * k, h - 4 * k);
    }
    const faces = (st.faces && st.faces.f) || [];
    const stale = st.faces && (!st.faces.fresh || Math.abs(fr.t - st.faces.t) > 1500);
    g.font = (12 * k) + "px ui-monospace, Menlo, monospace";
    g.textBaseline = "bottom";
    for (const f of faces) {
      const [x0, y0, x1, y1] = f.box, col = faceColour(f);
      const x = ox + x0 * dw, y = oy + y0 * dh, bw = (x1 - x0) * dw, bh = (y1 - y0) * dh;
      g.globalAlpha = stale ? 0.45 : 1;
      g.strokeStyle = col;
      g.lineWidth = (f.speaking === "yes" ? 4 : 2) * k;
      g.strokeRect(x, y, bw, bh);
      const label = f.id + (f.looking ? " · looking" : f.facing ? " · facing" : "") + (f.speaking === "yes" ? " · speaking" : "");
      const tw = g.measureText(label).width + 8 * k;
      g.fillStyle = "rgba(0,0,0,.7)";
      g.fillRect(x, Math.max(0, y - 16 * k), tw, 16 * k);
      g.fillStyle = col;
      g.fillText(label, x + 4 * k, Math.max(16 * k, y) - 2 * k);
    }
    g.globalAlpha = 1;
  }
  function cameraFacts() {
    if (!cam) return;
    const now = Date.now();
    frameTimes = frameTimes.filter(t => now - t < 3000);
    cam.fps.textContent = frameTimes.length ? (frameTimes.length / 3).toFixed(1) : "0";
    const fr = st && st.frame;
    cam.age.textContent = fr ? Math.max(0, st.now - fr.t) + " ms" : "–";
    cam.size.textContent = fr && fr.w ? fr.w + "×" + fr.h : "–";
    const faces = (st && st.faces && st.faces.f) || [];
    cam.nfaces.textContent = st && st.faces ? faces.length : "–";
    cam.faces.replaceChildren(...faces.map(f => {
      const d = document.createElement("div");
      d.innerHTML = dot(faceColour(f));
      d.appendChild(document.createTextNode([f.id, "conf " + (f.conf == null ? "?" : f.conf.toFixed(2)),
        f.looking ? "looking" : f.facing ? "facing" : (f.facing === false ? "turned away" : "facing ?"),
        "speaking " + (f.speaking || "?") + (f.speaking_score != null ? " " + f.speaking_score.toFixed(2) : "")].join(" · ")));
      return d;
    }));
  }
  function fetchFrame() {
    const fr = st && st.frame;
    if (cam && !fr) { img = null; lastSeq = 0; }          // shut, or no session: the last picture goes
    if (!cam || fetching || !fr || fr.seq === lastSeq) return;
    fetching = true;
    const want = fr.seq, next = new Image();
    next.onload = () => { if (mounted) { img = next; lastSeq = want; frameTimes.push(Date.now()); } fetching = false; };
    next.onerror = () => { fetching = false; lastSeq = want; };
    next.src = "/media/frame.jpg?s=" + want;
  }

  // -- audio, touch and air -----------------------------------------------------------------------------------
  function drawAudio() {
    if (!aud) return;
    const [w, h, k] = fit(aud.lvl), g = aud.lvl.getContext("2d");
    g.clearRect(0, 0, w, h);
    const now = st ? st.now : Date.now(), x = t => w - (now - t) / SPAN_MS * w;
    const y = db => h - (Math.max(DB_LO, Math.min(DB_HI, db)) - DB_LO) / (DB_HI - DB_LO) * h;
    g.strokeStyle = COL.line; g.lineWidth = 1; g.fillStyle = COL.dim;
    g.font = (10 * k) + "px ui-monospace, Menlo, monospace";
    for (let db = -80; db <= 0; db += 20) {
      g.beginPath(); g.moveTo(0, y(db)); g.lineTo(w, y(db)); g.stroke();
      g.fillText(db + " dB", 4 * k, y(db) - 2 * k);
    }
    for (let s = 5; s < 15; s += 5) {
      g.beginPath(); g.moveTo(x(now - s * 1000), 0); g.lineTo(x(now - s * 1000), h); g.stroke();
      g.fillText("-" + s + " s", x(now - s * 1000) + 3 * k, h - 3 * k);
    }
    if (!st) return;
    for (const e of st.events) {
      if (now - e.t > SPAN_MS) continue;
      const ex = x(e.t);
      if (e.topic === "hearing/line") {
        g.strokeStyle = "rgba(216,221,230,.35)"; g.setLineDash([3 * k, 3 * k]); g.lineWidth = k;
        g.beginPath(); g.moveTo(ex, 0); g.lineTo(ex, h); g.stroke(); g.setLineDash([]);
        continue;
      }
      if (e.topic === "controls/touch") {
        g.fillStyle = COL.touch; g.fillRect(ex - 2 * k, 0, 4 * k, 10 * k);
        continue;
      }
      const sc = e.f && e.f.score;
      if (sc == null) continue;
      g.fillStyle = e.topic === "stop/heard" ? COL.stop : e.topic === "name/rising" ? COL.rise : COL.name;
      g.fillRect(ex - 2 * k, h - sc * h, 4 * k, sc * h);
    }
    g.strokeStyle = "rgba(210,153,34,.7)"; g.lineWidth = k; g.setLineDash([4 * k, 4 * k]);
    g.beginPath();
    let started = false;
    for (const p of st.level) {
      if (p[2] == null) continue;
      if (!started) { g.moveTo(x(p[0]), y(p[2])); started = true; } else g.lineTo(x(p[0]), y(p[2]));
    }
    g.stroke(); g.setLineDash([]);
    const pts = st.level.filter(p => p[1] != null);
    g.lineWidth = 2 * k;
    for (let i = 1; i < pts.length; i++) {
      g.strokeStyle = pts[i][3] ? COL.own : COL.text;
      g.beginPath(); g.moveTo(x(pts[i - 1][0]), y(pts[i - 1][1])); g.lineTo(x(pts[i][0]), y(pts[i][1])); g.stroke();
    }
  }
  function airText(a) {
    if (!a) return ["air: nothing read yet (pai-air off, or no sensor)"];
    const n = (v, d, u) => v == null ? "?" : v.toFixed(d) + u;
    return ["air " + (a.feel || "?").replace("_", " ") + (a.fresh === false ? " (old)" : ""),
      "CO₂ " + (a.co2_ppm == null ? "?" : a.co2_ppm + " ppm"), "PM2.5 " + n(a.pm2_5, 1, " µg/m³"),
      "humidity " + n(a.humidity, 0, "%"), "in the base " + n(a.temperature, 1, " °C")];
  }
  // The hearing/line nearest a heard line's first piece (within 5 s): who said it, and whether it was a call.
  function lineNear(t) {
    let best = null;
    for (const e of st.events) if (e.topic === "hearing/line" && Math.abs(e.t - t) < 5000 && (!best || Math.abs(e.t - t) < Math.abs(best.t - t))) best = e;
    return best && best.f;
  }
  function eventRow(e) {
    const f = e.f || {};
    if (e.topic === "voice/heard" || e.topic === "voice/said") {
      const words = "“" + (f.text || "") + (f.finished ? "”" : "…");
      if (e.topic === "voice/said") return ["the lamp said", "", words];
      const l = lineNear(e.t);
      return ["heard", "", words + (l ? " · " + (l.who != null ? "person " + l.who : "who: not seen") + " · " +
        (l.open ? "called by " + (WHY[l.why] || "?") : "not called") : "")];
    }
    if (e.topic === "hearing/line")
      return ["line heard", "", [f.line || "?", f.final ? "final" : "so far",
        f.open ? "called by " + (WHY[f.why] || "?") : "not called",
        f.who != null ? "who: person " + f.who : "who: not seen"].join(" · ")];
    if (e.topic === "controls/touch")
      return ["touch", "", [f.source || "?", f.gesture || "?", f.pads && f.pads.length ? "pads " + f.pads.join(", ") : "",
        f.position != null ? "at " + f.position.toFixed(2) : "", f.released ? "released" : "held",
        f.enabled === false ? "controls off" : ""].filter(Boolean).join(" · ")];
    const what = { "name/heard": "name heard", "name/rising": "name rising", "stop/heard": "stop heard" }[e.topic] || e.topic;
    return [what, f.score != null ? f.score.toFixed(2) : "?", f.ago_ms != null ? "began " + f.ago_ms + " ms before" : ""];
  }
  function audioFacts() {
    if (!aud || !st) return;
    const last = st.level.length ? st.level[st.level.length - 1] : null;
    const fresh = last && st.now - last[0] < 1000;
    aud.db.textContent = fresh && last[1] != null ? last[1].toFixed(0) : "–";
    aud.floor.textContent = fresh && last[2] != null ? last[2].toFixed(0) : "–";
    const lastOf = topic => { for (let i = st.events.length - 1; i >= 0; i--) if (st.events[i].topic === topic) return st.events[i]; };
    const n = lastOf("name/heard"), s = lastOf("stop/heard");
    aud.name.textContent = n && n.f.score != null ? n.f.score.toFixed(2) : "–";
    aud.stop.textContent = s && s.f.score != null ? s.f.score.toFixed(2) : "–";
    aud.words.textContent = st.words === "not shown"
      ? "the words heard and said are not shown: the lamp's forgets (memory/forgot) can't be heard now"
      : "the words heard and said show on this computer alone, for at most 10 minutes, and go at once on a forget";
    aud.air.replaceChildren(...airText(st.air).map(t => { const sp = document.createElement("span"); sp.textContent = t; return sp; }));
    const rows = [];
    for (let i = st.events.length - 1; i >= 0 && rows.length < 40; i--) {
      const e = st.events[i], [what, score, details] = eventRow(e), tr = document.createElement("tr");
      for (const [text, cls] of [[hms(e.t), ""], [what, ""], [score, ""], [details, "mx-wide"]]) {
        const td = document.createElement("td");
        td.textContent = text;
        if (cls) td.className = cls;
        tr.appendChild(td);
      }
      rows.push(tr);
    }
    if (!rows.length) {
      const tr = document.createElement("tr"), td = document.createElement("td");
      td.colSpan = 4; td.className = "mx-wide"; td.style.color = COL.dim;
      const subs = st.subs || {}, missing = Object.keys(subs).filter(t => subs[t] !== "ok");
      td.textContent = "nothing heard yet" + (missing.length ? " · not listening to " + missing.map(t => t + " (" + subs[t] + ")").join(", ") : "");
      tr.appendChild(td); rows.push(tr);
    }
    aud.events.replaceChildren(...rows);
  }

  // -- the loop -----------------------------------------------------------------------------------------------
  async function poll() {
    if (!mounted) return;
    try {
      const r = await fetch("/media/state.json", { cache: "no-store" });
      if (r.ok) st = await r.json();
    } catch (e) { st = st && Object.assign({}, st, { frame: null, faces: null, events: [], level: [], conn: { state: "down", error: "the dashboard server is not answering" } }); }
    if (!mounted) return;
    if (st) for (const p of [cam, aud]) {
      if (!p) continue;
      const [text, cls] = connText(st.conn);
      p.conn.textContent = text; p.conn.className = "mx-conn " + cls;
    }
    fetchFrame();
    cameraFacts();
    audioFacts();
    timer = setTimeout(poll, POLL_MS);
  }
  function frameLoop() {
    if (!mounted) return;
    drawCamera(); drawAudio();
    raf = requestAnimationFrame(frameLoop);
  }

  function mount(opts) {
    unmount();
    if (!document.getElementById("mx-style")) {
      const s = document.createElement("style");
      s.id = "mx-style"; s.textContent = CSS;
      document.head.appendChild(s);
    }
    cam = opts && opts.camera ? parts(opts.camera, CAMERA) : null;
    aud = opts && opts.audio ? parts(opts.audio, AUDIO) : null;
    mounted = true;
    poll();
    raf = requestAnimationFrame(frameLoop);
  }
  function unmount() {
    mounted = false;
    clearTimeout(timer); timer = null;
    if (raf != null) cancelAnimationFrame(raf);
    raf = null;
    for (const p of [cam, aud]) if (p) { p.el.replaceChildren(); p.el.classList.remove("mx"); }
    cam = aud = st = img = null; lastSeq = 0; fetching = false; frameTimes = [];
  }
  window.Media = { mount, unmount };
})();
