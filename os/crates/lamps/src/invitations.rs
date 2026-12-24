//! Invitations between lamps and the plan they agree on: a pure state
//! machine. It reads no clock, socket or bus: the program passes the time in
//! and carries out what comes back. It never says yes, no or stop for the
//! brain; it keeps the books.
//!
//! On the wire, in a message's `data` (lite's shape):
//! `invite {code, actions, version, start}`, `yes {code, late}`,
//! `no {code, why}`, `index {code, who, index}`, `stop {code}`.
//! `start` is wall-clock seconds; on this lamp it becomes a time of the bus's
//! monotonic clock once, so a clock set in the middle moves nothing.

use std::collections::BTreeMap;

use pai_msgs::BodyMoveRequest;
use serde_json::{Value, json};

use crate::link::same_lamp;

/// How long after the ask the lamps start, when the ask names no time.
pub const DEFAULT_IN_MS: u64 = 12_000;
/// The inviter stops taking a yes this long before the start, so the last
/// `index` still arrives in time.
const CLOSE_BEFORE_US: u64 = 1_000_000;
/// Clocks further apart than this can't start together.
const CLOCKS_S: f64 = 0.2;
const FAR_US: u64 = 24 * 3600 * 1_000_000 + 60_000_000;
/// A started plan whose end nobody told is forgotten after this.
const FORGET_US: u64 = 600_000_000;
/// Size limits.
const MOST_LAMPS: usize = 8;
const MOST_OPEN: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Body,
    Light,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub kind: Kind,
    /// A move or dance clip's name, or what the light shows.
    pub what: String,
    pub args: Value,
}

/// The time now, on both clocks.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub mono_us: u64,
    pub wall_s: f64,
    /// Whether the network sets the wall clock.
    pub synced: bool,
}

/// What this lamp has: an action's version, or `None` when it lacks it.
pub trait Catalog {
    fn version(&self, action: &Action) -> Option<String>;
}

/// The moves every body plays by name, and any light. A move's clip isn't
/// compared yet, so lamps of different builds may play it differently.
pub struct Named;

impl Catalog for Named {
    fn version(&self, action: &Action) -> Option<String> {
        let has = match action.kind {
            Kind::Body => BodyMoveRequest::NAMED.contains(&action.what.as_str()),
            Kind::Light => true,
        };
        has.then(|| "1".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Agreed,
    Off,
    Over,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub code: String,
    /// This lamp's invite or join ask, under which its acts start.
    pub ask: Option<String>,
    pub by: String,
    pub with: Vec<String>,
    pub index: usize,
    pub of: usize,
    pub actions: Vec<Action>,
    pub start_us: u64,
    pub state: State,
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    /// A message to send; `to` empty means every lamp.
    Send {
        to: String,
        text: String,
        data: Value,
    },
    /// `lamps/invited`.
    Invited {
        code: String,
        from: String,
        mine: bool,
        actions: Vec<Action>,
        start_us: u64,
        can: bool,
        why_not: Option<&'static str>,
    },
    /// `lamps/plan`, kept.
    Plan(Plan),
    /// A yes to an invitation of this lamp's that takes no more, for the
    /// journal only (no bus topic). The other lamp is told at once, so its
    /// join ends "closed".
    Late { code: String, from: String },
    /// The end of an accepted ask, for its `robot/outcome`: `what` is
    /// `op.code`, `why` and `by` (the other lamp) are codes.
    Ended {
        ask: String,
        what: String,
        did: bool,
        why: Option<String>,
        by: Option<String>,
    },
}

/// An invitation heard, not yet answered with a yes or no.
struct Heard {
    from: String,
    actions: Vec<Action>,
    start_us: u64,
    late: Option<f64>,
    why_not: Option<&'static str>,
}

/// The one plan being made or agreed.
struct Mine {
    code: String,
    by: String,
    /// The invite or join ask here.
    ask: String,
    open: bool,
    /// Name to index, of all who are in.
    row: BTreeMap<String, usize>,
    /// Why lamps said no.
    no: Vec<(String, String)>,
    to: String,
    actions: Vec<Action>,
    start_us: u64,
    /// The inviter takes no more yeses; the joiner has its index.
    settled: bool,
}

impl Mine {
    /// The act by name, `op.code`, of the ask here.
    fn what(&self, me: &str) -> String {
        let op = if self.by == me { "invite" } else { "join" };
        format!("{op}.{}", self.code)
    }
}

pub struct Invitations {
    me: String,
    heard: BTreeMap<String, Heard>,
    mine: Option<Mine>,
    /// This lamp's own codes and until when a yes to one is still answered.
    invited: Vec<(String, u64)>,
}

impl Invitations {
    pub fn new(me: impl Into<String>) -> Self {
        Self {
            me: me.into(),
            heard: BTreeMap::new(),
            mine: None,
            invited: Vec::new(),
        }
    }

    /// `op: invite`. `code` is the caller's fresh random one. An error is the
    /// code the ask is refused with.
    #[allow(clippy::too_many_arguments)]
    pub fn invite(
        &mut self,
        ask: &str,
        code: &str,
        actions: Vec<Action>,
        to: &str,
        in_ms: Option<u64>,
        now: Now,
        have: &dyn Catalog,
    ) -> Result<Vec<Out>, &'static str> {
        if self.mine.is_some() {
            return Err("already_planned");
        }
        if actions.is_empty() || !one_of_each(&actions) {
            return Err("bad_actions");
        }
        let Some(version) = version(&actions, have) else {
            return Err("unknown_action");
        };
        if !now.synced {
            return Err("clock_not_set");
        }
        let in_us = in_ms.unwrap_or(DEFAULT_IN_MS).saturating_mul(1000);
        if in_us <= CLOSE_BEFORE_US || in_us > FAR_US {
            return Err("bad_time");
        }
        let start_s = now.wall_s + in_us as f64 / 1e6;
        self.invited.retain(|(_, until)| *until > now.mono_us);
        if self.invited.len() >= MOST_OPEN {
            self.invited.remove(0);
        }
        self.invited
            .push((code.into(), now.mono_us + in_us + FORGET_US));
        let data = json!({"act": "invite", "code": code, "actions": to_wire(&actions),
            "version": version, "start": start_s});
        self.mine = Some(Mine {
            code: code.into(),
            by: self.me.clone(),
            ask: ask.into(),
            open: true,
            row: BTreeMap::from([(self.me.clone(), 0)]),
            no: Vec::new(),
            to: to.into(),
            actions,
            start_us: now.mono_us + in_us,
            settled: false,
        });
        Ok(vec![send(to, "Who joins me?", data)])
    }

    /// `op: join`.
    pub fn join(&mut self, ask: &str, code: &str, now: Now) -> Result<Vec<Out>, &'static str> {
        if self.mine.is_some() {
            return Err("already_planned");
        }
        let h = self.heard.get(code).ok_or("no_invitation")?;
        if let Some(why) = h.why_not {
            return Err(why);
        }
        if h.start_us <= now.mono_us + CLOSE_BEFORE_US {
            return Err("too_late");
        }
        let h = self.heard.remove(code).ok_or("no_invitation")?;
        let out = send(
            &h.from,
            "I'm in!",
            json!({"act": "yes", "code": code, "late": h.late}),
        );
        self.mine = Some(Mine {
            code: code.into(),
            by: h.from.clone(),
            ask: ask.into(),
            open: true,
            row: BTreeMap::from([(h.from, 0)]),
            no: Vec::new(),
            to: String::new(),
            actions: h.actions,
            start_us: h.start_us,
            settled: false,
        });
        Ok(vec![out])
    }

    /// `op: decline`; the ask is done at once.
    pub fn decline(&mut self, ask: &str, code: &str, why: &str) -> Result<Vec<Out>, &'static str> {
        let h = self.heard.remove(code).ok_or("no_invitation")?;
        let data = json!({"act": "no", "code": code, "why": clean(why, 100)});
        let done = ended(ask, format!("decline.{code}"), true, None, None);
        Ok(vec![send(&h.from, "Not me.", data), done])
    }

    /// `op: stop`; the ask is done at once.
    pub fn stop(&mut self, ask: &str, code: &str) -> Result<Vec<Out>, &'static str> {
        if self.mine.as_ref().is_none_or(|m| m.code != code) {
            return Err("no_plan");
        }
        let mut out = self.stop_all("stopped");
        out.push(ended(ask, format!("stop.{code}"), true, None, None));
        Ok(out)
    }

    /// Off on this lamp, and the others are told: a person's stop, or the plan
    /// could not be played here.
    pub fn stop_all(&mut self, why: &str) -> Vec<Out> {
        let Some(code) = self.mine.as_ref().map(|m| m.code.clone()) else {
            return Vec::new();
        };
        let mut out = vec![send("", "It is off.", json!({"act": "stop", "code": code}))];
        out.extend(self.off(why, None));
        out
    }

    /// How the plan's acts ended on this lamp.
    pub fn played(&mut self, code: &str, did: bool, why: &str) -> Vec<Out> {
        if self.mine.as_ref().is_none_or(|m| m.code != code) {
            return Vec::new();
        }
        if !did {
            return self.stop_all(why);
        }
        let Some(m) = self.mine.take() else {
            return Vec::new();
        };
        if m.row.len() < 2 || !m.row.contains_key(&self.me) {
            return Vec::new();
        }
        vec![Out::Plan(self.plan(&m, State::Over, None))]
    }

    /// A message's `data` from another lamp. `late` is the seconds it was
    /// under way by both wall clocks, `None` when the sender said no time.
    pub fn hear(
        &mut self,
        from: &str,
        mine: bool,
        late: Option<f64>,
        data: &Value,
        now: Now,
        have: &dyn Catalog,
    ) -> Vec<Out> {
        let (Some(act), Some(code)) = (data["act"].as_str(), data["code"].as_str()) else {
            return Vec::new();
        };
        if from == self.me || !is_code(code) {
            return Vec::new();
        }
        match act {
            "invite" if mine => self.invited(from, code, late, data, now, have),
            "yes" if mine => self.yes(from, code, late, data),
            "no" if mine => self.no(from, code, data),
            "index" => self.index(from, code, data),
            "stop" => self.stopped(from, code, data["why"].as_str() == Some("closed")),
            _ => Vec::new(),
        }
    }

    /// Call often: closes what has run out of time.
    pub fn tick(&mut self, now: Now) -> Vec<Out> {
        self.heard.retain(|_, h| h.start_us > now.mono_us);
        let Some(m) = self.mine.as_ref() else {
            return Vec::new();
        };
        if now.mono_us >= m.start_us.saturating_add(FORGET_US) {
            self.mine = None;
            return Vec::new();
        }
        if m.settled {
            return Vec::new();
        }
        if m.by == self.me {
            if now.mono_us + CLOSE_BEFORE_US >= m.start_us {
                return self.close();
            }
        } else if now.mono_us >= m.start_us {
            return self.off("not_counted", None);
        }
        Vec::new()
    }

    fn invited(
        &mut self,
        from: &str,
        code: &str,
        late: Option<f64>,
        data: &Value,
        now: Now,
        have: &dyn Catalog,
    ) -> Vec<Out> {
        let known =
            self.heard.contains_key(code) || self.mine.as_ref().is_some_and(|m| m.code == code);
        if known || self.heard.len() >= MOST_OPEN {
            return Vec::new();
        }
        let Some(start_s) = data["start"].as_f64() else {
            return Vec::new();
        };
        let in_s = start_s - now.wall_s;
        let start_us = now
            .mono_us
            .saturating_add((in_s.clamp(0.0, 1e9) * 1e6) as u64);
        let mut out = Vec::new();
        // Both invited at once: the lower code stays.
        if let Some(m) = self.mine.as_ref()
            && m.by == self.me
            && !m.settled
            && m.row.len() == 1
            && (m.to.is_empty() || same_lamp(&m.to, from))
        {
            if m.code.as_str() < code {
                return out;
            }
            if let Some(m) = self.mine.take() {
                let what = m.what(&self.me);
                out.push(ended(&m.ask, what, false, Some("both_invited"), Some(from)));
            }
        }
        let actions = from_wire(&data["actions"]);
        let why_not = if actions.is_none() {
            Some("bad_actions")
        } else if self.mine.is_some() {
            Some("already_planned")
        } else {
            match actions.as_deref().and_then(|a| version(a, have)) {
                None => Some("unknown_action"),
                Some(v) if data["version"].as_str() != Some(v.as_str()) => Some("other_version"),
                _ if !now.synced => Some("clock_not_set"),
                _ if !late.is_some_and(|l| l.abs() <= CLOCKS_S) => Some("clocks_apart"),
                _ if in_s * 1e6 <= CLOSE_BEFORE_US as f64 || in_s * 1e6 > FAR_US as f64 => {
                    Some("too_late")
                }
                _ => None,
            }
        };
        let actions = actions.unwrap_or_default();
        out.push(Out::Invited {
            code: code.into(),
            from: from.into(),
            // Only one meant for this lamp gets here.
            mine: true,
            actions: actions.clone(),
            start_us,
            can: why_not.is_none(),
            why_not,
        });
        self.heard.insert(
            code.into(),
            Heard {
                from: from.into(),
                actions,
                start_us,
                late,
                why_not,
            },
        );
        out
    }

    fn yes(&mut self, from: &str, code: &str, late: Option<f64>, data: &Value) -> Vec<Out> {
        let me = self.me.clone();
        let open = self
            .mine
            .as_ref()
            .is_some_and(|m| m.code == code && m.by == me && !m.settled);
        if !open {
            return self.late(from, code);
        }
        let Some(m) = self.mine.as_mut() else {
            return Vec::new();
        };
        // The invitation took `theirs`, the yes took `late`: half their
        // difference is how far the two clocks are apart.
        let apart = match (data["late"].as_f64(), late) {
            (Some(theirs), Some(mine)) => (theirs - mine).abs() / 2.0,
            _ => f64::INFINITY,
        };
        if apart > CLOCKS_S {
            m.no.push((from.into(), "clocks_apart".into()));
            return Vec::new();
        }
        if !m.row.contains_key(from) && m.row.len() >= MOST_LAMPS {
            return Vec::new();
        }
        let next = m.row.len();
        let index = *m.row.entry(from.into()).or_insert(next);
        // All of the row each time: a lamp that joins late missed the others.
        let row = &m.row;
        let data = json!({"act": "index", "code": code, "who": from, "index": index, "row": row});
        let mut out = vec![send("", &format!("{from}, you are number {index}."), data)];
        let only = same_lamp(&m.to, from);
        if let Some(m) = self.mine.as_ref() {
            out.push(Out::Plan(self.plan(m, State::Agreed, None)));
        }
        if only {
            out.extend(self.close());
        }
        out
    }

    fn late(&mut self, from: &str, code: &str) -> Vec<Out> {
        let counted = self
            .mine
            .as_ref()
            .is_some_and(|m| m.code == code && m.row.contains_key(from));
        if counted || !self.invited.iter().any(|(c, _)| c == code) {
            return Vec::new();
        }
        let data = json!({"act": "stop", "code": code, "why": "closed"});
        vec![
            send(from, "Too late: it is closed.", data),
            Out::Late {
                code: code.into(),
                from: from.into(),
            },
        ]
    }

    fn no(&mut self, from: &str, code: &str, data: &Value) -> Vec<Out> {
        let me = self.me.clone();
        let Some(m) = self.mine.as_mut() else {
            return Vec::new();
        };
        if m.code != code || m.by != me || m.settled || m.no.len() >= MOST_LAMPS {
            return Vec::new();
        }
        m.no.push((from.into(), clean(data["why"].as_str().unwrap_or(""), 100)));
        if same_lamp(&m.to, from) {
            self.close()
        } else {
            Vec::new()
        }
    }

    /// The inviter takes no more yeses.
    fn close(&mut self) -> Vec<Out> {
        let Some(m) = self.mine.as_mut() else {
            return Vec::new();
        };
        m.settled = true;
        m.open = false;
        let (ask, what) = (m.ask.clone(), m.what(&self.me));
        if m.row.len() > 1 {
            return vec![ended(&ask, what, true, None, None)];
        }
        let by = m.no.first().map(|(name, _)| name.clone());
        let why = match by {
            Some(_) => "said_no",
            None => "nobody_answered",
        };
        self.mine = None;
        vec![ended(&ask, what, false, Some(why), by.as_deref())]
    }

    fn index(&mut self, from: &str, code: &str, data: &Value) -> Vec<Out> {
        let me = self.me.clone();
        let (Some(who), Some(index)) = (data["who"].as_str(), data["index"].as_u64()) else {
            return Vec::new();
        };
        let index = index as usize;
        let Some(m) = self.mine.as_mut() else {
            return Vec::new();
        };
        if m.code != code || m.by != from || from == me || index == 0 || index >= MOST_LAMPS {
            return Vec::new();
        }
        if !m.row.contains_key(who) && m.row.len() >= MOST_LAMPS {
            return Vec::new();
        }
        let before = m.row.clone();
        for (name, i) in data["row"].as_object().into_iter().flatten() {
            let fits = m.row.contains_key(name) || m.row.len() < MOST_LAMPS;
            if let Some(i) = i.as_u64().filter(|i| fits && *i < MOST_LAMPS as u64) {
                m.row.insert(name.clone(), i as usize);
            }
        }
        m.row.insert(who.into(), index);
        if m.row == before || !m.row.contains_key(&me) {
            return Vec::new();
        }
        let ask = (who == me && m.open).then(|| (m.ask.clone(), m.what(&me)));
        if who == me {
            m.settled = true;
            m.open = false;
        }
        let mut out = Vec::new();
        if let Some(m) = self.mine.as_ref() {
            out.push(Out::Plan(self.plan(m, State::Agreed, None)));
        }
        out.extend(ask.map(|(a, what)| ended(&a, what, true, None, None)));
        out
    }

    fn stopped(&mut self, from: &str, code: &str, closed: bool) -> Vec<Out> {
        if self.heard.get(code).is_some_and(|h| h.from == from) {
            self.heard.remove(code);
            return Vec::new();
        }
        let Some(m) = self.mine.as_mut() else {
            return Vec::new();
        };
        if m.code != code || !m.row.contains_key(from) {
            return Vec::new();
        }
        // More than two go on without one of them; never without the inviter.
        if from != m.by && m.row.len() > 2 {
            m.row.remove(from);
            let Some(m) = self.mine.as_ref() else {
                return Vec::new();
            };
            if !m.row.contains_key(&self.me) {
                return Vec::new();
            }
            return vec![Out::Plan(self.plan(m, State::Agreed, None))];
        }
        // A yes that came too late ends as "closed", which the brain can say.
        if closed && from == m.by {
            self.off("closed", None)
        } else {
            self.off("stopped", Some(from))
        }
    }

    fn off(&mut self, why: &str, by: Option<&str>) -> Vec<Out> {
        let Some(m) = self.mine.take() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if m.row.len() > 1 && m.row.contains_key(&self.me) {
            out.push(Out::Plan(self.plan(&m, State::Off, Some(into_code(why)))));
        }
        if m.open {
            let what = m.what(&self.me);
            out.push(ended(&m.ask, what, false, Some(why), by));
        }
        out
    }

    /// `index` and `of` are places among those in now, so one who left
    /// leaves no gap.
    fn plan(&self, m: &Mine, state: State, why: Option<String>) -> Plan {
        let mine = m.row.get(&self.me).copied().unwrap_or(0);
        Plan {
            code: m.code.clone(),
            ask: Some(m.ask.clone()),
            by: m.by.clone(),
            with: m.row.keys().filter(|n| **n != self.me).cloned().collect(),
            index: m.row.values().filter(|i| **i < mine).count(),
            of: m.row.len(),
            actions: m.actions.clone(),
            start_us: m.start_us,
            state,
            why,
        }
    }
}

fn send(to: &str, text: &str, data: Value) -> Out {
    Out::Send {
        to: to.into(),
        text: text.into(),
        data,
    }
}

fn ended(ask: &str, what: String, did: bool, why: Option<&str>, by: Option<&str>) -> Out {
    Out::Ended {
        ask: ask.into(),
        what,
        did,
        why: why.map(into_code),
        by: by.map(into_code),
    }
}

/// `robot/outcome` takes codes only, and a lamp's name is a stranger's.
fn into_code(text: &str) -> String {
    let code: String = text
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'a'..='z' | '0'..='9' | '_' | '-' | ':' | '.' => c,
            _ => '_',
        })
        .take(64)
        .collect();
    if code.is_empty() {
        "other".into()
    } else {
        code
    }
}

fn version(actions: &[Action], have: &dyn Catalog) -> Option<String> {
    let each: Option<Vec<String>> = actions.iter().map(|a| have.version(a)).collect();
    each.map(|v| v.join(","))
}

fn clean(text: &str, most: usize) -> String {
    let line: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    line.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(most)
        .collect()
}

fn is_code(code: &str) -> bool {
    // Lowercase: it is part of an act's name.
    let fits = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    !code.is_empty() && code.len() <= 40 && code.bytes().all(fits)
}

fn to_wire(actions: &[Action]) -> Value {
    actions
        .iter()
        .map(|a| {
            let kind = match a.kind {
                Kind::Body => "body",
                Kind::Light => "light",
            };
            json!({"kind": kind, "what": a.what, "args": a.args})
        })
        .collect()
}

/// Body and light only, whatever another lamp sends.
fn from_wire(value: &Value) -> Option<Vec<Action>> {
    let list = value.as_array()?;
    if list.is_empty() || list.len() > 2 {
        return None;
    }
    let actions: Option<Vec<Action>> = list
        .iter()
        .map(|a| {
            let kind = match a["kind"].as_str()? {
                "body" => Kind::Body,
                "light" => Kind::Light,
                _ => return None,
            };
            let what = a["what"].as_str()?;
            let fits = !what.is_empty() && clean(what, 100) == what;
            fits.then(|| Action {
                kind,
                what: what.into(),
                args: a["args"].clone(),
            })
        })
        .collect();
    actions.filter(|a| one_of_each(a))
}

/// At most one move and one light: each is told of by its own name.
fn one_of_each(actions: &[Action]) -> bool {
    match actions {
        [_] => true,
        [a, b] => a.kind != b.kind,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
