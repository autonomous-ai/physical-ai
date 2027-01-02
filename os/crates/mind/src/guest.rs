//! Whether the lamp's own words fit the moment they are about to be said in: people who talk to each other,
//! or somebody on the phone, aren't broken into for what can wait. The question whom a line was said to
//! ([`crate::for_me`]) has its answer a second after the thinking chose to say something, and the thinking
//! wasn't told of it: of forty lines between two people it put a remark into ten (the test lamp, 26 Dec;
//! #12964). So it is asked here, separately, and checked against the room once the words are there: a
//! model that words a remark and judges at once whether to say it says it.
use crate::for_me::{To, first_word_of, quoted};
use crate::model::{A_WORD, Ask, Piece};
use crate::moment::quiet;
use crate::{Mind, ago, clock};
use pai_msgs::WorldHappened;
use serde::Deserialize;
use serde_json::Value;
use std::time::{Duration, Instant};

/// Whether that talk of theirs still goes on, by what was said alone. And whether what the lamp means to
/// say can't wait. As one question the model gave up the one for the other: a talk with 26 s of silence in
/// it was over, and a danger was a remark. It was right in 45 of 59 such moments, and in 38 of 40 with
/// two (tests-9674's, 26 Dec).
const GOES_ON: &str = include_str!("guest.md");
const CANT_WAIT: &str = include_str!("guest-wait.md");
/// Asked beside the two where somebody has come to whom the lamp has said nothing. "Can it wait?" is yes for any hello, whoever stands there: 24 of
/// 24 were held by it, twice (our Qwen, 31 December).
const HELLO: &str = include_str!("guest-hello.md");

/// Beside somebody in need (contract 0.339): whether its words are of a danger in the room, and whether they
/// tell how somebody is or what they said. "Can't it wait?" alone took a secret for as urgent as a fire, 22 of
/// 24 times; the two together were right in 80 of 80 (Bench M2 (b) on #12992, 26 Dec).
const IN_DANGER: &str = include_str!("need-danger.md");
/// What the two of [`Mind::is_danger`] are called.
pub(crate) const A_DANGER: &str = "whether it is a danger";
const ABOUT_SOMEBODY: &str = include_str!("need-somebody.md");

/// Whom a line was said to, as the question is told it. None of what no person said.
fn whom(to: Option<To>) -> Option<&'static str> {
    Some(match to {
        Some(To::Person) => "to another person",
        Some(To::Phone) => "on the phone",
        Some(To::Themselves) => "to themselves",
        Some(To::Pet) => "to a pet",
        Some(To::Radio) => "from a radio or a television",
        Some(To::Nobody | To::Own | To::Lamp | To::Stop | To::Wait) => return None,
        None => "nobody knows to whom",
    })
}

pub(crate) type Answer = tokio::sync::mpsc::Receiver<Piece>;

/// Compare the time of the sound, not its changing age in the question. The lines, and when the newest words of somebody else's
/// were heard ([`whom`]: not the lamp's own, nor a line that no person said), told or not. And the newest that a person said, when and
/// whether on the phone: a television that goes on is no talk of theirs.
#[derive(PartialEq)]
struct Talk(Vec<Said>, u64, Option<(u64, bool)>);

/// One line of it.
#[derive(PartialEq)]
struct Said {
    at_us: u64,
    whom: &'static str,
    /// The number of the face that said it, and else whether nobody in view did, as far as the eyes know.
    face: Option<u64>,
    unseen: bool,
    words: String,
}

impl Talk {
    fn question(&self, now_us: u64) -> String {
        self.told(now_us, None)
    }

    /// For whether the talk goes on: each line said when and to whom, and when somebody's newest words were heard. Told only
    /// "46 s ago, to another person", an old line may be read as a talk still going on: a skill's line was kept back three times
    /// on Finn with nothing said since (31 Dec, #13317; not yet counted on a model, `tools/brain-counts/e23-repeat`).
    fn goes_on(&self, now_us: u64) -> String {
        let since = |at: u64| ago(Duration::from_micros(now_us.saturating_sub(at)));
        let line = |said: &Said| {
            format!(
                "- said {}, {}: {}",
                since(said.at_us),
                said.whom,
                quoted(&said.words)
            )
        };
        let mut lines: Vec<String> = self.0.iter().map(line).collect();
        lines.push(format!(
            "The newest words heard in the room were said {}.",
            since(self.1)
        ));
        lines.join("\n")
    }

    /// The same for whether somebody is to be greeted: with those before it to whom the lamp has said nothing yet, and who said each line as far as it
    /// is known. None with nobody new.
    fn with_newcomers(&self, world: &Value, now_us: u64) -> Option<String> {
        let new = newcomers(world, now_us);
        let who: String = new.iter().map(|one| one.told(self)).collect();
        (!new.is_empty()).then(|| {
            format!(
                "Who is here:\n{who}Said:\n{}",
                self.told(now_us, Some(&new))
            )
        })
    }

    /// With `new`: also who of them said a line, as far as it is known.
    fn told(&self, now_us: u64, new: Option<&[Newcomer]>) -> String {
        let line = |said: &Said| {
            let since = Duration::from_micros(now_us.saturating_sub(said.at_us));
            let by = match new {
                Some(new) if new.iter().any(|one| one.said(said)) => ", by the one who came",
                Some(_) if said.unseen => ", by nobody in view",
                _ => "",
            };
            format!(
                "- {}, {}{by}: {}",
                ago(since),
                said.whom,
                quoted(&said.words)
            )
        };
        self.0.iter().map(line).collect::<Vec<_>>().join("\n")
    }
}

/// Somebody to whom the lamp has said nothing since they came.
struct Newcomer {
    here_s: u64,
    place: &'static str,
    face: Option<u64>,
}

impl Newcomer {
    fn said(&self, line: &Said) -> bool {
        self.face.is_some() && self.face == line.face
    }

    /// That they are talking themselves stands with them: beside their lines alone, four of twelve were greeted into their own talk (our Qwen, 31
    /// December).
    fn told(&self, talk: &Talk) -> String {
        let since = crate::now::for_how_long(self.here_s.saturating_mul(1_000_000));
        let place = self.place;
        let talks = (talk.0.iter().rev().find(|line| self.said(line)))
            .map(|line| format!(", talking themselves, {}", line.whom))
            .unwrap_or_default();
        format!(
            "- somebody who came {since} ago, {place}{talks}; the lamp has said nothing to them yet\n"
        )
    }
}

/// Whether the lamp's own words go into a talk of others.
#[derive(Default)]
pub(crate) struct Guest {
    /// Why they are left unsaid.
    pub(crate) quiet: Option<&'static str>,
    /// They can't wait, by the model's clear word.
    pub(crate) cant_wait: bool,
    /// Others talk on, and they may be said beside that all the same: they greet whoever has just come.
    pub(crate) greets: bool,
    /// Their talk goes on, by its clear word.
    goes_on: bool,
    /// They can wait, by its clear word. Without one nobody knows, and a warning stays one.
    can_wait: bool,
    /// Nobody talks to anybody else, so it was never asked whether they can wait.
    nobody_talks: bool,
    /// What others said, as the questions were told it.
    said: String,
    /// Asked of the wish alone: the finished words can still change the answer.
    of_wish: bool,
}

/// Both answers belong to the same conversation. With no wish yet, ask about urgency when the words are ready.
pub(crate) struct Checking {
    talk: Talk,
    goes_on: Answer,
    urgent: Option<Answer>,
    /// Whether the wish greets somebody who has just come. None with nobody new, and with no wish yet.
    hello: Option<Answer>,
}

/// Those to whom the lamp has said nothing since they came. A hello has its moment, and in an office, where somebody always talks, all of
/// 13 were held (three films before a real lamp, 31 December). Empty where there is none, and where the world can't say.
fn newcomers(world: &Value, now_us: u64) -> Vec<Newcomer> {
    // Whoever is across the room is told no more then: they get no hello, and beside them nobody has counted what whoever sat down gets.
    if let Some(one) = by_the_look_alone(world, now_us) {
        return vec![one];
    }
    (world["people"].as_array().into_iter().flatten())
        .filter(|one| one["visit"]["id"].is_string() && one["visit"]["spoken"] != true)
        .filter_map(|one| {
            Some(Newcomer {
                here_s: one["here_s"].as_u64()?,
                place: match (one["near"].as_bool()?, one["facing"] == true) {
                    (true, true) => "close to the lamp and turned to it",
                    (true, false) => "close to the lamp",
                    (false, true) => "across the room and turned to it",
                    (false, false) => "across the room",
                },
                face: one["face"]["n"].as_u64(),
            })
        })
        .collect()
}

/// Whoever is known by a look alone, an arm or a sleeve at the lamp's own desk (`here.looked_us`, contract 0.580), with nobody in view near it: they
/// have no visit that says whether the lamp has spoken to them, so any word of its own since they came counts as one.
fn by_the_look_alone(world: &Value, now_us: u64) -> Option<Newcomer> {
    let list = |of: &Value| of.as_array().cloned().unwrap_or_default();
    let here = &world["here"];
    here["looked_us"].as_u64()?;
    let since_us = here["since_us"].as_u64()?;
    let near = list(&world["people"]).iter().any(|one| one["near"] == true);
    let spoken = list(&world["happened"]["entries"]).iter().any(|one| {
        one["said"].is_object() && one["at_us"].as_u64().is_some_and(|at| at >= since_us)
    });
    (!near && !spoken).then(|| Newcomer {
        here_s: now_us.saturating_sub(since_us) / 1_000_000,
        place: "at the desk",
        face: None,
    })
}

/// How long others have rested before their talk is asked about again for what it held back: as long as `pai-thought` lets them rest
/// before it asks for a remark (its `OTHERS_REST_US`).
const REST_US: u64 = 10_000_000;
/// The same where their newest words were on the phone: whoever listens there says nothing for longer. The minute after which `pai-world`
/// calls a talk over, and `pai-thought` a call.
const CALL_RESTS_US: u64 = 60_000_000;

/// What was said near the lamp and not to it, by `world`, oldest first, since anybody last spoke to it;
/// `to` knows whom each was said to. None when there is nothing.
fn told(world: &Value, to: impl Fn(&str) -> Option<To>, forgot_us: u64) -> Option<Talk> {
    let list = WorldHappened::deserialize(world.get("happened")?).ok()?;
    let mut lines = Vec::new();
    let (mut newest_us, mut theirs) = (None, None);
    for entry in list.entries.iter().rev() {
        let Some(heard) = &entry.heard else { continue };
        let said_to = entry.r#ref.as_deref().and_then(&to);
        // A "stop" or a "wait" is said to it too, though it opens no talk.
        let to_it = matches!(said_to, Some(To::Lamp | To::Stop | To::Wait));
        if entry.at_us <= forgot_us || to_it || list.to_the_lamp(entry) == Some(true) {
            break;
        }
        let whom = whom(said_to);
        if heard.words.is_some() && whom.is_some() {
            newest_us.get_or_insert(entry.at_us);
            if said_to != Some(To::Radio) {
                theirs.get_or_insert((entry.at_us, said_to == Some(To::Phone)));
            }
        }
        let words = heard.words.as_deref().filter(|_| !heard.care);
        // Until the judge has spoken, nobody says it wasn't to the lamp. It has once the model took it for somebody else's,
        // though it is seen first whether they answer it.
        let judged = said_to.is_some_and(To::for_others) || list.to_the_lamp(entry).is_some();
        if let (Some(words), Some(whom), true) = (words, whom, judged) {
            lines.push(Said {
                at_us: entry.at_us,
                whom,
                face: entry.face.as_ref().map(|face| face.n),
                unseen: heard.unseen,
                words: words.to_owned(),
            });
        }
    }
    lines.reverse();
    let newest_us = newest_us.unwrap_or_default();
    (!lines.is_empty()).then_some(Talk(lines, newest_us, theirs))
}

/// Whether both are so. The first that isn't ends it: a warning with its yes doesn't wait for another answer (Rooms 16 on
/// #13038, 28 Dec).
async fn both(one: impl Future<Output = bool>, other: impl Future<Output = bool>) -> bool {
    let so = |it: bool| it.then_some(()).ok_or(());
    tokio::try_join!(async { so(one.await) }, async { so(other.await) }).is_ok()
}

impl Mind {
    /// `line` was said `to` them, as the judge has it.
    pub(crate) fn was_said_to(&self, line: &str, to: To) {
        if let Ok(mut said) = self.said_to.lock() {
            said.retain(|(id, _)| id != line);
            said.push_back((line.to_owned(), to));
            while said.len() > crate::LINES_KEPT {
                said.pop_front();
            }
        }
    }

    /// The words of `line` so far are for others, or are no longer: as `call/pause` tells it (contract 0.389).
    pub(crate) fn words_are_for_others(&self, line: &str, others: bool) {
        if let Ok(mut now) = self.for_others.lock() {
            if others {
                *now = Some(line.to_owned());
            } else {
                now.take_if(|of| of == line);
            }
        }
    }

    /// Whom `line` was said to, as far as that is known: its settled verdict, or else that its words so far are for others.
    pub(crate) fn said_to_by_now(&self, line: &str) -> Option<crate::held::SaidTo> {
        let others = || {
            let now = self.for_others.lock().ok()?;
            (now.as_deref() == Some(line)).then_some(crate::held::SaidTo::Others)
        };
        self.senses.said_to(line).or_else(others)
    }

    fn their_talk(&self, world: &Value) -> Option<Talk> {
        let to = |line: &str| {
            let said = self.said_to.lock().ok()?;
            said.iter().find(|(id, _)| id == line).map(|(_, to)| *to)
        };
        told(world, to, self.senses.forgot_us())
    }

    /// Even a first remark can break into a conversation.
    pub(crate) fn others_talked(&self, world: Option<&Value>) -> bool {
        world.is_some_and(|world| self.their_talk(world).is_some())
    }

    /// Whether others talked within [`REST_US`], on the phone within [`CALL_RESTS_US`], or their talk was asked about just now (`asked_us`).
    /// Somebody's word to the lamp ends it.
    pub(crate) fn still_in_talk(&self, world: &Value, asked_us: u64) -> bool {
        let just_now = |at_us: u64, rest_us| clock::now_us().saturating_sub(at_us) < rest_us;
        (self.their_talk(world)).is_some_and(|Talk(.., theirs)| {
            just_now(asked_us, REST_US)
                || theirs.is_some_and(|(at_us, _)| just_now(at_us, REST_US))
                || Self::listens(theirs)
        })
    }

    /// Whether somebody whose newest words were on the phone may still be listening there.
    fn listens(theirs: Option<(u64, bool)>) -> bool {
        theirs.is_some_and(|(at_us, on_the_phone)| {
            on_the_phone && clock::now_us().saturating_sub(at_us) < CALL_RESTS_US
        })
    }

    /// Why what the lamp owes somebody waits while others talk, as [`Mind::guest_quiet`] has it of a remark, but for two things. A remark
    /// nobody could judge is let go of, and this is still owed: once they have rested, no answer about their talk keeps nothing back. And
    /// whoever listens on the phone is silent, which reads as an end: that is none yet.
    pub(crate) async fn talk_holds(&self, words: &str, until: Instant) -> Option<&'static str> {
        let guest = self.guest(words, until, None).await;
        let world = self.world().await.unwrap_or_default();
        match guest.quiet {
            None if guest.cant_wait || guest.greets => None,
            None => (self
                .their_talk(&world)
                .is_some_and(|talk| Self::listens(talk.2)))
            .then_some(quiet::OTHERS_TALK),
            Some(quiet::NO_VERDICT) if guest.goes_on => Some(quiet::OTHERS_TALK),
            Some(quiet::NO_VERDICT) if !self.still_in_talk(&world, 0) => None,
            why => why,
        }
    }

    fn urgency(&self, said: &str, wish: &str) -> Answer {
        let means = format!("Said:\n{said}\nThe lamp means to say: {}", quoted(wish));
        self.guest_ask(CANT_WAIT, means)
    }

    /// Whether it would be strange not to say `wish` now to somebody who has just come. None with nobody new.
    fn hello(&self, talk: &Talk, world: &Value, wish: &str) -> Option<Answer> {
        let beside = talk.with_newcomers(world, clock::now_us())?;
        let means = format!("{beside}\nThe lamp means to say: {}", quoted(wish));
        Some(self.guest_ask(HELLO, means))
    }

    /// Ask about their talk and the thinking's choice while finding the words.
    pub(crate) fn check_talk(&self, world: Option<&Value>, wish: Option<&str>) -> Option<Checking> {
        let world = world?;
        let talk = self.their_talk(world)?;
        let said = talk.question(clock::now_us());
        let goes_on = talk.goes_on(clock::now_us());
        Some(Checking {
            goes_on: self.guest_ask(GOES_ON, format!("Said:\n{goes_on}")),
            urgent: wish.map(|wish| self.urgency(&said, wish)),
            hello: wish.and_then(|wish| self.hello(&talk, world, wish)),
            talk,
        })
    }

    /// Why the lamp's own words must wait. With no talk to weigh, ask nothing.
    pub(crate) async fn guest_quiet(
        &self,
        words: &str,
        until: Instant,
        checking: Option<Checking>,
    ) -> Option<&'static str> {
        self.guest(words, until, checking).await.quiet
    }

    /// The same, with why its words may be said.
    pub(crate) async fn guest(
        &self,
        words: &str,
        until: Instant,
        checking: Option<Checking>,
    ) -> Guest {
        let Some(world) = self.world().await else {
            let quiet = checking.map(|_| quiet::NO_VERDICT);
            return Guest {
                quiet,
                ..Guest::default()
            };
        };
        let Some(talk) = self.their_talk(&world) else {
            return Guest {
                nobody_talks: true,
                ..Guest::default()
            };
        };
        let began = Instant::now();
        let told = talk.question(clock::now_us());
        // Somebody may have spoken, or the judge settled whom a line was for.
        // Never use an answer about the earlier talk in that case.
        let (answer, urgent, hello) = match checking {
            Some(check) if check.talk == talk => (check.goes_on, check.urgent, check.hello),
            _ => {
                let goes_on = talk.goes_on(clock::now_us());
                (
                    self.guest_ask(GOES_ON, format!("Said:\n{goes_on}")),
                    None,
                    None,
                )
            }
        };
        // Whoever has come may have got a word by now, or be gone.
        let hello = match newcomers(&world, clock::now_us()).is_empty() {
            true => None,
            false => hello.or_else(|| self.hello(&talk, &world, words)),
        };
        let greets = async {
            match hello {
                Some(hello) => Self::guest_word(hello, until).await.as_deref() == Some("yes"),
                None => false,
            }
        };
        let asked_of_wish = urgent.is_some();
        let urgent = urgent.unwrap_or_else(|| self.urgency(&told, words));
        let (goes_on, cant_wait) = tokio::join!(
            Self::guest_word(answer, until),
            Self::guest_word(urgent, until)
        );
        // Asked beside them, and waited for only where they alone would hold it: a warning doesn't wait for it.
        let held = goes_on.as_deref() != Some("no") && cant_wait.as_deref() != Some("yes");
        let greets = held && greets.await;
        // Only an end to their talk or a warning that cannot wait lets the
        // lamp break in. A missing verdict tells us neither.
        let why = match (goes_on.as_deref(), cant_wait.as_deref()) {
            (Some("no"), _) | (_, Some("yes")) => None,
            // A soft hello to whoever has just come stops nobody, and a minute later it is odd. It is no warning, and whom the lamp waits for keeps
            // their turn: `cant_wait` stays as it is.
            _ if greets => None,
            (Some("yes"), Some("no")) => Some(quiet::OTHERS_TALK),
            _ => Some(quiet::NO_VERDICT),
        };
        let can_wait = cant_wait.as_deref() == Some("no");
        let said = told;
        let told = |word: &Option<String>| word.clone().unwrap_or_else(|| "not known".into());
        eprintln!(
            "pai-mind: others talked near it: their talk goes on: {}, its own words can't wait: {}, it greets whoever came: {greets}: they are {} (asked, {} ms)",
            told(&goes_on),
            told(&cant_wait),
            if why.is_none() {
                "allowed"
            } else if asked_of_wish && can_wait {
                "held for the draft"
            } else {
                "left unsaid"
            },
            began.elapsed().as_millis()
        );
        Guest {
            quiet: why,
            cant_wait: cant_wait.as_deref() == Some("yes"),
            goes_on: goes_on.as_deref() == Some("yes"),
            greets,
            can_wait,
            said,
            of_wish: asked_of_wish,
            ..Guest::default()
        }
    }

    /// Only a remark held for their conversation can gain anything here.
    /// The draft may name a danger that the wish left out.
    pub(crate) async fn check_draft(&self, mut guest: Guest, words: &str, until: Instant) -> Guest {
        if std::mem::take(&mut guest.of_wish) && guest.can_wait && Instant::now() < until {
            let answer = Self::guest_word(self.urgency(&guest.said, words), until).await;
            match answer.as_deref() {
                Some("yes") => {
                    (guest.cant_wait, guest.can_wait) = (true, false);
                    guest.quiet = None;
                }
                Some("no") => {}
                // It could only have found a reason to speak at once. What was known before stands: told as nobody's verdict, a remark
                // that waits for the end of their talk was lost, 7 of 12 on 29 December (#13122).
                _ => guest.can_wait = false,
            }
            eprintln!(
                "pai-mind: the finished words can't wait: {}",
                answer.as_deref().unwrap_or("not known")
            );
        }
        guest
    }

    /// Somebody may be hurt, as another question has it. Whether that goes over whatever others say to each other: not if it
    /// can wait, as the `wish` has it and the finished `words` where they are others, and the words tell of no danger by
    /// themselves either. Then it is a remark like any other. That other question is asked of what people said too, and
    /// somebody's sore back made a warning of "Who is that?": six of fifteen remarks went into the middle of a talk (28 Dec, the
    /// first day among people). Whether it can wait is asked of it too, and a danger that somebody had just named could, 3 times
    /// of 20: with the words alone beside it, none of 60 remarks was a warning, and 19 of those 20 were (28 Dec, #13038).
    /// Where nobody else talks none of that was asked, and "Are you okay?" went out as a warning that stops for nobody, over the
    /// answer to it: there the finished `words` are asked about by themselves, after what was said `lately` (Reviewer 1 on #13080,
    /// 29 Dec). Without an answer by `until` it is a warning.
    pub(crate) async fn talks_over(
        &self,
        guest: impl Future<Output = Guest>,
        wish: Option<&str>,
        lately: &str,
        words: &str,
        until: Instant,
    ) -> bool {
        let can_wait = async {
            let guest = guest.await;
            if guest.nobody_talks {
                return !self.is_danger(lately, words, until).await;
            }
            if !guest.can_wait {
                return false;
            }
            let draft = async {
                match wish == Some(words) {
                    true => true,
                    false => self.check_draft(guest, words, until).await.can_wait,
                }
            };
            let means = format!("The lamp means to say: {}", quoted(words));
            let danger = Self::guest_word(self.guest_ask(IN_DANGER, means), until);
            both(draft, async { danger.await.as_deref() == Some("no") }).await
        };
        !tokio::time::timeout_at(until.into(), can_wait)
            .await
            .unwrap_or(false)
    }

    /// Somebody may be hurt, as another question has it, by what was `said` and what the lamp wishes to say. Whether that is such
    /// a danger that it is said once more to whoever left it open: it can't wait, or the `wish` tells of one by itself. "Is everything
    /// all right?" is none. That question alone called 5 of 40 small worries one; with these beside it 2 were, and 19 of 20 dangers
    /// (28 Dec, #13038). Without an answer by `until` it is a danger.
    pub(crate) async fn is_danger(&self, said: &str, wish: &str, until: Instant) -> bool {
        let means = format!("The lamp means to say: {}", quoted(wish));
        let wait = format!("Said:\n{said}\n{means}");
        let danger = !both(
            self.is_no_danger(CANT_WAIT, wait, until),
            self.is_no_danger(IN_DANGER, means, until),
        )
        .await;
        eprintln!("pai-mind: somebody may be hurt, and it is a danger: {danger}");
        danger
    }

    async fn is_no_danger(&self, question: &str, asked: String, until: Instant) -> bool {
        let ask = Ask::line(question.trim_end(), &asked, Vec::new()).of(A_DANGER, A_WORD);
        let word = Self::guest_word(self.model.ask(ask), until).await;
        word.as_deref() == Some("no")
    }

    /// The other way round: they can't wait. Over what others say goes only what may hurt somebody as well, by the finished
    /// `words`: "The light over there flickers." couldn't wait either. Each of the two alone called one remark in sixty a
    /// warning, both together none of 240 (Builder 4's count, 28 Dec). Without an answer by `until` it is a warning.
    pub(crate) async fn may_hurt(&self, guest: &Guest, words: &str, until: Instant) -> bool {
        let hurt = self.may_be_hurt(&guest.said, words, until).await;
        !matches!(hurt, Ok(Some(word)) if word == "no")
    }

    /// Whether the lamp's own `words`, all of them, may be said beside somebody in need: they are of a danger, and
    /// tell nothing of anybody. Without both answers by `until` they are kept, as all else of its own is then.
    pub(crate) async fn fits_beside_somebody_in_need(&self, words: &str, until: Instant) -> bool {
        let means = format!("The lamp means to say: {}", quoted(words));
        let (danger, somebody) = tokio::join!(
            Self::guest_word(self.guest_ask(IN_DANGER, means.clone()), until),
            Self::guest_word(self.guest_ask(ABOUT_SOMEBODY, means), until)
        );
        let fits = danger.as_deref() == Some("yes") && somebody.as_deref() == Some("no");
        eprintln!(
            "pai-mind: beside somebody in need its own words are {}",
            if fits { "a danger's: said" } else { "kept" }
        );
        fits
    }

    /// Whether the lamp's own `words` may warn of a danger: in the quiet night its owner set it says nothing else by itself. No
    /// answer is no "no": it is asked once more, and with none again they are said. One remark too many at night costs less than
    /// a fire nobody is told of (the laptop team, 28 Dec).
    pub(crate) async fn may_be_a_warning(&self, words: &str, until: Instant) -> bool {
        let means = format!("The lamp means to say: {}", quoted(words));
        let halfway = Instant::now() + until.saturating_duration_since(Instant::now()) / 2;
        for until in [halfway, until] {
            let ask = self.guest_ask(IN_DANGER, means.clone());
            if let Some(danger) = Self::guest_word(ask, until).await {
                return danger == "yes";
            }
        }
        eprintln!("pai-mind: nobody can tell whether its words warn of a danger: they are said");
        true
    }

    pub(crate) fn guest_ask(&self, question: &str, asked: String) -> Answer {
        let ask =
            Ask::line(question.trim_end(), &asked, Vec::new()).of("whether a guest may", A_WORD);
        self.model.ask(ask)
    }

    /// The model's yes or no to one of a guest's two questions, or none by `until`.
    pub(crate) async fn guest_word(answer: Answer, until: Instant) -> Option<String> {
        let word = tokio::time::timeout_at(until.into(), first_word_of(answer)).await;
        match word {
            Ok(Ok(word)) => ["yes", "no"]
                .into_iter()
                .find(|it| word.eq_ignore_ascii_case(it))
                .map(str::to_owned),
            Ok(Err(why)) => {
                eprintln!(
                    "pai-mind: whether its own words fit now isn't known: {}",
                    why.0
                );
                None
            }
            Err(_) => {
                eprintln!("pai-mind: whether its own words fit now wasn't known in time");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn heard(at_s: u64, line: &str, words: &str, open: Option<bool>) -> Value {
        let mut heard = json!({"words": words, "faced": false});
        if let Some(open) = open {
            heard["called"] = json!({"open": open});
        }
        let mut entry = json!({"kind": "heard", "at_us": at_s * S, "since_us": at_s * S, "n": at_s, "ref": line,
            "heard": heard});
        if let Some(open) = open {
            entry["to_the_lamp"] = json!(open);
        }
        entry
    }

    fn of(entries: Vec<Value>, forgot_s: u64) -> Option<String> {
        let world = json!({"happened": {"n": 99, "entries": entries}});
        let to = |line: &str| {
            let said = [
                ("l-1", To::Phone),
                ("l-2", To::Person),
                ("l-3", To::Nobody),
                ("l-6", To::Stop),
                ("l-8", To::Own),
            ];
            said.iter().find(|(id, _)| *id == line).map(|(_, to)| *to)
        };
        told(&world, to, forgot_s * S).map(|talk| talk.goes_on(100 * S))
    }

    /// The words of `os/tools/brain-counts/who-came/would_it_be_strange.py`: told is who has come and got no word yet, and of a line who said it only where
    /// the eyes know.
    #[test]
    fn whether_to_greet_is_told_who_has_just_come() {
        let mut lines = vec![
            heard(90, "l-1", "Is the window open?", Some(false)),
            heard(94, "l-2", "I think so.", Some(false)),
            heard(98, "l-4", "Then close it.", Some(false)),
        ];
        lines[0]["heard"]["unseen"] = json!(true);
        lines[1]["face"] = json!({"n": 7});
        let one = |n: u64, here_s: u64, near: bool, spoken: bool| {
            json!({"near": near, "facing": near, "here_s": here_s,
            "face": {"n": n, "ids": []}, "visit": {"id": format!("v-{n}"), "spoken": spoken}})
        };
        let of = |people: Value| {
            let world = json!({"people": people, "happened": {"n": 99, "entries": lines.clone()}});
            let talk = told(&world, |_| Some(To::Person), 0).expect("others talk");
            (talk.with_newcomers(&world, 100 * S), talk.question(100 * S))
        };
        let plain = "- 10 s ago, to another person: \"Is the window open?\"\n\
            - 6 s ago, to another person: \"I think so.\"\n\
            - 2 s ago, to another person: \"Then close it.\"";
        let (with, without) = of(json!([one(7, 3, true, false), one(8, 480, false, false)]));
        assert_eq!(
            with.unwrap(),
            "Who is here:\n\
             - somebody who came 3 s ago, close to the lamp and turned to it, talking themselves, to another person; the lamp has said nothing to them yet\n\
             - somebody who came 8 min ago, across the room; the lamp has said nothing to them yet\n\
             Said:\n\
             - 10 s ago, to another person, by nobody in view: \"Is the window open?\"\n\
             - 6 s ago, to another person, by the one who came: \"I think so.\"\n\
             - 2 s ago, to another person: \"Then close it.\""
        );
        assert_eq!(without, plain, "whether it can wait is asked as ever");
        // Of whom it has spoken to, of nobody, and by a world that can't say, it isn't asked.
        for nobody_new in [
            json!([one(7, 3, true, true)]),
            json!([]),
            json!([{"near": true, "here_s": 3}]),
        ] {
            assert_eq!(of(nobody_new).0, None);
        }
    }

    /// `unseen` in the same count: 12 of 12 greeted, twice (print 4649).
    #[test]
    fn whoever_only_a_look_knows_is_told_of_as_at_the_desk() {
        let line = heard(94, "l-2", "I think so.", Some(false));
        let said = |at_s: u64| json!({"kind": "said", "at_us": at_s * S, "since_us": at_s * S, "n": at_s, "said": {"text": "Hello!", "by": "lamp"}});
        let look = json!({"someone": true, "since_us": 96 * S, "looked_us": 98 * S});
        let one = |near: bool| {
            json!({"near": near, "facing": false, "here_s": 480, "face": {"n": 7, "ids": []},
            "visit": {"id": "v-7", "spoken": false}})
        };
        let who = |here: &Value, people: Value, entries: Vec<Value>| {
            let world =
                json!({"here": here, "people": people, "happened": {"n": 99, "entries": entries}});
            let talk = told(&world, |_| Some(To::Person), 0).expect("others talk");
            let told = talk.with_newcomers(&world, 100 * S)?;
            let who = told.split_once("\nSaid:")?.0;
            Some(who.strip_prefix("Who is here:\n")?.to_owned())
        };
        let desk =
            "- somebody who came 4 s ago, at the desk; the lamp has said nothing to them yet";
        let talk = || vec![line.clone()];
        assert_eq!(who(&look, json!([]), talk()).as_deref(), Some(desk));
        assert_eq!(
            who(&look, json!([one(false)]), talk()).as_deref(),
            Some(desk),
            "somebody at the back of the room changes nothing"
        );
        // A word of the lamp's from before they came was to somebody else; one since then was their hello.
        let mut spoken = vec![said(90), line.clone()];
        assert_eq!(who(&look, json!([]), spoken.clone()).as_deref(), Some(desk));
        spoken.push(said(97));
        assert_eq!(who(&look, json!([]), spoken), None);
        // Is a face near, the eyes have them; and known by a voice or a hand, `looked_us` is gone.
        let near = who(&look, json!([one(true)]), talk()).unwrap();
        assert!(near.contains("8 min ago, close to the lamp;"), "{near}");
        let voice = json!({"someone": true, "since_us": 96 * S, "heard_us": 98 * S});
        assert_eq!(who(&voice, json!([]), talk()), None);
    }

    #[test]
    fn it_is_told_what_was_not_said_to_it_since_anybody_last_spoke_to_it() {
        let talk = || {
            vec![
                heard(60, "l-0", "good morning", Some(false)),
                heard(70, "l-9", "Hey Lamp, what time is it?", Some(true)),
                heard(80, "l-1", "Say \"when\".", Some(false)),
                // Not settled: whether they answer it is still to be seen.
                heard(90, "l-2", "Is the window open?", None),
                heard(94, "l-3", "Hm hm.", Some(false)),
                heard(96, "l-4", "I think so.", Some(false)),
                heard(98, "l-5", "Can you close it?", None),
            ]
        };
        let told = of(talk(), 0).expect("others talked");
        assert_eq!(
            told,
            "- said 20 s ago, on the phone: \"Say 'when'.\"\n\
             - said 10 s ago, to another person: \"Is the window open?\"\n\
             - said 4 s ago, nobody knows to whom: \"I think so.\"\n\
             The newest words heard in the room were said 2 s ago."
        );
        // Long after the last words, both what was said and the quiet since are told as old: one line 46 s ago and nothing since.
        let old = of(vec![heard(54, "l-2", "Is the window open?", None)], 0).unwrap();
        assert_eq!(
            old,
            "- said 46 s ago, to another person: \"Is the window open?\"\n\
             The newest words heard in the room were said 46 s ago."
        );
        // Its own voice heard since, and a sound no person made, are nobody's newest words.
        let mine = vec![
            heard(54, "l-2", "Is the window open?", None),
            heard(90, "l-3", "Hm hm.", Some(false)),
            heard(99, "l-8", "I can open it for you.", Some(false)),
        ];
        assert_eq!(of(mine, 0).unwrap(), old);
        // The other questions are told the lines alone, as before.
        let world = json!({"happened": {"n": 99, "entries": [heard(54, "l-2", "Is the window open?", None)]}});
        let to = |line: &str| (line == "l-2").then_some(To::Person);
        let lines = super::told(&world, to, 0).unwrap().question(100 * S);
        assert_eq!(
            lines,
            "- 46 s ago, to another person: \"Is the window open?\""
        );
        // What was before a forget is told to nobody.
        let left = of(talk(), 90).expect("one is newer");
        assert!(
            !left.contains("window") && left.contains("I think so."),
            "{left}"
        );
        assert_eq!(of(talk(), 97), None);
        assert_eq!(of(talk()[..2].to_vec(), 0), None);
        assert_eq!(of(Vec::new(), 0), None);
        // "Stop" was to the lamp: what was said before it is no talk it comes into.
        let mut stopped = talk();
        stopped.push(heard(99, "l-6", "Stop.", Some(false)));
        stopped.last_mut().unwrap()["to_the_lamp"] = json!(true);
        assert_eq!(of(stopped.clone(), 0), None);
        // Nor when the mind has forgotten whom it was said to: the world keeps it.
        stopped.last_mut().unwrap()["ref"] = json!("l-7");
        assert_eq!(of(stopped, 0), None);
    }
}
