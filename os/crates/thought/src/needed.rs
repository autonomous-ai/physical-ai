//! What a skill's own file asks for in numbers (`skills/brief`'s `starts`, contract 0.489), told beside what
//! is so now: "in view for 75 s, it asks for 60 s (met)". The model that picks a skill read 80 s as not yet
//! a minute, and that is a sum, no judgment. Which skill fits stays its own: nothing starts by this.
use pai_msgs::{SkillNeed, SkillStart};
use serde_json::Value;

/// The facts the numbers are held against.
pub struct Facts<'a> {
    pub world: &'a Value,
    pub now_us: u64,
    /// The local minute, the weekday (0 is Monday); none before the clock was set.
    pub clock: Option<(u16, usize)>,
    pub over: &'a Over,
}

/// Since when the air has been over each line a skill asks for: the world tells only its newest number.
#[derive(Debug, Default)]
pub struct Over(Vec<(Air, u32, u64)>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Air {
    Co2,
    Dust,
}

impl Air {
    /// Its number now, as the facts beside the question round it.
    fn now(self, world: &Value) -> Option<f64> {
        world["air"][match self {
            Self::Co2 => "co2_ppm",
            Self::Dust => "pm2_5_ug_m3",
        }]
        .as_f64()
    }
}

impl Over {
    /// With each view of the world: which lines the air is over now, each since it came to be.
    pub fn seen<'a>(
        &mut self,
        starts: impl Iterator<Item = &'a SkillStart>,
        world: &Value,
        now_us: u64,
    ) {
        let mut over = Vec::new();
        for need in starts.flat_map(|start| &start.needs) {
            let (air, line) = match need {
                SkillNeed::Co2 { over, .. } => (Air::Co2, *over),
                SkillNeed::Dust { over, .. } => (Air::Dust, *over),
                _ => continue,
            };
            if air.now(world).is_some_and(|is| is > f64::from(line)) {
                over.push((air, line, self.since(air, line).unwrap_or(now_us)));
            }
        }
        self.0 = over;
    }

    fn since(&self, air: Air, line: u32) -> Option<u64> {
        let known = (self.0.iter()).find(|(is, at, _)| (*is, *at) == (air, line));
        known.map(|(.., since)| *since)
    }
}

/// One need: what is so and what is asked, whether that is met, and for how long it has been going on.
struct Held {
    text: String,
    met: bool,
    for_s: Option<u64>,
}

/// Both lengths in one unit: whole minutes where the smaller is ten or more, or both are whole ones.
fn both(is: u64, asked: u64) -> (String, String) {
    let minutes = is.min(asked) >= 600 || (is.is_multiple_of(60) && asked.is_multiple_of(60));
    let said = |s: u64| match (minutes, s) {
        (false, _) => format!("{s} s"),
        (true, 0..3_600) => format!("{} min", s / 60),
        (true, _) => format!("{} h {} min", s / 3_600, s % 3_600 / 60),
    };
    (said(is), said(asked))
}

/// "in view for 75 s, it asks for 60 s", or `what` alone where no while is asked.
fn lasts(what: &str, there: &str, is: u64, asked: u32) -> Held {
    let asked = u64::from(asked);
    let text = match asked {
        0 => what.to_owned(),
        _ => {
            let (is, asked) = both(is, asked);
            format!("{there} for {is}, it asks for {asked}")
        }
    };
    Held {
        text,
        met: is >= asked,
        for_s: Some(is),
    }
}

fn not(text: &str) -> Held {
    Held {
        text: text.to_owned(),
        met: false,
        for_s: None,
    }
}

fn clock(from: u16, to: u16, days: &[u8], now: Option<(u16, usize)>) -> Held {
    let Some((minute, weekday)) = now else {
        return not("the time isn't known");
    };
    let at = |minute: u16| format!("{:02}:{:02}", minute / 60, minute % 60);
    let overnight = from > to;
    let open = match overnight {
        false => (from..to).contains(&minute),
        true => minute >= from || minute < to,
    };
    let mut text = format!(
        "it is {}, it asks for {} to {}",
        at(minute),
        at(from),
        at(to)
    );
    let mut met = open;
    if !days.is_empty() {
        // The hours after midnight are the day's it opened on.
        let day = match overnight && minute < to {
            true => (weekday + 6) % 7,
            false => weekday,
        };
        met &= days.iter().any(|on| usize::from(*on) == day);
        let named: Vec<&str> = (days.iter())
            .map(|on| pai_mind::time::weekday(usize::from(*on)))
            .collect();
        text.push_str(&format!(
            " on {}, and it is {}",
            named.join(" or "),
            pai_mind::time::weekday(weekday)
        ));
    }
    let since = u64::from((minute + 1_440 - from) % 1_440) * 60;
    Held {
        text,
        met,
        for_s: open.then_some(since),
    }
}

/// For how long `need` has been asked to go on.
fn asked_s(need: &SkillNeed) -> u64 {
    u64::from(match need {
        SkillNeed::Here { for_s, .. }
        | SkillNeed::Gone { for_s }
        | SkillNeed::OutOfView { for_s }
        | SkillNeed::Music { for_s }
        | SkillNeed::Co2 { for_s, .. }
        | SkillNeed::Dust { for_s, .. } => *for_s,
        SkillNeed::StoodUp { .. } | SkillNeed::Clock { .. } => 0,
    })
}

/// A start that is due once, as its first need comes to be so: how long ago that was. It is not met where the
/// others weren't so yet just then, or within the while it waits for them, nor where it was done since.
fn as_it_begins(start: &SkillStart, all: &mut [Held], did_s: Option<u64>) {
    let needs = &start.needs;
    // That somebody has just stood up says itself when it was.
    if matches!(needs.first(), Some(SkillNeed::StoodUp { .. })) {
        return;
    }
    let since = |at: usize| {
        let (need, held): (&SkillNeed, &Held) = (needs.get(at)?, all.get(at)?);
        let within = match need {
            _ if at == 0 => 0,
            // The clock beside it reads whole minutes.
            SkillNeed::Clock { .. } => 59,
            _ => u64::from(start.wait_s.unwrap_or(0)),
        };
        Some(held.for_s?.checked_sub(asked_s(need))? + within)
    };
    let Some(began) = since(0).filter(|_| all[0].met) else {
        return;
    };
    let before = (1..needs.len()).all(|at| since(at).is_none_or(|is| is >= began));
    let ago = pai_mind::now::for_how_long(began * 1_000_000);
    let held = &mut all[0];
    held.text = format!("{}, and it starts as that begins, {ago} ago", held.text);
    held.met = before && did_s.is_none_or(|did| did >= began);
}

impl Facts<'_> {
    fn ago_s(&self, at_us: &Value) -> Option<u64> {
        Some(self.now_us.saturating_sub(at_us.as_u64()?) / 1_000_000)
    }

    fn air(&self, air: Air, (name, unit): (&str, &str), line: u32, for_s: u32) -> Held {
        let Some(is) = air.now(self.world) else {
            return not("no reading of the air");
        };
        let is = is.round();
        let Some(since) = self.over.since(air, line) else {
            return not(&format!("{name} {is} {unit}, it asks for over {line}"));
        };
        let over_s = self.now_us.saturating_sub(since) / 1_000_000;
        let (long, asked) = both(over_s, u64::from(for_s));
        let text = match for_s {
            0 => format!("{name} {is} {unit}, it asks for over {line}"),
            _ => format!("{name} {is} {unit} for {long}, it asks for over {line} for {asked}"),
        };
        Held {
            text,
            met: over_s >= u64::from(for_s),
            for_s: Some(over_s),
        }
    }

    fn held(&self, need: &SkillNeed) -> Held {
        let here = &self.world["here"];
        let someone = here["someone"] == true;
        let since = self.ago_s(&here["since_us"]);
        match need {
            SkillNeed::Here { for_s, away_s } => {
                // For a minute after they are gone somebody still counts as there, whom nobody sees.
                let seen = someone && here["unseen_since_us"].is_null();
                let Some(is) = since.filter(|_| seen) else {
                    return not("nobody is in view");
                };
                if *away_s == 0 {
                    return lasts("somebody is in view", "in view", is, *for_s);
                }
                let gone = here["nobody_since_us"].as_u64();
                let Some(away) = gone.zip(here["since_us"].as_u64()) else {
                    return not("nobody has just come into view");
                };
                let away = away.1.saturating_sub(away.0) / 1_000_000;
                let (long, asked) = both(away, u64::from(*away_s));
                let mut held = lasts("", "in view", is, *for_s);
                let now = pai_mind::now::for_how_long(is * 1_000_000);
                let comes = match for_s {
                    0 => format!("in view for {now}"),
                    _ => format!("{} there", held.text),
                };
                held.text = format!("{comes} after {long} away, it asks for {asked} away");
                held.met &= away >= u64::from(*away_s);
                held
            }
            SkillNeed::Gone { for_s } => match since.filter(|_| !someone) {
                Some(is) => lasts("nobody is there", "nobody there", is, *for_s),
                None => not("somebody is there"),
            },
            SkillNeed::OutOfView { for_s } => {
                let unseen = self.ago_s(&here["unseen_since_us"]);
                match unseen.or(since.filter(|_| !someone)) {
                    Some(is) => lasts("nobody is in view", "nobody in view", is, *for_s),
                    None => not("somebody is in view"),
                }
            }
            SkillNeed::StoodUp { sat_s } => {
                match self.world["signals"]["stood_up"]["sitting_s"].as_u64() {
                    Some(sat) => {
                        let up = "somebody has just stood up";
                        let (long, asked) = both(sat, u64::from(*sat_s));
                        Held {
                            text: match sat_s {
                                0 => up.to_owned(),
                                _ => format!("{up} after sitting {long}, it asks for {asked}"),
                            },
                            met: sat >= u64::from(*sat_s),
                            for_s: Some(0),
                        }
                    }
                    None => not("nobody has just stood up"),
                }
            }
            SkillNeed::Music { for_s } => match self.world["heard"]["music_playing_s"].as_u64() {
                Some(is) => lasts("music plays", "music", is, *for_s),
                None => not("no music plays"),
            },
            SkillNeed::Co2 { over, for_s } => self.air(Air::Co2, ("CO₂", "ppm"), *over, *for_s),
            SkillNeed::Dust { over, for_s } => {
                self.air(Air::Dust, ("PM2.5", "µg/m³"), *over, *for_s)
            }
            SkillNeed::Clock { from, to, days } => clock(*from, *to, days, self.clock),
        }
    }

    /// Whether everything `start` asks for is so, the skill last done `did_s` ago. Never of one that also asks
    /// for something no number says.
    pub fn met(&self, start: &SkillStart, did_s: Option<u64>) -> bool {
        !start.in_words && self.all(start, did_s).iter().all(|held| held.met)
    }

    fn all(&self, start: &SkillStart, did_s: Option<u64>) -> Vec<Held> {
        let mut all: Vec<Held> = start.needs.iter().map(|need| self.held(need)).collect();
        if start.once {
            as_it_begins(start, &mut all, did_s);
        }
        let Some(did) = did_s else { return all };
        let ago = pai_mind::now::for_how_long(did * 1_000_000);
        // One time it goes on is one time it is done: the music that still plays was answered.
        let began = all.iter().filter_map(|held| held.for_s).min();
        let today = (self.clock).is_some_and(|(minute, _)| did < u64::from(minute) * 60);
        let (text, met) = match (start.between_s, start.once_a_day) {
            (Some(between), _) => {
                let (is, asked) = both(did, u64::from(between));
                let text = format!("done {is} ago, it asks for {asked} between");
                (text, did >= u64::from(between))
            }
            (None, true) => (format!("done {ago} ago, it asks for once a day"), !today),
            (None, false) if began.is_some_and(|began| did < began) => {
                (format!("you did it {ago} ago, since that began"), false)
            }
            (None, false) => (format!("you did it {ago} ago, before that began"), true),
        };
        all.push(Held {
            text,
            met,
            for_s: None,
        });
        all
    }

    /// `starts` as they stand now: "Now: in view for 75 s, it asks for 60 s (met)." None with none.
    pub fn told(&self, starts: &[SkillStart], did_s: Option<u64>) -> Option<String> {
        let each = starts.iter().map(|start| {
            let all = self.all(start, did_s);
            let mut all: Vec<String> = (all.iter())
                .map(|held| match held.met {
                    true => format!("{} (met)", held.text),
                    false => format!("{} (not met)", held.text),
                })
                .collect();
            if start.in_words {
                all.push("whether the rest has just happened you tell by what you are told".into());
            }
            all.join("; ")
        });
        let each: Vec<String> = each.collect();
        (!each.is_empty()).then(|| format!("Now: {}.", each.join(". Or: ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn told(need: SkillNeed, world: Value, clock: Option<(u16, usize)>) -> String {
        let start = SkillStart {
            needs: vec![need],
            ..SkillStart::default()
        };
        let mut over = Over::default();
        over.seen([&start].into_iter(), &world, 9_850 * S);
        let facts = Facts {
            world: &world,
            now_us: 10_000 * S,
            clock,
            over: &over,
        };
        facts.told(&[start], None).unwrap()
    }

    #[test]
    fn what_is_so_stands_beside_what_is_asked_in_one_unit() {
        let here = |since: u64| json!({"here": {"someone": true, "since_us": since * S}});
        let view = |for_s| SkillNeed::Here { for_s, away_s: 0 };
        for (need, world, is) in [
            (
                view(60),
                here(9_925),
                "in view for 75 s, it asks for 60 s (met)",
            ),
            (
                view(180),
                here(9_830),
                "in view for 170 s, it asks for 180 s (not met)",
            ),
            (
                view(300),
                here(9_820),
                "in view for 3 min, it asks for 5 min (not met)",
            ),
            (view(0), here(9_999), "somebody is in view (met)"),
            (view(60), json!({}), "nobody is in view (not met)"),
            (
                SkillNeed::Here {
                    for_s: 0,
                    away_s: 1_200,
                },
                json!({"here": {"someone": true, "since_us": 9_995 * S, "nobody_since_us": 8_495 * S}}),
                "in view for 5 s after 25 min away, it asks for 20 min away (met)",
            ),
            (
                SkillNeed::Gone { for_s: 30 },
                json!({"here": {"someone": false, "since_us": 9_905 * S}}),
                "nobody there for 95 s, it asks for 30 s (met)",
            ),
            (
                SkillNeed::StoodUp { sat_s: 3_000 },
                json!({"signals": {"stood_up": {"sitting_s": 2_700}}}),
                "somebody has just stood up after sitting 45 min, it asks for 50 min (not met)",
            ),
            (
                SkillNeed::Music { for_s: 45 },
                json!({"heard": {"music_playing_s": 50}}),
                "music for 50 s, it asks for 45 s (met)",
            ),
            (
                SkillNeed::Co2 {
                    over: 1_300,
                    for_s: 120,
                },
                json!({"air": {"co2_ppm": 1_350}}),
                "CO₂ 1350 ppm for 150 s, it asks for over 1300 for 120 s (met)",
            ),
            (
                SkillNeed::Co2 {
                    over: 1_400,
                    for_s: 120,
                },
                json!({"air": {"co2_ppm": 1_350}}),
                "CO₂ 1350 ppm, it asks for over 1400 (not met)",
            ),
        ] {
            assert_eq!(told(need, world, None), format!("Now: {is}."));
        }
    }

    /// Its numbers alone never say that a pat has come.
    #[test]
    fn what_no_number_says_is_never_met_by_numbers() {
        let world = json!({"here": {"someone": true, "since_us": 9_000 * S}});
        let start = SkillStart {
            needs: vec![SkillNeed::Here {
                for_s: 0,
                away_s: 0,
            }],
            in_words: true,
            ..SkillStart::default()
        };
        let facts = Facts {
            world: &world,
            now_us: 10_000 * S,
            clock: None,
            over: &Over::default(),
        };
        assert!(!facts.met(&start, None));
        assert_eq!(
            facts.told(&[start], None).unwrap(),
            "Now: somebody is in view (met); whether the rest has just happened you tell by what you are told."
        );
    }

    /// After midnight it is still the day it opened on.
    #[test]
    fn an_hour_and_its_days() {
        let bins = |from, to, days: &[u8]| SkillNeed::Clock {
            from,
            to,
            days: days.to_vec(),
        };
        let at = |need, minute, day| told(need, json!({}), Some((minute, day)));
        assert_eq!(
            at(bins(1_080, 1_100, &[]), 1_085, 0),
            "Now: it is 18:05, it asks for 18:00 to 18:20 (met)."
        );
        assert_eq!(
            at(bins(1_080, 1_100, &[5, 6]), 1_085, 0),
            "Now: it is 18:05, it asks for 18:00 to 18:20 on Saturday or Sunday, and it is Monday (not met)."
        );
        assert!(at(bins(1_350, 180, &[4]), 60, 5).ends_with("(met)."));
        assert!(at(bins(1_350, 180, &[5]), 60, 5).ends_with("(not met)."));
    }

    #[test]
    fn what_was_done_counts_for_as_long_as_it_goes_on() {
        let world = json!({"here": {"someone": true, "since_us": 9_000 * S}});
        let over = Over::default();
        let facts = Facts {
            world: &world,
            now_us: 10_000 * S,
            clock: Some((600, 0)),
            over: &over,
        };
        let start = |between_s, once_a_day| SkillStart {
            needs: vec![SkillNeed::Here {
                for_s: 60,
                away_s: 0,
            }],
            in_words: false,
            once: false,
            wait_s: None,
            between_s,
            once_a_day,
        };
        for (start, did_s, met) in [
            (start(None, false), None, true),
            (start(None, false), Some(500), false),
            (start(None, false), Some(1_500), true),
            (start(Some(600), false), Some(500), false),
            (start(Some(600), false), Some(700), true),
            (start(None, true), Some(500), false),
            (start(None, true), Some(40_000), true),
        ] {
            let text = facts.told(std::slice::from_ref(&start), did_s);
            assert_eq!(facts.met(&start, did_s), met, "{text:?}");
        }
    }

    /// "As they leave, at night" isn't while nobody is there at night, and "as they come" isn't hours after.
    #[test]
    fn what_starts_as_it_begins_is_told_when_that_was() {
        let night = SkillNeed::Clock {
            from: 1_350,
            to: 180,
            days: Vec::new(),
        };
        let left = |since_s: u64| json!({"here": {"someone": false, "since_us": since_s * S}});
        let start = SkillStart {
            needs: vec![SkillNeed::Gone { for_s: 0 }, night],
            once: true,
            between_s: Some(3_600),
            ..SkillStart::default()
        };
        for (world, minute, did_s, met, says) in [
            // Gone since nine: half past ten begins nothing.
            (left(4_600), 1_350, None, false, "1 h 30 min ago (not met)"),
            // Done as they left, and the hour between is over.
            (
                left(6_340),
                1_412,
                Some(3_655),
                false,
                "1 h 1 min ago (not met)",
            ),
            (left(9_995), 1_361, None, true, "5 s ago (met)"),
            // They left in the very minute it opened.
            (left(9_970), 1_350, None, true, "30 s ago (met)"),
        ] {
            let facts = Facts {
                world: &world,
                now_us: 10_000 * S,
                clock: Some((minute, 1)),
                over: &Over::default(),
            };
            let text = facts.told(std::slice::from_ref(&start), did_s).unwrap();
            let says = format!("it starts as that begins, {says}");
            assert!(text.contains(&says), "{text}");
            assert_eq!(facts.met(&start, did_s), met, "{text}");
        }
    }

    /// With a time alone, that is what begins.
    #[test]
    fn a_time_that_starts_once_says_when_it_came() {
        let start = SkillStart {
            needs: vec![SkillNeed::Clock {
                from: 480,
                to: 540,
                days: Vec::new(),
            }],
            once: true,
            ..SkillStart::default()
        };
        let facts = Facts {
            world: &json!({}),
            now_us: 10_000 * S,
            clock: Some((490, 1)),
            over: &Over::default(),
        };
        assert_eq!(
            facts.told(&[start], None).unwrap(),
            "Now: it is 08:10, it asks for 08:00 to 09:00, and it starts as that begins, 10 min ago (met)."
        );
    }

    /// "At eight, if I'm here": it is the time that begins, and they may have sat there long before. Who
    /// comes later is still told, for as long as the skill waits for them.
    #[test]
    fn at_a_time_while_somebody_is_there() {
        let start = |wait_s| SkillStart {
            needs: vec![
                SkillNeed::Clock {
                    from: 480,
                    to: 540,
                    days: Vec::new(),
                },
                SkillNeed::Here {
                    for_s: 0,
                    away_s: 0,
                },
            ],
            once: true,
            wait_s,
            ..SkillStart::default()
        };
        // Ten past eight.
        for (here_s, wait_s, met) in [
            (1_200, None, true),
            (60, None, false),
            (60, Some(900), true),
            (60, Some(300), false),
        ] {
            let world = json!({"here": {"someone": true, "since_us": (10_000 - here_s) * S}});
            let facts = Facts {
                world: &world,
                now_us: 10_000 * S,
                clock: Some((490, 1)),
                over: &Over::default(),
            };
            assert_eq!(facts.met(&start(wait_s), None), met, "{here_s} {wait_s:?}");
        }
    }

    /// They got up half a minute ago: the world still counts them as there, and nobody is in view.
    #[test]
    fn who_is_no_longer_seen_is_not_in_view() {
        let world =
            json!({"here": {"someone": true, "since_us": 9_940 * S, "unseen_since_us": 9_970 * S}});
        let view = SkillNeed::Here {
            for_s: 60,
            away_s: 0,
        };
        assert_eq!(told(view, world, None), "Now: nobody is in view (not met).");
    }
}
