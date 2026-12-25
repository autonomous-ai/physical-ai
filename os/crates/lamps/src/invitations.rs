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

use pai_msgs::{
    ActFor, ActLibrary, BodyMoveRequest, Claim, GateHold, LampsAct, LampsActKind, LampsAsk,
    LampsInvited, LampsNo, LampsPlan, LampsPlanState, Output, is_lamp_name,
};
use serde_json::{Value, json};

use crate::link::same_lamp;

/// The inviter stops taking a yes this long before the start, so the last
/// `index` still arrives in time.
const CLOSE_BEFORE_US: u64 = 1_000_000;
/// Clocks further apart than this can't start together.
const CLOCKS_S: f64 = 0.2;
const FAR_US: u64 = 24 * 3600 * 1_000_000 + 60_000_000;
/// A yes not yet counted is said again this often: the index back may be lost.
const AGAIN_US: u64 = 1_500_000;
/// A plan's acts begin at its start or not at all, and each ends with its
/// claim: no claim is longer than this. A plan still here this long after its
/// start has lost its end (a lost outcome, `pai-act` gone), and is closed.
const END_BY_US: u64 = Claim::MOST_US;
/// A yes to one of this lamp's codes is answered this long after its start.
const FORGET_US: u64 = 600_000_000;
/// Size limits.
const MOST_LAMPS: usize = 8;
const MOST_OPEN: usize = 8;

/// The time now, on both clocks.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub mono_us: u64,
    pub wall_s: f64,
    /// Whether the network sets the wall clock.
    pub synced: bool,
}

/// What this lamp has: an action's version, or why it can't do it with others, as a code.
pub trait Catalog {
    fn version(&self, action: &LampsAct) -> Result<String, &'static str>;
    /// The digest of the library's act that `action` is here, when it is one.
    fn digest(&self, _action: &LampsAct) -> Option<String> {
        None
    }
}

/// The acts of this lamp's library by name, those whose file is open to other lamps; the moves every
/// body plays by name that are no such act; and any light. An act's version is its digest. A move with frames of its
/// own is that recording's digest ([`BodyMoveRequest::DIGESTS`]), so lamps whose
/// builds play it differently don't do it together.
pub struct Named<'a> {
    /// `act/library`, as `pai-act` last told it.
    pub acts: &'a ActLibrary,
}

impl Catalog for Named<'_> {
    fn digest(&self, action: &LampsAct) -> Option<String> {
        let mut acts = self.acts.acts.iter();
        (action.kind == LampsActKind::Body)
            .then(|| acts.find(|act| act.name == action.what))
            .flatten()
            .map(|act| act.digest.clone())
    }

    fn version(&self, action: &LampsAct) -> Result<String, &'static str> {
        if let Some(digest) = self.digest(action) {
            let mut acts = self.acts.acts.iter();
            let open = acts.any(|act| act.name == action.what && act.open);
            return open.then_some(digest).ok_or("not_open");
        }
        let has = match action.kind {
            LampsActKind::Body => BodyMoveRequest::NAMED.contains(&action.what.as_str()),
            LampsActKind::Light => true,
        };
        let recording = match action.kind {
            LampsActKind::Body => BodyMoveRequest::digest(&action.what),
            LampsActKind::Light => None,
        };
        has.then(|| recording.unwrap_or("1").into())
            .ok_or("unknown_action")
    }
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
    Invited(LampsInvited),
    /// `lamps/plan`, kept.
    Plan(LampsPlan),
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
        /// Of an invitation, for `lamps/sent`: who is in, and who said no.
        joined: Vec<String>,
        declined: Vec<LampsNo>,
    },
}

/// An invitation heard, not yet answered with a yes or no.
struct Heard {
    from: String,
    actions: Vec<LampsAct>,
    /// Of the library's act its move is here ([`Catalog::digest`]).
    digest: Option<String>,
    start_us: u64,
    late: Option<f64>,
    why_not: Option<&'static str>,
    /// Its place in the order heard.
    n: u64,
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
    actions: Vec<LampsAct>,
    digest: Option<String>,
    start_us: u64,
    /// The inviter takes no more yeses; the joiner has its index.
    settled: bool,
    /// Of a yes: how late the invitation came, and when the yes was last said.
    late: Option<f64>,
    said_us: u64,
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
    heard_count: u64,
    /// The latest time passed in, for what is said on the bus.
    at_us: u64,
    /// The gate's hold, as last passed in.
    hold: GateHold,
}

impl Invitations {
    pub fn new(me: impl Into<String>) -> Self {
        Self {
            me: me.into(),
            heard: BTreeMap::new(),
            mine: None,
            invited: Vec::new(),
            heard_count: 0,
            at_us: 1,
            hold: GateHold {
                scopes: Vec::new(),
                why: None,
            },
        }
    }

    /// `gate/hold` as it stands now.
    pub fn gate(&mut self, hold: GateHold) {
        self.hold = hold;
    }

    /// Whether the gate holds one of `actions` as this lamp's own, as a joined plan's acts are
    /// weighed: that "held" is true now and may not be later, so it is never kept.
    fn held(&self, actions: &[LampsAct]) -> Option<&'static str> {
        let holds = |a: &LampsAct| {
            let output = match a.kind {
                LampsActKind::Body => Output::Move,
                LampsActKind::Light => Output::Light,
            };
            self.hold.holds(ActFor::Own, output)
        };
        actions.iter().any(holds).then_some("held")
    }

    /// `op: invite`. `code` is the caller's fresh random one. An error is the
    /// code the ask is refused with.
    #[allow(clippy::too_many_arguments)]
    pub fn invite(
        &mut self,
        ask: &str,
        code: &str,
        actions: Vec<LampsAct>,
        to: &str,
        in_ms: Option<u64>,
        now: Now,
        have: &dyn Catalog,
    ) -> Result<Vec<Out>, &'static str> {
        self.at_us = now.mono_us.max(1);
        if self.mine.is_some() {
            return Err("already_planned");
        }
        if LampsAct::check_all(&actions).is_err() {
            return Err("bad_actions");
        }
        let version = version(&actions, have)?;
        let digest = digest(&actions, have);
        if !now.synced {
            return Err("clock_not_set");
        }
        let in_us = in_ms.unwrap_or(LampsAsk::IN_MS).saturating_mul(1000);
        if in_us <= CLOSE_BEFORE_US || in_us > FAR_US {
            return Err("bad_time");
        }
        let start_s = now.wall_s + in_us as f64 / 1e6;
        // One heard before this was made: the lower code stays here too, and it can be joined.
        let stays = |(theirs, h): (&String, &Heard)| {
            theirs.as_str() < code
                && h.why_not.is_none()
                && h.start_us > now.mono_us + CLOSE_BEFORE_US
                && (to.is_empty() || same_lamp(to, &h.from))
        };
        if self.heard.iter().any(stays) {
            return Err("both_invited");
        }
        self.invited.retain(|(_, until)| *until > now.mono_us);
        if self.invited.len() >= MOST_OPEN {
            self.invited.remove(0);
        }
        self.invited
            .push((code.into(), now.mono_us + in_us + FORGET_US));
        let data = json!({"act": "invite", "code": code, "actions": actions,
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
            digest,
            start_us: now.mono_us + in_us,
            settled: false,
            late: None,
            said_us: 0,
        });
        Ok(vec![send(to, "Who joins me?", data)])
    }

    /// `op: join`.
    pub fn join(&mut self, ask: &str, code: &str, now: Now) -> Result<Vec<Out>, &'static str> {
        self.at_us = now.mono_us.max(1);
        if self.mine.is_some() {
            return Err("already_planned");
        }
        let h = self.heard.get(code).ok_or("no_invitation")?;
        if let Some(why) = h.why_not.or_else(|| self.held(&h.actions)) {
            return Err(why);
        }
        if h.start_us <= now.mono_us + CLOSE_BEFORE_US {
            return Err("too_late");
        }
        let h = self.heard.remove(code).ok_or("no_invitation")?;
        let out = yes_to(&h.from, code, h.late);
        self.mine = Some(Mine {
            code: code.into(),
            by: h.from.clone(),
            ask: ask.into(),
            open: true,
            row: BTreeMap::from([(h.from, 0)]),
            no: Vec::new(),
            to: String::new(),
            actions: h.actions,
            digest: h.digest,
            start_us: h.start_us,
            settled: false,
            late: h.late,
            said_us: now.mono_us,
        });
        Ok(vec![out])
    }

    /// `op: decline`; the ask is done at once.
    pub fn decline(&mut self, ask: &str, code: &str, why: &str) -> Result<Vec<Out>, &'static str> {
        let h = self.heard.remove(code).ok_or("no_invitation")?;
        // With no words of its own, a lamp that can't says what keeps it from it.
        let mut why = clean(why, 100);
        if why.is_empty() {
            why = h
                .why_not
                .or_else(|| self.held(&h.actions))
                .unwrap_or("")
                .into();
        }
        let data = json!({"act": "no", "code": code, "why": why});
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

    /// The plan this program had said when it last ended. Nothing here holds it any more, so it
    /// is off, and the others are told as after a person's stop.
    pub fn left_behind(&self, plan: &LampsPlan, now: Now) -> Vec<Out> {
        if plan.state != LampsPlanState::Agreed {
            return Vec::new();
        }
        let off = LampsPlan {
            state: LampsPlanState::Off,
            why: Some("restarted".into()),
            at_us: now.mono_us.max(1),
            ..plan.clone()
        };
        let stop = json!({"act": "stop", "code": plan.code});
        vec![send("", "It is off.", stop), Out::Plan(off)]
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
        vec![Out::Plan(self.plan(&m, LampsPlanState::Over, None))]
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
        self.at_us = now.mono_us.max(1);
        // A name the bus can't carry is no lamp's.
        if from == self.me || !is_lamp_name(from) || !is_code(code) {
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
        self.at_us = now.mono_us.max(1);
        self.heard.retain(|_, h| h.start_us > now.mono_us);
        let Some(m) = self.mine.as_ref() else {
            return Vec::new();
        };
        if now.mono_us >= m.start_us.saturating_add(END_BY_US) {
            return self.off("no_outcome", None);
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
        } else if now.mono_us >= m.said_us + AGAIN_US
            && let Some(m) = self.mine.as_mut()
        {
            m.said_us = now.mono_us;
            return vec![yes_to(&m.by, &m.code, m.late)];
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
        if known {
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
            match version(actions.as_deref().unwrap_or_default(), have) {
                Err(why) => Some(why),
                Ok(v) if data["version"].as_str() != Some(v.as_str()) => Some("other_version"),
                _ if !now.synced => Some("clock_not_set"),
                _ if !late.is_some_and(|l| l.abs() <= CLOCKS_S) => Some("clocks_apart"),
                _ if in_s * 1e6 <= CLOSE_BEFORE_US as f64 || in_s * 1e6 > FAR_US as f64 => {
                    Some("too_late")
                }
                _ => None,
            }
        };
        let actions = actions.unwrap_or_default();
        let cannot = why_not.or_else(|| self.held(&actions));
        out.push(Out::Invited(LampsInvited {
            code: code.into(),
            from: from.into(),
            // Only one meant for this lamp gets here.
            mine: true,
            actions: actions.clone(),
            start_us: start_us.max(1),
            can: cannot.is_none(),
            why_not: cannot.map(String::from),
            at_us: self.at_us,
        }));
        self.make_room(from);
        self.heard_count += 1;
        self.heard.insert(
            code.into(),
            Heard {
                from: from.into(),
                digest: digest(&actions, have),
                actions,
                start_us,
                late,
                why_not,
                n: self.heard_count,
            },
        );
        out
    }

    /// A sender has one invitation open, its newest. When full, the one that
    /// starts furthest ahead goes (at a tie the oldest), and a new one is
    /// always taken. One said yes to is no longer here.
    fn make_room(&mut self, from: &str) {
        self.heard.retain(|_, h| h.from != from);
        while self.heard.len() >= MOST_OPEN {
            let furthest = self
                .heard
                .iter()
                .max_by_key(|(_, h)| (h.start_us, std::cmp::Reverse(h.n)))
                .map(|(code, _)| code.clone());
            let Some(code) = furthest else { break };
            self.heard.remove(&code);
        }
    }

    fn yes(&mut self, from: &str, code: &str, late: Option<f64>, data: &Value) -> Vec<Out> {
        let me = self.me.clone();
        // Said again by one already counted: its index was lost, so say it again.
        if let Some(m) = self.mine.as_ref()
            && m.code == code
            && m.by == me
            && from != me
            && let Some(&index) = m.row.get(from)
        {
            return vec![index_of(code, from, index, &m.row)];
        }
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
        let mut out = vec![index_of(code, from, index, &m.row)];
        let only = same_lamp(&m.to, from);
        if let Some(m) = self.mine.as_ref() {
            out.push(Out::Plan(self.plan(m, LampsPlanState::Agreed, None)));
        }
        if only {
            out.extend(self.close());
        }
        out
    }

    fn late(&mut self, from: &str, code: &str) -> Vec<Out> {
        if !self.invited.iter().any(|(c, _)| c == code) {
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
        let why = clean(data["why"].as_str().unwrap_or(""), 100);
        let why = if why.is_empty() { "no".into() } else { why };
        m.no.push((from.into(), why));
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
            let mut end = ended(&ask, what, true, None, None);
            tally(&mut end, m, &self.me);
            return vec![end];
        }
        let by = m.no.first().map(|(name, _)| name.clone());
        let why = match by {
            Some(_) => "said_no",
            None => "nobody_answered",
        };
        let mut end = ended(&ask, what, false, Some(why), by.as_deref());
        tally(&mut end, m, &self.me);
        self.mine = None;
        vec![end]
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
        if !is_lamp_name(who)
            || m.code != code
            || m.by != from
            || from == me
            || index == 0
            || index >= MOST_LAMPS
        {
            return Vec::new();
        }
        if !m.row.contains_key(who) && m.row.len() >= MOST_LAMPS {
            return Vec::new();
        }
        let before = m.row.clone();
        for (name, i) in data["row"].as_object().into_iter().flatten() {
            let fits = is_lamp_name(name) && m.row.contains_key(name) || m.row.len() < MOST_LAMPS;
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
            out.push(Out::Plan(self.plan(m, LampsPlanState::Agreed, None)));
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
            return vec![Out::Plan(self.plan(m, LampsPlanState::Agreed, None))];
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
            out.push(Out::Plan(self.plan(
                &m,
                LampsPlanState::Off,
                Some(into_code(why)),
            )));
        }
        if m.open {
            let what = m.what(&self.me);
            out.push(ended(&m.ask, what, false, Some(why), by));
        }
        out
    }

    /// `index` and `of` are places among those in now, so one who left
    /// leaves no gap.
    fn plan(&self, m: &Mine, state: LampsPlanState, why: Option<String>) -> LampsPlan {
        let mine = m.row.get(&self.me).copied().unwrap_or(0);
        LampsPlan {
            code: m.code.clone(),
            ask: m.ask.clone(),
            by: m.by.clone(),
            with: m.row.keys().filter(|n| **n != self.me).cloned().collect(),
            index: m.row.values().filter(|i| **i < mine).count() as u32,
            of: m.row.len() as u32,
            actions: m.actions.clone(),
            digest: m.digest.clone(),
            start_us: m.start_us.max(1),
            state,
            why,
            at_us: self.at_us,
        }
    }
}

/// Who is in and who said no, on the end of an invitation.
fn tally(end: &mut Out, m: &Mine, me: &str) {
    let Out::Ended {
        joined, declined, ..
    } = end
    else {
        return;
    };
    *joined = m.row.keys().filter(|n| *n != me).cloned().collect();
    *declined =
        m.no.iter()
            .map(|(name, why)| LampsNo {
                name: name.clone(),
                why: why.clone(),
            })
            .collect();
}

/// All of the row each time: a lamp that joins late missed the others.
fn index_of(code: &str, who: &str, index: usize, row: &BTreeMap<String, usize>) -> Out {
    let data = json!({"act": "index", "code": code, "who": who, "index": index, "row": row});
    send("", &format!("{who}, you are number {index}."), data)
}

fn yes_to(by: &str, code: &str, late: Option<f64>) -> Out {
    let data = json!({"act": "yes", "code": code, "late": late});
    send(by, "I'm in!", data)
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
        joined: Vec::new(),
        declined: Vec::new(),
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

fn version(actions: &[LampsAct], have: &dyn Catalog) -> Result<String, &'static str> {
    let each: Result<Vec<String>, _> = actions.iter().map(|a| have.version(a)).collect();
    each.map(|v| v.join(","))
}

fn digest(actions: &[LampsAct], have: &dyn Catalog) -> Option<String> {
    actions.iter().find_map(|a| have.digest(a))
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

/// A move and a light at most, whatever another lamp sends.
fn from_wire(value: &Value) -> Option<Vec<LampsAct>> {
    let actions: Vec<LampsAct> = serde_json::from_value(value.clone()).ok()?;
    LampsAct::check_all(&actions).ok().map(|()| actions)
}

#[cfg(test)]
mod tests;
