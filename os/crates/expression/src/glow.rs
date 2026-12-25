//! The feeling in the ring, beside the head's (Brain v3, `docs/brain-v3.md`,
//! the amygdala's row: "The feeling shows at once in the light and the
//! head"). One planner has two outputs: what `feeling.rs` shows in the head,
//! this asks of the ring in the same tick, on `act/request`: `pai-act` passes it
//! on under the lamp's own holds.
//!
//! The ring never shows a feeling alone. A glow begins only while the head
//! shows the feeling and
//! is renewed only while the head may go on. After a nod or a thought it
//! comes back with the head. Each ask holds for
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
//! shows in it once, for one ask's time ([`HOLDS_US`]), as one breath up from it, and never dims
//! it. A low light is the lamp's own: there the glow
//! lasts as long as the feeling does. Nothing shows over a light they put
//! out, and a person who changes their light has it back until the lamp feels
//! something anew. It asks at `idle`, under every app's light.
use pai_msgs::{
    ActFrom, ActRequest, ActionKind, Dials, Light, LightPattern, LightRequest, PatternKind,
    StepAction,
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
    // Over a light they work by each has the one level that a single breath goes up.
    let more = if own {
        Dials::along(felt.height(), LEVELS).round() as i8
    } else {
        1
    };
    // A low light always has a breath, down to the lowest at least: its pace, its colour and its shape say what it
    // feels. At one there is nothing below to breathe to, and five feelings were the same still light.
    let least = if own { 2 } else { 1 };
    let level = person
        .level
        .saturating_add_signed(more)
        .clamp(least, Light::BRIGHTEST);
    // White and warm are nobody's choice of a colour: any other stays. The ring makes white cool with a cold one, and
    // over a light they work by as warm as it can without less light.
    let colour = match person.colour.as_str() {
        "white" if own && felt.warmth > 0.0 => "warm",
        "warm" if felt.warmth <= 0.0 => "white",
        chosen => chosen,
    };
    let light = Light {
        on: true,
        colour: colour.to_owned(),
        level,
    };
    // Down to their own level, or one under what it glows at where that is no higher. Over a light they work by the
    // breath is as quick as one may be: half of it is all that one ask has time for.
    let pattern = (own || level > person.level).then(|| LightPattern {
        kind: PatternKind::Breathe,
        period_ms: if own {
            Dials::along(felt.energy, BREATH_MS) as u32
        } else {
            *LightPattern::BREATHE_MS.start()
        },
        low: person.level.min(level - 1),
    });
    // At its brightest there is no breath up: white says it in the ring's own warm or cool.
    let tinted = felt.warmth != 0.0 && light.colour == "white";
    (light != *person || pattern.is_some() || tinted).then_some((light, pattern))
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
        forgot_us: None,
        drawn: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
        work: None,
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
    /// The lamp rests and the head shows the feeling.
    pub begin: bool,
    /// The head may go on showing it.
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
}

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
    ) -> Option<ActRequest> {
        if felt != self.felt {
            self.felt = felt;
            self.lit = None;
            self.spent = false;
        }
        let felt = felt.filter(|_| !self.spent)?;
        // Before anyone set one, the light a new lamp's ring rests in.
        let first = crate::notice::at_first();
        let person = person.unwrap_or(&first);
        if self.lit.is_none() {
            if !(may.begin && may.go_on) {
                return None;
            }
            let Some((light, pattern)) = over(felt, person) else {
                self.spent = true;
                return None;
            };
            self.lit = Some(Lit {
                id: ask_id(CAUSE, clock_id, now_us),
                person: person.clone(),
                light,
                pattern,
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
        if now_us < lit.renew_us {
            return None;
        }
        lit.renew_us = now_us + RENEW_US;
        // Over a light they work by, this one ask is all.
        self.spent = person.level > LOW;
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

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::FeltKind;

    const S: u64 = 1_000_000;
    const YES: May = May {
        begin: true,
        go_on: true,
    };
    const ON_ONLY: May = May {
        begin: false,
        go_on: true,
    };
    const NO: May = May {
        begin: false,
        go_on: false,
    };

    fn light(colour: &str, level: u8) -> Light {
        Light::new(true, colour, level).unwrap()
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
                glow.step(now, "boot", felt, may, Some(person))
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
                    if level == LOW {
                        assert!(up * brighter >= 0.0, "{name}: {up} and {brighter}");
                    }
                    if level <= LOW {
                        let low = pattern.map(|made| made.low);
                        assert!(low.is_some_and(|low| low <= level), "{name}: {made:?}");
                    } else {
                        // One breath up from it, or at its brightest only a colour.
                        let low = pattern.map(|made| made.low);
                        assert_eq!(low, (level < Light::BRIGHTEST).then_some(level), "{name}");
                        assert!(brighter >= 0.0, "{name} at work");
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

    /// Over their work light each feeling shows once, for a moment, whatever came before it, and leaves the light alone
    /// for as long as it goes on. None is darker than theirs. Only at the very brightest does one with no colour of its
    /// own to add stay unseen.
    #[test]
    fn a_work_light_shows_each_feeling_once_and_is_never_dimmed() {
        for level in LOW + 1..=Light::BRIGHTEST {
            let work = light("white", level);
            let mut glow = Glow::default();
            for (at, (kind, name)) in FeltKind::NAMED.into_iter().enumerate() {
                let from = 20 * S * at as u64;
                let felt = kind.dials();
                let asks = run(&mut glow, from, from + 20 * S, Some(felt), YES, &work);
                let seen = level < Light::BRIGHTEST || felt.warmth != 0.0;
                assert_eq!(asks.len(), usize::from(seen), "{name} over {level}");
                for (when, ask) in asks {
                    assert_eq!(until(&ask), when + HOLDS_US);
                    let args = &ask.action.args;
                    assert_eq!(args["level"], (level + 1).min(Light::BRIGHTEST), "{name}");
                    let low = args.get("pattern").map(|made| made["low"].as_u64());
                    assert!(low.is_none_or(|low| low == Some(level.into())), "{name}");
                }
            }
        }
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
