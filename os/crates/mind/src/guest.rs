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
pub(crate) const IN_DANGER: &str = include_str!("need-danger.md");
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

/// Compare the time of the sound, not its changing age in the question.
#[derive(PartialEq)]
struct Talk(Vec<Said>);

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

<<<<<<< f161fd696b9ee89d117a13a539c7f617a199440a
    /// The same for whether somebody is to be greeted: with those before it to whom the lamp has said nothing yet, and who said each line as far as it
    /// is known. None with nobody new.
    fn with_newcomers(&self, world: &Value, now_us: u64) -> Option<String> {
        let new = newcomers(world);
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
=======
    /// The same for whether somebody is to be greeted: with whom it would be for in front, and which lines were theirs as far as it is known. None
    /// with nobody new.
    ///
    /// One of them alone: near before far, whoever has said nothing in this talk before those who have, and who came last. Told of two, the lamp left whoever stood
    /// silent beside somebody who talks without a word, 24 of 24 (our Qwen, 31 December).
    fn with_newcomer(&self, world: &Value, now_us: u64) -> Option<String> {
        let spoke = |one: &Newcomer| self.0.iter().any(|line| one.said(line));
        let new = (newcomers(world, now_us).into_iter())
            .min_by_key(|one| (!one.near, spoke(one), one.here_s))?;
        let who = new.told(self, now_us);
        Some(format!(
            "Who is here:\n{who}Said:\n{}",
            self.told(now_us, Some(&new))
        ))
    }

    /// With `new`: also which lines were theirs, as far as it is known.
    fn told(&self, now_us: u64, new: Option<&Newcomer>) -> String {
        let line = |said: &Said| {
            let since = Duration::from_micros(now_us.saturating_sub(said.at_us));
            let by = match new {
                Some(new) if new.said(said) => ", by the one who came",
>>>>>>> cb3fa19f8b51ef13b1fe1b2e33811983972b0e99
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

<<<<<<< f161fd696b9ee89d117a13a539c7f617a199440a
/// Somebody in view to whom the lamp has said nothing since they came.
struct Newcomer {
    here_s: u64,
    near: bool,
    facing: bool,
=======
/// Somebody to whom the lamp has said nothing since they came.
struct Newcomer {
    here_s: u64,
    near: bool,
    place: &'static str,
>>>>>>> cb3fa19f8b51ef13b1fe1b2e33811983972b0e99
    face: Option<u64>,
}

impl Newcomer {
    fn said(&self, line: &Said) -> bool {
        self.face.is_some() && self.face == line.face
    }

<<<<<<< f161fd696b9ee89d117a13a539c7f617a199440a
    /// That they are talking themselves stands with them: beside their lines alone, four of twelve were greeted into their own talk (our Qwen, 31
    /// December).
    fn told(&self, talk: &Talk) -> String {
        let since = crate::now::for_how_long(self.here_s.saturating_mul(1_000_000));
        let near = match self.near {
            true => "close to the lamp",
            false => "across the room",
        };
        let turned = if self.facing { " and turned to it" } else { "" };
        let talks = (talk.0.iter().rev().find(|line| self.said(line)))
            .map(|line| format!(", talking themselves, {}", line.whom))
            .unwrap_or_default();
        format!(
            "- somebody who came {since} ago, {near}{turned}{talks}; the lamp has said nothing to them yet\n"
=======
    /// That they spoke themselves, and when last, stands with them: beside their lines alone, half of them were greeted into their own talk (our Qwen, 31
    /// December).
    fn told(&self, talk: &Talk, now_us: u64) -> String {
        let since = crate::now::for_how_long(self.here_s.saturating_mul(1_000_000));
        let spoke = (talk.0.iter().rev().find(|line| self.said(line)))
            .map(|line| {
                let last = Duration::from_micros(now_us.saturating_sub(line.at_us));
                format!(", who last spoke {}, {}", ago(last), line.whom)
            })
            .unwrap_or_default();
        format!(
            "- somebody who came {since} ago, {}{spoke}; the lamp has said nothing to them yet\n",
            self.place
>>>>>>> cb3fa19f8b51ef13b1fe1b2e33811983972b0e99
        )
    }
}

/// Whether the lamp's own words go into a talk of others.
#[derive(Clone, Default)]
pub(crate) struct Guest {
    /// Why they are left unsaid.
    pub(crate) quiet: Option<&'static str>,
    /// They can't wait, by the model's clear word.
    pub(crate) cant_wait: bool,
    /// They can wait, by its clear word. Without one nobody knows, and a warning stays one.
    can_wait: bool,
    /// Nobody talks to anybody else, so it was never asked whether they can wait.
    nobody_talks: bool,
    /// What others said, as the questions were told it.
    said: String,
    /// What the thought behind them saw.
    saw: Option<Seen>,
    /// Asked of the wish alone: the finished words can still change the answer.
    of_wish: bool,
}

/// What the thought behind a wish saw in its picture ([`pai_msgs::MindTalk::SEEING`]): who sat there, and what they held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub(crate) what: String,
    /// The newest forget its step knew of.
    pub(crate) knew_us: u64,
}

/// Both answers belong to the same conversation. With no wish yet, ask about urgency when the words are ready.
pub(crate) struct Checking {
    talk: Talk,
    goes_on: Answer,
    urgent: Option<Answer>,
<<<<<<< f161fd696b9ee89d117a13a539c7f617a199440a
    /// Whether the wish greets somebody who has just come. None with nobody new, and with no wish yet.
    hello: Option<Answer>,
}

/// Those in view to whom the lamp has said nothing since they came. A hello has its moment, and in an office, where somebody always talks, all of
/// 13 were held (three films before a real lamp, 31 December). Empty where there is none, and where the world can't say.
fn newcomers(world: &Value) -> Vec<Newcomer> {
    (world["people"].as_array().into_iter().flatten())
        .filter(|one| one["visit"]["id"].is_string() && one["visit"]["spoken"] != true)
        .filter_map(|one| {
            Some(Newcomer {
                here_s: one["here_s"].as_u64()?,
                near: one["near"].as_bool()?,
                facing: one["facing"] == true,
                face: one["face"]["n"].as_u64(),
            })
        })
        .collect()
=======
}

/// Those to whom the lamp has said nothing since they came. A hello has its moment, and in an office, where somebody always talks, all of 13 were
/// held (three films before a real lamp, 31 December). With nobody in view near it, also whoever the look alone knows at its desk, by an arm
/// or a hand (contract 0.580). Empty where there is none, and where the world can't say.
fn newcomers(world: &Value, now_us: u64) -> Vec<Newcomer> {
    let people = || world["people"].as_array().into_iter().flatten();
    let mut new: Vec<_> = people()
        .filter(|one| one["visit"]["id"].is_string() && one["visit"]["spoken"] != true)
        .filter_map(|one| {
            let near = one["near"].as_bool()?;
            Some(Newcomer {
                here_s: one["here_s"].as_u64()?,
                near,
                place: match (near, one["facing"] == true) {
                    (true, true) => "close to the lamp and turned to it",
                    (true, false) => "close to the lamp",
                    (false, true) => "across the room and turned to it",
                    (false, false) => "across the room",
                },
                face: one["face"]["n"].as_u64(),
            })
        })
        .collect();
    let here = &world["here"];
    if let (Some(since_us), true) = (here["since_us"].as_u64(), here["looked_us"].is_u64()) {
        let mut entries = world["happened"]["entries"]
            .as_array()
            .into_iter()
            .flatten();
        let spoken = entries.any(|one| {
            one["said"].is_object() && one["at_us"].as_u64().is_some_and(|at| at >= since_us)
        });
        if !spoken && !people().any(|one| one["near"] == true) {
            new.push(Newcomer {
                here_s: now_us.saturating_sub(since_us) / 1_000_000,
                near: true,
                place: "at the desk",
                face: None,
            });
        }
    }
    new
>>>>>>> cb3fa19f8b51ef13b1fe1b2e33811983972b0e99
}

/// What was said near the lamp and not to it, by `world`, oldest first, since anybody last spoke to it;
/// `to` knows whom each was said to. None when there is nothing.
fn told(world: &Value, to: impl Fn(&str) -> Option<To>, forgot_us: u64) -> Option<Talk> {
    let list = WorldHappened::deserialize(world.get("happened")?).ok()?;
    let mut lines = Vec::new();
    for entry in list.entries.iter().rev() {
        let Some(heard) = &entry.heard else { continue };
        let said_to = entry.r#ref.as_deref().and_then(&to);
        // A "stop" or a "wait" is said to it too, though it opens no talk.
        let to_it = matches!(said_to, Some(To::Lamp | To::Stop | To::Wait));
        if entry.at_us <= forgot_us || to_it || list.to_the_lamp(entry) == Some(true) {
            break;
        }
        let words = heard.words.as_deref().filter(|_| !heard.care);
        let whom = whom(said_to);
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
    (!lines.is_empty()).then_some(Talk(lines))
}

/// Whether both are so. The first that isn't ends it: a warning with its yes doesn't wait for another answer (Rooms 16 on
/// #13038, 28 Dec).
async fn both(one: impl Future<Output = bool>, other: impl Future<Output = bool>) -> bool {
    let so = |it: bool| it.then_some(()).ok_or(());
    tokio::try_join!(async { so(one.await) }, async { so(other.await) }).is_ok()
}

/// Words that aren't said, and whether they were clearly called of no danger.
pub(crate) struct NoDanger(pub bool);

/// What the lamp `wishes` to say, as a door is asked whether it is of a danger. What its eyes said of who will be hurt isn't told
/// beside it: with that our Qwen took 30 of 40 remarks about something else for the danger (4608 on #13270, 31 Dec).
pub(crate) fn means_to_say(wishes: &str) -> String {
    format!("The lamp means to say: {}", quoted(wishes))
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

    /// What a thought `saw`, as a question that may hold its wish back is told it: the one place that puts it into words. From before a
    /// forget it is told to nobody, also where the wish goes on and when the forget came as the words were found.
    fn told_it_saw(&self, saw: &Seen) -> Option<String> {
        let what = &saw.what;
        (saw.knew_us >= self.senses.forgot_us())
            .then(|| format!("\nWhat the lamp saw, for which it wishes to: {what}"))
    }

    /// Whether the `wish` can wait. What its thought `saw` goes with it: "ask if he is okay" of a man on a kitchen floor could wait, by the
    /// words alone, 12 of 12, and with the floor told none could; everyday remarks could all the same (our Qwen, 31 December).
    fn urgency(&self, said: &str, wish: &str, saw: Option<&Seen>) -> Answer {
        let saw = saw.and_then(|saw| self.told_it_saw(saw));
        let means = format!(
            "Said:\n{said}\nThe lamp means to say: {}{}",
            quoted(wish),
            saw.unwrap_or_default()
        );
        self.guest_ask(CANT_WAIT, means)
    }

<<<<<<< f161fd696b9ee89d117a13a539c7f617a199440a
    /// Whether it would be strange not to say `wish` now to somebody who has just come. None with nobody new.
    fn hello(&self, talk: &Talk, world: &Value, wish: &str) -> Option<Answer> {
        let beside = talk.with_newcomers(world, clock::now_us())?;
        let means = format!("{beside}\nThe lamp means to say: {}", quoted(wish));
=======
    /// Whether it would be strange not to say `words` now to somebody who has just come. None with nobody new. Asked of the finished words and of who
    /// is there by then, never of the wish: meanwhile they may have got a word, gone further off or begun to talk, and more than a hello may
    /// have come of it.
    fn hello(&self, talk: &Talk, world: &Value, words: &str) -> Option<Answer> {
        let beside = talk.with_newcomer(world, clock::now_us())?;
        let means = format!("{beside}\nThe lamp means to say: {}", quoted(words));
>>>>>>> cb3fa19f8b51ef13b1fe1b2e33811983972b0e99
        Some(self.guest_ask(HELLO, means))
    }

    /// Ask about their talk and the thinking's choice while finding the words.
    pub(crate) fn check_talk(
        &self,
        world: Option<&Value>,
        wish: Option<&str>,
        saw: Option<&Seen>,
    ) -> Option<Checking> {
        let world = world?;
        let talk = self.their_talk(world)?;
        let said = talk.question(clock::now_us());
        Some(Checking {
            goes_on: self.guest_ask(GOES_ON, format!("Said:\n{said}")),
            urgent: wish.map(|wish| self.urgency(&said, wish, saw)),
<<<<<<< f161fd696b9ee89d117a13a539c7f617a199440a
            hello: wish.and_then(|wish| self.hello(&talk, world, wish)),
            talk,
=======
>>>>>>> cb3fa19f8b51ef13b1fe1b2e33811983972b0e99
        })
    }

    /// Why the lamp's own words must wait. With no talk to weigh, ask nothing.
    pub(crate) async fn guest_quiet(
        &self,
        words: &str,
        until: Instant,
        checking: Option<Checking>,
        saw: Option<&Seen>,
    ) -> Option<&'static str> {
        self.guest(words, until, checking, saw).await.quiet
    }

    /// The same, with why its words may be said. What their thought `saw` comes by itself: others may begin to talk only as the words are found.
    pub(crate) async fn guest(
        &self,
        words: &str,
        until: Instant,
        checking: Option<Checking>,
        saw: Option<&Seen>,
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
<<<<<<< f161fd696b9ee89d117a13a539c7f617a199440a
        let (answer, urgent, hello) = match checking {
            Some(check) if check.talk == talk => (check.goes_on, check.urgent, check.hello),
            _ => (
                self.guest_ask(GOES_ON, format!("Said:\n{told}")),
                None,
                None,
            ),
        };
        // Whoever has come may have got a word by now, or be gone.
        let hello = match newcomers(&world).is_empty() {
            true => None,
            false => hello.or_else(|| self.hello(&talk, &world, words)),
        };
        let greets = async {
            match hello {
                Some(hello) => Self::guest_word(hello, until).await.as_deref() == Some("yes"),
                None => false,
            }
=======
        let (answer, urgent) = match checking {
            Some(check) if check.talk == talk => (check.goes_on, check.urgent),
            _ => (self.guest_ask(GOES_ON, format!("Said:\n{told}")), None),
>>>>>>> cb3fa19f8b51ef13b1fe1b2e33811983972b0e99
        };
        let hello = self.hello(&talk, &world, words);
        let greets = async {
            match hello {
                Some(hello) => Self::guest_word(hello, until).await.as_deref() == Some("yes"),
                None => false,
            }
        };
        let asked_of_wish = urgent.is_some();
        let urgent = urgent.unwrap_or_else(|| self.urgency(&told, words, saw));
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
            can_wait,
            said,
            saw: saw.cloned(),
            of_wish: asked_of_wish,
            ..Guest::default()
        }
    }

    /// Only a remark held for their conversation can gain anything here.
    /// The draft may name a danger that the wish left out.
    pub(crate) async fn check_draft(&self, mut guest: Guest, words: &str, until: Instant) -> Guest {
        if std::mem::take(&mut guest.of_wish) && guest.can_wait && Instant::now() < until {
            let answer =
                Self::guest_word(self.urgency(&guest.said, words, guest.saw.as_ref()), until).await;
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
    /// tell nothing of anybody. Without both answers by `until` they are kept, as all else of its own is then. Did its eyes see that
    /// somebody will be hurt (`hurts`), no answer to the first is a yes: only the other one keeps them.
    pub(crate) async fn fits_beside_somebody_in_need(
        &self,
        words: &str,
        hurts: bool,
        until: Instant,
    ) -> Result<(), NoDanger> {
        let means = format!("The lamp means to say: {}", quoted(words));
        let (danger, somebody) = tokio::join!(
            Self::guest_word(self.guest_ask(IN_DANGER, means.clone()), until),
            Self::guest_word(self.guest_ask(ABOUT_SOMEBODY, means), until)
        );
        let none = NoDanger(danger.as_deref() == Some("no"));
        let danger = danger.map_or(hurts, |danger| danger == "yes");
        let fits = danger && somebody.as_deref() == Some("no");
        eprintln!(
            "pai-mind: beside somebody in need its own words are {}",
            if fits { "a danger's: said" } else { "kept" }
        );
        fits.then_some(()).ok_or(none)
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

    /// Whether what the lamp `wishes` to say is of a danger, by the wish alone, before anything else keeps it: their call, the answer it
    /// is saying, or that the talk has their line. None without an answer by `until`.
    pub(crate) async fn tells_of_a_danger(&self, wishes: &str, until: Instant) -> Option<bool> {
        let danger = self.guest_ask(IN_DANGER, means_to_say(wishes));
        let danger = Self::guest_word(danger, until).await;
        eprintln!(
            "pai-mind: something keeps its own words, and they are of a danger: {}",
            danger.as_deref().unwrap_or("not known")
        );
        danger.map(|danger| danger == "yes")
    }

    /// Why `words` of a thought whose eyes saw a danger aren't said, once one question had them clearly of none and `why` kept them. Does
    /// the other say no as well, whether somebody may be hurt, that is the end of it. Else the thinking still has it open.
    pub(crate) async fn unless_no_danger(
        &self,
        why: &'static str,
        lately: &str,
        words: &str,
        until: Instant,
    ) -> &'static str {
        match self.may_be_hurt(lately, words, until).await {
            Ok(Some(word)) if word == "no" => quiet::NO_DANGER,
            _ => why,
        }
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
            ];
            said.iter().find(|(id, _)| *id == line).map(|(_, to)| *to)
        };
        told(&world, to, forgot_s * S).map(|talk| talk.question(100 * S))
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
<<<<<<< f161fd696b9ee89d117a13a539c7f617a199440a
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
=======
        let of = |people: Value, here: Value| {
            let world = json!({"people": people, "here": here, "happened": {"n": 99, "entries": lines.clone()}});
            let talk = told(&world, |_| Some(To::Person), 0).expect("others talk");
            let with = talk.with_newcomer(&world, 100 * S);
            // Whether their talk goes on is asked as ever.
            let ever = "- 10 s ago, to another person: \"Is the window open?\"\n\
                - 6 s ago, to another person: \"I think so.\"\n\
                - 2 s ago, to another person: \"Then close it.\"";
            assert_eq!(talk.question(100 * S), ever);
            with
        };
        let who = |told: Option<String>| told.unwrap().lines().nth(1).unwrap().to_owned();
        let talks = one(7, 9, true, false);
        assert_eq!(
            of(json!([talks]), json!({})).unwrap(),
            "Who is here:\n\
             - somebody who came 9 s ago, close to the lamp and turned to it, who last spoke 6 s ago, to another person; the lamp has said nothing to them yet\n\
>>>>>>> cb3fa19f8b51ef13b1fe1b2e33811983972b0e99
             Said:\n\
             - 10 s ago, to another person, by nobody in view: \"Is the window open?\"\n\
             - 6 s ago, to another person, by the one who came: \"I think so.\"\n\
             - 2 s ago, to another person: \"Then close it.\""
        );
<<<<<<< f161fd696b9ee89d117a13a539c7f617a199440a
        assert_eq!(
            without, plain,
            "whether their talk goes on is asked as ever"
        );
        // Of whom it has spoken to, of nobody, and by a world that can't say, it isn't asked.
        for nobody_new in [
            json!([one(7, 3, true, true)]),
            json!([]),
            json!([{"near": true, "here_s": 3}]),
        ] {
            assert_eq!(of(nobody_new).0, None);
=======
        // Near before far, the one who is silent before the one who talks, and who came last.
        let silent = "- somebody who came 4 s ago, close to the lamp and turned to it; the lamp has said nothing to them yet";
        let all = json!([
            talks,
            one(8, 480, true, false),
            one(9, 2, false, false),
            one(10, 4, true, false)
        ]);
        assert_eq!(who(of(all, json!({}))), silent);
        // Somebody silent at the back of the room is none to greet, and doesn't stand before whoever came to the desk with a word to the others.
        let spoke = "- somebody who came 9 s ago, close to the lamp and turned to it, who last spoke 6 s ago, to another person; the lamp has said nothing to them yet";
        assert_eq!(
            who(of(json!([talks, one(9, 480, false, false)]), json!({}))),
            spoke
        );
        // Whoever the look alone knows, by an arm at the desk: until the lamp has said a word, and only with nobody in view near it.
        let look = json!({"someone": true, "since_us": 97 * S, "looked_us": 98 * S});
        let far = one(9, 2, false, false);
        assert_eq!(
            who(of(json!([far]), look.clone())),
            "- somebody who came 3 s ago, at the desk; the lamp has said nothing to them yet"
        );
        let greeted = json!([one(7, 3, true, true)]);
        assert_eq!(of(greeted.clone(), look.clone()), None);
        let mut spoken = heard(98, "s-1", "", None);
        spoken["heard"].take();
        spoken["said"] = json!({"text": "Hi!"});
        let after = json!({"people": [], "here": look, "happened": {"n": 99, "entries": [spoken]}});
        assert!(newcomers(&after, 100 * S).is_empty());
        // Of whom it has spoken to, of nobody, and by a world that can't say, it isn't asked.
        for nobody_new in [greeted, json!([]), json!([{"near": true, "here_s": 3}])] {
            assert_eq!(
                of(nobody_new, json!({"someone": true, "since_us": 97 * S})),
                None
            );
>>>>>>> cb3fa19f8b51ef13b1fe1b2e33811983972b0e99
        }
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
            "- 20 s ago, on the phone: \"Say 'when'.\"\n\
             - 10 s ago, to another person: \"Is the window open?\"\n\
             - 4 s ago, nobody knows to whom: \"I think so.\""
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
