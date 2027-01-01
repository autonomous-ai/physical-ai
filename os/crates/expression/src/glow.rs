//! The feeling in the ring, beside the head's (Brain v3, `docs/brain-v3.md`,
//! the amygdala's row: "The feeling shows at once in the light and the
//! head"). One planner has two outputs: what `feeling.rs` shows in the head,
//! this asks of the ring in the same tick, on `act/request`: `pai-act` passes it
//! on under the lamp's own holds.
//!
//! At rest the glow starts with the head. When the arm stops reporting its
//! joints the ring can still show the feeling. When the arm returns it
//! joins the same glow. Pause and unplug hold both. Each ask holds for
//! [`HOLDS_US`], the time the head takes to go back, so a glow no longer
//! renewed is gone about when the head is, with nothing to take back.
//!
//! The ring reads the same dials as the head and the breath ([`over`]; the
//! living lamp, #12872): as bright as the feeling is tall, as quick as it has
//! energy, and from cool white to warm amber with its warmth.
//! The lowest light has nothing under it: there every feeling breathes one up from it, and only its
//! pace and its warmth tell it.
//!
//! **The person's light comes first.** Their work light is theirs: a feeling
//! may lift or warm it for one ask's time ([`HOLDS_US`]), and never dims it, breathes in it
//! or gives it another colour. A low light is the lamp's own: there the glow
//! lasts as long as the feeling does. Nothing shows over a light they put
//! out, and a person who changes their light has it back until the lamp feels
//! something anew. It asks at `idle`, under every app's light.
use pai_msgs::{
    ActBeat, ActFrom, ActRequest, ActionKind, Dials, FeltKind, Light, LightOwner, LightPattern,
    LightRequest, PatternKind, StepAction,
};

/// What it is asked for. It names no feeling: the bus is read by others, and
/// what the lamp feels stays with Mood (#1671).
pub const CAUSE: &str = ActRequest::FEELING;
/// One ask holds this long: as long as the head takes to go back.
pub const HOLDS_US: u64 = crate::feeling::OUT_US;
/// It is renewed this often.
pub const RENEW_US: u64 = 500_000;
/// The brightest a person's light is and still the lamp's own to breathe in; above it they work by
/// it.
pub const LOW: u8 = 2;
/// The levels a feeling adds to a low light, sunk, at rest and at its tallest.
const LEVELS: [f32; 3] = [-2.0, 0.0, 2.0];
/// One breath of the ring with no energy, at rest and with all of it, in ms. The quickest is the
/// quickest a breath may be (`LightPattern::BREATHE_MS`).
const BREATH_MS: [f32; 3] = [12_000.0, 5_200.0, 4_000.0];

/// The light of a feeling made of `felt` over the person's: `None` where there is none to
/// see, or their light is off.
pub fn over(felt: Dials, person: &Light) -> Option<(Light, Option<LightPattern>)> {
    if !person.on {
        return None;
    }
    let own = person.level <= LOW;
    let more = Dials::along(felt.height(), LEVELS).round() as i8;
    // A low light always has a breath, down to the lowest at least: its pace, its colour and its shape say what it
    // feels. At one there is nothing below to breathe to, and five feelings were the same still light.
    let least = if own { 2 } else { 1 };
    let level = person
        .level
        .saturating_add_signed(if own { more } else { more.clamp(0, 1) })
        .clamp(least, Light::BRIGHTEST);
    // White and warm are nobody's choice of a colour: any other stays. The ring makes white cool with a cold one.
    let colour = match person.colour.as_str() {
        "white" if felt.warmth > 0.0 => "warm",
        "warm" if own && felt.warmth <= 0.0 => "white",
        chosen => chosen,
    };
    let light = Light {
        on: true,
        colour: colour.to_owned(),
        level,
    };
    // Down to their own level, or one under what it glows at where that is no higher.
    let pattern = (own && level > 1).then(|| LightPattern {
        kind: PatternKind::Breathe,
        period_ms: breath_ms(felt),
        low: person.level.min(level - 1),
        beat_ms: None,
        high_us: None,
    });
    (light != *person || pattern.is_some()).then_some((light, pattern))
}

/// `pattern` with an act that the head makes: its beats are the act's, as many whole ones in a breath as make it long enough
/// to be one. A quick act has two of its own to each beat. With no act, or one too slow for it, the feeling's own; and one
/// that only breathes, as a sadness, keeps its breath.
fn in_time(pattern: LightPattern, felt: Dials, beat: Option<ActBeat>) -> LightPattern {
    let every_ms = beat.filter(|_| felt.beats() > 0.0).map(|beat| {
        let quick = beat.every_ms.max(1);
        let twos = LightPattern::BEAT_MS.start().div_ceil(quick);
        quick * twos
    });
    let every_ms = every_ms.filter(|every| LightPattern::BEAT_MS.contains(every));
    LightPattern {
        period_ms: every_ms.map_or(breath_ms(felt), |every| {
            every * LightPattern::BREATHE_MS.start().div_ceil(every)
        }),
        beat_ms: every_ms,
        high_us: every_ms.and(beat).and_then(|beat| beat.high_us),
        ..pattern
    }
}

/// One breath of a feeling, by its energy.
fn breath_ms(felt: Dials) -> u32 {
    Dials::along(felt.energy, BREATH_MS) as u32
}

/// The same, in us: as long as a feeling takes to go, once what it was felt with is over (`held.rs`).
pub fn breath_us(felt: Dials) -> u64 {
    u64::from(breath_ms(felt)) * 1_000
}

/// The ring eases into it over the time the head takes to come in, from the least a fade may be.
/// Over a light they work by it takes that least: one ask is all, and a slower ease would be let go
/// before anybody saw it.
fn fade_ms(felt: Dials, person: &Light) -> u32 {
    let least = *LightRequest::FADE_MS.start();
    if person.level > LOW {
        return least;
    }
    let in_ms = (crate::feeling::look(felt).in_us / 1_000) as u32;
    in_ms.max(least)
}

/// A light asked of `pai-act` for `lasts_us`, in the lamp's own name.
pub(crate) fn ask(
    id: String,
    cause: &str,
    now_us: u64,
    light: &Light,
    pattern: Option<LightPattern>,
    fade_ms: Option<u32>,
    lasts_us: u64,
) -> ActRequest {
    let mut args = std::collections::BTreeMap::from([
        ("level".to_owned(), light.level.into()),
        ("lasts_ms".to_owned(), (lasts_us / 1_000).into()),
    ]);
    if let Some(pattern) = pattern.and_then(|pattern| serde_json::to_value(pattern).ok()) {
        args.insert("pattern".to_owned(), pattern);
    }
    if let Some(fade_ms) = fade_ms {
        args.insert("fade_ms".to_owned(), fade_ms.into());
    }
    ActRequest {
        id,
        at_us: now_us,
        cause: Some(cause.to_owned()),
        asked_by: None,
        from: ActFrom::Expression,
        action: StepAction {
            kind: ActionKind::Light,
            what: light.colour.clone(),
            answers: None,
            args,
        },
        when: None,
        withheld: None,
        forgot_us: None,
        drawn: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    }
}

/// An ask's own id, unique across restarts: what it is for, the boot's clock
/// id, then the monotonic time it was first asked at.
pub(crate) fn ask_id(what: &str, clock_id: &str, now_us: u64) -> String {
    let boot: String = clock_id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect();
    format!("{what}-{boot}-{now_us}")
}

/// What the planner allows the ring this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct May {
    /// The lamp rests and the ring may begin showing the feeling.
    pub begin: bool,
    /// The lamp speaks. The voice's face covers a light that begins now, but not the beat of the act the head makes.
    pub with_an_act: bool,
    /// The ring may renew a glow already underway.
    pub go_on: bool,
}

#[derive(Clone, Debug)]
struct Lit {
    /// One ask while it lasts: each renewal has the same id.
    id: String,
    /// The person's light it was made over.
    person: Light,
    light: Light,
    pattern: Option<LightPattern>,
    /// The beat of the act it goes with.
    beat: Option<ActBeat>,
    /// When it is next asked again.
    renew_us: u64,
}

/// The feeling the ring follows, and its glow while it lasts.
#[derive(Clone, Debug, Default)]
pub struct Glow {
    felt: Option<Dials>,
    lit: Option<Lit>,
    /// The person changed their light while it glowed, or it had none to show:
    /// nothing more until another feeling.
    spent: bool,
    /// It has lifted a light they work by, and has gone on feeling something since.
    lifted: bool,
    /// The ask last said in the journal, when, and how many new ones went unsaid since ([`Self::line`]).
    said: Option<(String, u64)>,
    unsaid: u32,
}

/// The least time between two journal lines of the glow: one a renewal never makes, and a new ask
/// within it is counted in the next.
pub const SAID_EVERY_US: u64 = HOLDS_US;

impl Glow {
    /// The request to publish at `now_us`, if one is due. `person` is the
    /// person's own light, `None` before anyone set one.
    pub fn step(
        &mut self,
        now_us: u64,
        clock_id: &str,
        felt: Option<Dials>,
        may: May,
        person: Option<&Light>,
        beat: Option<ActBeat>,
    ) -> Option<ActRequest> {
        if felt != self.felt {
            self.felt = felt;
            self.lit = None;
            self.spent = false;
            self.lifted &= felt.is_some();
        }
        let felt = felt.filter(|_| !self.spent)?;
        // Before anyone set one, the light a new lamp's ring rests in.
        let first = crate::notice::at_first();
        let person = person.unwrap_or(&first);
        if self.lit.is_none() {
            // Under its words only with an act, and a light they work by waits for the rest: it is lifted once.
            let with_an_act = may.with_an_act && beat.is_some() && person.level <= LOW;
            if !(may.go_on && (may.begin || with_an_act)) {
                return None;
            }
            // In a lively talk one feeling follows another: their work light is lifted for the first.
            let shown = over(felt, person).filter(|_| !(self.lifted && person.level > LOW));
            let Some((light, pattern)) = shown else {
                self.spent = true;
                return None;
            };
            self.lit = Some(Lit {
                id: ask_id(CAUSE, clock_id, now_us),
                person: person.clone(),
                light,
                pattern,
                beat: None,
                renew_us: now_us,
            });
        }
        let lit = self.lit.as_mut()?;
        if *person != lit.person {
            self.lit = None;
            self.spent = true;
            return None;
        }
        if !may.go_on {
            self.lit = None;
            return None;
        }
        // An act that begins or ends is told at once: the ring goes with it, and then as the feeling alone.
        if beat != lit.beat {
            lit.beat = beat;
            lit.pattern = lit.pattern.map(|pattern| in_time(pattern, felt, beat));
            lit.renew_us = now_us;
        }
        if now_us < lit.renew_us {
            return None;
        }
        lit.renew_us = now_us + RENEW_US;
        // Over a light they work by, this one ask is all.
        self.spent = person.level > LOW;
        self.lifted |= self.spent;
        Some(ask(
            lit.id.clone(),
            CAUSE,
            now_us,
            &lit.light,
            lit.pattern,
            Some(fade_ms(felt, person)),
            HOLDS_US,
        ))
    }
}

impl Glow {
    /// The journal's line for `ask`, which [`Self::step`] gave for a feeling `kind`: once for each ask, never for its
    /// renewals, and no more often than [`SAID_EVERY_US`]. It says what was asked, and whether it shows or waits
    /// under another's light, by whose light the world last said the ring shows (`self.light.whose`).
    pub fn line(
        &mut self,
        ask: &ActRequest,
        kind: FeltKind,
        warmth: f32,
        over: Option<LightOwner>,
        now_us: u64,
    ) -> Option<String> {
        if self.said.as_ref().is_some_and(|(id, _)| *id == ask.id) {
            return None;
        }
        if self
            .said
            .as_ref()
            .is_some_and(|(_, at)| now_us < at + SAID_EVERY_US)
        {
            self.unsaid += 1;
            return None;
        }
        self.said = Some((ask.id.clone(), now_us));
        let name = FeltKind::NAMED
            .iter()
            .find_map(|(named, name)| (*named == kind).then_some(*name))
            .unwrap_or("a feeling");
        let level = &ask.action.args["level"];
        let shows = match over {
            None => "shown, no light known under it".to_owned(),
            Some(LightOwner::Person | LightOwner::Mood) => "shown".to_owned(),
            // `light-theirs`, the lamp's own light for a while and its words' light are all the lamp's.
            Some(LightOwner::Lamp) => {
                "held under the lamp's light (light-theirs or its own)".to_owned()
            }
            Some(whose) => format!("held under a light of {whose:?}").to_lowercase(),
        };
        let unsaid = match std::mem::take(&mut self.unsaid) {
            0 => String::new(),
            unsaid => format!(" ({unsaid} more unsaid before it)"),
        };
        Some(format!(
            "pai-expression: the feeling's light: {name}, {} at {level}, warmth {warmth:.2}: {shows}{unsaid}",
            ask.action.what
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::FeltKind;

    const S: u64 = 1_000_000;
    const YES: May = May {
        begin: true,
        with_an_act: false,
        go_on: true,
    };
    const ON_ONLY: May = May {
        begin: false,
        with_an_act: false,
        go_on: true,
    };
    const NO: May = May {
        begin: false,
        with_an_act: false,
        go_on: false,
    };

    fn light(colour: &str, level: u8) -> Light {
        Light::new(true, colour, level).unwrap()
    }

    /// Under its words a feeling's light begins with the beat of an act and goes on after it, and alone it waits for the
    /// rest. A light they work by waits in any case.
    #[test]
    fn under_its_words_a_feelings_light_begins_with_an_act() {
        let speaks = May {
            begin: false,
            with_an_act: true,
            go_on: true,
        };
        let beat = Some(ActBeat {
            every_ms: 900,
            since_us: 1,
            high_us: Some(1),
        });
        let glad = Some(pai_msgs::FeltKind::Happy.dials());
        let person = |level| Light {
            level,
            ..crate::notice::at_first()
        };
        let mut glow = Glow::default();
        let mut step = |now, beat| glow.step(now, "boot", glad, speaks, Some(&person(LOW)), beat);
        assert!(step(S, None).is_none(), "the voice's face covers it");
        let with = step(2 * S, beat).expect("the head moves");
        let told = |ask: &ActRequest| ask.action.args["pattern"]["beat_ms"].as_u64();
        assert_eq!(told(&with), Some(900));
        let after = step(3 * S, None).expect("told at once that the act is over");
        assert_eq!((told(&after), &after.id), (None, &with.id));
        let mut works = Glow::default();
        let ask = works.step(S, "boot", glad, speaks, Some(&person(LOW + 1)), beat);
        assert!(ask.is_none());
        let rests = works.step(2 * S, "boot", glad, YES, Some(&person(LOW + 1)), None);
        assert!(rests.is_some(), "its one lift is still there");
    }

    /// E17 (Kai, 31 Dec): the journal says each glow asked, once, and whether it shows or waits under another's
    /// light; renewals say nothing, and a new ask within [`SAID_EVERY_US`] is counted in the next line.
    #[test]
    fn each_glow_ask_is_said_once_shown_or_held_under_anothers_light() {
        let glad = FeltKind::Happy.dials();
        let person = light("white", LOW);
        let mut glow = Glow::default();
        let asks = run(&mut glow, S, 2 * S, Some(glad), YES, &person);
        assert!(asks.len() > 1, "renewed: {asks:?}");
        let said: Vec<_> = (asks.iter())
            .filter_map(|(at, ask)| {
                glow.line(
                    ask,
                    FeltKind::Happy,
                    glad.warmth,
                    Some(LightOwner::Person),
                    *at,
                )
            })
            .collect();
        assert_eq!(
            said,
            ["pai-expression: the feeling's light: happy, warm at 4, warmth 1.00: shown"]
        );
        // Another feeling's ask, too soon after: counted, and said with the next.
        let sad = FeltKind::Sad.dials();
        let (at, ask) = run(&mut glow, 2 * S, 3 * S, Some(sad), YES, &person).remove(0);
        assert_eq!(glow.line(&ask, FeltKind::Sad, sad.warmth, None, at), None);
        let (at, ask) = run(&mut glow, 4 * S, 5 * S, Some(glad), YES, &person).remove(0);
        let held = glow.line(
            &ask,
            FeltKind::Happy,
            glad.warmth,
            Some(LightOwner::Lamp),
            at,
        );
        assert_eq!(
            held.as_deref(),
            Some(
                "pai-expression: the feeling's light: happy, warm at 4, warmth 1.00: \
                 held under the lamp's light (light-theirs or its own) (1 more unsaid before it)"
            )
        );
        let skill = Some(LightOwner::Skill);
        let again = glow.line(&ask, FeltKind::Happy, glad.warmth, skill, 9 * S);
        assert_eq!(again, None, "the same ask is said once");
    }

    /// Steps of 20 ms, as the planner's, over `[from, to)`: when each ask
    /// was made, and the ask.
    fn run(
        glow: &mut Glow,
        from: u64,
        to: u64,
        felt: Option<Dials>,
        may: May,
        person: &Light,
    ) -> Vec<(u64, ActRequest)> {
        (from..to)
            .step_by(20_000)
            .filter_map(|now| {
                glow.step(now, "boot", felt, may, Some(person), None)
                    .map(|ask| (now, ask))
            })
            .collect()
    }

    /// When an ask made at its `at_us` has lapsed.
    fn until(ask: &ActRequest) -> u64 {
        ask.at_us + ask.action.args["lasts_ms"].as_u64().unwrap() * 1_000
    }

    /// Over every light a person may have: each is a request the ring takes, a colour they chose
    /// stays, and the ring is brighter where the head is up. A low light always has a breath, so none is
    /// the still light that was there.
    #[test]
    fn every_feeling_has_a_light_that_goes_with_the_head() {
        for colour in Light::COLOURS {
            for level in 1..=Light::BRIGHTEST {
                let person = light(colour, level);
                for (kind, name) in FeltKind::NAMED {
                    let felt = kind.dials();
                    let shown = over(felt, &person);
                    let asks = run(&mut Glow::default(), S, 2 * S, Some(felt), YES, &person);
                    assert_eq!(asks.is_empty(), shown.is_none(), "{name} {person:?}");
                    for (_, ask) in &asks {
                        ask.check().unwrap();
                    }
                    let Some((made, pattern)) = shown else {
                        continue;
                    };
                    if !["white", "warm"].contains(&colour) {
                        assert_eq!(made.colour, colour, "{name}");
                    }
                    let up = -crate::feeling::look(felt).pose.head_pitch;
                    let brighter = f64::from(made.level) - f64::from(level);
                    if level > 1 {
                        assert!(up * brighter >= 0.0, "{name}: {up} and {brighter}");
                    }
                    if level <= LOW {
                        let low = pattern.map(|made| made.low);
                        assert!(low.is_some_and(|low| low <= level), "{name}: {made:?}");
                    } else {
                        assert!(brighter >= 0.0 && pattern.is_none(), "{name} at work");
                        assert_eq!(asks.len(), 1, "{name}: once, for a moment");
                    }
                }
            }
        }
        for (kind, name) in FeltKind::NAMED {
            assert!(over(kind.dials(), &light("warm", 1)).is_some(), "{name}");
        }
        let off = Light {
            on: false,
            ..light("white", 2)
        };
        for (kind, _) in FeltKind::NAMED {
            assert_eq!(over(kind.dials(), &off), None);
        }
    }

    /// Whatever shows over their work light is in well before it is let go, a slow feeling too; and a
    /// low light breathes no further down than they set it, or one level where it is dimmed.
    #[test]
    fn a_glow_is_seen_and_breathes_by_no_more_than_it_rose() {
        for (kind, name) in FeltKind::NAMED {
            let asks = |level| {
                let person = light("white", level);
                run(&mut Glow::default(), 0, S, Some(kind.dials()), YES, &person)
            };
            for (_, ask) in asks(LOW + 1) {
                assert!(
                    ask.action.args["fade_ms"].as_u64().unwrap() * 2_000 <= HOLDS_US,
                    "{name}"
                );
            }
            for (_, ask) in asks(LOW) {
                let level = ask.action.args["level"].as_u64().unwrap() as u8;
                let pattern = ask.action.args.get("pattern");
                let deep = pattern.map_or(0, |made| level - made["low"].as_u64().unwrap() as u8);
                assert!(deep <= level.abs_diff(LOW).max(1), "{name}: {deep}");
            }
        }
    }

    /// Over their work light a glad lamp warms it once, and leaves it alone for as long as it goes on
    /// feeling so. A sad one leaves it alone altogether.
    #[test]
    fn a_work_light_is_warmed_for_a_moment_and_never_dimmed() {
        let work = light("white", 4);
        let mut glow = Glow::default();
        let asks = run(
            &mut glow,
            0,
            60 * S,
            Some(FeltKind::Happy.dials()),
            YES,
            &work,
        );
        assert_eq!(asks.len(), 1);
        let act = &asks[0].1.action;
        assert_eq!((act.what.as_str(), &act.args["level"]), ("warm", &5.into()));
        assert_eq!(until(&asks[0].1), asks[0].0 + HOLDS_US);
        // Another feeling straight after lifts it no more; one after a calm does.
        let amused = Some(FeltKind::Amused.dials());
        assert!(run(&mut glow, 60 * S, 70 * S, amused, YES, &work).is_empty());
        assert!(run(&mut glow, 70 * S, 71 * S, None, YES, &work).is_empty());
        assert_eq!(run(&mut glow, 71 * S, 80 * S, amused, YES, &work).len(), 1);
        let sad = Some(FeltKind::Sad.dials());
        assert!(run(&mut glow, 80 * S, 90 * S, sad, YES, &work).is_empty());
        assert_eq!(run(&mut Glow::default(), 0, S, sad, YES, &work), []);
    }

    /// Asked at once and renewed without a gap for as long as it is felt; not
    /// asked again once it isn't.
    #[test]
    fn a_feeling_glows_without_a_gap_for_as_long_as_it_is_felt() {
        let person = light("white", 2);
        let mut glow = Glow::default();
        let asks = run(
            &mut glow,
            0,
            90 * S,
            Some(FeltKind::Happy.dials()),
            YES,
            &person,
        );
        assert_eq!(asks[0].0, 0);
        for pair in asks.windows(2) {
            assert!(pair[1].0 < until(&pair[0].1), "a gap: {pair:?}");
        }
        assert!(until(&asks.last().unwrap().1) > 90 * S);
        assert!(
            asks.iter()
                .all(|(_, ask)| { ask.from == ActFrom::Expression && ask.id == asks[0].1.id })
        );
        assert!(run(&mut glow, 90 * S, 91 * S, None, YES, &person).is_empty());
    }

    /// It waits for the head to begin, goes on through a nod, and once the
    /// head may not go on it is asked no more: what was asked has lapsed
    /// within the head's own way back. It comes back with the head.
    #[test]
    fn the_ring_begins_with_the_head_and_ends_with_it() {
        let person = light("white", 2);
        let glad = Some(FeltKind::Happy.dials());
        let mut glow = Glow::default();
        assert!(run(&mut glow, 0, 5 * S, glad, ON_ONLY, &person).is_empty());
        assert_eq!(run(&mut glow, 5 * S, 6 * S, glad, YES, &person)[0].0, 5 * S);
        let nod = run(&mut glow, 6 * S, 8 * S, glad, ON_ONLY, &person);
        assert!(nod.len() >= 4, "{nod:?}");
        assert!(until(&nod.last().unwrap().1) <= 8 * S + HOLDS_US);
        assert!(run(&mut glow, 8 * S, 9 * S, glad, NO, &person).is_empty());
        assert_eq!(
            run(&mut glow, 9 * S, 10 * S, glad, YES, &person)[0].0,
            9 * S
        );
    }

    /// The person's own change of light ends it, and a light put on after a
    /// feeling found it off is left as they set it.
    #[test]
    fn a_light_the_person_changes_is_left_alone() {
        let glad = Some(FeltKind::Happy.dials());
        let mut glow = Glow::default();
        assert!(!run(&mut glow, 0, 2 * S, glad, YES, &light("white", 2)).is_empty());
        assert!(run(&mut glow, 2 * S, 9 * S, glad, YES, &light("blue", 5)).is_empty());
        assert!(run(&mut glow, 9 * S, 12 * S, glad, YES, &light("white", 2)).is_empty());
        let mut dark = Glow::default();
        let off = Light {
            on: false,
            ..light("white", 2)
        };
        assert!(run(&mut dark, 0, S, glad, YES, &off).is_empty());
        assert!(run(&mut dark, S, 9 * S, glad, YES, &light("white", 2)).is_empty());
    }
}
