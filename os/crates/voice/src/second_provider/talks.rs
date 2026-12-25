//! The talks being said, a piece at a time (`voice/say`'s `talk` and `n`,
//! `docs/brain-v3-contract.md`): each piece's words go on as [`ChatEvent`]s
//! the moment they come, so an answer is made into sound as it is written.
//!
//! A talk that answers a heard line waits here for the turn that says it
//! ([`Talks::answer`]), whichever of the two comes first. Dropping that
//! answer (the lamp was talked over, told to stop, or touched) is what cuts
//! the talk: its next piece is refused [`CUT`], and its writer stops.
use super::net::{self, ChatEvent};
use futures_util::{
    StreamExt,
    stream::{self, BoxStream},
};
use pai_bus::{
    Bus,
    service::{Client, Server, Writer},
};
use pai_msgs::{AnswerEnd, MindDecision, TalkPiece};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::{
    sync::{
        Notify,
        mpsc::{self, UnboundedReceiver, UnboundedSender},
    },
    time::Instant,
};

/// The refusal of a piece of a talk nobody listens to any more.
pub(crate) const CUT: &str = "cut";
/// The refusal of a piece that follows one that never came.
pub(crate) const MISSING: &str = "piece_missing";
/// The refusal of a piece of a talk that isn't open: never begun, or over.
pub(crate) const UNKNOWN: &str = "unknown_talk";
/// The refusal of a talk past [`crate::say::MOST_WAITING`] open at once.
pub(crate) const BUSY: &str = "busy";

type Event = net::Result<ChatEvent>;

/// The voice's own service for them: `voice/say` is served by the process
/// that plays sound, and an answer is made in the second route's.
const NAME: &str = "voice/talk";
const STEM: &str = "pai_msgs/VoiceTalk";
const VOICE: &[Writer] = &[Writer::new("pai-voice.service", "root")];

/// One piece handed on, a talk stopped, or a line typed on the lamp itself
/// (`crate::typed_line`), which the process that hears says on `hearing/line`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Handed {
    Piece {
        piece: TalkPiece,
        /// With the first: the line it answers.
        line: Option<String>,
        begins_before_us: Option<u64>,
    },
    Stop {
        talk: String,
    },
    Typed {
        words: String,
        start_us: u64,
    },
}

/// The other process's side of [`Talks::serve`].
pub(crate) struct Hand(Client);

impl Hand {
    pub(crate) fn on(bus: &Bus) -> io::Result<Self> {
        #[cfg(all(target_os = "linux", not(test)))]
        let client = Client::new_private_from(bus, NAME, STEM, crate::bus_out::SOURCE, VOICE)?;
        // Off Linux, and in a test's one process, no kernel names the voice.
        #[cfg(not(all(target_os = "linux", not(test))))]
        let client = Client::new_private(bus, NAME, STEM, crate::bus_out::SOURCE)?;
        Ok(Self(client))
    }

    /// Hands it on under `id`, within `limit`: or the refusal's code, and
    /// `unavailable` when nobody took it.
    pub(crate) fn give(&mut self, id: &str, what: &Handed, limit: Duration) -> Result<(), String> {
        self.ask(id, what, limit).map(drop)
    }

    /// The `hearing/line` id of a line typed on the lamp, said there by now;
    /// none when the microphones are shut. An error when nobody took it.
    pub(crate) fn typed(
        &mut self,
        id: &str,
        words: &str,
        start_us: u64,
    ) -> Result<Option<String>, String> {
        const WITHIN: Duration = Duration::from_secs(1);
        let words = words.to_owned();
        let said = self.ask(id, &Handed::Typed { words, start_us }, WITHIN)?;
        Ok(said["line"].as_str().map(str::to_owned))
    }

    fn ask(&mut self, id: &str, what: &Handed, limit: Duration) -> Result<Value, String> {
        let body = serde_json::to_value(what).map_err(|_| "unavailable".to_owned())?;
        match self.0.call(id, &body, limit) {
            Ok(said) => Ok(said),
            Err(error) if error.kind() == io::ErrorKind::Other => Err(error.to_string()),
            Err(_) => Err("unavailable".to_owned()),
        }
    }
}

/// The minds running now, as the bus lists them: each shows it is alive on
/// `mind/decision` from its start, between decisions too. None when the bus
/// can't be read, which tells nothing of them.
pub(crate) fn minds(bus: &Bus) -> Option<Vec<(u32, String)>> {
    let running = bus.publishers(MindDecision::TOPIC).ok()?;
    Some(running.into_iter().map(|one| (one.pid, one.boot)).collect())
}

/// `answer`, for as long as a mind that ran as it was asked still runs. One that
/// is gone, or has started again since, has the line no more: the answer has
/// failed then, and the person is told, rather than waited for.
pub(crate) fn while_its_mind_runs(
    bus: Bus,
    answer: BoxStream<'static, Event>,
) -> BoxStream<'static, Event> {
    /// How often the bus is looked at: it lists what runs, and tells no end.
    const LOOK_EVERY: Duration = Duration::from_millis(250);
    let asked = minds(&bus);
    stream::unfold(Some((answer, bus, asked)), |state| async move {
        let (mut answer, bus, asked) = state?;
        loop {
            // What it wrote before it went is said first.
            tokio::select! {
                biased;
                event = answer.next() => return event.map(|event| (event, Some((answer, bus, asked)))),
                () = tokio::time::sleep(LOOK_EVERY) => {}
            }
            let (Some(asked), Some(now)) = (&asked, minds(&bus)) else {
                continue;
            };
            if !now.iter().any(|mind| asked.contains(mind)) {
                return Some((Err(net::Error::Transport("mind")), None));
            }
        }
    })
    .boxed()
}

/// The failed talk that stands for an answer to `line` nobody will write.
fn lost_of(line: &str) -> String {
    format!("{line}-lost")
}

struct Talk {
    id: String,
    /// The heard line it answers.
    line: String,
    /// Its turn may begin no later than this, on the host's clock.
    begins_before_us: Option<u64>,
    /// The number its next piece has.
    next: u32,
    /// Whether any of its words came.
    worded: bool,
    out: UnboundedSender<Event>,
    /// Its events until a turn takes them.
    waiting: Option<UnboundedReceiver<Event>>,
}

impl Talk {
    /// Nobody will hear more of it: its turn let it go, or none took it in
    /// time.
    fn let_go(&self, now_us: u64) -> bool {
        self.out.is_closed()
            || self.waiting.is_some() && self.begins_before_us.is_some_and(|by| by <= now_us)
    }
}

/// The talks open in this process.
#[derive(Clone, Default)]
pub(crate) struct Talks {
    open: Arc<Mutex<Vec<Talk>>>,
    begun: Arc<Notify>,
}

impl Talks {
    /// Takes the pieces the voice's other process hands on, on a thread of
    /// its own, for as long as this process lasts.
    pub(crate) fn serve(&self, bus: &Bus) -> io::Result<()> {
        self.serve_on(Server::bind_private(
            bus,
            NAME,
            STEM,
            crate::bus_out::SOURCE,
            VOICE,
        )?)
    }

    /// [`Self::serve`], with the voice's other process this test's own.
    #[cfg(test)]
    pub(crate) fn serve_for_test(&self, bus: &Bus) {
        let voice = pai_bus::service::Caller {
            pid: std::process::id(),
            uid: 0,
            unit: Some("pai-voice.service".into()),
        };
        let source = crate::bus_out::SOURCE;
        let server = Server::bind_private_for_test(bus, NAME, STEM, source, VOICE, voice);
        self.serve_on(server.unwrap()).unwrap();
    }

    fn serve_on(&self, mut server: Server) -> io::Result<()> {
        const READ_EVERY: Duration = Duration::from_millis(500);
        let talks = self.clone();
        std::thread::Builder::new()
            .name("voice-talk".into())
            .spawn(move || {
                loop {
                    match server.recv(READ_EVERY) {
                        Ok(Some(request)) => {
                            let taken = talks.handed(&request.body);
                            let reply = taken.map_err(str::to_owned);
                            if let Err(error) = server.reply(request, reply) {
                                eprintln!("pai-voice second: a talk's piece not answered: {error}");
                            }
                        }
                        Ok(None) => {}
                        Err(error) => {
                            eprintln!("pai-voice second: a talk's piece not read: {error}");
                            std::thread::sleep(READ_EVERY);
                        }
                    }
                }
            })
            .map(drop)
    }

    fn handed(&self, body: &Value) -> Result<Value, &'static str> {
        match Handed::deserialize(body).map_err(|_| "invalid_piece")? {
            Handed::Piece {
                piece,
                line,
                begins_before_us,
            } => {
                let now_us = pai_ipc::monotonic_us();
                self.take(piece, line.as_deref(), begins_before_us, now_us)?;
            }
            Handed::Stop { talk } => self.stop(&talk),
            Handed::Typed { words, start_us } => {
                let line = crate::hearing::typed_line(start_us, &words)?;
                return Ok(json!({ "line": line }));
            }
        }
        Ok(json!({}))
    }

    fn open(&self) -> std::sync::MutexGuard<'_, Vec<Talk>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes `piece`, read at `now_us`. The first opens its talk, the answer
    /// to `line`, whose turn begins before `begins_before_us` or not at all.
    /// One taken already is taken again, its words said once.
    pub(crate) fn take(
        &self,
        piece: TalkPiece,
        line: Option<&str>,
        begins_before_us: Option<u64>,
        now_us: u64,
    ) -> Result<(), &'static str> {
        let mut open = self.open();
        if piece.n == 1 && !open.iter().any(|talk| talk.id == piece.talk) {
            let line = line.ok_or(UNKNOWN)?;
            open.retain(|talk| !talk.let_go(now_us));
            if open.len() >= crate::say::MOST_WAITING {
                return Err(BUSY);
            }
            let (out, waiting) = mpsc::unbounded_channel();
            open.push(Talk {
                id: piece.talk.clone(),
                line: line.to_owned(),
                begins_before_us,
                next: 1,
                worded: false,
                out,
                waiting: Some(waiting),
            });
        }
        let at = open
            .iter()
            .position(|talk| talk.id == piece.talk)
            .ok_or(UNKNOWN)?;
        let talk = &mut open[at];
        if talk.let_go(now_us) {
            open.remove(at);
            return Err(CUT);
        }
        if piece.n < talk.next {
            return Ok(());
        }
        if piece.n > talk.next {
            return Err(MISSING);
        }
        talk.next += 1;
        let ended = piece.ended;
        if piece.withheld.is_some() {
            let _ = talk.out.send(Ok(ChatEvent::Withheld));
        }
        // Before the words they stand in, so that none of these plays untold.
        for mark in piece.marks {
            let _ = talk.out.send(Ok(ChatEvent::Mark(talk.line.clone(), mark)));
        }
        if !piece.text.is_empty() {
            talk.worded = true;
            let _ = talk.out.send(Ok(ChatEvent::Text(piece.text)));
        }
        match ended {
            None => {}
            Some(AnswerEnd::Whole) => {
                let _ = talk.out.send(Ok(ChatEvent::Done));
            }
            Some(AnswerEnd::Cut | AnswerEnd::Failed) => {
                let limit = piece.why.as_deref() == Some(TalkPiece::USAGE_LIMIT);
                talk.broke_off(limit.then_some(piece.back_at));
            }
        }
        if ended.is_some() && talk.waiting.is_none() {
            open.remove(at);
        }
        drop(open);
        self.begun.notify_waiters();
        Ok(())
    }

    /// The mind will not answer `line`, as what it waits for never reached it:
    /// the turn that waits for its answer, or begins to within
    /// [`net::STALL`], has a failed one.
    pub(crate) fn no_answer(&self, line: &str) {
        let now_us = pai_ipc::monotonic_us();
        let stall_us = u64::try_from(net::STALL.as_micros()).unwrap_or(u64::MAX);
        let failed = TalkPiece {
            talk: lost_of(line),
            n: 1,
            text: String::new(),
            marks: Vec::new(),
            ended: Some(AnswerEnd::Failed),
            why: None,
            back_at: None,
            withheld: None,
        };
        let _ = self.take(failed, Some(line), Some(now_us + stall_us), now_us);
    }

    /// Its writer stops the talk `id`: nothing more of it is said.
    pub(crate) fn stop(&self, id: &str) {
        let mut open = self.open();
        if let Some(at) = open.iter().position(|talk| talk.id == id) {
            open[at].broke_off(None);
            // One no turn took yet tells the turn that will.
            if open[at].waiting.is_none() {
                open.remove(at);
            }
        }
    }

    /// The answer to `line`, from its talk's first piece, which may have
    /// come already, until its end. One that never comes, or sends no word
    /// for [`net::STALL`], has failed.
    pub(crate) fn answer(&self, line: &str) -> BoxStream<'static, Event> {
        struct State {
            talks: Talks,
            line: String,
            events: Option<UnboundedReceiver<Event>>,
            heard: Instant,
            named: bool,
            over: bool,
        }
        let state = State {
            talks: self.clone(),
            line: line.to_owned(),
            events: None,
            heard: Instant::now(),
            named: false,
            over: false,
        };
        stream::unfold(state, |mut state| async move {
            if state.over {
                return None;
            }
            // The voice says which line it answers from here on
            // (`voice/now`), before a word of the answer has come.
            if !state.named {
                state.named = true;
                return Some((Ok(ChatEvent::Line(state.line.clone())), state));
            }
            let next = async {
                if state.events.is_none() {
                    state.events = Some(state.talks.begun(&state.line).await);
                }
                state.events.as_mut()?.recv().await
            };
            let event = tokio::time::timeout_at(state.heard + net::STALL, next)
                .await
                .unwrap_or(Some(Err(net::Error::Timeout("mind"))))
                .unwrap_or(Err(net::Error::Protocol("incomplete agent reply")));
            match &event {
                Ok(ChatEvent::Text(_)) => state.heard = Instant::now(),
                Ok(ChatEvent::Done) | Err(_) => state.over = true,
                Ok(_) => {}
            }
            Some((event, state))
        })
        .boxed()
    }

    /// The events of the talk that answers `line`, once there is one.
    async fn begun(&self, line: &str) -> UnboundedReceiver<Event> {
        loop {
            let begun = self.begun.notified();
            tokio::pin!(begun);
            // Before the look, so that a talk that opens after it wakes this.
            begun.as_mut().enable();
            if let Some(events) = self.waiting(line) {
                return events;
            }
            begun.await;
        }
    }

    /// Whether the answer to `line` is lost, once that is known: false when its
    /// talk has come, or a newer line's, which it goes along with, and when the
    /// mind tells nothing of it for [`net::STALL`], unless it is `sure` that it would have. The turn
    /// opened to say so finds a failed answer.
    pub(crate) async fn lost(&self, bus: &Bus, line: &str, sure: bool) -> bool {
        const LOOK_EVERY: Duration = Duration::from_millis(250);
        let asked = minds(bus);
        let by = Instant::now() + net::STALL;
        // What is being said to older lines. A remark is kept under its own name.
        let older: Vec<String> = self
            .open()
            .iter()
            .filter(|talk| talk.line != line)
            .map(|talk| talk.id.clone())
            .collect();
        loop {
            let begun = self.begun.notified();
            tokio::pin!(begun);
            begun.as_mut().enable();
            let come = self
                .open()
                .iter()
                .find(|talk| talk.id != talk.line && !older.contains(&talk.id))
                .map(|talk| talk.id == lost_of(line));
            if let Some(lost) = come {
                return lost;
            }
            tokio::select! {
                () = begun => continue,
                () = tokio::time::sleep_until(by) => {
                    if sure {
                        self.no_answer(line);
                    }
                    return sure;
                }
                () = tokio::time::sleep(LOOK_EVERY) => {}
            }
            if let (Some(asked), Some(now)) = (&asked, minds(bus))
                && !now.iter().any(|mind| asked.contains(mind))
            {
                self.no_answer(line);
            }
        }
    }

    /// Done once words of an answer to a person wait for their turn.
    pub(crate) async fn answer_waits(&self) {
        loop {
            let begun = self.begun.notified();
            tokio::pin!(begun);
            begun.as_mut().enable();
            let now_us = pai_ipc::monotonic_us();
            // A remark, which answers nobody, is kept under its own name.
            let waits = self.open().iter().any(|talk| {
                talk.worded
                    && talk.waiting.is_some()
                    && talk.line != talk.id
                    && !talk.let_go(now_us)
            });
            if waits {
                return;
            }
            begun.await;
        }
    }

    fn waiting(&self, line: &str) -> Option<UnboundedReceiver<Event>> {
        let mut open = self.open();
        let at = open
            .iter()
            .position(|talk| talk.line == line && talk.waiting.is_some())?;
        open[at].waiting.take()
    }
}

impl Talk {
    /// It ended before its end: with none of its words out, the line has no answer at all.
    /// `limit`: the model's service has given all it gives, and when it
    /// answers again, if it said.
    fn broke_off(&self, limit: Option<Option<i64>>) {
        let _ = self.out.send(Err(match limit {
            _ if self.worded => net::Error::Protocol("incomplete agent reply"),
            Some(back_at) => net::Error::UsageLimit(back_at),
            None => net::Error::Status(502),
        }));
    }
}

#[cfg(test)]
mod tests;
