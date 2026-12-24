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
//! Each feeling has a colour, a brightness beside the person's own light and
//! a breath ([`over`]; the PM's 22:30 and 22:57 on #12464, 23 Dec, agreed with the
//! product owner). White and warm take the feeling's colour. Any other is one
//! the person chose and stays, so there the brightness and the breath say it.
//! It lasts as long as the feeling does, at any hour. Nothing shows over a
//! light they put out, and a person who changes their light has it back until
//! the lamp feels something anew. It asks at `idle`, under every app's light.
use pai_msgs::{
    ActFrom, ActRequest, ActionKind, FeltKind, Light, LightPattern, PatternKind, StepAction,
};

/// What it is asked for. It names no feeling: the bus is read by others, and
/// what the lamp feels stays with Mood (#1671).
pub const CAUSE: &str = ActRequest::FEELING;
/// One ask holds this long: as long as the head takes to go back.
pub const HOLDS_US: u64 = crate::feeling::OUT_US;
/// It is renewed this often.
pub const RENEW_US: u64 = 500_000;
/// The ring eases into it over the time the head takes to come in.
pub const FADE_MS: u32 = (crate::feeling::IN_US / 1_000) as u32;
/// The light of a feeling over the person's: `None` where there is none to
/// see, their light off, or a dimmer one over the dimmest.
pub fn over(kind: FeltKind, person: &Light) -> Option<(Light, Option<LightPattern>)> {
    // Its colour, its levels above the person's, how many levels down its
    // breath goes, and how long one takes. Slower is calmer; 4 s is the
    // quickest a breath may be (`LightPattern::BREATHE_MS`).
    let (colour, more, deep, period_ms) = match kind {
        FeltKind::Excited => ("yellow", 2, 2, 4_000),
        FeltKind::Playful => ("orange", 1, 2, 4_500),
        FeltKind::Amused => ("yellow", 1, 1, 5_000),
        FeltKind::Happy => ("warm", 1, 1, 6_000),
        FeltKind::Curious => ("cyan", 0, 1, 5_000),
        FeltKind::Confused => ("purple", 0, 1, 7_000),
        // Bright and still, a held breath.
        FeltKind::Surprised => ("white", 2, 0, 0),
        FeltKind::Shy => ("pink", -1, 0, 0),
        // Small, cold and quick.
        FeltKind::Scared => ("white", -1, 1, 4_000),
        FeltKind::Sad => ("blue", -1, 1, 10_000),
        FeltKind::Sleepy => ("orange", -1, 1, 12_000),
    };
    if !person.on {
        return None;
    }
    let level = person
        .level
        .saturating_add_signed(more)
        .clamp(1, Light::BRIGHTEST);
    let light = Light {
        on: true,
        colour: if matches!(person.colour.as_str(), "white" | "warm") {
            colour.to_owned()
        } else {
            person.colour.clone()
        },
        level,
    };
    let pattern = (deep > 0 && level > 1).then(|| LightPattern {
        kind: PatternKind::Breathe,
        period_ms,
        low: level.saturating_sub(deep).max(1),
    });
    (light != *person || pattern.is_some()).then_some((light, pattern))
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
        // A colour is no words of theirs.
        withheld: None,
        drawn: None,
        piece: None,
        said_us: None,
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
    felt: Option<FeltKind>,
    lit: Option<Lit>,
    /// The person changed their light while it glowed, or it had none to show:
    /// nothing more until another feeling.
    spent: bool,
}

impl Glow {
    /// The request to publish at `now_us`, if one is due. `person` is the
    /// person's own light, `None` while it isn't known.
    pub fn step(
        &mut self,
        now_us: u64,
        clock_id: &str,
        felt: Option<FeltKind>,
        may: May,
        person: Option<&Light>,
    ) -> Option<ActRequest> {
        if felt != self.felt {
            self.felt = felt;
            self.lit = None;
            self.spent = false;
        }
        let kind = felt.filter(|_| !self.spent)?;
        let person = person?;
        if self.lit.is_none() {
            if !(may.begin && may.go_on) {
                return None;
            }
            let Some((light, pattern)) = over(kind, person) else {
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
        Some(ask(
            lit.id.clone(),
            CAUSE,
            now_us,
            &lit.light,
            lit.pattern,
            Some(FADE_MS),
            HOLDS_US,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        felt: Option<FeltKind>,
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

    /// Over every light a person may have: each is a request the ring takes,
    /// a colour they chose stays, joy is never dimmer than theirs and sorrow
    /// never brighter.
    #[test]
    fn every_feeling_has_a_light_over_every_persons() {
        for colour in Light::COLOURS {
            for level in 1..=5 {
                let person = light(colour, level);
                for (kind, name) in FeltKind::NAMED {
                    let shown = over(kind, &person);
                    let asks = run(&mut Glow::default(), S, 2 * S, Some(kind), YES, &person);
                    assert_eq!(asks.is_empty(), shown.is_none(), "{name} {person:?}");
                    for (_, ask) in &asks {
                        ask.check().unwrap();
                    }
                    let Some((made, _)) = shown else {
                        continue;
                    };
                    assert!(made.on);
                    if !["white", "warm"].contains(&colour) {
                        assert_eq!(made.colour, colour, "{name}");
                    }
                    let (joy, sorrow) = match kind {
                        FeltKind::Happy
                        | FeltKind::Amused
                        | FeltKind::Excited
                        | FeltKind::Playful => (true, false),
                        FeltKind::Sad | FeltKind::Sleepy | FeltKind::Scared | FeltKind::Shy => {
                            (false, true)
                        }
                        _ => (false, false),
                    };
                    assert!(!joy || made.level >= level, "{name}");
                    assert!(!sorrow || made.level <= level, "{name}");
                }
            }
        }
        // At the light most lamps have, no two look alike.
        let shown = FeltKind::NAMED.map(|(kind, _)| over(kind, &light("white", 3)).unwrap());
        for (index, one) in shown.iter().enumerate() {
            assert!(!shown[index + 1..].contains(one), "{one:?}");
        }
        let off = Light {
            on: false,
            ..light("white", 3)
        };
        for kind in FeltKind::NAMED.map(|(kind, _)| kind) {
            assert_eq!(over(kind, &off), None);
        }
    }

    /// Asked at once and renewed without a gap for as long as it is felt; not
    /// asked again once it isn't.
    #[test]
    fn a_feeling_glows_without_a_gap_for_as_long_as_it_is_felt() {
        let person = light("white", 3);
        let mut glow = Glow::default();
        let asks = run(&mut glow, 0, 90 * S, Some(FeltKind::Happy), YES, &person);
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
        let person = light("white", 3);
        let glad = Some(FeltKind::Happy);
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
        let glad = Some(FeltKind::Happy);
        let mut glow = Glow::default();
        assert!(!run(&mut glow, 0, 2 * S, glad, YES, &light("white", 3)).is_empty());
        assert!(run(&mut glow, 2 * S, 9 * S, glad, YES, &light("blue", 5)).is_empty());
        assert!(run(&mut glow, 9 * S, 12 * S, glad, YES, &light("white", 3)).is_empty());
        let mut dark = Glow::default();
        let off = Light {
            on: false,
            ..light("white", 3)
        };
        assert!(run(&mut dark, 0, S, glad, YES, &off).is_empty());
        assert!(run(&mut dark, S, 9 * S, glad, YES, &light("white", 3)).is_empty());
    }
}
