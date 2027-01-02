//! An act of the library's under way ([`crate::acts`]): what its script asks goes to the parts inside the act's
//! one turn, and the act has one end.
use crate::{Act, Ended, SAY, acts, turns};
use pai_msgs::{ActNow, ActProgress, ActRequest, ActionKind, Drawn, StepAction, Undone, Went};

/// A light of an act's, by name, among what wasn't done of it.
const LIGHT: &str = "light";

/// An act under way: its request, its script, and what it asked for.
pub(crate) struct Playing {
    pub(crate) request: ActRequest,
    script: acts::Script,
    begun_us: u64,
    /// Which act of this program's it is, by count: several may begin at one time.
    nth: u64,
    /// When its first ask went to its part: the act is seen from then.
    seen_us: Option<u64>,
    /// The script's own names of its asks; an ask's place here is its number in its id on the bus.
    names: Vec<String>,
    /// The asks whose end hasn't come, by their ids.
    open: Vec<(String, ActionKind)>,
    /// The moves and the sounds asked so far, by their ids, each with its name on `act/progress`.
    asked: Vec<(String, String)>,
    /// The lights given to the ring, by their ids, in the order asked.
    lights: Vec<String>,
    /// Those that weren't done, lights too: a dance with its middle missing says so.
    undone: Vec<Undone>,
    /// How each ask that wasn't done ended, by its script's own name, for the act's own end.
    ends: Vec<(String, Went, String, By)>,
    /// One of its asks was done, or the body said that a move of its own plays: something of it was seen,
    /// however that move ended.
    did_some: bool,
    /// The move its script was told of last, as the body began to play it.
    begun: Option<String>,
    /// Its moves that go there and back, by their ids, each with its beat, when the head is first high in it, and when
    /// it is over, ms.
    beats: Vec<(String, (u32, u32, u32))>,
    /// When the going to and fro of the move it plays is over.
    beat_over_us: Option<u64>,
    /// It has had the head, and let it go: it lost nothing when somebody else took it since.
    let_go: bool,
    /// Its moves that wait for the end of the body's look to someone who called, in the order asked.
    waits: Vec<ActRequest>,
    /// Asks that begin with another one, by that one's id.
    with: Vec<(String, ActRequest)>,
    /// Its sounds that gave way to what the voice says to a person, by their ids.
    hushed: Vec<String>,
    /// Its light, asked again while the act goes on: the ring holds a claim no longer than
    /// [`pai_msgs::Claim::MOST_US`].
    light: Option<(ActRequest, u64)>,
    /// It has lit the ring.
    lit: bool,
    /// Its light is on the ring, not given back.
    has_ring: bool,
    /// Its script is done: it ends with its last move.
    done: bool,
}

impl Playing {
    fn id_of(&mut self, name: &str) -> String {
        let known = self.names.iter().position(|known| known == name);
        let n = known.unwrap_or_else(|| {
            self.names.push(name.to_owned());
            self.names.len() - 1
        });
        format!("{}{n}", self.ids())
    }

    /// How the ids of all its asks begin, and no other act's do.
    fn ids(&self) -> String {
        format!("act-{}.{}-", self.begun_us, self.nth)
    }

    /// Whether it was asked for its moves alone ([`ActRequest::MOVES_ALONE`]).
    fn moves_alone(&self) -> bool {
        let said = self.request.action.args.get(ActRequest::MOVES_ALONE);
        said.is_some_and(|said| said.as_bool() == Some(true))
    }

    /// An ask of its script's, as its asker's own: who asks, for whom and in which line is the act's.
    fn ask(&mut self, id: &str, action: StepAction, drawn: Option<Drawn>) -> ActRequest {
        let id = self.id_of(id);
        let beat = drawn.as_ref().and_then(Drawn::a_move);
        if let Some(beat) = beat.and_then(pai_msgs::DrawnMove::beat) {
            self.beats.push((id.clone(), beat));
        }
        ActRequest {
            id,
            cause: Some(self.request.id.clone()),
            action,
            drawn,
            when: None,
            ..self.request.clone()
        }
    }

    /// The move or the sound `id` ended so.
    fn not_done(&mut self, id: &str, went: &Went, why: Option<&str>) {
        let what = self.asked.iter().find(|(asked, _)| asked == id);
        if let Some((_, what)) = what.filter(|(_, what)| !what.is_empty()) {
            let what = what.clone();
            self.misses(what, went, why, None);
        }
    }

    /// Its light `id` ended so, by `by`. One that gave way to the act's own next light isn't missing.
    fn not_lit(&mut self, id: &str, went: &Went, why: Option<&str>, by: &By) {
        let gave_way = why == Some("replaced")
            && self.lights.iter().any(|light| light == id)
            && self.lights.last().is_some_and(|newest| newest != id);
        if !gave_way {
            let by = by.as_ref().map(|(by, _)| by.clone());
            self.misses(LIGHT.to_owned(), went, why, by);
        }
    }

    /// The same one missed for the same reason is told once.
    fn misses(&mut self, what: String, went: &Went, why: Option<&str>, by: Option<String>) {
        if *went == Went::Did {
            return;
        }
        let missed = Undone {
            what,
            outcome: *went,
            why: why.unwrap_or("not_done").to_owned(),
            by,
        };
        if !self.undone.contains(&missed) {
            self.undone.push(missed);
        }
    }

    /// The ask its script calls `name` ended so: the script is told, and it is kept for the act's own end.
    fn ended(&mut self, name: &str, went: Went, why: Option<&str>, by: By) {
        self.script.ended(name, &went, why);
        self.did_some |= went == Went::Did;
        self.ends.retain(|(ended, ..)| ended != name);
        if went != Went::Did {
            let why = why.unwrap_or("not_done").to_owned();
            self.ends.push((name.to_owned(), went, why, by));
        }
    }

    /// How the act ends whose script didn't go on without its ask `name`: as that ask did, for the same
    /// reason. One dropped is the act `cut` when something of it was seen before. `script` when it was
    /// the script itself that failed.
    fn missed(&mut self, name: Option<&str>) -> (Went, String, By) {
        let its = name.and_then(|name| self.ends.iter().position(|(ended, ..)| ended == name));
        let Some(at) = its else {
            return (Went::Failed, "script".to_owned(), None);
        };
        let (_, went, why, by) = self.ends.swap_remove(at);
        let seen = self.lit || self.did_some;
        let went = if went == Went::Dropped && seen {
            Went::Cut
        } else {
            went
        };
        (went, why, by)
    }

    /// Its moves under way.
    fn moves(&self) -> impl Iterator<Item = &String> {
        self.under_way(ActionKind::Body)
    }

    /// Its sounds under way, from the ask to the end.
    fn sounds(&self) -> impl Iterator<Item = &String> {
        self.under_way(ActionKind::Talk)
    }

    fn under_way(&self, of: ActionKind) -> impl Iterator<Item = &String> {
        let asks = self.open.iter();
        asks.filter(move |(_, kind)| *kind == of).map(|(id, _)| id)
    }
}

impl Act {
    /// The acts it can play, from now on: `library`'s.
    pub fn library(&mut self, library: acts::Library) {
        self.library = library;
    }

    /// The library as its files are now: asked for on a change, and told on `act/library`.
    pub(crate) fn look_at_library(&mut self, now_us: u64) {
        let looked = self.looked_us;
        let due =
            looked.is_none_or(|at| now_us.saturating_sub(at) >= ActNow::EVERY.as_micros() as u64);
        if due {
            self.looked_us = Some(now_us);
            let error = self.library.look().err().map(|error| error.to_string());
            if let Some(error) = error.as_ref().filter(|_| error != self.no_library) {
                (self.note)(format!("act/library: the acts can't be read: {error}"));
            }
            self.no_library = error;
        }
        let mut told = due && !self.library.list.acts.is_empty();
        match self.library.read() {
            Ok(false) => {}
            Ok(true) => {
                let acts = self.library.list.acts.iter();
                let voiced = acts.clone().filter(|act| act.voice_only);
                self.turns.knows_voiced(voiced.map(|act| act.name.clone()));
                self.turns.knows(acts.map(|act| act.name.clone()));
                for why in &self.library.left_out {
                    (self.note)(format!("act/library: left out, {why}"));
                }
                (self.note)(format!(
                    "act/library: {} acts",
                    self.library.list.acts.len()
                ));
                told = true;
            }
            Err(why) => (self.note)(format!("act/library: the list isn't read: {why}")),
        }
        // Said again as it stands: a mind that begins to listen later has it too.
        if told && let Err(error) = self.acts_told.publish_json(now_us, &self.library.list) {
            (self.note)(format!("act/library not said: {error}"));
        }
    }

    /// The act under way ranks above `request`, another act: it stays, though it has let the head go.
    pub(crate) fn plays_above(&self, request: &ActRequest) -> bool {
        let playing = self.playing.as_ref();
        request.action.kind == ActionKind::Act
            && playing.is_some_and(|playing| turns::ranks_above(&playing.request, request))
    }

    /// The act `request` has its turn: its script begins, in the place of the one under way.
    pub(crate) fn begin(&mut self, request: ActRequest, now_us: u64) {
        if self.plays_above(&request) {
            if let Some(ended) = Ended::of(&request) {
                self.end(ended, Went::Dropped, "busy", now_us);
            }
            return;
        }
        // Two lamps begin at their moment or not at all.
        if request.moment_us().is_some_and(|at_us| at_us < now_us) {
            if let Some(ended) = Ended::of(&request) {
                self.end(ended, Went::Dropped, "late", now_us);
            }
            return;
        }
        if let Some(older) = self.playing.take() {
            let by = Some(asker(request.from, &request.id));
            self.act_over(older, Went::Cut, "instead", by, now_us);
        }
        let mut args = request.action.args.clone();
        // Who asks, and how much it matters, are said to `pai-act`: the act's own function has no such words.
        let said = [
            ActRequest::SOURCE,
            ActRequest::PRIORITY,
            ActRequest::MOVES_ALONE,
        ];
        args.retain(|name, _| !said.contains(&name.as_str()));
        let args = args.into_iter().collect();
        match self.library.begin(request.action.what.trim(), args) {
            Ok(script) => {
                self.acts_begun += 1;
                self.playing = Some(Playing {
                    request,
                    script,
                    begun_us: now_us,
                    nth: self.acts_begun,
                    seen_us: None,
                    names: Vec::new(),
                    open: Vec::new(),
                    asked: Vec::new(),
                    lights: Vec::new(),
                    undone: Vec::new(),
                    ends: Vec::new(),
                    did_some: false,
                    begun: None,
                    let_go: false,
                    beats: Vec::new(),
                    beat_over_us: None,
                    waits: Vec::new(),
                    with: Vec::new(),
                    hushed: Vec::new(),
                    light: None,
                    lit: false,
                    has_ring: false,
                    done: false,
                });
            }
            Err(error) => {
                (self.note)(format!("act/request {}: not begun: {error}", request.id));
                if let Some(ended) = Ended::of(&request) {
                    self.end(ended, Went::Failed, "not_begun", now_us);
                }
            }
        }
    }

    /// The act under way goes on: what its script asked since goes to its parts, inside the act's own
    /// turn. Once that turn is somebody else's, the act is over.
    pub(crate) fn play(&mut self, gate: &turns::Gate, now_us: u64) {
        let Some(mut playing) = self.playing.take() else {
            return;
        };
        let id = playing.request.id.clone();
        if playing.moves().next().is_some() {
            self.turns.moves_on(&id, now_us);
        }
        let plays = gate.head_plays.as_ref();
        let plays = playing.moves().find(|id| plays == Some(id)).cloned();
        if plays.is_some() && plays != playing.begun {
            playing.did_some = true;
            let name = plays.as_deref().map(|id| playing.name_of(id));
            playing.script.begins(&name.unwrap_or_default());
            let since = self.plays_since.as_ref();
            let since = since.filter(|(id, _)| plays.as_ref() == Some(id));
            let begun_us = since.map_or(now_us, |(_, begun_us)| *begun_us);
            let beat = playing
                .beats
                .iter()
                .find(|(id, _)| plays.as_ref() == Some(id));
            // An act that lights the ring itself has a light of its own time.
            let beat = beat.filter(|_| !playing.lit);
            playing.beat_over_us =
                beat.map(|(_, (_, _, over_ms))| begun_us + u64::from(*over_ms) * 1_000);
            let beat = beat.map(|(_, (every_ms, high_ms, _))| pai_msgs::ActBeat {
                every_ms: *every_ms,
                since_us: begun_us,
                high_us: Some(begun_us + u64::from(*high_ms) * 1_000),
            });
            self.turns.beats(&id, beat);
            playing.begun = plays;
        } else if plays.is_none()
            || playing.lit
            || playing
                .beat_over_us
                .is_some_and(|over_us| now_us >= over_us)
        {
            self.turns.beats(&id, None);
        }
        let has = self.turns.has_head(&id);
        if !has
            && !playing.let_go
            && let Some(other) = self.turns.now().head.now
        {
            let by = Some(asker(other.from, &other.id));
            self.act_over(playing, Went::Cut, "outranked", by, now_us);
            return;
        }
        playing.let_go = !has;
        if (playing.request.moment_us()).is_some_and(|at_us| now_us < at_us) {
            self.playing = Some(playing);
            return;
        }
        if !gate.head_reflex {
            for request in std::mem::take(&mut playing.waits) {
                self.step(&mut playing, request, false, gate, now_us);
            }
        }
        // One line a turn: whatever a script asks, the stops and everybody else's asks are read between.
        if !playing.done {
            let line = match playing.script.next() {
                Ok(None) => acts::Line::default(),
                Ok(Some(line)) if line == acts::Line::default() => {
                    (self.note)(format!("act {}: a line of nothing", playing.request.id));
                    line
                }
                Ok(Some(line)) => line,
                Err(why) => {
                    (self.note)(format!("act {}: its script: {why}", playing.request.id));
                    self.act_over(playing, Went::Failed, "script", None, now_us);
                    return;
                }
            };
            match line {
                acts::Line {
                    failed: Some(why),
                    id,
                    ..
                } => {
                    (self.note)(format!("act {}: its script: {why}", playing.request.id));
                    let (went, why, by) = playing.missed(id.as_deref());
                    self.act_over(playing, went, &why, by, now_us);
                    return;
                }
                acts::Line { done: true, .. } => playing.done = true,
                acts::Line {
                    id: Some(id),
                    action: Some(action),
                    drawn,
                    with,
                    ..
                } => {
                    let request = playing.ask(&id, action, drawn);
                    let with = with.map(|with| playing.id_of(&with));
                    match with {
                        Some(with) => playing.with.push((with, request)),
                        None => self.step(&mut playing, request, false, gate, now_us),
                    }
                }
                _ => {}
            }
        }
        // What goes with a move goes as the body says that one plays. It may be asked before that move is.
        // Once the move is over its light still comes, and its sound comes too late.
        for (with, request) in std::mem::take(&mut playing.with) {
            let over = playing.asked.iter().any(|(id, _)| *id == with)
                && !playing.moves().any(|id| *id == with);
            let waits = !over && gate.head_plays.as_ref() != Some(&with);
            if waits {
                playing.with.push((with, request));
            } else if over && request.action.kind == ActionKind::Talk {
                self.left_out(&mut playing, &request, "late", now_us);
            } else {
                self.step(&mut playing, request, true, gate, now_us);
            }
        }
        if let Some((light, since_us)) = playing.light.take() {
            if now_us.saturating_sub(since_us) >= pai_msgs::Claim::MOST_US / 2 {
                self.step(&mut playing, light, false, gate, now_us);
            } else {
                playing.light = Some((light, since_us));
            }
        }
        self.hush_sounds(&mut playing);
        let over = playing.moves().chain(playing.sounds()).next().is_none();
        if playing.done && over && playing.waits.is_empty() {
            self.act_over(playing, Went::Did, "", None, now_us);
        } else {
            self.playing = Some(playing);
        }
    }

    /// Its sounds under way end once the voice says something to a person: nobody's answer waits for one.
    fn hush_sounds(&mut self, playing: &mut Playing) {
        if !self.turns.speaks_to_someone() {
            return;
        }
        let gone: Vec<_> = (playing.sounds())
            .filter(|id| !playing.hushed.contains(id))
            .cloned()
            .collect();
        for of in gone {
            self.parts.send(turns::Ask::Hush {
                id: format!("hush-{of}"),
                of: of.clone(),
            });
            playing.hushed.push(of);
        }
    }

    /// A sound of the act's that isn't said: its script is told, and the act goes on.
    fn left_out(&mut self, playing: &mut Playing, sound: &ActRequest, why: &str, now_us: u64) {
        (self.note)(format!("act {}: a sound left out ({why})", sound.id));
        if !playing.asked.iter().any(|(id, _)| *id == sound.id) {
            playing.asked.push((sound.id.clone(), SAY.to_owned()));
        }
        playing.not_done(&sound.id, &Went::Dropped, Some(why));
        let name = playing.name_of(&sound.id);
        playing.ended(&name, Went::Dropped, Some(why), None);
        let ended = Ended {
            ask: sound.id.clone(),
            cause: sound.cause.clone(),
            who: pai_msgs::Actor::Voice,
            what: SAY.to_owned(),
        };
        self.end(ended, Went::Dropped, why, now_us);
    }

    /// One ask of the act's script: to its part, or refused, which its script is told as that ask's end.
    /// `beside`: it goes with a move of the act's.
    fn step(
        &mut self,
        playing: &mut Playing,
        request: ActRequest,
        beside: bool,
        gate: &turns::Gate,
        now_us: u64,
    ) {
        if playing.moves_alone() && request.action.kind != ActionKind::Body {
            // Its script waits for the end of a sound, and of no light.
            if request.action.kind == ActionKind::Talk {
                self.left_out(playing, &request, "not_asked", now_us);
            }
            return;
        }
        let mut taken = self.turns.step(&playing.request, &request, gate, now_us);
        if taken == turns::Taken::Waits {
            playing.waits.push(request.clone());
            self.taken(&request, taken, now_us);
            return;
        }
        let (id, kind) = (request.id.clone(), request.action.kind);
        if kind == ActionKind::Talk {
            playing.asked.push((id.clone(), SAY.to_owned()));
        }
        match &mut taken {
            turns::Taken::Given(turns::Ask::Sound { made, .. }) => *made = beside,
            turns::Taken::Passed(why) if kind == ActionKind::Talk => {
                self.left_out(playing, &request, why, now_us);
                return;
            }
            _ => {}
        }
        if kind == ActionKind::Body {
            let what = Ended::of(&request).map(|ended| ended.what);
            playing.asked.push((id.clone(), what.unwrap_or_default()));
        }
        match &taken {
            turns::Taken::Given(ask) => {
                if playing.seen_us.is_none() {
                    playing.seen_us = Some(now_us);
                    self.act_starts(playing, kind, now_us);
                }
                if kind == ActionKind::Light {
                    if !playing.lights.contains(&id) {
                        playing.lights.push(id.clone());
                    }
                    playing.lit = true;
                    let lit = matches!(ask, turns::Ask::Light { back: false, .. });
                    playing.has_ring = lit;
                    let holds = lit && !request.action.args.contains_key("lasts_ms");
                    playing.light = holds.then(|| (request.clone(), now_us));
                }
                if !playing.open.iter().any(|(open, _)| *open == id) {
                    playing.open.push((id, kind));
                }
            }
            turns::Taken::Passed(why) => {
                // Asked again, its end is its own; a new one ends here.
                let name = playing.name_of(&id);
                let went_on = playing.open.iter().any(|(open, _)| *open == id);
                playing.open.retain(|(open, _)| *open != id);
                if kind == ActionKind::Light {
                    // One the ring had goes no further; a new one never came.
                    let went = if went_on { Went::Cut } else { Went::Dropped };
                    playing.not_lit(&id, &went, Some(why), &None);
                } else {
                    playing.not_done(&id, &Went::Dropped, Some(why));
                }
                playing.ended(&name, Went::Dropped, Some(why), None);
            }
            _ => {}
        }
        let whose = &playing.request;
        let lights = turns::Lights {
            line: turns::heard_line(whose),
            asked_us: self.turns.asked_us(&whose.id),
        };
        let keeps = playing.has_ring && turns::by_a_person(whose);
        self.turns.ring_has(keeps.then_some(lights));
        self.taken(&request, taken, now_us);
    }

    /// The act's first ask went to its part, `kind`: the lamp does this act from here, by its name. No part
    /// can say so, as each knows only its own piece.
    fn act_starts(&mut self, playing: &Playing, kind: ActionKind, now_us: u64) {
        let Some(act) = Ended::of(&playing.request) else {
            return;
        };
        let who = match kind {
            ActionKind::Light => pai_msgs::Actor::Light,
            ActionKind::Talk => pai_msgs::Actor::Voice,
            _ => act.who,
        };
        let Some(kind) = pai_msgs::ActSort::of(who) else {
            return;
        };
        let took_ms = now_us.saturating_sub(playing.begun_us) / 1_000;
        let ask = (act.ask.as_str(), act.cause.as_deref());
        let started = ActProgress::started(ask, kind, act.what, now_us, took_ms);
        self.going(started, playing.request.asked_by.clone());
    }

    /// The ask `id` is over: the script that asked for it is told, once.
    /// `by` is who had its turn or ended it, and with which ask, where that is known.
    pub(crate) fn step_over(&mut self, id: &str, went: Went, why: Option<&str>, by: By) {
        let Some(playing) = &mut self.playing else {
            return;
        };
        let Some(at) = playing.open.iter().position(|(open, _)| open == id) else {
            return;
        };
        let (_, kind) = playing.open.remove(at);
        if kind == ActionKind::Light {
            playing.not_lit(id, &went, why, &by);
        } else {
            playing.not_done(id, &went, why);
        }
        let name = playing.name_of(id);
        playing.ended(&name, went, why, by);
    }

    /// The act is over: its script stops, its light is given back, and its one end is told. A move of
    /// its own still under way is taken back, unless another has taken its place: a stop ends it itself.
    /// `by` is who cut it, and with which ask.
    pub(crate) fn act_over(
        &mut self,
        playing: Playing,
        went: Went,
        why: &str,
        by: By,
        now_us: u64,
    ) {
        let id = playing.request.id.clone();
        self.turns.ring_has(None);
        if self.turns.has_head(&id) {
            for of in playing.moves() {
                self.parts.send(turns::Ask::End {
                    id: id.clone(),
                    of: of.clone(),
                });
            }
        }
        for of in playing.sounds() {
            self.parts.send(turns::Ask::Hush {
                id: format!("hush-{of}"),
                of: of.clone(),
            });
        }
        for request in &playing.waits {
            self.taken(request, turns::Taken::Passed("withdrawn"), now_us);
        }
        let shows_us = pai_ipc::monotonic_us();
        let prefix = playing.ids();
        let (over, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lit)
            .into_iter()
            .partition(|kept| kept.ask.starts_with(&prefix));
        self.lit = stay;
        let over = over.into_iter().filter(|kept| kept.until_us > shows_us);
        let over = over.collect();
        self.give_back(&id, over);
        (self.note)(format!("act {id}: over ({went:?} {why})"));
        if let Some(mut ended) = Ended::of(&playing.request) {
            // One that asked for no move and lit the ring was the light's: nobody saw the lamp move. One
            // that only said something was the voice's.
            let moved = playing.asked.iter().any(|(_, what)| what != SAY);
            if playing.lit && !moved {
                ended.who = pai_msgs::Actor::Light;
            } else if !moved && !playing.asked.is_empty() {
                ended.who = pai_msgs::Actor::Voice;
            }
            let mut end = ended.outcome(went, why, now_us);
            let took_us = playing
                .seen_us
                .map_or(0, |at_us| now_us.saturating_sub(at_us));
            end.took_ms = took_us / 1_000;
            end.undone = playing.undone;
            if let Some((by, by_ask)) = by {
                (end.by, end.by_ask) = (Some(by), by_ask);
            }
            self.tell_end(&end, now_us);
        }
    }
}

/// Who ended an ask or had its turn, and with which ask of theirs.
pub(crate) type By = Option<(String, Option<String>)>;

/// Who cut an act: the asker `from`, by its ask `id`.
fn asker(from: pai_msgs::ActFrom, id: &str) -> (String, Option<String>) {
    (format!("{from:?}").to_lowercase(), Some(id.to_owned()))
}

/// Whether `id` is an ask of an act's script ([`Playing::id_of`]).
pub(crate) fn is_of_an_act(id: &str) -> bool {
    id.starts_with("act-")
}

impl Playing {
    /// The script's own name of the ask `id`.
    fn name_of(&self, id: &str) -> String {
        let n = id.rsplit('-').next().and_then(|n| n.parse::<usize>().ok());
        let name = n.and_then(|n| self.names.get(n)).cloned();
        name.unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{Bus, service::Server};
    use pai_ipc::act_ends::ActEnds;
    use pai_msgs::{ActLibrary, ActSort, ActStatus, GateStop, RobotOutcome};
    use serde_json::{Value, json};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::{Duration, Instant};

    /// A lamp of the test's own: a library of one act, `script` in place of Python, and a body that
    /// takes every move.
    struct Lamp {
        root: PathBuf,
        act: Act,
        requests: pai_bus::Publisher,
        ends: pai_ipc::act_ends::Ends,
        goes: pai_bus::Subscriber,
        lights: pai_bus::Subscriber,
        moves: Arc<Mutex<Vec<Value>>>,
        ended: Vec<RobotOutcome>,
        lit: Vec<Value>,
        /// Its `pai-world` is there.
        world: bool,
    }

    impl Lamp {
        fn new(name: &str, script: &str) -> Self {
            Self::with(("sway", name), script, true)
        }

        fn without_a_body(name: &str, script: &str) -> Self {
            Self::with(("sway", name), script, false)
        }

        /// Its library's one act is `act`.
        fn of(act_name: &str, name: &str, script: &str) -> Self {
            Self::with((act_name, name), script, true)
        }

        fn with((act_name, name): (&str, &str), script: &str, body: bool) -> Self {
            // A socket's path is short, and a Mac's own folder for such files is not.
            let short = Some(std::env::temp_dir()).filter(|at| at.as_os_str().len() < 32);
            let of = short.unwrap_or("/tmp".into());
            let root = of.join(format!("pact-play-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("lib/acts")).unwrap();
            std::fs::write(root.join(format!("lib/acts/{act_name}.py")), "one").unwrap();
            let bus = Bus::new(root.join("bus")).unwrap();
            let served = body.then(|| {
                Server::bind_for_test(
                    &bus,
                    "body/move",
                    "pai_msgs/BodyMove",
                    "body",
                    &[pai_bus::Writer::new("pai-act.service", "root")],
                    pai_bus::caller::Caller {
                        pid: 1,
                        uid: 0,
                        unit: Some("pai-act.service".into()),
                    },
                )
                .unwrap()
            });
            let moves = Arc::new(Mutex::new(Vec::new()));
            let taken = Arc::clone(&moves);
            std::thread::spawn(move || {
                let Some(mut body) = served else { return };
                while let Ok(Some(asked)) = body.recv(Duration::from_secs(20)) {
                    taken.lock().unwrap().push(asked.body.clone());
                    let _ = body.reply(asked, Ok(json!({"accepted": true})));
                }
            });
            let same = "0a".repeat(32);
            let script = format!(
                r#"read first; case "$first" in *list*) echo '{{"acts": [{{"name": "{act_name}", "line": "It sways.", "digest": "{same}"}}]}}'; exit;; esac; {script}"#
            );
            // The mind asks it here.
            let door = Server::bind_private_for_test(
                &bus,
                pai_msgs::ActAskReply::SERVICE,
                pai_msgs::ActAskReply::STEM,
                crate::BUS_NAME,
                &[pai_bus::Writer::new("pai-mind.service", "root")],
                pai_bus::caller::Caller {
                    pid: 1,
                    uid: 0,
                    unit: Some("pai-mind.service".into()),
                },
            )
            .unwrap();
            let note = Box::new(|line: String| eprintln!("{line}"));
            let mut act = Act::open_with(&bus, &bus, door, note).unwrap();
            act.library(acts::Library::new(
                acts::Runner::Command(vec!["sh".into(), "-c".into(), script]),
                vec![root.join("lib")],
            ));
            let request = ActRequest::declaration();
            Self {
                requests: (bus.publisher_declared(ActRequest::TOPIC, &request, "mind")).unwrap(),
                ends: pai_ipc::act_ends::ends(&bus, "test").unwrap(),
                goes: bus.subscribe(ActProgress::TOPIC, "test").unwrap(),
                lights: (bus.subscribe(pai_msgs::LightRequest::TOPIC, "test")).unwrap(),
                root,
                act,
                moves,
                ended: Vec::new(),
                lit: Vec::new(),
                world: true,
            }
        }

        fn turn(&mut self) {
            self.turn_at(pai_ipc::monotonic_us());
        }

        fn turn_at(&mut self, now: u64) {
            let all = pai_msgs::GateMaySay::of(pai_msgs::MaySay::All);
            self.act.may_say_at = Some((now, all));
            self.act.hold_at = Some((now, Vec::new()));
            self.act.world_at = self.world.then(|| (now, Vec::new()));
            self.act.world_seen = Some(json!({}));
            self.act.poll(now);
            while let Ok(Some(message)) = self.ends.recv(Duration::ZERO) {
                self.ended.push(message.parse().unwrap());
            }
            while let Ok(Some(message)) = self.lights.recv(Duration::ZERO) {
                self.lit.push(message.parse().unwrap());
            }
            std::thread::sleep(Duration::from_millis(2));
        }

        fn until(&mut self, what: &str, mut so: impl FnMut(&Self) -> bool) {
            let from = Instant::now();
            while !so(self) {
                assert!(from.elapsed() < Duration::from_secs(15), "never: {what}");
                self.turn();
            }
        }

        fn ask(&mut self, id: &str, kind: &str, what: &str) {
            let now = pai_ipc::monotonic_us();
            let asked = json!({"id": id, "at_us": now, "cause": id, "asked_by": id, "from": "talk",
                "action": {"kind": kind, "what": what}});
            self.requests.publish_json(now, &asked).unwrap();
        }

        /// The body's word that its `n`th move was done.
        fn moved(&mut self, n: usize) {
            let ask = self.move_id(n);
            let now = pai_ipc::monotonic_us();
            let end = Ended {
                ask,
                cause: None,
                who: pai_msgs::Actor::Body,
                what: "move.nod".into(),
            };
            let end = end.outcome(Went::Did, "", now);
            self.act.tell_end(&end, now);
        }

        fn move_id(&self, n: usize) -> String {
            let moves = self.moves.lock().unwrap();
            moves[n]["id"].as_str().unwrap_or_default().to_owned()
        }

        fn moves(&self) -> usize {
            self.moves.lock().unwrap().len()
        }

        /// Each start told so far: whose, which act, and who asked for it.
        fn started(&mut self) -> Vec<(ActSort, String, Option<String>)> {
            let told = std::iter::from_fn(|| self.goes.recv(Duration::ZERO).unwrap());
            told.map(|message| message.parse::<ActProgress>().unwrap())
                .filter(|act| act.status == ActStatus::Started)
                .map(|act| (act.kind, act.what, act.asked_by))
                .collect()
        }

        fn end_of(&self, id: &str) -> Vec<(Went, Option<String>)> {
            let its = self.ended.iter().filter(|end| end.ask == id);
            its.map(|end| (end.outcome, end.why.clone())).collect()
        }
    }

    impl Lamp {
        /// Who cut `id`, and with which ask.
        fn cut_by(&self, id: &str) -> (Option<String>, Option<String>) {
            let its = self.ended.iter().find(|end| end.ask == id).unwrap();
            (its.by.clone(), its.by_ask.clone())
        }
    }

    impl Drop for Lamp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    const SWAYS: &str = r#"
        echo '{"id": "light", "action": {"kind": "light", "what": "blue", "args": {"level": 4}}, "drawn": {"step_ms": 100, "frames": [[[0, 0, 255]], [[255, 0, 0]]]}}'
        echo '{"id": "one", "action": {"kind": "body", "what": "look_up"}}'
        read end; case "$end" in *one*did*) ;; *) echo '{"failed": "no end"}'; exit;; esac
        echo '{"id": "two", "action": {"kind": "body", "what": "look_down"}}'
        read end; echo '{"done": true}'"#;

    /// Asked for its moves alone, as a program's gesture is, an act leaves the ring to whoever has it,
    /// and says no sound. Its script goes on to its end all the same.
    #[test]
    fn an_act_asked_for_its_moves_alone_lights_nothing_and_says_nothing() {
        const SCRIPT: &str = r#"
            echo '{"id": "light", "action": {"kind": "light", "what": "warm", "args": {"level": 2}}}'
            echo '{"id": "hum", "action": {"kind": "talk", "what": "Mmm."}}'
            read end; case "$end" in *hum*dropped*) ;; *) echo '{"failed": "no end"}'; exit;; esac
            echo '{"id": "one", "action": {"kind": "body", "what": "look_up"}}'
            read end; echo '{"id": "two", "action": {"kind": "body", "what": "look_up"}}'
            read end; echo '{"done": true}'"#;
        // Whoever follows it by `act/now`, as the bridge does, finds it there until its end.
        let there = |lamp: &Lamp| {
            let now = lamp.act.turns.now().head.now;
            assert_eq!(now.map(|act| act.id).as_deref(), Some("g1"));
        };
        for alone in [true, false] {
            let mut lamp = Lamp::new(if alone { "ma1" } else { "ma2" }, SCRIPT);
            lamp.until("the list", |lamp| lamp.act.library.has("sway"));
            let now = pai_ipc::monotonic_us();
            let asked = json!({"id": "g1", "at_us": now, "from": "computer", "action": {"kind": "act",
                "what": "sway", "args": {"source": "my-program", "moves_alone": alone}}});
            lamp.requests.publish_json(now, &asked).unwrap();
            if alone {
                lamp.until("its move", |lamp| lamp.moves() == 1);
                there(&lamp);
                lamp.moved(0);
                lamp.until("its second", |lamp| {
                    there(lamp);
                    lamp.moves() == 2
                });
                lamp.moved(1);
                lamp.until("its end", |lamp| !lamp.end_of("g1").is_empty());
                assert_eq!(lamp.end_of("g1"), [(Went::Did, None)]);
                assert!(lamp.lit.is_empty(), "{:?}", lamp.lit);
            } else {
                lamp.until("its light", |lamp| !lamp.lit.is_empty());
            }
        }
    }

    /// An act the lamp thinks of itself while a person has it sit: the body is asked for nothing. In a line that asks for it, it goes.
    #[test]
    fn an_act_of_its_own_leaves_a_lamp_that_was_told_to_sit() {
        // As `pai_act` does: a move that isn't done ends the act.
        const SCRIPT: &str = r#"
            echo '{"id": "one", "action": {"kind": "body", "what": "look_up"}}'
            read end; case "$end" in *dropped*) echo '{"failed": "not done", "id": "one"}'; exit;; esac
            echo '{"done": true}'"#;
        for (nth, line) in [(1, None), (2, Some("l-2"))] {
            let mut lamp = Lamp::new(&format!("sit{nth}"), SCRIPT);
            lamp.until("the list", |lamp| lamp.act.library.has("sway"));
            let now = pai_ipc::monotonic_us();
            let sat = json!({"ask": "f", "cause": "l-1", "who": "body", "what": "move.fold", "outcome": "did",
                "at_us": now, "took_ms": 1});
            lamp.act
                .turns
                .stood(&serde_json::from_value(sat).unwrap(), now);
            let asked = json!({"id": "g1", "at_us": now, "from": "talk", "cause": "s1", "asked_by": line,
                "action": {"kind": "act", "what": "sway"}});
            lamp.requests.publish_json(now, &asked).unwrap();
            if line.is_some() {
                lamp.until("its move", |lamp| lamp.moves() == 1);
            } else {
                lamp.until("its end", |lamp| !lamp.end_of("g1").is_empty());
                assert_eq!(lamp.moves(), 0);
                let ended = lamp.end_of("g1");
                assert_eq!(
                    ended,
                    [(Went::Dropped, Some(crate::PERSON_ASKED_LOWER.to_owned()))]
                );
            }
        }
    }

    /// The beat of the moves the lamp plays is read off their own frames, at any size and pace. One that goes once has none.
    #[test]
    fn a_moves_beat_is_its_there_and_back() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../acts/recordings");
        let read = |name: &str, faster: u16, half: bool| {
            let file = std::fs::read(folder.join(format!("{name}.json"))).unwrap();
            let mut file: Value = serde_json::from_slice(&file).unwrap();
            let step_ms = file["step_ms"].as_u64().unwrap() as u16 / faster;
            let frames: Vec<[i16; 5]> = serde_json::from_value(file["frames"].take()).unwrap();
            let size = |frame: [i16; 5]| frame.map(|count| if half { count / 2 } else { count });
            pai_msgs::DrawnMove {
                step_ms,
                frames: frames.into_iter().map(size).collect(),
                hand_over_at_ms: None,
                path: Default::default(),
                as_it_is: false,
            }
            .beat_ms()
        };
        for (name, beat) in [
            ("happy_wiggle", Some(1_200..=1_500)),
            ("excited", Some(800..=1_000)),
            ("laugh", Some(750..=1_000)),
            ("shy", None),
            ("sad", None),
        ] {
            let told = read(name, 1, false);
            assert_eq!(told.is_some(), beat.is_some(), "{name}: {told:?}");
            if let (Some(told), Some(beat)) = (told, beat) {
                assert!(beat.contains(&told), "{name}: {told}");
                let half = read(name, 1, true).unwrap();
                assert!(told.abs_diff(half) * 10 <= told, "{name}, smaller: {half}");
                let twice = read(name, 2, false).unwrap() * 2;
                assert!(
                    told.abs_diff(twice) * 10 <= told,
                    "{name}, quicker: {twice}"
                );
            }
        }
        // When the head is first high in it: as the 3D lamp has it, to a tenth of a beat, and later or sooner with the pace.
        // And it is over as the head comes to rest, though the recordings go on for up to 1.7 s.
        for (name, high, rests) in [
            ("happy_wiggle", 0.10, 7_300_u32),
            ("excited", 0.58, 6_500),
            ("laugh", 0.68, 5_040),
        ] {
            let move_of = |faster| {
                let file = std::fs::read(folder.join(format!("{name}.json"))).unwrap();
                let mut file: Value = serde_json::from_slice(&file).unwrap();
                pai_msgs::DrawnMove {
                    step_ms: file["step_ms"].as_u64().unwrap() as u16 / faster,
                    frames: serde_json::from_value(file["frames"].take()).unwrap(),
                    hand_over_at_ms: None,
                    path: Default::default(),
                    as_it_is: false,
                }
            };
            for faster in [1, 2] {
                let (every, at, over) = move_of(faster).beat().unwrap();
                let over = over * u32::from(faster);
                assert!(over.abs_diff(rests) < 200, "{name}: {over}, wanted {rests}");
                let off = (at as f32 / every as f32 - high + 0.5).rem_euclid(1.0) - 0.5;
                assert!(off.abs() < 0.1, "{name}: {at} of {every}, wanted {high}");
            }
        }
        // Nothing at all, and standing still.
        let still = |frames| pai_msgs::DrawnMove {
            step_ms: 40,
            frames,
            hand_over_at_ms: None,
            path: Default::default(),
            as_it_is: false,
        };
        assert_eq!(still(Vec::new()).beat_ms(), None);
        assert_eq!(still(vec![[0; 5]; 50]).beat_ms(), None);
    }

    /// While the body plays a move that goes there and back, `act/now` says its beat, and since when. Before and after it says
    /// none, nor of an act that lights the ring itself.
    #[test]
    fn the_beat_goes_with_the_move_that_is_played() {
        // The last: its going to and fro is over, and the move goes on to its rest.
        for (nth, lights, ago_us) in [(1, false, 0), (2, true, 0), (3, false, 4_500_000)] {
            let light = r#"echo '{"id": "light", "action": {"kind": "light", "what": "blue", "args": {"level": 4}}}'; "#;
            let up_and_down = "[0,0,0,0,0], [90,0,0,0,0], [180,0,0,0,0], [90,0,0,0,0]";
            let frames = [up_and_down; 5].join(", ");
            let script = format!(
                r#"{}echo '{{"id": "one", "action": {{"kind": "body", "what": "drawn"}}, "drawn": {{"step_ms": 200, "frames": [{frames}, [0,0,0,0,0]]}}}}'; read ended; echo '{{"done": true}}'"#,
                if lights { light } else { "" }
            );
            let mut lamp = Lamp::new(&format!("beat{nth}"), &script);
            let beat = |lamp: &Lamp| lamp.act.turns.now().head.now.and_then(|act| act.beat);
            lamp.until("the list", |lamp| lamp.act.library.has("sway"));
            lamp.ask("a1", "act", "sway");
            lamp.until("its move", |lamp| lamp.moves() == 1);
            lamp.turn();
            assert_eq!(beat(&lamp), None, "the body hasn't begun it");
            // The body said so a moment before this program read it.
            let begun_us = pai_ipc::monotonic_us() - ago_us;
            lamp.act.plays_since = Some((lamp.move_id(0), begun_us));
            lamp.act.plays_at = Some((begun_us + ago_us + 40_000, Some(lamp.move_id(0))));
            for _ in 0..5 {
                lamp.turn();
            }
            let told = beat(&lamp);
            assert_eq!(told.map(|beat| beat.every_ms), (nth == 1).then_some(800));
            assert!(told.is_none_or(|beat| beat.since_us == begun_us));
            // Its head goes down first and comes back: it is high as it begins, and each 800 ms after that.
            let high_us = told.map_or(0, |beat| (beat.high_us.unwrap() - begun_us) % 800_000);
            assert!(!(50_000..=750_000).contains(&high_us), "{high_us}");
            lamp.act.plays_at = Some((pai_ipc::monotonic_us(), None));
            lamp.turn();
            assert_eq!(beat(&lamp), None, "it plays no more");
        }
    }

    /// An act is one act: its moves go in its own turn, one after the other, and a lower rank's comes in
    /// between none of them: it waits for the act's end. Its light goes with it, and it has one end.
    #[test]
    fn an_acts_script_moves_and_lights_inside_its_one_turn() {
        let mut lamp = Lamp::new("a1", SWAYS);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its first move", |lamp| lamp.moves() == 1);
        assert_eq!(lamp.lit.len(), 1, "{:?}", lamp.lit);
        assert_eq!(lamp.lit[0]["light"]["colour"], "blue");
        assert_eq!(lamp.lit[0]["drawn"]["step_ms"], 100, "{:?}", lamp.lit);
        let first = lamp.move_id(0);
        lamp.moved(0);
        lamp.until("its first move's end", |lamp| {
            !lamp.end_of(&first).is_empty()
        });
        let now = pai_ipc::monotonic_us();
        let own = json!({"id": "s1-0", "at_us": now, "cause": "s1", "from": "thought",
            "action": {"kind": "body", "what": "look_up"}});
        lamp.requests.publish_json(now, &own).unwrap();
        lamp.until("its second move", |lamp| lamp.moves() == 2);
        for _ in 0..5 {
            lamp.turn();
        }
        assert_eq!(lamp.moves(), 2);
        assert_eq!(lamp.end_of("s1-0"), []);
        assert_eq!(lamp.moves.lock().unwrap()[1]["move"], "look_down");
        assert_eq!(lamp.end_of("a1"), []);
        lamp.moved(1);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        for _ in 0..5 {
            lamp.turn();
        }
        assert_eq!(lamp.end_of("a1"), [(Went::Did, None)]);
        // By its name, once, though its light and its two moves each began: the lamp knows what it does.
        let sways = (ActSort::Light, "act.sway".into(), Some("a1".into()));
        assert_eq!(lamp.started(), [sways]);
        // Its turn over, the lamp's own idea goes.
        lamp.until("the lamp's own idea", |lamp| lamp.moves() == 3);
        assert_eq!(lamp.moves.lock().unwrap()[2]["move"], "look_up");
        // Given back: the same light's claim again, over as it is asked.
        assert_eq!(lamp.lit.len(), 2, "{:?}", lamp.lit);
        assert!(lamp.lit[1].get("id").is_none_or(Value::is_null));
    }

    /// A `pai-act` that is gone tells no end of what it had. The next one does, by the last word it
    /// kept: what waited never began, how the act went isn't known, and a move is the body's to end.
    #[test]
    fn what_the_last_one_left_open_is_ended_once_by_the_next() {
        let mut lamp = Lamp::new("b8", SWAYS);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its move", |lamp| lamp.moves() == 1);
        let its = lamp.move_id(0);
        lamp.until("it is told", |lamp| {
            let now = lamp.act.turns.now();
            now.head.now.is_some_and(|act| act.id == "a1")
        });
        lamp.turn();
        assert_eq!(lamp.end_of("a1"), []);
        let bus = Bus::new(lamp.root.join("bus")).unwrap();
        let kept: ActNow = (bus.latest(ActNow::TOPIC).unwrap().unwrap().parse()).unwrap();
        let of = |id: &str, kind| pai_msgs::ActHeld {
            id: id.into(),
            kind: Some(kind),
            what: None,
            ..kept.head.now.clone().unwrap()
        };
        let answer = pai_msgs::ActHeld {
            kind: None,
            ..of("line-1", ActionKind::Talk)
        };
        let kept = ActNow {
            voice: pai_msgs::ActQueue {
                now: Some(of("t1", ActionKind::Talk)),
                waiting: vec![
                    of("t2", ActionKind::Talk),
                    of("t3", ActionKind::Talk),
                    answer,
                ],
            },
            skills: pai_msgs::ActQueue {
                now: Some(of("s1", ActionKind::Skill)),
                waiting: Vec::new(),
            },
            ..kept.clone()
        };
        // One that begins reads what the last one kept.
        let next = Bus::new(lamp.root.join("next")).unwrap();
        let mut last = next
            .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
            .unwrap();
        last.publish_json(pai_ipc::monotonic_us(), &kept).unwrap();
        let begun = Act::open(&next, Box::new(|line| eprintln!("{line}"))).unwrap();
        assert_eq!(begun.left, Some(kept.clone()));
        // One it had ended, with no time left to say on `act/now` that it is gone.
        let its_end = Ended {
            ask: "t3".to_owned(),
            cause: None,
            who: pai_msgs::Actor::Voice,
            what: "talk".to_owned(),
        };
        lamp.act.end(its_end, Went::Dropped, "busy", 9);
        lamp.act.left = Some(kept);
        for _ in 0..5 {
            lamp.turn();
        }
        let not_known = (Went::Failed, Some("not_known".to_owned()));
        for ended in ["a1", "t1"] {
            let told = lamp.end_of(ended);
            assert_eq!(told, std::slice::from_ref(&not_known), "{ended}, told once");
        }
        let never = (Went::Dropped, Some("not_known".to_owned()));
        assert_eq!(lamp.end_of("t2"), [never], "it waited");
        let busy = (Went::Dropped, Some("busy".to_owned()));
        assert_eq!(lamp.end_of("t3"), [busy], "as it was told, and no other");
        for its in [its.as_str(), "s1", "line-1"] {
            assert_eq!(
                lamp.end_of(its),
                [],
                "{its}: the body's, pai-skills' and nobody's"
            );
        }
    }

    /// No body on this lamp, and no skills: nobody has the ask, so nobody else tells its end.
    #[test]
    fn an_ask_whose_part_is_not_there_ends_at_once() {
        let mut lamp = Lamp::without_a_body("b9", SWAYS);
        for (id, kind, what) in [
            ("m1", "body", "look_up"),
            ("s1", "skill", "story"),
            ("t1", "talk", "hello"),
        ] {
            lamp.ask(id, kind, what);
            lamp.until("its end", |lamp| !lamp.end_of(id).is_empty());
            let not_there = (Went::Dropped, Some("not_there".to_owned()));
            assert_eq!(lamp.end_of(id), [not_there], "{id}, told once");
        }
    }

    fn body_door(bus: &Bus) -> Server {
        let caller = pai_bus::caller::Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-act.service".into()),
        };
        let from = [pai_bus::Writer::new("pai-act.service", "root")];
        Server::bind_for_test(bus, "body/move", "pai_msgs/BodyMove", "body", &from, caller).unwrap()
    }

    fn a_move(asked: &pai_bus::service::Request) -> pai_msgs::ActHeldAsk {
        pai_msgs::ActHeldAsk {
            id: asked.body["id"].as_str().unwrap().to_owned(),
            cause: asked.body["cause"].as_str().map(str::to_owned),
            who: pai_msgs::Actor::Body,
            what: "move.look_up".to_owned(),
            at_us: 1,
        }
    }

    /// A body that dies tells no end: the next one ends what it left, by its list. A move asked by
    /// itself and an act's end once, and the lamp's next move goes. Whether its yes arrived makes no
    /// difference.
    #[test]
    fn a_move_whose_body_started_again_ends() {
        for (name, says_yes) in [("yes", true), ("noyes", false)] {
            let mut lamp = Lamp::without_a_body(name, SWAYS);
            let bus = Bus::new(lamp.root.join("bus")).unwrap();
            let mut door = body_door(&bus);
            let starts = || ActEnds::on(&bus, "body").unwrap();
            let mut body = Some(starts());
            lamp.until("the list", |lamp| lamp.act.library.has("sway"));
            for (id, kind, what) in [("m1", "body", "look_up"), ("a1", "act", "sway")] {
                lamp.ask(id, kind, what);
                let mut asked = None;
                lamp.until("its move", |_| {
                    asked = door.recv(Duration::ZERO).unwrap();
                    asked.is_some()
                });
                let asked = asked.unwrap();
                let its = a_move(&asked);
                let move_id = its.id.clone();
                let ends = body.as_ref().unwrap();
                assert!(ends.holds().takes(its, asked.deadline));
                if says_yes {
                    door.reply(asked, Ok(json!({"accepted": true}))).unwrap();
                }
                let waited = std::time::Instant::now();
                while waited.elapsed() < crate::ACT_WAIT + Duration::from_millis(300) {
                    lamp.turn();
                }
                assert_eq!(lamp.end_of(&move_id), [], "its body has it");
                drop(body.take());
                body = Some(starts());
                lamp.until("its end", |lamp| !lamp.end_of(id).is_empty());
                let not_known = (Went::Failed, Some("not_known".to_owned()));
                assert_eq!(lamp.end_of(&move_id), [not_known], "told once");
                lamp.until("the head is free", |lamp| {
                    lamp.act.turns.now().head.now.is_none()
                });
            }
        }
    }

    /// The yes to a move never came. What became of it is known all the same, whatever the order in
    /// which its body did, told and struck off, and the asker looked (Rooms A's cases, for 0.336).
    #[test]
    fn a_move_with_no_answer_ends_as_it_went() {
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Body {
            NeverHadIt,
            DidItBeforeTheLook,
            DoesItAfterTheLook,
        }
        let cases = [
            (Body::NeverHadIt, Went::Dropped),
            (Body::DidItBeforeTheLook, Went::Did),
            (Body::DoesItAfterTheLook, Went::Did),
        ];
        for (nth, (how, went)) in cases.into_iter().enumerate() {
            let mut lamp = Lamp::without_a_body(&format!("n{nth}"), SWAYS);
            let bus = Bus::new(lamp.root.join("bus")).unwrap();
            let mut door = body_door(&bus);
            let mut body = ActEnds::on(&bus, "body").unwrap();
            lamp.ask("m1", "body", "look_up");
            let mut asked = None;
            lamp.until("the move", |_| {
                asked = door.recv(Duration::ZERO).unwrap();
                asked.is_some()
            });
            let asked = asked.unwrap();
            let its = a_move(&asked);
            let did = Ended {
                ask: its.id.clone(),
                cause: its.cause.clone(),
                who: its.who,
                what: its.what.clone(),
            }
            .outcome(Went::Did, "", 5);
            if how != Body::NeverHadIt {
                assert!(body.holds().takes(its, asked.deadline));
            }
            if how == Body::DidItBeforeTheLook {
                body.tell(5, &did).unwrap();
            }
            // The asker's thread looks while its loop is busy elsewhere: nothing is read meanwhile.
            std::thread::sleep(crate::ACT_WAIT + Duration::from_millis(200));
            for _ in 0..20 {
                lamp.turn();
            }
            if how == Body::DoesItAfterTheLook {
                assert_eq!(lamp.end_of("m1"), [], "its body has it");
                body.tell(5, &did).unwrap();
            }
            for _ in 0..20 {
                lamp.turn();
            }
            let ends = lamp.end_of("m1");
            assert_eq!(ends.len(), 1, "{how:?}: {ends:?}");
            assert_eq!(ends[0].0, went, "{how:?}");
            assert!(lamp.act.turns.now().head.now.is_none(), "{how:?}");
            // One that is taken past its time says so, and isn't done.
            assert!(!body.holds().takes(a_move(&asked), asked.deadline));
        }
    }

    /// Two lamps that agreed on a moment begin together: the script is started at once, and what it asks
    /// first waits for that moment. A stop before it ends the act, and no move comes.
    #[test]
    fn an_act_begins_at_its_moment_and_a_stop_before_it_ends_it() {
        for stopped in [false, true] {
            let mut lamp = Lamp::new(if stopped { "b4" } else { "b3" }, SWAYS);
            lamp.until("the list", |lamp| lamp.act.library.has("sway"));
            let now = pai_ipc::monotonic_us();
            let at_us = now + 700_000;
            let asked = json!({"id": "a1", "at_us": now, "cause": "a1", "asked_by": "a1",
                "from": "talk", "action": {"kind": "act", "what": "sway"}, "when": {"at_us": at_us}});
            lamp.requests.publish_json(now, &asked).unwrap();
            lamp.until("its script", |lamp| lamp.act.playing.is_some());
            if stopped {
                let now = pai_ipc::monotonic_us();
                let stop = json!({"id": "stop-1", "at_us": now, "from": "gate", "said_us": now,
                    "action": {"kind": "stop", "what": "said"}});
                let request: ActRequest = serde_json::from_value(stop).unwrap();
                lamp.act.stop(&GateStop::of(&request).unwrap(), now);
                while pai_ipc::monotonic_us() < at_us + 100_000 {
                    lamp.turn();
                }
                // A machine held up past that moment hasn't read its end yet.
                lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
                assert_eq!((lamp.moves(), lamp.lit.len()), (0, 0));
                assert_eq!(lamp.end_of("a1"), [(Went::Cut, Some("stopped".into()))]);
                continue;
            }
            lamp.until("its first move", |lamp| lamp.moves() == 1);
            assert!(pai_ipc::monotonic_us() >= at_us);
            assert!(lamp.act.playing.as_ref().unwrap().seen_us.unwrap() >= at_us);
            for n in 0..2 {
                lamp.until("a move", |lamp| lamp.moves() == n + 1);
                let from = Instant::now();
                while from.elapsed() < Duration::from_millis(60) {
                    lamp.turn();
                }
                lamp.moved(n);
            }
            lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
            let end = lamp.ended.iter().find(|end| end.ask == "a1").unwrap();
            // From its first ask, not from when it was asked for, 700 ms before.
            let since_ms = (pai_ipc::monotonic_us() - at_us) / 1_000;
            assert!(
                (120..=since_ms).contains(&end.took_ms),
                "{} of {since_ms}",
                end.took_ms
            );
        }
    }

    /// Two lamps begin at their moment or not at all: an act whose moment is past when it is asked asks for
    /// nothing, and its end says why.
    #[test]
    fn an_act_whose_moment_is_past_does_not_begin_and_says_so() {
        let mut lamp = Lamp::new("past", SWAYS);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        let now = pai_ipc::monotonic_us();
        let asked = json!({"id": "a1", "at_us": now, "cause": "a1", "asked_by": "a1", "from": "talk",
            "action": {"kind": "act", "what": "sway"}, "when": {"at_us": now - 1}});
        lamp.requests.publish_json(now, &asked).unwrap();
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Dropped, Some("late".into()))]);
        assert!(lamp.act.playing.is_none());
        assert_eq!((lamp.moves(), lamp.lit.len()), (0, 0));
        // The next one has its turn.
        lamp.ask("a2", "act", "sway");
        lamp.until("its first move", |lamp| lamp.moves() == 1);
    }

    /// An act that lit the ring and asked for no move is told as the light's, with the time it shone: nobody
    /// is told that the lamp moved.
    #[test]
    fn an_act_that_only_lights_is_the_lights() {
        let shows = r#"
            echo '{"id": "light", "action": {"kind": "light", "what": "blue", "args": {"level": 4}}}'
            sleep 0.3; echo '{"done": true}'"#;
        let mut lamp = Lamp::new("lights", shows);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        // From the turn its light went out in, to the turn it ended in.
        let turned = |lamp: &mut Lamp, so: fn(&Lamp) -> bool| {
            let mut now = 0;
            while !so(lamp) {
                now = pai_ipc::monotonic_us();
                lamp.turn_at(now);
            }
            now
        };
        let lit_us = turned(&mut lamp, |lamp| !lamp.lit.is_empty());
        let over_us = turned(&mut lamp, |lamp| !lamp.end_of("a1").is_empty());
        let end = lamp.ended.iter().find(|end| end.ask == "a1").unwrap();
        assert_eq!((end.who, end.outcome), (pai_msgs::Actor::Light, Went::Did));
        assert_eq!(end.took_ms, (over_us - lit_us) / 1_000);
        assert_eq!(lamp.moves(), 0);
    }

    /// A show a person asked for keeps the ring until it is over: a mark in the lamp's words, an idea of its own and
    /// the light for the call it answers are passed over. What a person asks for since goes, and the light for a newer call.
    #[test]
    fn a_show_somebody_asked_for_keeps_the_ring_until_it_is_over() {
        let show = r#"echo '{"id": "light", "action": {"kind": "light", "what": "blue"}}'; sleep 1; echo '{"done": true}'"#;
        let mut lamp = Lamp::new("show", show);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        for (line, at_us) in [("l-0", 500), ("l-1", 1_000), ("l-2", 2_000)] {
            lamp.act.turns.line_ended(line, at_us);
        }
        let now = pai_ipc::monotonic_us();
        let show = json!({"id": "a1", "at_us": now, "cause": "l-1", "asked_by": "l-1", "from": "talk",
            "action": {"kind": "act", "what": "sway"}});
        lamp.requests.publish_json(now, &show).unwrap();
        lamp.until("its light", |lamp| !lamp.lit.is_empty());
        let called = |line: Value| json!({"cause": ActRequest::CALLED, "args": {"line": line}});
        let mark = |line: &str| json!({"when": {"of": line, "mark": "k1"}, "asked_by": line});
        let asks = [
            ("talk", mark("l-1"), false),
            ("talk", mark("l-2"), false),
            ("thought", json!({}), false),
            ("thought", json!({"asked_by": "l-1"}), false),
            ("thought", json!({"asked_by": "l-0"}), false),
            ("expression", called(json!("l-1")), false),
            ("expression", called(json!("l-0")), false),
            ("expression", called(Value::Null), true),
            ("expression", called(json!("l-2")), true),
            ("talk", json!({"asked_by": "l-2"}), true),
        ];
        let ask = |lamp: &mut Lamp, n: usize, from: &str, with: &Value| {
            let now = pai_ipc::monotonic_us();
            let mut ask = json!({"id": format!("n{n}"), "at_us": now, "cause": "l-1", "from": from,
                "action": {"kind": "light", "what": "red", "args": with["args"]}});
            if with["args"].is_null() {
                ask["action"]["args"] = json!({"level": 3});
            }
            for name in ["when", "asked_by", "cause"] {
                if let Some(value) = with.get(name) {
                    ask[name] = value.clone();
                }
            }
            let ask: ActRequest = serde_json::from_value(ask).unwrap();
            let gate = lamp.act.gate(now);
            lamp.act.turns.request(&ask, &gate, &|_| Some(true), now)
        };
        for (n, (from, with, goes)) in asks.iter().enumerate() {
            let taken = ask(&mut lamp, n, from, with);
            match goes {
                true => assert!(matches!(taken, turns::Taken::Given(_)), "{with}: {taken:?}"),
                false => assert_eq!(taken, turns::Taken::Passed("busy"), "{with}"),
            }
        }
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        let taken = ask(&mut lamp, 20, "thought", &json!({}));
        assert!(matches!(taken, turns::Taken::Given(_)), "{taken:?}");
    }

    /// A feeling's move is an act as any other: over, its light is given back, and the feeling's own
    /// light, which breathes on under it, shows again. Kept, the ring stood still for 30 s (26 Dec).
    #[test]
    fn the_light_of_a_feelings_act_ends_with_it() {
        let mut lamp = Lamp::new("a2feel", SWAYS);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        let now = pai_ipc::monotonic_us();
        let feels = json!({"id": "feeling-1", "at_us": now, "cause": "s1", "from": "expression",
            "action": {"kind": "act", "what": "sway"}});
        lamp.requests.publish_json(now, &feels).unwrap();
        lamp.until("its first move", |lamp| lamp.moves() == 1);
        lamp.moved(0);
        lamp.until("its second", |lamp| lamp.moves() == 2);
        assert_eq!(lamp.lit.len(), 1, "{:?}", lamp.lit);
        lamp.moved(1);
        lamp.until("its end", |lamp| !lamp.end_of("feeling-1").is_empty());
        lamp.until("its light is over", |lamp| lamp.lit.len() == 2);
        let of = |n: usize| lamp.lit[n]["claim"]["source"].clone();
        assert_eq!(of(0), of(1));
        assert!(lamp.act.lit.is_empty(), "{:?}", lamp.act.lit);
    }

    /// A person's stop ends an act whole: its script is gone, its light is given back, and no other
    /// move of it comes.
    #[test]
    fn a_stop_ends_an_acts_script_and_its_light() {
        let mut lamp = Lamp::new("a2", SWAYS);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its first move", |lamp| lamp.moves() == 1);
        let now = pai_ipc::monotonic_us();
        let stop = json!({"id": "stop-1", "at_us": now, "from": "gate", "said_us": now,
            "action": {"kind": "stop", "what": "said"}});
        let request: ActRequest = serde_json::from_value(stop).unwrap();
        lamp.act.stop(&GateStop::of(&request).unwrap(), now);
        assert!(lamp.act.playing.is_none());
        lamp.moved(0);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        for _ in 0..50 {
            lamp.turn();
        }
        assert_eq!(lamp.end_of("a1"), [(Went::Cut, Some("stopped".into()))]);
        let by = (Some("person".into()), Some("stop-1".into()));
        assert_eq!(lamp.cut_by("a1"), by);
        assert_eq!((lamp.moves(), lamp.lit.len()), (1, 2));
    }

    /// An act another ask takes the place of says whose: a nod the person asked for, or another act.
    #[test]
    fn an_act_cut_for_another_ask_names_it() {
        for (kind, what, why) in [("body", "look_up", "outranked"), ("act", "sway", "instead")] {
            let mut lamp = Lamp::new(&format!("a9{kind}"), SWAYS);
            lamp.until("the list", |lamp| lamp.act.library.has("sway"));
            let now = pai_ipc::monotonic_us();
            let own = json!({"id": "a1", "at_us": now, "cause": "s1", "from": "thought",
                "action": {"kind": "act", "what": "sway"}});
            lamp.requests.publish_json(now, &own).unwrap();
            lamp.until("its first move", |lamp| lamp.moves() == 1);
            lamp.ask("b1", kind, what);
            lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
            assert_eq!(lamp.end_of("a1"), [(Went::Cut, Some(why.into()))]);
            assert_eq!(
                lamp.cut_by("a1"),
                (Some("talk".into()), Some("b1".into())),
                "{kind}"
            );
        }
    }

    /// Two acts that begin at one time, as they do while a scene's clock stands still, are two: the second one's move was
    /// taken for the first one's, asked already.
    #[test]
    fn acts_that_begin_at_one_time_share_no_id() {
        let mut lamp = Lamp::new("a9t", SWAYS);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        let still = pai_ipc::monotonic_us();
        for (n, id) in ["a1", "b1"].into_iter().enumerate() {
            let from = ["thought", "talk"][n];
            let asked = json!({"id": id, "at_us": still, "cause": id, "from": from,
                "action": {"kind": "act", "what": "sway"}});
            lamp.requests.publish_json(still, &asked).unwrap();
            let from = Instant::now();
            while lamp.moves() == n {
                assert!(from.elapsed() < Duration::from_secs(5), "{id} never moved");
                lamp.turn_at(still);
            }
        }
        assert_ne!(lamp.move_id(0), lamp.move_id(1));
    }

    /// The next act marked in the same answer waits for the one before to end, and then plays.
    #[test]
    fn the_next_act_marked_in_an_answer_goes_as_the_one_before_ends() {
        let mut lamp = Lamp::new("a9marks", SWAYS);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        for id in ["a1", "a2"] {
            let now = pai_ipc::monotonic_us();
            let ask = json!({"id": id, "at_us": now, "cause": "l-7", "from": "talk",
                "action": {"kind": "act", "what": "sway"}, "when": {"of": "l-7", "mark": id}});
            lamp.requests.publish_json(now, &ask).unwrap();
            lamp.act.phrases.begins("l-7", id, now);
            lamp.until("the first one's move", |lamp| lamp.moves() == 1);
        }
        lamp.until("the next one's wait", |lamp| lamp.act.turns.waiting() == 1);
        for (id, last) in [("a1", 2), ("a2", 4)] {
            lamp.until("its first move", |lamp| lamp.moves() == last - 1);
            lamp.moved(last - 2);
            lamp.until("its second move", |lamp| lamp.moves() == last);
            lamp.moved(last - 1);
            lamp.until("its end", |lamp| !lamp.end_of(id).is_empty());
            assert_eq!(lamp.end_of(id), [(Went::Did, None)]);
        }
    }

    /// The voice gave a talk up before its first word, so it begins no phrase of it and tells no end of
    /// one: what was marked in it ends as the talk does, at once. A talk that answers the same line
    /// since keeps its marks, and so does any other speech.
    #[test]
    fn what_is_marked_in_a_talk_given_up_ends_with_it() {
        let mut lamp = Lamp::new("a9unsaid", SWAYS);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        let mark = |lamp: &mut Lamp, id: &str, of: &str| {
            let now = pai_ipc::monotonic_us();
            let ask = json!({"id": id, "at_us": now, "cause": of, "from": "talk",
                "action": {"kind": "act", "what": "sway"}, "when": {"of": of, "mark": id}});
            lamp.requests.publish_json(now, &ask).unwrap();
            lamp.turn();
        };
        let given_up = |lamp: &mut Lamp, ask: &str| {
            let now = pai_ipc::monotonic_us();
            let talk = Ended {
                ask: ask.into(),
                cause: None,
                who: pai_msgs::Actor::Voice,
                what: "say".into(),
            };
            let end = talk.outcome(Went::Dropped, "expired", now);
            lamp.act.tell_end(&end, now);
            for _ in 0..5 {
                lamp.turn();
            }
        };
        lamp.act.phrases.says("d-1", "l-7");
        mark(&mut lamp, "a1", "l-7");
        mark(&mut lamp, "a2", "l-8");
        mark(&mut lamp, "a3", "say-1");
        given_up(&mut lamp, "d-1");
        let over = [(Went::Dropped, Some("speech_over".into()))];
        assert_eq!(lamp.end_of("a1"), over);
        assert!(lamp.end_of("a2").is_empty() && lamp.end_of("a3").is_empty());
        // The lamp's own words are marked under their own ask.
        given_up(&mut lamp, "say-1");
        assert_eq!(lamp.end_of("a3"), over);
        // Another answer to that line is on its way by the time the first one's end is told.
        for ask in ["d-2", "d-3"] {
            lamp.act.phrases.says(ask, "l-8");
        }
        given_up(&mut lamp, "d-2");
        assert!(lamp.end_of("a2").is_empty());
        given_up(&mut lamp, "d-3");
        assert_eq!(lamp.end_of("a2"), over);
    }

    /// A light named beside a move waits for the body's word that this move plays, though it is asked
    /// before it; and an act that asks nothing more lets the head go as any turn does.
    #[test]
    fn a_light_begins_with_its_move_and_a_script_that_hangs_holds_nothing() {
        let hangs = r#"
            echo '{"id": "light", "with": "1", "action": {"kind": "light", "what": "red"}}'
            echo '{"id": "1", "action": {"kind": "body", "what": "look_up"}}'
            cat > /dev/null"#;
        let mut lamp = Lamp::new("a5", hangs);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its move", |lamp| lamp.moves() == 1);
        for _ in 0..20 {
            lamp.turn();
        }
        assert_eq!(lamp.lit.len(), 0, "{:?}", lamp.lit);
        lamp.act.plays_at = Some((pai_ipc::monotonic_us(), Some(lamp.move_id(0))));
        lamp.until("its light", |lamp| lamp.lit.len() == 1);
        lamp.moved(0);
        for _ in 0..20 {
            lamp.turn();
        }
        assert!(lamp.act.turns.has_head("a1"));
        let later = pai_ipc::monotonic_us() + turns::MOVE_HOLDS_US + 1;
        lamp.turn_at(later);
        assert!(!lamp.act.turns.has_head("a1"));
        assert!(lamp.act.playing.is_some(), "its light goes on");
        lamp.ask("n1", "body", "look_up");
        lamp.until("the look_up", |lamp| lamp.moves() == 2);
        assert!(lamp.act.playing.is_some());
    }

    /// A script that asks without end, and reads nothing, is one line a turn: everybody else's asks and
    /// a stop are read as ever. One that is told more than it reads has failed.
    #[test]
    fn a_script_that_floods_neither_deafens_nor_blocks_the_lamp() {
        let lights =
            r#"while :; do echo '{"id": "l", "action": {"kind": "light", "what": "red"}}'; done"#;
        let mut lamp = Lamp::new("a7", lights);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its lights", |lamp| lamp.lit.len() > 5);
        lamp.ask("n1", "light", "blue");
        lamp.until("another's light", |lamp| {
            lamp.lit.iter().any(|lit| lit["light"]["colour"] == "blue")
        });
        let now = pai_ipc::monotonic_us();
        let stop = json!({"id": "stop-1", "at_us": now, "from": "gate", "said_us": now,
            "action": {"kind": "stop", "what": "said"}});
        let request: ActRequest = serde_json::from_value(stop).unwrap();
        lamp.act.stop(&GateStop::of(&request).unwrap(), now);
        assert!(lamp.act.playing.is_none());

        let refused =
            r#"while :; do echo '{"id": "x", "action": {"kind": "body", "what": "fly"}}'; done"#;
        let mut lamp = Lamp::new("a8", refused);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Failed, Some("script".into()))]);
    }

    /// An act that waited for a move another had the body for ends as that move did, for the same
    /// reason and by the same one: only a script that broke is `script`.
    #[test]
    fn an_act_ends_as_the_move_it_could_not_go_on_without() {
        let nod = r#"echo '{"id": "1", "action": {"kind": "body", "what": "look_up"}}'; read end"#;
        let failed = r#"echo '{"failed": "dropped: hand", "id": "1"}'"#;
        let light = r#"echo '{"id": "light", "action": {"kind": "light", "what": "red"}}'"#;
        let by = || Some(("person".to_owned(), Some("touch-1".to_owned())));
        for (dir, script, went, told) in [
            (
                "c1",
                format!("{nod}; {failed}"),
                Went::Dropped,
                Went::Dropped,
            ),
            ("c2", format!("{nod}; {failed}"), Went::Cut, Went::Cut),
            ("c3", format!("{nod}; {failed}"), Went::Failed, Went::Failed),
            // Its light was seen, so it isn't one that never began.
            (
                "c4",
                format!("{light}; {nod}; {failed}"),
                Went::Dropped,
                Went::Cut,
            ),
        ] {
            let mut lamp = Lamp::new(dir, &script);
            lamp.until("the list", |lamp| lamp.act.library.has("sway"));
            lamp.ask("a1", "act", "sway");
            lamp.until("its move", |lamp| lamp.moves() == 1);
            let id = lamp.move_id(0);
            lamp.act.step_over(&id, went, Some("hand"), by());
            lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
            let end = lamp.ended.iter().find(|end| end.ask == "a1").unwrap();
            assert_eq!(
                (end.outcome, end.why.as_deref()),
                (told, Some("hand")),
                "{dir}"
            );
            assert_eq!(end.by.as_deref(), Some("person"));
            assert_eq!(end.by_ask.as_deref(), Some("touch-1"));
        }
        // A failure of its own, beside a move that was done.
        let own = format!(r#"{nod}; echo '{{"failed": "ValueError: size", "id": "1"}}'"#);
        let mut lamp = Lamp::new("c5", &own);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its move", |lamp| lamp.moves() == 1);
        lamp.moved(0);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Failed, Some("script".into()))]);
    }

    /// "Hey Lamp, do the dance" (the lamp of 26 Dec, 01:29): the act has its turn, then the body looks to
    /// who called, then its script asks for the first move. It waits for the end of the look, and then plays.
    #[test]
    fn a_persons_act_waits_for_the_end_of_the_look_to_who_called() {
        let nods = r#"
            echo '{"id": "light", "action": {"kind": "light", "what": "red"}, "with": "one"}'
            echo '{"id": "one", "action": {"kind": "body", "what": "look_up"}}'
            read end; case "$end" in *one*did*) ;; *) echo '{"failed": "no end", "id": "one"}'; exit;; esac
            echo '{"done": true}'"#;
        let looks = |lamp: &mut Lamp, looks| {
            let now = pai_ipc::monotonic_us();
            lamp.act.reflex_at = Some((now, looks));
            lamp.turn_at(now);
        };
        let mut lamp = Lamp::new("w1", nods);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its turn", |lamp| lamp.act.playing.is_some());
        let from = Instant::now();
        while lamp.act.playing.as_ref().unwrap().waits.is_empty() {
            assert!(from.elapsed() < Duration::from_secs(15), "never waits");
            looks(&mut lamp, true);
        }
        for _ in 0..50 {
            looks(&mut lamp, true);
        }
        assert_eq!((lamp.moves(), lamp.lit.len()), (0, 0), "during the look");
        assert_eq!(lamp.end_of("a1"), []);
        looks(&mut lamp, false);
        lamp.until("its move", |lamp| lamp.moves() == 1);
        lamp.moved(0);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Did, None)]);
        assert_eq!(lamp.moves(), 1, "asked of the body once");

        // A stop during the look ends it, and its move with it.
        let mut lamp = Lamp::new("w2", nods);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its turn", |lamp| lamp.act.playing.is_some());
        let from = Instant::now();
        while lamp.act.playing.as_ref().unwrap().waits.is_empty() {
            assert!(from.elapsed() < Duration::from_secs(15), "never waits");
            looks(&mut lamp, true);
        }
        let stop = GateStop {
            id: "p1".into(),
            by: pai_msgs::StopBy::Touch,
            at_us: pai_ipc::monotonic_us(),
            said_us: None,
        };
        lamp.act.stop(&stop, stop.at_us);
        looks(&mut lamp, false);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        for _ in 0..20 {
            looks(&mut lamp, false);
        }
        assert_eq!(lamp.moves(), 0, "stopped");
        let moves = lamp.ended.iter().filter(|end| end.what == "move.look_up");
        assert_eq!(moves.count(), 1, "its move has one end");

        // Asked for in the words of the answer ("Sure! [sway]"), which begin while the body still looks to
        // them: the whole act waits for the end of the look, and isn't lost with it.
        let mut lamp = Lamp::new("w3", nods);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        let now = pai_ipc::monotonic_us();
        let marked = json!({"id": "a1", "at_us": now, "cause": "l1", "from": "talk",
            "action": {"kind": "act", "what": "sway"}, "when": {"of": "l1", "mark": "m1"}});
        looks(&mut lamp, true);
        lamp.requests.publish_json(now, &marked).unwrap();
        looks(&mut lamp, true);
        lamp.act.phrases.begins("l1", "m1", now);
        for _ in 0..50 {
            looks(&mut lamp, true);
        }
        assert!(lamp.act.playing.is_none(), "during the look");
        assert_eq!(lamp.end_of("a1"), []);
        looks(&mut lamp, false);
        lamp.until("its move", |lamp| lamp.moves() == 1);
        lamp.moved(0);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Did, None)]);
    }

    /// "Dance for me", "[sway] Here I go!": with `pai-world` gone nobody knows whether somebody is in need, and
    /// the dance goes all the same, its light too, as its answer does. Its next move waits for the body's look to
    /// whoever calls meanwhile. A dance of the lamp's own doesn't begin.
    #[test]
    fn a_dance_marked_in_an_answer_needs_no_world() {
        let dances = r#"
            echo '{"id": "light", "action": {"kind": "light", "what": "red"}, "with": "one"}'
            echo '{"id": "one", "action": {"kind": "body", "what": "look_up"}}'
            read end; while :; do case "$end" in *one*did*) break;; esac; read end; done
            echo '{"id": "two", "action": {"kind": "body", "what": "look_down"}}'
            read end; while :; do case "$end" in *two*did*) break;; esac; read end; done
            echo '{"done": true}'"#;
        let mut lamp = Lamp::new("nw", dances);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.world = false;
        let now = pai_ipc::monotonic_us();
        let own = json!({"id": "o1", "at_us": now, "cause": "o1", "from": "thought",
            "action": {"kind": "act", "what": "sway"}});
        lamp.requests.publish_json(now, &own).unwrap();
        lamp.until("its end", |lamp| !lamp.end_of("o1").is_empty());
        assert_eq!(lamp.end_of("o1"), [(Went::Dropped, Some("held".into()))]);

        let marked = json!({"id": "a1", "at_us": now, "cause": "l1", "from": "talk",
            "action": {"kind": "act", "what": "sway"}, "when": {"of": "l1", "mark": "m1"}});
        lamp.requests.publish_json(now, &marked).unwrap();
        lamp.turn();
        let now = pai_ipc::monotonic_us();
        lamp.act.phrases.begins("l1", "m1", now);
        lamp.until("its first move", |lamp| lamp.moves() == 1);
        // Somebody calls, and the body looks to them as the first move ends.
        let looks = |lamp: &mut Lamp, looks| {
            let now = pai_ipc::monotonic_us();
            lamp.act.reflex_at = Some((now, looks));
            lamp.turn_at(now);
        };
        looks(&mut lamp, true);
        lamp.moved(0);
        let from = Instant::now();
        while (lamp.act.playing.as_ref()).is_some_and(|playing| playing.waits.is_empty()) {
            assert!(from.elapsed() < Duration::from_secs(15), "never waits");
            looks(&mut lamp, true);
        }
        assert_eq!((lamp.end_of("a1"), lamp.moves()), (Vec::new(), 1));
        looks(&mut lamp, false);
        lamp.until("its second move", |lamp| lamp.moves() == 2);
        lamp.moved(1);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Did, None)]);
        let red = |light: &&Value| light["light"]["colour"] == "red";
        assert!(lamp.lit.iter().any(|light| red(&light)), "{:?}", lamp.lit);
        let end = lamp.ended.iter().find(|end| end.ask == "a1").unwrap();
        assert_eq!(end.undone, []);
    }

    /// A move marked in the lamp's words waits behind an app's that plays, and goes if that ends within the
    /// words. Once they are all said it goes no further, however long the app's move is; behind the body's
    /// look to who called it still goes, as that is over in a moment.
    #[test]
    fn a_marked_move_behind_an_apps_ends_with_its_words() {
        for (name, plays, words_end_first, goes) in [
            ("w4", "other", false, true),
            ("w5", "other", true, false),
            ("w6", "look", true, true),
        ] {
            let mut lamp = Lamp::new(name, SWAYS);
            let bus = Bus::new(lamp.root.join("bus")).unwrap();
            let mut body = bus
                .publisher_declared(
                    pai_msgs::BodyNow::TOPIC,
                    &pai_msgs::BodyNow::declaration(),
                    "body",
                )
                .unwrap();
            let mut voice = bus
                .publisher_declared(
                    pai_msgs::VoicePhrase::TOPIC,
                    &pai_msgs::VoicePhrase::declaration(),
                    "voice",
                )
                .unwrap();
            let mut says = |plays: &str| {
                let now = pai_ipc::monotonic_us();
                let reflex = (plays == "look").then_some("called");
                let said = json!({"ask": null, "reflex": reflex, "other": plays == "other", "since_us": now});
                body.publish_json(now, &said).unwrap();
            };
            lamp.until("the list", |lamp| lamp.act.library.has("sway"));
            says(plays);
            lamp.until("it is told", |lamp| lamp.act.reflex_at.is_some());
            let now = pai_ipc::monotonic_us();
            let marked = json!({"id": "m1", "at_us": now, "cause": "l1", "from": "talk",
                "action": {"kind": "body", "what": "look_up"}, "when": {"of": "l1", "mark": "m1"}});
            lamp.requests.publish_json(now, &marked).unwrap();
            let begins = json!({"of": "l1", "mark": "m1", "at_us": now});
            voice.publish_json(now, &begins).unwrap();
            lamp.until("it waits", |lamp| lamp.act.turns.waiting() == 1);
            if words_end_first {
                let now = pai_ipc::monotonic_us();
                let over = json!({"of": "l1", "ended": "done", "at_us": now});
                voice.publish_json(now, &over).unwrap();
                for _ in 0..50 {
                    lamp.turn();
                }
            }
            let speech_over = (Went::Dropped, Some("speech_over".to_owned()));
            let ends = if goes { vec![] } else { vec![speech_over] };
            assert_eq!(lamp.end_of("m1"), ends, "{name}: while the other plays");
            assert_eq!(lamp.moves(), 0, "{name}");
            says("nothing");
            if goes {
                lamp.until("its move", |lamp| lamp.moves() == 1);
            }
            for _ in 0..50 {
                lamp.turn();
            }
            assert_eq!(lamp.moves(), usize::from(goes), "{name}: at the end");
        }
    }

    /// The body takes a move and first ends what it was at: the script hears when its move begins, once, and
    /// what it times by that move goes from there.
    #[test]
    fn a_script_hears_when_the_body_begins_its_move() {
        let script = r#"
            echo '{"id": "one", "action": {"kind": "body", "what": "look_up"}}'
            read said; case "$said" in *begins*one*|*one*begins*) ;; *) echo '{"failed": "no begin"}'; exit;; esac
            echo '{"id": "light", "action": {"kind": "light", "what": "red"}}'
            read end; case "$end" in *one*did*) ;; *) echo '{"failed": "told twice"}'; exit;; esac
            echo '{"done": true}'"#;
        let mut lamp = Lamp::new("g1", script);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its move", |lamp| lamp.moves() == 1);
        let plays = |lamp: &mut Lamp, what: Option<String>| {
            let now = pai_ipc::monotonic_us();
            lamp.act.plays_at = Some((now, what));
            lamp.turn_at(now);
        };
        for _ in 0..20 {
            plays(&mut lamp, Some("somebody-elses".into()));
        }
        assert!(lamp.lit.is_empty(), "before its move plays");
        let its = lamp.move_id(0);
        let from = Instant::now();
        while lamp.lit.is_empty() {
            assert!(from.elapsed() < Duration::from_secs(15), "never told");
            plays(&mut lamp, Some(its.clone()));
        }
        for _ in 0..20 {
            plays(&mut lamp, Some(its.clone()));
        }
        lamp.moved(0);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Did, None)]);
    }

    /// A move that played and came up short was seen, so an act whose next one is dropped was cut. One the
    /// body never played wasn't.
    #[test]
    fn an_act_whose_move_came_up_short_was_seen() {
        let two = r#"
            echo '{"id": "1", "action": {"kind": "body", "what": "look_up"}}'
            read end; case "$end" in *begins*) read end;; esac
            echo '{"id": "2", "action": {"kind": "body", "what": "look_up"}}'; read end
            echo '{"failed": "dropped: hand", "id": "2"}'"#;
        for (dir, plays, told) in [("e1", true, Went::Cut), ("e2", false, Went::Dropped)] {
            let mut lamp = Lamp::new(dir, two);
            lamp.until("the list", |lamp| lamp.act.library.has("sway"));
            lamp.ask("a1", "act", "sway");
            lamp.until("its move", |lamp| lamp.moves() == 1);
            let first = lamp.move_id(0);
            if plays {
                lamp.act.plays_at = Some((pai_ipc::monotonic_us(), Some(first.clone())));
                lamp.turn();
            }
            let (went, why) = (Went::Failed, if plays { "servo" } else { "not_known" });
            lamp.act.step_over(&first, went, Some(why), None);
            lamp.until("its next move", |lamp| lamp.moves() == 2);
            let next = lamp.move_id(1);
            lamp.act.step_over(&next, Went::Dropped, Some("hand"), None);
            lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
            assert_eq!(lamp.end_of("a1"), [(told, Some("hand".into()))], "{dir}");
        }
    }

    /// An act that goes on past a move it didn't get is done, and its end names that move.
    #[test]
    fn a_dance_with_its_middle_missing_says_so() {
        let dances = r#"
            echo '{"id": "1", "action": {"kind": "body", "what": "fly"}}'; read end
            echo '{"id": "2", "action": {"kind": "body", "what": "look_up"}}'; read end
            echo '{"done": true}'"#;
        let mut lamp = Lamp::new("b6", dances);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its move", |lamp| lamp.moves() == 1);
        lamp.moved(0);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        let end = lamp.ended.iter().find(|end| end.ask == "a1").unwrap();
        assert_eq!((&end.outcome, end.undone.len()), (&Went::Did, 1), "{end:?}");
        // A name the lamp does not know is not said on.
        assert_eq!(end.undone[0].what, "move");
        assert_eq!(end.undone[0].outcome, Went::Dropped);
    }

    /// A light that didn't come is named as a move is: one passed over here, and one the ring never showed. One that
    /// gave way to the act's own next light isn't missing. The act stays the body's.
    #[test]
    fn a_dance_whose_light_did_not_come_says_so() {
        let dances = r#"
            echo '{"id": "1", "action": {"kind": "light", "what": "no such colour"}}'
            echo '{"id": "2", "action": {"kind": "light", "what": "red"}}'
            echo '{"id": "3", "action": {"kind": "light", "what": "green"}}'
            echo '{"id": "4", "action": {"kind": "body", "what": "look_up"}}'
            read end; while :; do case "$end" in *'"4"'*did*) break;; esac; read end; done
            echo '{"done": true}'"#;
        let person = || Some(("person".to_owned(), None));
        for (dir, went, by) in [("u1", Went::Dropped, person()), ("u2", Went::Did, None)] {
            let mut lamp = Lamp::new(dir, dances);
            lamp.until("the list", |lamp| lamp.act.library.has("sway"));
            lamp.ask("a1", "act", "sway");
            lamp.until("its move", |lamp| lamp.moves() == 1 && lamp.lit.len() == 2);
            let light = |n: usize| lamp.lit[n]["id"].as_str().unwrap().to_owned();
            let (red, green) = (light(0), light(1));
            let its_own = Some(("pai-act".to_owned(), None));
            (lamp.act).step_over(&red, Went::Cut, Some("replaced"), its_own);
            let why = by.as_ref().map(|_| "outranked");
            lamp.act.step_over(&green, went, why, by.clone());
            lamp.moved(0);
            lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
            let end = lamp.ended.iter().find(|end| end.ask == "a1").unwrap();
            assert_eq!((end.who, end.outcome), (pai_msgs::Actor::Body, Went::Did));
            let missed = |why: &str, by: Option<&str>| Undone {
                what: "light".into(),
                outcome: Went::Dropped,
                why: why.into(),
                by: by.map(str::to_owned),
            };
            let mut told = vec![missed("empty", None)];
            told.extend(by.map(|_| missed("outranked", Some("person"))));
            assert_eq!(end.undone, told, "{dir}");
        }
    }

    /// What an act's function is given are its own words, never who asked for it.
    #[test]
    fn an_acts_function_is_not_told_who_asked() {
        let told = r#"case "$first" in *source*|*priority*) echo '{"failed": "told"}';; *size*) echo '{"done": true}';; esac"#;
        let mut lamp = Lamp::new("b5", told);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        let now = pai_ipc::monotonic_us();
        let request = json!({"id": "s1", "at_us": now, "from": "skill", "action": {"kind": "act",
            "what": "sway", "args": {"source": "skill:tea", "priority": "normal", "size": 0.5}}});
        lamp.act
            .begin(serde_json::from_value(request).unwrap(), now);
        lamp.until("its end", |lamp| !lamp.end_of("s1").is_empty());
        assert_eq!(lamp.end_of("s1"), [(Went::Did, None)]);
    }

    /// One act whose name won't do is left out alone, and a list that breaks off is asked for again.
    #[test]
    fn one_bad_name_takes_no_other_act_away() {
        let mut lamp = Lamp::new("a9", "exit");
        let list = r#"read first; if [ ! -e "$0/tried" ]; then touch "$0/tried"; exit; fi
            D=$(printf '0a%.0s' $(seq 32)); echo '{"acts": [{"name": "Wave", "line": "It waves.", "digest": "'$D'"},
            {"name": "nap", "line": "It naps.", "digest": "none"},
            {"name": "bow", "line": "It bows.", "digest": "'$D'", "open": true}]}' | tr -d '\n'; echo"#;
        lamp.act.library(acts::Library::new(
            acts::Runner::Command(vec!["sh".into(), "-c".into(), list.into()]),
            vec![lamp.root.join("lib")],
        ));
        lamp.until("the list", |lamp| lamp.act.library.has("bow"));
        assert!(!lamp.act.library.has("Wave"));
        assert_eq!(lamp.act.library.left_out.len(), 2);
        assert!(lamp.act.library.list.acts[0].open);
        let before = lamp.act.library.files();
        std::fs::create_dir_all(lamp.root.join("lib/poses")).unwrap();
        std::fs::write(lamp.root.join("lib/poses/low.json"), "{}").unwrap();
        assert_ne!(
            lamp.act.library.files(),
            before,
            "a pose is part of its acts"
        );
    }

    /// An act that has let the head go is still its asker's: a lower rank's act doesn't take its place,
    /// and an agent's ends with its work.
    #[test]
    fn an_act_with_no_move_keeps_its_place_and_goes_with_its_work() {
        let lights = r#"echo '{"id": "light", "action": {"kind": "light", "what": "red"}}'; cat > /dev/null"#;
        let mut lamp = Lamp::new("b1", lights);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its light", |lamp| lamp.lit.len() == 1);
        lamp.turn_at(pai_ipc::monotonic_us() + turns::MOVE_HOLDS_US + 1);
        assert!(!lamp.act.turns.has_head("a1"));
        let now = pai_ipc::monotonic_us();
        let own = json!({"id": "s1-0", "at_us": now, "cause": "s1", "from": "thought",
            "action": {"kind": "act", "what": "sway"}});
        lamp.requests.publish_json(now, &own).unwrap();
        lamp.until("the lamp's own", |lamp| !lamp.end_of("s1-0").is_empty());
        assert_eq!(lamp.end_of("s1-0"), [(Went::Dropped, Some("busy".into()))]);
        assert_eq!(lamp.end_of("a1"), []);

        let mut lamp = Lamp::new("b2", lights);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        let now = pai_ipc::monotonic_us();
        let request: ActRequest = serde_json::from_value(json!({"id": "g1", "at_us": now,
            "from": "agent", "task": 7, "action": {"kind": "act", "what": "sway"}}))
        .unwrap();
        lamp.act.begin(request.clone(), now);
        lamp.until("its light", |lamp| lamp.lit.len() == 1);
        lamp.act.end_work(&request, 7, pai_ipc::monotonic_us());
        assert!(lamp.act.playing.is_none());
        lamp.until("its end", |lamp| !lamp.end_of("g1").is_empty());
        assert_eq!(lamp.end_of("g1"), [(Went::Cut, Some("withdrawn".into()))]);
        assert_eq!(lamp.lit.len(), 2, "given back: {:?}", lamp.lit);
    }

    /// The build's own library, laid out and played by the real program: its list is read, and the 529
    /// dance asks for a drawn move with its light beside it.
    #[test]
    fn the_builds_own_dance_is_played_by_its_file() {
        let mut lamp = Lamp::new("a6", "exit");
        let folder = lamp.root.join("carried");
        let own = crate::carried::lay_out(&folder).unwrap();
        lamp.act.library(acts::Library::new(
            acts::Runner::Command(crate::carried::command(&folder)),
            vec![own, lamp.root.join("added")],
        ));
        lamp.until("the list", |lamp| lamp.act.library.has("dance_529"));
        for name in [
            "music_hiphop",
            "music_groove",
            "dance_long",
            "excited",
            "laugh",
            "recoil",
            "goodbye",
        ] {
            assert!(lamp.act.library.has(name), "{name}");
        }
        let later = include_str!("../../../acts/later.json");
        let later: std::collections::BTreeMap<String, String> =
            serde_json::from_str(later).unwrap();
        for name in later.keys() {
            assert!(!lamp.act.library.has(name), "{name}");
            lamp.ask(name, "act", name);
            lamp.until("refused", |lamp| !lamp.end_of(name).is_empty());
            assert_eq!(
                lamp.end_of(name),
                [(Went::Dropped, Some("unknown_act".into()))],
                "{name}"
            );
        }
        assert_eq!(lamp.moves(), 0);
        lamp.ask("a1", "act", "dance_529");
        lamp.until("its first move", |lamp| lamp.moves() == 1);
        let first = lamp.moves.lock().unwrap()[0].clone();
        assert!(first["drawn"]["frames"].as_array().unwrap().len() > 50);
        lamp.act.plays_at = Some((pai_ipc::monotonic_us(), Some(lamp.move_id(0))));
        lamp.until("its light", |lamp| !lamp.lit.is_empty());
        assert_eq!(lamp.lit[0]["pixels"].as_array().map(Vec::len), Some(32));
        lamp.moved(0);
        lamp.until("its second part", |lamp| lamp.moves() == 2);
    }

    /// A script that goes with no last word has failed, and says so once; a name no file has is refused.
    #[test]
    fn a_script_that_breaks_ends_its_act_as_failed() {
        let mut lamp = Lamp::new("a3", "exit 1");
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        lamp.ask("a2", "act", "fly");
        lamp.until("the other's end", |lamp| !lamp.end_of("a2").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Failed, Some("script".into()))]);
        assert_eq!(
            lamp.end_of("a2"),
            [(Went::Dropped, Some("unknown_act".into()))]
        );
    }

    /// The list is told as it is, and again once a file is added: no restart.
    #[test]
    fn a_new_file_is_an_act_at_once() {
        let mut lamp = Lamp::new("a4", "exit");
        let count = r#"read first; n=$(ls "$0/acts" | wc -l | tr -d ' '); echo "{\"acts\": [{\"name\": \"act_$n\", \"line\": \"One.\", \"digest\": \"$(printf '0a%.0s' $(seq 32))\"}]}""#;
        lamp.act.library(acts::Library::new(
            acts::Runner::Command(vec!["sh".into(), "-c".into(), count.into()]),
            vec![lamp.root.join("lib")],
        ));
        lamp.until("the list", |lamp| lamp.act.library.has("act_1"));
        std::fs::write(lamp.root.join("lib/acts/wave.py"), "two").unwrap();
        lamp.until("the new list", |lamp| lamp.act.library.has("act_2"));
        let bus = Bus::new(lamp.root.join("bus")).unwrap();
        let kept = bus.latest(ActLibrary::TOPIC).unwrap().unwrap();
        let kept: ActLibrary = kept.parse().unwrap();
        assert_eq!(kept.acts[0].name, "act_2");
        // And each second as it stands: a mind that began to listen after it was read has it too.
        let mut later = bus
            .subscribe_typed(ActLibrary::TOPIC, "test", ActLibrary::TYPE)
            .unwrap();
        while later.recv(Duration::ZERO).unwrap().is_some() {}
        let from = Instant::now();
        while later.recv(Duration::ZERO).unwrap().is_none() {
            assert!(from.elapsed() < Duration::from_secs(15), "never said again");
            lamp.turn();
        }
    }

    /// The voice's door on the lamp's bus: each sound asked, and each one stopped.
    fn voice(lamp: &Lamp) -> mpsc::Receiver<(String, Value)> {
        let bus = Bus::new(lamp.root.join("bus")).unwrap();
        let mut door = pai_bus::action::Server::bind_private_for_test(
            &bus,
            pai_msgs::SAY_ACTION,
            pai_msgs::SAY_TYPE,
            "voice",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::service::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let (told, heard) = mpsc::channel();
        std::thread::spawn(move || {
            let mut goals = Vec::new();
            loop {
                if let Ok(Some(goal)) = door.recv_goal(Duration::from_millis(5)) {
                    let (ask, body) = (goal.call_id.clone(), goal.body.clone());
                    goals.push((door.accept(goal).unwrap(), ask.clone()));
                    if told.send((ask, body)).is_err() {
                        return;
                    }
                }
                if let Ok(Some(cancel)) = door.recv_cancel(Duration::ZERO) {
                    let of = goals.iter().find(|(goal, _)| *goal == cancel.goal_id);
                    let of = of.map(|(_, ask)| ask.clone()).unwrap_or_default();
                    let cut = json!({"outcome": "dropped"});
                    let over = pai_bus::action::Outcome::Cancelled;
                    let _ = door.finish(&cancel.goal_id, over, &cut);
                    let _ = told.send((of, Value::Null));
                }
            }
        });
        heard
    }

    impl Lamp {
        /// What the voice's door hears next.
        fn hears(
            &mut self,
            voice: &mpsc::Receiver<(String, Value)>,
            what: &str,
        ) -> (String, Value) {
            let from = Instant::now();
            loop {
                if let Ok(heard) = voice.try_recv() {
                    return heard;
                }
                assert!(from.elapsed() < Duration::from_secs(15), "never: {what}");
                self.turn();
            }
        }

        /// The voice's word that the sound `ask` ended so.
        fn sounded(&mut self, ask: &str, went: Went, why: &str) {
            let end = Ended {
                ask: ask.to_owned(),
                cause: Some("a1".into()),
                who: pai_msgs::Actor::Voice,
                what: SAY.into(),
            };
            let now = pai_ipc::monotonic_us();
            self.act.tell_end(&end.outcome(went, why, now), now);
        }

        /// The voice answers a person's line now, or nobody.
        fn answering(&mut self, line: Option<&str>) {
            let now = pai_ipc::monotonic_us();
            self.act.voice_at = now;
            self.act.turns.answering(line.map(|line| (line, now)));
        }
    }

    const MEOWS: &str = r#"
        echo '{"id": "s2", "action": {"kind": "talk", "what": "[sleepy, soft] Mrrrow?"}, "with": "one"}'
        echo '{"id": "one", "action": {"kind": "body", "what": "look_up"}}'
        echo '{"id": "s3", "action": {"kind": "talk", "what": "Prrrr."}}'
        for one in s3 s2 one; do read end; case "$end" in *begins*) read end;; esac; done
        echo '{"done": true}'"#;

    /// A sound of the act's own goes to the voice with its tags: one beside a move as that move begins,
    /// and only if it is made; the other now. It gives way to what the voice says to a person, and the
    /// act goes on and says at its end what of it wasn't heard.
    #[test]
    fn an_acts_sound_begins_with_its_move_and_gives_way_to_an_answer() {
        let mut lamp = Lamp::new("v1", MEOWS);
        let voice = voice(&lamp);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        let (now, body) = lamp.hears(&voice, "the sound for now");
        let of = |body: &Value| (body["text"].clone(), body["made_only"].clone());
        assert_eq!(of(&body), (json!("Prrrr."), json!(false)));
        assert_eq!(
            (&body["act"], &body["exact"], &body["skill"], &body["cause"]),
            (&json!(true), &json!(true), &json!("act"), &json!("a1"))
        );
        lamp.until("the move", |lamp| lamp.moves() == 1);
        lamp.sounded(&now, Went::Did, "");
        for _ in 0..20 {
            lamp.turn();
        }
        assert!(voice.try_recv().is_err(), "before its move plays");
        lamp.act.plays_at = Some((pai_ipc::monotonic_us(), Some(lamp.move_id(0))));
        let (beside, body) = lamp.hears(&voice, "the sound beside the move");
        assert_eq!(of(&body), (json!("[sleepy, soft] Mrrrow?"), json!(true)));
        lamp.answering(Some("l1"));
        assert_eq!(
            lamp.hears(&voice, "its stop"),
            (beside.clone(), Value::Null)
        );
        lamp.sounded(&beside, Went::Cut, "cancelled");
        assert_eq!(lamp.end_of("a1"), []);
        lamp.moved(0);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Did, None)]);
        let end = lamp.ended.iter().find(|end| end.ask == "a1").unwrap();
        let undone: Vec<_> = (end.undone.iter())
            .map(|missed| (missed.what.as_str(), missed.why.as_str()))
            .collect();
        assert_eq!(undone, [("say", "cancelled")]);
        assert!(voice.try_recv().is_err(), "stopped once");
    }

    /// A sound with no words goes to the voice by its name, and one the voice doesn't have is asked of nobody.
    #[test]
    fn an_acts_sound_with_no_words_goes_by_its_name() {
        let hums = r#"
            echo '{"id": "s1", "action": {"kind": "talk", "what": "moo", "args": {"sound": "moo"}}}'
            echo '{"id": "s2", "action": {"kind": "talk", "what": "hm", "args": {"sound": "hm"}}}'
            read a; read b; echo '{"done": true}'"#;
        let mut lamp = Lamp::new("v9", hums);
        let voice = voice(&lamp);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        let (hum, body) = lamp.hears(&voice, "the sound");
        assert_eq!(
            (&body["sound"], &body["act"], &body["text"], &body["cause"]),
            (&json!("hm"), &json!(true), &Value::Null, &json!("a1"))
        );
        lamp.sounded(&hum, Went::Did, "");
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
    }

    /// What the loudspeaker gave.
    #[derive(Default)]
    struct Heard {
        /// Its blocks of 20 ms so far, silent or not.
        blocks: u64,
        /// The ask whose sound came last.
        of: Option<String>,
        /// All it gave from the first sample that isn't silent, with every silence after that.
        sound: Vec<i16>,
    }

    /// `samples` without the silence before and after.
    fn sounding(samples: &[i16]) -> &[i16] {
        let from = samples.iter().position(|sample| *sample != 0);
        let to = samples.iter().rposition(|sample| *sample != 0);
        from.zip(to).map_or(&[], |(from, to)| &samples[from..=to])
    }

    /// The program that speaks and the speaker, over the lamp's bus, and what came out. They take turns in
    /// one thread, and a late block moves those after it: however busy the computer is, the voice has its
    /// look between two blocks, so a gap in the sound is one the programs made.
    fn speaks(lamp: &Lamp, voices: Vec<pai_speak::service::Setting>) -> Arc<Mutex<Heard>> {
        use pai_msgs::{SpeakerPlay, SpeakerPlayed};
        use pai_speak::serve::{Doors, NAME, Serve};
        let bus = Bus::new(lamp.root.join("bus")).unwrap();
        let goals = pai_bus::action::Server::bind_private_for_test(
            &bus,
            pai_msgs::SAY_ACTION,
            pai_msgs::SAY_TYPE,
            NAME,
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::service::Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let mut play =
            (bus.subscribe_typed(SpeakerPlay::TOPIC, "sound", SpeakerPlay::TYPE)).unwrap();
        let declared = SpeakerPlayed::declaration();
        let mut played =
            (bus.publisher_declared(SpeakerPlayed::TOPIC, &declared, "sound")).unwrap();
        let (root, of) = (bus.root().to_owned(), bus.clone());
        let (ready, is_ready) = mpsc::channel();
        let heard = Arc::new(Mutex::new(Heard::default()));
        let out = Arc::clone(&heard);
        std::thread::spawn(move || {
            let doors = Doors::for_a_test(&of, goals).unwrap();
            let mut serve = Serve::on(&of, doors, move || voices.clone()).unwrap();
            ready.send(()).unwrap();
            let (mut player, mut block) = (pai_sound::player::Player::default(), [0; 480]);
            while root.exists() {
                let next = Instant::now() + Duration::from_millis(20);
                loop {
                    if let Err(error) = serve.step() {
                        eprintln!("pai-speak ended: {error}");
                        return;
                    }
                    if Instant::now() >= next {
                        break;
                    }
                }
                while let Ok(Some(message)) = play.recv(Duration::ZERO) {
                    let (header, sound) = SpeakerPlay::split(&message.payload).unwrap();
                    let samples = sound.chunks_exact(2);
                    let samples = samples.map(|two| i16::from_le_bytes([two[0], two[1]]));
                    if header.of.is_some() {
                        out.lock().unwrap().of.clone_from(&header.of);
                    }
                    player.take(header, samples.collect());
                }
                player.fill(&mut block);
                let now = pai_ipc::monotonic_us();
                {
                    let mut heard = out.lock().unwrap();
                    heard.blocks += 1;
                    if !heard.sound.is_empty() || block.iter().any(|sample| *sample != 0) {
                        heard.sound.extend(block);
                    }
                }
                player.given(block.len(), now);
                for told in player.sounded(0, now) {
                    let _ = played.publish_json(now, &told);
                }
            }
        });
        is_ready.recv().unwrap();
        heard
    }

    /// A hand stays on the head until the lamp sleeps, through the programs one after the other: who asks
    /// for the breath, the gate, this one, the voice and the speaker. The breath is heard whole, sample for
    /// sample, and asked for once the lamp sleeps nobody hears any of it. The hand's time is the speaker's:
    /// a block played is 20 ms of it. It stands still from the ask to the first sound, as how long that
    /// takes here is the computer's.
    #[test]
    fn the_breath_is_heard_while_a_hand_puts_the_lamp_to_sleep() {
        use pai_expression::reflexes::{FALLING_ASLEEP, Reflexes, Told};
        use pai_msgs::{GateMaySay, HEAD_SLEEP_US, OwnSound};
        let breathes = r#"
            echo '{"id": "s1", "action": {"kind": "talk", "what": "breath", "args": {"sound": "breath"}}}'
            read end; echo '{"done": true}'"#;
        for too_late in [false, true] {
            let name = if too_late { "h2" } else { "h1" };
            let mut lamp = Lamp::of(FALLING_ASLEEP, name, breathes);
            let heard = speaks(&lamp, Vec::new());
            lamp.until("the list", |lamp| lamp.act.library.has(FALLING_ASLEEP));
            let bus = Bus::new(lamp.root.join("bus")).unwrap();
            let declared = GateMaySay::declaration();
            let mut says = (bus.publisher_declared(GateMaySay::TOPIC, &declared, "gate")).unwrap();
            let mut gate = pai_gate::Gate::new();
            let no_slide = json!({"stamp": {"clock_id": "c", "at_us": 1, "sequence": 1},
                "session_id": "s", "enabled": true, "ready": true, "buttons": [], "head_active": false,
                "base_ready": true, "base_tier": "none", "event_sequence": 0, "rejected_inputs": 0,
                "no_privacy_slide": true});
            gate.controls(&serde_json::from_value(no_slide).unwrap(), 1);
            gate.muted(pai_gate::Mute::Open);
            let mut reflexes = Reflexes::default();
            let came = pai_ipc::monotonic_us();
            let (mut asked, mut sent) = (None, false);
            let (mut there_us, mut blocks) = (0, 0);
            let from = Instant::now();
            while there_us < HEAD_SLEEP_US + 1_500_000 {
                assert!(from.elapsed() < Duration::from_secs(60), "no breath");
                {
                    let heard = heard.lock().unwrap();
                    let waits = sent && !too_late && heard.sound.is_empty();
                    // One at a time: where this thread was held up, the hand doesn't jump over the ask.
                    if heard.blocks > blocks && !waits {
                        there_us += 20_000;
                    }
                    blocks = heard.blocks;
                }
                let now = pai_ipc::monotonic_us();
                let sleeps = there_us >= HEAD_SLEEP_US;
                if sleeps {
                    gate.muted(pai_gate::Mute::PutToSleep);
                }
                let told = gate.may_say(now).unwrap();
                says.publish_json(now, &told).unwrap();
                let view = json!({"people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                    "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
                    "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
                    "privacy": "open", "muted": sleeps, "quiet_hours": false, "room": "quiet",
                    "at_ms": 1, "seq": 1, "people": [], "signals": {
                        "mute": {"muted": sleeps, "reason": sleeps.then_some("sleep")},
                        "held": [{"source": "head", "name": "head", "contact_id": 7,
                            "began_us": came}]}});
                let view = Told::of(&serde_json::from_value(view).unwrap()).unwrap();
                let due = reflexes.step(came + there_us, &view, false, true);
                asked = asked.or(due);
                if let Some(ask) = asked.take_if(|_| !too_late || sleeps) {
                    let ask = ActRequest { at_us: now, ..ask };
                    lamp.requests.publish_json(now, &ask).unwrap();
                    sent = true;
                }
                lamp.act.may_say_at = Some((now, told));
                lamp.act.hold_at = Some((now, Vec::new()));
                lamp.act.world_at = Some((now, Vec::new()));
                lamp.act.world_seen = Some(json!({}));
                lamp.act.poll(now);
                std::thread::sleep(Duration::from_millis(5));
            }
            let heard = heard.lock().unwrap();
            let came_out = sounding(&heard.sound);
            if too_late {
                assert!(sent && came_out.is_empty(), "heard in its sleep");
                continue;
            }
            let of = heard.of.as_deref().expect("no breath before the sleep");
            let breath = pai_speak::own_sound::samples(OwnSound::Breath, of);
            let breath = sounding(&breath);
            let same = (came_out.iter().zip(breath))
                .take_while(|(one, other)| one == other)
                .count();
            assert!(
                came_out == breath,
                "{} samples came out of {}, the first {same} as they were made",
                came_out.len(),
                breath.len()
            );
        }
    }

    /// A voice's service: a second and a half of sound for each ask.
    fn voice_service() -> pai_speak::service::Setting {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let _ = stream.read(&mut [0; 4_096]);
                let sound = [7, 0].repeat(36_000);
                let head = format!(
                    "HTTP/1.1 200 x\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    sound.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(&sound);
            }
        });
        pai_speak::service::Setting {
            provider: pai_speak::service::Provider::ElevenLabs,
            base_url,
            key: "k".to_owned(),
            voice: "Piper".to_owned(),
            model: "m".to_owned(),
            speed: 1.0,
        }
    }

    impl Lamp {
        /// What the mind asks at the door, and it is taken: given, or it waits its turn. The voice says how an
        /// answer ended before it says that it answers nobody, so what is asked between the two waits for the
        /// next look at the bus.
        fn mind(&mut self, asked: Value) {
            let bus = Bus::new(self.root.join("bus")).unwrap();
            let asker = std::thread::spawn(move || {
                let (name, stem) = (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM);
                let mut client =
                    pai_bus::service::Client::new_private(&bus, name, stem, "mind").unwrap();
                let id = asked["id"].as_str().unwrap();
                client.call(id, &asked, Duration::from_secs(5)).unwrap()
            });
            self.until("the door's answer", |_| asker.is_finished());
            let reply = asker.join().unwrap();
            assert_ne!(reply["turn"], "refused", "{reply}");
        }

        /// A piece of the talk `talk`, asked as `id`: an answer to `line`, or a remark.
        fn piece(&mut self, id: &str, line: Option<&str>, piece: Value) {
            let now = pai_ipc::monotonic_us();
            self.mind(
                json!({"id": id, "at_us": now, "cause": "d-1", "from": "talk", "piece": piece,
                "action": {"kind": "talk", "what": "answer", "answers": line,
                    "args": {"start_before_us": now + 9_000_000}}}),
            );
        }

        /// The move or the light `id`, marked by that name in the words of the speech `of`.
        fn marked(&mut self, id: &str, of: &str, (kind, what): (&str, &str)) {
            let now = pai_ipc::monotonic_us();
            let asked = json!({"id": id, "at_us": now, "cause": of, "from": "talk",
                "action": {"kind": kind, "what": what}, "when": {"of": of, "mark": id}});
            self.requests.publish_json(now, &asked).unwrap();
        }
    }

    /// What the talk writes into its words goes with them, through the program that speaks and this one: a
    /// light and a move of an answer, one of an answer cut in the middle and of the next to that same line,
    /// one of a remark, and one of a line said as written, whose speech is its ask though it answers a line.
    #[test]
    fn what_is_marked_in_the_words_goes_as_the_voice_says_them() {
        const MOVE: (&str, &str) = ("body", "look_up");
        let mut lamp = Lamp::new("p1", SWAYS);
        let _heard = speaks(&lamp, vec![voice_service()]);
        let done = || vec![(Went::Did, None)];

        // Its second mark comes with its second piece.
        let first = json!({"talk": "t-1", "n": 1, "text": "It is one. ",
            "marks": [{"id": "a-1-m1", "at": 0}]});
        lamp.marked("a-1-m1", "l-1", ("light", "warm"));
        lamp.piece("a-1", Some("l-1"), first);
        lamp.marked("a-1-m2", "l-1", MOVE);
        let rest = json!({"talk": "t-1", "n": 2, "text": "It is two.", "ended": "whole",
            "marks": [{"id": "a-1-m2", "at": 11}]});
        lamp.piece("a-1-2", Some("l-1"), rest);
        lamp.until("its light", |lamp| lamp.lit.len() == 1);
        assert_eq!(lamp.moves(), 0, "before its phrase");
        lamp.until("its move", |lamp| lamp.moves() == 1);
        assert_eq!(lamp.end_of("a-1"), [], "after its words");
        lamp.moved(0);
        lamp.until("its end", |lamp| !lamp.end_of("a-1").is_empty());
        assert_eq!(lamp.end_of("a-1"), done());

        // Cut in the middle: what was still to come goes no more.
        let three = json!({"talk": "t-2", "n": 1, "text": "It is one. It is two. It is three.",
            "ended": "whole", "marks": [{"id": "a-2-m1", "at": 11}, {"id": "a-2-m2", "at": 22}]});
        lamp.marked("a-2-m1", "l-2", MOVE);
        lamp.marked("a-2-m2", "l-2", MOVE);
        lamp.piece("a-2", Some("l-2"), three);
        lamp.until("the move before the cut", |lamp| lamp.moves() == 2);
        lamp.moved(1);
        lamp.mind(
            json!({"id": "w-2", "at_us": pai_ipc::monotonic_us(), "from": "talk",
            "action": {"kind": "withdraw", "what": "a-2"}}),
        );
        lamp.until("the cut", |lamp| !lamp.end_of("a-2-m2").is_empty());
        let speech_over = (Went::Dropped, Some("speech_over".to_owned()));
        assert_eq!(lamp.end_of("a-2-m2"), [speech_over]);
        lamp.until("its end", |lamp| !lamp.end_of("a-2").is_empty());
        assert_eq!(lamp.end_of("a-2")[0].0, Went::Cut);

        // The next answer to that line, one more after that one was said to its end, then a remark. Nothing goes
        // before the words it is marked in.
        let next = [("a-3", Some("l-2")), ("a-4", Some("l-2")), ("a-5", None)];
        for (nth, (id, line)) in (2..).zip(next) {
            let words = json!({"talk": format!("t-{id}"), "n": 1, "text": "It is four.",
                "ended": "whole", "marks": [{"id": format!("{id}-m1"), "at": 0}]});
            lamp.marked(&format!("{id}-m1"), line.unwrap_or(id), MOVE);
            for _ in 0..30 {
                lamp.turn();
            }
            assert_eq!(lamp.moves(), nth, "{id}: before its words");
            lamp.piece(id, line, words);
            lamp.until("its move", |lamp| lamp.moves() == nth + 1);
            lamp.moved(nth);
            lamp.until("its end", |lamp| !lamp.end_of(id).is_empty());
            assert_eq!(lamp.end_of(id), done(), "{id}");
        }

        // The mind has this one said itself.
        let bus = Bus::new(lamp.root.join("bus")).unwrap();
        let (name, stem) = (pai_msgs::SAY_ACTION, pai_msgs::SAY_TYPE);
        let mut says = pai_bus::action::Client::asking_private(&bus, name, stem, "mind").unwrap();
        let line = json!({"skill": "mind", "text": "It is five.", "exact": true, "cause": "d-5",
            "answers_line": "l-5", "marks": [{"id": "d-5-s1-m1", "at": 0}],
            "start_before_us": pai_ipc::monotonic_us() + 9_000_000});
        lamp.marked("d-5-s1-m1", "d-5-s1", MOVE);
        says.goal("d-5-s1", &line, Duration::from_secs(3))
            .unwrap()
            .unwrap();
        lamp.until("its move", |lamp| lamp.moves() == 6);
    }

    /// The body looks to who called as the act begins: its first move waits for the look's end, and the
    /// sound beside that move with it, so the two still begin together.
    #[test]
    fn a_sound_waits_with_the_move_it_is_beside() {
        let meow = r#"
            echo '{"id": "s2", "action": {"kind": "talk", "what": "Mrrrow?"}, "with": "one"}'
            echo '{"id": "one", "action": {"kind": "body", "what": "look_up"}}'
            read begins; read a; read b; echo '{"done": true}'"#;
        let mut lamp = Lamp::new("v4", meow);
        let voice = voice(&lamp);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        lamp.until("its turn", |lamp| lamp.act.playing.is_some());
        let looks = |lamp: &mut Lamp| {
            let now = pai_ipc::monotonic_us();
            lamp.act.reflex_at = Some((now, true));
            lamp.turn_at(now);
        };
        let from = Instant::now();
        while lamp.act.playing.as_ref().unwrap().waits.is_empty() {
            assert!(from.elapsed() < Duration::from_secs(15), "never waits");
            looks(&mut lamp);
        }
        for _ in 0..50 {
            looks(&mut lamp);
        }
        assert!(voice.try_recv().is_err(), "said during the look");
        lamp.act.reflex_at = None;
        lamp.until("the move", |lamp| lamp.moves() == 1);
        assert!(voice.try_recv().is_err(), "before its move plays");
        lamp.act.plays_at = Some((pai_ipc::monotonic_us(), Some(lamp.move_id(0))));
        let (sound, _) = lamp.hears(&voice, "the sound beside the move");
        lamp.moved(0);
        lamp.sounded(&sound, Went::Did, "");
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Did, None)]);
    }

    /// While the voice answers somebody an act's sound is left out, and so is one whose move is over:
    /// each ends once, and the act is done.
    #[test]
    fn an_acts_sound_is_left_out_while_somebody_is_answered() {
        let mut lamp = Lamp::new("v2", MEOWS);
        let voice = voice(&lamp);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.answering(Some("l1"));
        lamp.ask("a1", "act", "sway");
        lamp.until("the move", |lamp| lamp.moves() == 1);
        lamp.until("the sound left out", |lamp| {
            lamp.ended.iter().any(|end| end.what == SAY)
        });
        lamp.moved(0);
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Did, None)]);
        let sounds = lamp.ended.iter().filter(|end| end.what == SAY);
        let sounds: Vec<_> = sounds
            .map(|end| (end.outcome, end.why.as_deref(), end.cause.as_deref()))
            .collect();
        assert_eq!(
            sounds,
            [
                (Went::Dropped, Some("busy"), Some("a1")),
                (Went::Dropped, Some("late"), Some("a1"))
            ]
        );
        assert!(voice.try_recv().is_err(), "asked of nobody");
    }

    /// A person's stop ends the act and its sound.
    #[test]
    fn a_stop_ends_an_acts_sound() {
        let mut lamp = Lamp::new("v3", MEOWS);
        let voice = voice(&lamp);
        lamp.until("the list", |lamp| lamp.act.library.has("sway"));
        lamp.ask("a1", "act", "sway");
        let (sound, _) = lamp.hears(&voice, "its sound");
        let stop = GateStop {
            id: "p1".into(),
            by: pai_msgs::StopBy::Touch,
            at_us: pai_ipc::monotonic_us(),
            said_us: None,
        };
        lamp.act.stop(&stop, stop.at_us);
        assert_eq!(lamp.hears(&voice, "its stop"), (sound, Value::Null));
        lamp.until("its end", |lamp| !lamp.end_of("a1").is_empty());
        assert_eq!(lamp.end_of("a1"), [(Went::Cut, Some("stopped".into()))]);
    }
}
