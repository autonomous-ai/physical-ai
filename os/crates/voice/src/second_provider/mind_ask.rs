//! A line handed to `pai-mind` on the bus (`docs/brain-v3-contract.md`,
//! `mind/hear` and `mind/words`), in place of the loopback chat door: chosen
//! by `PAI_SECOND_AGENT_URL=bus:mind/hear`. The line goes by `mind/hear`,
//! which is answered at once; the answer's words are then asked for by
//! `mind/words`, again after each reply, and go on as [`ChatEvent`]s as the
//! door's do. Both are private services, so no topic carries a word.
//!
//! A line is handed over once, whatever happens: the mind may act on it. A
//! stream dropped (the lamp was talked over, told to stop, or touched) stops
//! the mind's answer within [`pai_bus::service::KEEP_EVERY`] or so.
use super::{
    net::{self, ChatEvent},
    overtaken::Overtook,
};
use futures_util::{
    StreamExt,
    stream::{self, BoxStream},
};
use pai_bus::{Bus, service::Client};
use pai_msgs::{
    AnswerEnd, Called, CalledWhy, EarlierLine, HearingTurn, MindHearReply, MindHearRequest,
    MindWordsReply, MindWordsRequest,
};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::VecDeque,
    io,
    path::Path,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::mpsc::{self, UnboundedSender};

/// The name the voice asks under.
const SOURCE: &str = "voice";
/// The one server whose replies are taken on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
const MIND: &[pai_bus::service::Writer] =
    &[pai_bus::service::Writer::new("pai-mind.service", "pai")];
/// How long the mind has to take a line: the contract's 100 ms, with room for
/// a loaded lamp. Past it the line has failed, as with a door that is shut.
const TAKEN_WITHIN: Duration = Duration::from_secs(1);
/// How long one ask for words waits: the mind's own hold, with room for a
/// loaded lamp.
const WORDS_WITHIN: Duration = Duration::from_millis(2 * MindWordsRequest::HOLD_MS as u64);
/// How long a stop waits to be heard. An answer whose stop is lost ends by
/// itself, unasked ([`MindWordsRequest::GONE_MS`]).
const STOP_WITHIN: Duration = Duration::from_millis(200);
/// A line the person ended longer ago than this is not the one handed over.
const LINE_ENDED_WITHIN_US: u64 = 5_000_000;

/// A line for the mind, the voice's own number for it, and what called it.
pub struct AgentLine {
    pub request: u64,
    /// None for a sound that cut the answer `cut` names and brought no words.
    pub words: String,
    pub why: CalledWhy,
    /// The request whose answer was cut last, and how many of its characters
    /// were heard, spaces left out.
    pub cut: Option<(u64, u32)>,
    /// None of that answer was played, as this line came first.
    pub unheard: bool,
    /// The lines called before it and never asked ([`super::overtaken`]).
    pub earlier: Vec<Overtook>,
    /// A care turn ([`crate::care_line::Care::is_turn`]).
    pub care: bool,
    /// What `pai-call` settled of it beside its call.
    pub was: Option<pai_msgs::LineWas>,
}

/// The mind's two asks, shared by the voice's answers one at a time.
#[derive(Clone, Default)]
pub(crate) struct MindAsk {
    bus: Option<Bus>,
    clients: Arc<Mutex<Option<Clients>>>,
    /// The newest lines handed over, by request, to name the one whose answer
    /// was cut.
    handed: Arc<Mutex<VecDeque<(u64, String)>>>,
}

/// The lines [`MindAsk::handed`] keeps.
const HANDED_KEPT: usize = 8;

struct Clients {
    hear: Client,
    words: Client,
}

type Out = UnboundedSender<net::Result<ChatEvent>>;

/// Why an answer ended before its end.
enum Stopped {
    /// Nobody listens any more.
    Cut,
    Failed(net::Error),
}

impl From<net::Error> for Stopped {
    fn from(error: net::Error) -> Self {
        Self::Failed(error)
    }
}

impl MindAsk {
    /// The asks on the bus at `root`.
    pub(crate) fn on(root: &Path) -> io::Result<Self> {
        Ok(Self {
            bus: Some(Bus::new(root)?),
            clients: Arc::default(),
            handed: Arc::default(),
        })
    }

    /// Hands `line` to the mind and gives its answer as it is written. The
    /// bus's calls block, so they have a thread of their own for as long as
    /// the answer lasts.
    pub(crate) fn send(&self, line: AgentLine) -> BoxStream<'static, net::Result<ChatEvent>> {
        let (out, events) = mpsc::unbounded_channel();
        let failed = out.clone();
        let ask = self.clone();
        let asking = std::thread::Builder::new()
            .name("mind-ask".into())
            .spawn(move || {
                let last = match ask.answer(&line, &out) {
                    Ok(()) => Ok(ChatEvent::Done),
                    Err(Stopped::Cut) => return,
                    Err(Stopped::Failed(error)) => Err(error),
                };
                let _ = out.send(last);
            });
        if asking.is_err() {
            let _ = failed.send(Err(net::Error::Transport("mind ask")));
        }
        drop(failed);
        stream::unfold(events, |mut events| async move {
            events.recv().await.map(|event| (event, events))
        })
        .boxed()
    }

    fn answer(&self, line: &AgentLine, out: &Out) -> Result<(), Stopped> {
        let bus = self.bus.as_ref().ok_or(net::Error::Transport("mind bus"))?;
        // The answer before this one, cut, lets go within a moment.
        let mut kept = self.clients.lock().unwrap_or_else(PoisonError::into_inner);
        if out.is_closed() {
            // Cut before its turn came: never handed over.
            return Err(Stopped::Cut);
        }
        if kept.is_none() {
            *kept = Some(Clients::on(bus).map_err(|error| told(&error))?);
        }
        let Some(clients) = kept.as_mut() else {
            return Err(net::Error::Transport("mind ask").into());
        };
        let request = self.request(bus, line)?;
        // Its id is chosen once, here: the voice says which line it answers
        // (`voice/now`) under the one the mind has.
        out.send(Ok(ChatEvent::Line(request.line.clone())))
            .map_err(|_| Stopped::Cut)?;
        let answered = clients.answer(&request, out);
        // A client whose reply socket may be gone is made again next time.
        if let Err(Stopped::Failed(net::Error::Transport(_))) = answered {
            *kept = None;
        }
        answered
    }

    /// [`request`], with what was heard of the answer cut last.
    fn request(&self, bus: &Bus, line: &AgentLine) -> net::Result<MindHearRequest> {
        let mut handed = self.handed.lock().unwrap_or_else(PoisonError::into_inner);
        let line_unheard = line.unheard;
        let cut = line.cut.and_then(|(of, heard)| {
            let (_, line) = handed.iter().rev().find(|(handed, _)| *handed == of)?;
            Some(pai_msgs::CutHeard {
                line: line.clone(),
                heard,
                unheard: line_unheard,
            })
        });
        let request = request(bus, line, cut)?;
        handed.push_back((line.request, request.line.clone()));
        while handed.len() > HANDED_KEPT {
            handed.pop_front();
        }
        Ok(request)
    }
}

/// `line` as the mind takes it: under the id `hearing/line` has for it, so
/// the mind's decision and memory's recall are of the same line, else one of
/// the voice's own: a line typed at a computer has none. Its
/// `who` is the one `hearing/line` placed that line on; a line of the
/// voice's own id is placed on nobody.
fn request(
    bus: &Bus,
    line: &AgentLine,
    cut: Option<pai_msgs::CutHeard>,
) -> net::Result<MindHearRequest> {
    let now = pai_bus::monotonic_us();
    let turn = turn_heard(bus, line.request, now);
    let id = named(line.request, turn.as_ref()).unwrap_or_else(own_id);
    let (who, face) = crate::hearing::apart(crate::hearing::placed(&id));
    let request = MindHearRequest {
        // Who `hearing/line` placed the same line on: the person the eyes saw
        // saying it, or nobody (`crate::hearing::placed`).
        who,
        face,
        words: line.words.trim().to_owned(),
        called: Called {
            open: true,
            why: Some(line.why),
        },
        // As its own `hearing/line` said it, else when the turn's state began,
        // the nearest time this side has.
        start_us: crate::hearing::began(&id)
            .or_else(|| turn.map(|turn| turn.since_us))
            .unwrap_or(now)
            .max(1),
        early: crate::hearing::is_early(&id),
        line: id,
        cut,
        care: line.care,
        // One with no line of its own was never judged, so never called.
        earlier: line
            .earlier
            .iter()
            .filter_map(|earlier| {
                let id = crate::hearing::line_of(earlier.request)?;
                let (who, face) = crate::hearing::apart(crate::hearing::placed(&id));
                Some(EarlierLine {
                    words: earlier.words.trim().to_owned(),
                    who,
                    face,
                    called: Called {
                        open: true,
                        why: Some(earlier.why),
                    },
                    start_us: crate::hearing::began(&id).unwrap_or(now).max(1),
                    early: crate::hearing::is_early(&id),
                    line: id,
                })
            })
            .collect(),
        was: line.was.clone(),
    };
    request
        .check()
        .map_err(|_| net::Error::Protocol("line for the mind"))?;
    Ok(request)
}

fn named(request: u64, turn: Option<&HearingTurn>) -> Option<String> {
    crate::hearing::line_of(request).or_else(|| turn.map(|turn| turn.line.clone()))
}

/// The id `hearing/line` has for the voice's line `request`; none for one
/// that was never on it.
pub(crate) fn line_heard(bus: &Bus, request: u64) -> Option<String> {
    named(
        request,
        turn_heard(bus, request, pai_bus::monotonic_us()).as_ref(),
    )
}

/// The voice's line `request` as `hearing/turn` keeps it, being said or only
/// just ended. Any other line's turn is not its own.
fn turn_heard(bus: &Bus, request: u64, now: u64) -> Option<HearingTurn> {
    let kept = bus.latest(HearingTurn::TOPIC).ok().flatten()?;
    let turn: HearingTurn = serde_json::from_value(kept.json().ok()?).ok()?;
    let newest = !kept.expired || now.saturating_sub(turn.since_us) <= LINE_ENDED_WITHIN_US;
    let ours = turn.request == Some(request);
    (ours && newest && turn.check().is_ok()).then_some(turn)
}

/// An id no other of this voice's has, after a restart too: the bus answers
/// one made again with the old one's reply.
fn own_id() -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    format!("voice-{ms:x}.{:x}-{made}", std::process::id())
}

/// Replies only from the mind's own service, as the kernel names it.
#[cfg(all(target_os = "linux", not(test)))]
fn client(bus: &Bus, name: &str, stem: &str) -> io::Result<Client> {
    Client::new_private_from(bus, name, stem, SOURCE, MIND)
}

/// Off Linux, and in a test's one process, no kernel names the mind.
#[cfg(not(all(target_os = "linux", not(test))))]
fn client(bus: &Bus, name: &str, stem: &str) -> io::Result<Client> {
    Client::new_private(bus, name, stem, SOURCE)
}

fn json(ask: &impl Serialize) -> net::Result<Value> {
    serde_json::to_value(ask).map_err(|_| net::Error::Protocol("ask of the mind"))
}

/// A call's failure as the chat door's is told: never any words.
fn told(error: &io::Error) -> net::Error {
    match error.kind() {
        io::ErrorKind::TimedOut => net::Error::Timeout("mind"),
        // The mind's own refusal.
        io::ErrorKind::Other => net::Error::Protocol("refusal from the mind"),
        _ => net::Error::Transport("mind"),
    }
}

impl Clients {
    fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            hear: client(bus, MindHearRequest::SERVICE, MindHearRequest::STEM)?,
            words: client(bus, MindWordsRequest::SERVICE, MindWordsRequest::STEM)?,
        })
    }

    /// One line's whole answer, its words sent on as they come.
    fn answer(&mut self, request: &MindHearRequest, out: &Out) -> Result<(), Stopped> {
        let answered = self.hand_over(request, out);
        // Not ended by the mind: it may still be answering, or acting.
        if matches!(
            answered,
            Err(Stopped::Cut | Stopped::Failed(net::Error::Timeout(_)))
        ) {
            self.stop(&request.line);
        }
        answered
    }

    fn hand_over(&mut self, request: &MindHearRequest, out: &Out) -> Result<(), Stopped> {
        let keep = || !out.is_closed();
        let reply = self
            .hear
            .call_while(&own_id(), &json(request)?, TAKEN_WITHIN, &keep)
            .map_err(|error| cut_or(&error))?;
        let reply: MindHearReply =
            serde_json::from_value(reply).map_err(|_| net::Error::Protocol("reply of the mind"))?;
        if !reply.accepted {
            return Err(net::Error::Status(503).into());
        }
        let mut from = 0;
        let mut heard = Instant::now();
        loop {
            let ask = MindWordsRequest {
                line: request.line.clone(),
                from,
                stop: false,
            };
            let reply = match self
                .words
                .call_while(&own_id(), &json(&ask)?, WORDS_WITHIN, &keep)
            {
                Ok(reply) => reply,
                // A late reply: asked again from the same place, nothing is
                // missed or said twice.
                Err(error)
                    if error.kind() == io::ErrorKind::TimedOut && heard.elapsed() < net::STALL =>
                {
                    continue;
                }
                Err(error) => return Err(cut_or(&error)),
            };
            let reply: MindWordsReply = serde_json::from_value(reply)
                .map_err(|_| net::Error::Protocol("words of the mind"))?;
            if !reply.words.is_empty() {
                heard = Instant::now();
            }
            from += u32::try_from(reply.words.len()).unwrap_or(u32::MAX);
            // Before the words they stand in, so that none of these plays
            // untold.
            for mark in reply.marks {
                out.send(Ok(ChatEvent::Mark(request.line.clone(), mark)))
                    .map_err(|_| Stopped::Cut)?;
            }
            for piece in reply.words {
                out.send(Ok(ChatEvent::Text(piece)))
                    .map_err(|_| Stopped::Cut)?;
            }
            match reply.ended {
                None if heard.elapsed() < net::STALL => {}
                None => return Err(net::Error::Timeout("mind").into()),
                Some(AnswerEnd::Whole) => return Ok(()),
                // Nothing said, as the model's usage limit is reached: told
                // as a chat service's own, so the lamp says so, and when it
                // comes back (`agent_reply::say_the_limit`, contract 0.93).
                Some(_)
                    if from == 0 && reply.why.as_deref() == Some(MindWordsReply::USAGE_LIMIT) =>
                {
                    return Err(net::Error::UsageLimit(reply.back_at).into());
                }
                // Nothing said: the mind failed this line, as the door's 502.
                Some(_) if from == 0 => return Err(net::Error::Status(502).into()),
                Some(_) => return Err(net::Error::Protocol("incomplete agent reply").into()),
            }
        }
    }

    fn stop(&mut self, line: &str) {
        let ask = MindWordsRequest {
            line: line.to_owned(),
            from: 0,
            stop: true,
        };
        if let Ok(ask) = json(&ask) {
            let _ = self.words.call(&own_id(), &ask, STOP_WITHIN);
        }
    }
}

fn cut_or(error: &io::Error) -> Stopped {
    if error.kind() == io::ErrorKind::Interrupted {
        Stopped::Cut
    } else {
        Stopped::Failed(told(error))
    }
}

#[cfg(test)]
mod tests;
