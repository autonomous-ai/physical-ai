//! What the pair tells the ear that started it: a line each on its standard output. The ear alone
//! publishes, on `name/heard`, and hears for itself as long as the pair doesn't.
use crate::pair::{Judged, Verdict};
use pai_msgs::NameHeard;
use std::{
    fmt,
    str::FromStr,
    time::{Duration, Instant},
};

/// The pair says at least this often that it hears.
pub const SAYS: Duration = Duration::from_secs(1);
/// Three of these missed, as a kept topic lasts three of its beats: it hears nothing any more, and
/// the ear hears for itself again.
pub const SILENT: Duration = Duration::from_secs(3);
/// The most the small model alone counts for: a name being judged. It opens no ears by itself.
const JUDGED_YET: f32 = 0.5;

/// One line. Times are of the sound, by the host's clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Told {
    /// It hears.
    Hears,
    /// It is there and doesn't hear: the board is hot.
    Rests,
    /// It is gone. The ear's own side says so.
    Gone,
    /// The small model hears something like the name, from `since_us` on: the larger one is asked.
    Opens { since_us: u64, score: f32 },
    /// That was a call, heard best at `at_us`: by then the name is whole, and at its opening it isn't.
    Yes { at_us: u64, score: f32 },
    /// It wasn't, or nobody will know any more.
    No { since_us: u64 },
}

impl fmt::Display for Told {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Hears => write!(to, "hears"),
            Self::Rests => write!(to, "rests"),
            Self::Gone => write!(to, "gone"),
            Self::Opens { since_us, score } => write!(to, "opens {since_us} {score}"),
            Self::Yes { at_us, score } => write!(to, "yes {at_us} {score}"),
            Self::No { since_us } => write!(to, "no {since_us}"),
        }
    }
}

impl FromStr for Told {
    type Err = ();

    fn from_str(line: &str) -> Result<Self, ()> {
        let mut words = line.split(' ');
        let what = words.next().ok_or(())?;
        let since_us = words.next().map(str::parse::<u64>);
        let score = words.next().map(str::parse::<f32>);
        match (what, since_us, score) {
            ("hears", None, None) => Ok(Self::Hears),
            ("rests", None, None) => Ok(Self::Rests),
            ("gone", None, None) => Ok(Self::Gone),
            ("opens", Some(Ok(since_us)), Some(Ok(score))) => Ok(Self::Opens { since_us, score }),
            ("yes", Some(Ok(at_us)), Some(Ok(score))) => Ok(Self::Yes { at_us, score }),
            ("no", Some(Ok(since_us)), None) => Ok(Self::No { since_us }),
            _ => Err(()),
        }
    }
}

/// How sure the listener is, as `name/heard` says it: from the limit up it is the name
/// ([`NameHeard::ITS_NAME`]), as the limit is where the two models take it for a call.
fn sure(judged: &Judged) -> f32 {
    let its_name = f64::from(NameHeard::ITS_NAME);
    let over = (judged.score - judged.limit).max(0.0) / (1.0 - judged.limit).max(f64::EPSILON);
    (its_name + (1.0 - its_name) * over).min(1.0) as f32
}

/// The name in one sound, from its opening to its verdict: each opening has exactly one.
#[derive(Debug, Default)]
pub struct Calls {
    open: Option<u64>,
    /// Judged already: what is still open of it is not told again, only a yes to a later question.
    judged: bool,
}

impl Calls {
    /// What a step brought. An answer comes with when its word opened and when that was heard best.
    /// `called` is since when something like the name is heard now, `waits` whether an answer
    /// is still to come, `own` whether a time is one of the lamp's own word.
    pub fn heard(
        &mut self,
        answers: impl Iterator<Item = (Judged, u64, u64)>,
        called: Option<(u64, f32)>,
        waits: bool,
        own: impl Fn(u64) -> bool,
    ) -> Vec<Told> {
        let mut told = Vec::new();
        for (judged, since_us, at_us) in answers.filter(|(judged, ..)| !judged.order) {
            let open = self.open.take();
            self.judged = true;
            let since_us = open.unwrap_or(since_us);
            match judged.verdict {
                Verdict::Yes if !own(since_us) => told.push(Told::Yes {
                    at_us,
                    score: sure(&judged),
                }),
                _ => told.extend(open.map(|since_us| Told::No { since_us })),
            }
        }
        match called {
            None if !waits => {
                self.judged = false;
                told.extend(self.shuts());
            }
            Some((since_us, score)) if self.open.is_none() && !self.judged && !own(since_us) => {
                self.open = Some(since_us);
                told.push(Told::Opens { since_us, score });
            }
            _ => {}
        }
        told
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// It is heard no further: what was open gets no verdict of the models.
    pub fn shuts(&mut self) -> Option<Told> {
        self.open.take().map(|since_us| Told::No { since_us })
    }
}

/// Whether a hearing of today's ear, which goes on beside the pair, is told by itself: one that begins while the pair doesn't
/// lead is, to its last word; one that begins while it leads isn't, or from there on where the pair rests in its middle.
#[derive(Debug, Default)]
pub struct Tells {
    open: Option<bool>,
}

impl Tells {
    /// One is being told.
    pub fn is_open(&self) -> bool {
        self.open == Some(true)
    }

    pub fn this(&mut self, last: bool, pair_leads: bool) -> bool {
        let tells = self.open.unwrap_or(false) || !pair_leads;
        self.open = (!last).then_some(tells);
        tells
    }
}

/// Who hears for the lamp, and what `name/heard` is told of the pair's hearing.
#[derive(Debug, Default)]
pub struct Leads {
    /// When the pair last said that it hears.
    heard_at: Option<Instant>,
    /// The hearing it has open, by when its first sign was told.
    hearing: Option<u64>,
    /// What today's ear heard meanwhile, and when: told once the pair has turned its own down.
    kept: Option<(NameHeard, u64)>,
    /// When its last yes was told.
    yes_us: Option<u64>,
    /// When it began to hear: of a name begun before that it heard a part at most.
    began_us: u64,
    /// Today's ear is telling a hearing that began before the pair leads: it is told to its end, and the pair's own waits so long.
    todays: bool,
    /// The pair's yes meanwhile.
    late: Option<(u64, f32)>,
    /// When a sure hearing of today's ear was last told: the same name isn't called twice.
    todays_us: Option<u64>,
}

/// What came of a line of the pair's.
#[derive(Debug, PartialEq)]
pub enum News {
    /// From here on it hears for the lamp.
    Begins,
    /// From here on the ear does, again.
    Ends,
    Name(NameHeard),
    /// Today's ear heard it and the pair didn't: at most half sure, so it takes words that call to make a call of it.
    Half(NameHeard),
}

impl Leads {
    pub fn is_on(&self) -> bool {
        self.heard_at.is_some()
    }

    /// A line of the pair's at `now`, which is `now_us` by the host's clock.
    pub fn told(&mut self, told: Told, now: Instant, now_us: u64, news: &mut Vec<News>) {
        match told {
            Told::Hears => {
                if self.heard_at.replace(now).is_none() {
                    self.began_us = now_us;
                    news.push(News::Begins);
                }
            }
            Told::Rests | Told::Gone => self.ends(now_us, news),
            _ if !self.is_on() => {}
            Told::Yes { at_us, score } if self.todays => self.late = Some((at_us, score)),
            Told::Opens { .. } | Told::No { .. } if self.todays => {}
            Told::Yes { at_us, .. } if self.todays_us.is_some_and(|told_us| at_us <= told_us) => {
                self.no(at_us, now_us, news);
            }
            Told::Opens { since_us, score } => {
                // One before without a verdict is over: its last word was lost.
                self.no(since_us, now_us, news);
                self.hearing = Some(now_us);
                news.push(name(now_us, score.min(JUDGED_YET), since_us, now_us, true));
            }
            Told::Yes { at_us, score } => {
                // Without an opening told, its first sign is that sound itself.
                self.hearing.get_or_insert(at_us);
                self.over(score, at_us, now_us, news);
                self.kept = None;
                self.yes_us = Some(now_us);
            }
            Told::No { since_us } => self.no(since_us, now_us, news),
        }
    }

    /// Time went by.
    pub fn tick(&mut self, now: Instant, now_us: u64, news: &mut Vec<News>) {
        let silent = |at: Instant| now.saturating_duration_since(at) >= SILENT;
        if self.heard_at.is_some_and(silent) {
            self.ends(now_us, news);
        }
    }

    /// Today's ear, which isn't told by itself while the pair leads, heard `name` to its end. Readers of the topic know one hearing at
    /// a time, so it waits for the pair's own.
    pub fn beside(&mut self, name: NameHeard, now_us: u64, news: &mut Vec<News>) {
        if self.has_called(&name) {
            return;
        }
        match self.hearing {
            Some(_) => self.kept = Some((name, now_us)),
            None => news.push(self.todays_word(name, now_us)),
        }
    }

    /// `name` of today's ear began before the pair's yes: the same name, and called once, also where the pair rests since.
    pub fn has_called(&self, name: &NameHeard) -> bool {
        self.yes_us.is_some_and(|yes_us| name.hearing <= yes_us)
    }

    /// What today's ear heard counts for all it is worth where the pair can't have heard the whole name, and for half where it can.
    fn todays_word(&self, name: NameHeard, now_us: u64) -> News {
        let began_us = name.first_us(now_us).saturating_sub(NameHeard::BEFORE_US);
        if began_us < self.began_us {
            News::Name(name)
        } else {
            half(name)
        }
    }

    /// Whether today's ear has a hearing open that it tells by itself.
    pub fn todays_is_open(&mut self, open: bool) {
        self.todays = open;
    }

    /// Today's ear tells `name` by itself.
    pub fn tells_todays(&mut self, name: &NameHeard, own: bool, now_us: u64, news: &mut Vec<News>) {
        if name.rising {
            return;
        }
        self.todays = false;
        // The lamp's own word calls nobody, and takes no call from the pair.
        let sure = !own && name.score >= NameHeard::ITS_NAME;
        if sure {
            self.todays_us = Some(now_us);
        }
        if let Some((at_us, score)) = self.late.take().filter(|_| !sure) {
            self.told(Told::Yes { at_us, score }, Instant::now(), now_us, news);
        }
    }

    /// The pair turned its open hearing down.
    fn no(&mut self, since_us: u64, now_us: u64, news: &mut Vec<News>) {
        self.over(0.0, since_us, now_us, news);
        let waited = self.waited(now_us);
        news.extend(waited.map(|name| self.todays_word(name, now_us)));
    }

    /// What today's ear heard, told only now.
    fn waited(&mut self, now_us: u64) -> Option<NameHeard> {
        self.kept.take().map(|(name, kept_us)| {
            let waited_ms = now_us.saturating_sub(kept_us) / 1_000;
            let waited_ms = u32::try_from(waited_ms).unwrap_or(u32::MAX);
            NameHeard {
                ago_ms: name.ago_ms.saturating_add(waited_ms),
                ..name
            }
        })
    }

    fn ends(&mut self, now_us: u64, news: &mut Vec<News>) {
        self.over(0.0, now_us, now_us, news);
        // From here on today's ear counts for all it is worth, for what it has just heard as well.
        news.extend(self.waited(now_us).map(News::Name));
        (self.todays, self.late) = (false, None);
        if self.heard_at.take().is_some() {
            news.push(News::Ends);
        }
    }

    /// The open hearing's last word: how sure it was, or 0 where it was no call.
    fn over(&mut self, score: f32, at_us: u64, now_us: u64, news: &mut Vec<News>) {
        if let Some(hearing) = self.hearing.take() {
            news.push(name(hearing, score, at_us, now_us, false));
        }
    }
}

fn half(name: NameHeard) -> News {
    News::Half(NameHeard {
        score: name.score.min(NameHeard::ITS_NAME.next_down()),
        ..name
    })
}

fn name(hearing: u64, score: f32, at_us: u64, now_us: u64, rising: bool) -> News {
    let ago_ms = now_us.saturating_sub(at_us) / 1_000;
    News::Name(NameHeard {
        hearing,
        score,
        ago_ms: u32::try_from(ago_ms).unwrap_or(u32::MAX),
        rising,
        // What it takes for a call is a greeting with the name; while it is judged, and turned down, that isn't known.
        greeted: (!rising && score > 0.0).then_some(true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn judged(verdict: Verdict, score: f64) -> Judged {
        Judged {
            word: "lamp".into(),
            order: false,
            to: None,
            first: 0.8,
            second: 0.8,
            score,
            limit: 0.5,
            verdict,
            at: 0,
            back: 0,
            open: 0,
            took: Duration::ZERO,
        }
    }

    fn heard_by_ear(score: f32, ago_ms: u32) -> NameHeard {
        NameHeard {
            // Behind every yes of these tests.
            hearing: 7_100_000,
            score,
            ago_ms,
            rising: false,
            greeted: None,
        }
    }

    /// The pair hears nothing there, or turns it down: what today's ear heard is told as half sure at most. A yes of the pair is enough.
    #[test]
    fn what_todays_ear_hears_beside_the_pair_is_told_once_the_pair_has_not() {
        let (mut leads, mut news, now) = (Leads::default(), Vec::new(), Instant::now());
        let least = NameHeard::ITS_NAME;
        leads.told(Told::Hears, now, 1, &mut news);
        // It has led for long.
        leads.began_us = 0;
        news.clear();
        for (score, sure) in [(0.7, false), (0.97, false)] {
            leads.beside(heard_by_ear(score, 300), 2, &mut news);
            let Some(News::Half(name)) = news.pop() else {
                panic!("the pair heard nothing there")
            };
            assert_eq!((name.score >= least, name.score >= 0.7), (sure, true));
        }
        let opens = |since_us| Told::Opens {
            since_us,
            score: 0.3,
        };
        leads.told(opens(10), now, 1_000_000, &mut news);
        leads.beside(heard_by_ear(0.8, 300), 1_200_000, &mut news);
        assert_eq!(names(&news).len(), 1, "one hearing at a time");
        leads.told(Told::No { since_us: 10 }, now, 1_700_000, &mut news);
        assert_eq!(names(&news)[1].1, 0.0);
        assert_eq!(news.pop(), Some(News::Half(heard_by_ear(0.8, 800))));
        news.clear();
        leads.told(opens(20), now, 3_000_000, &mut news);
        leads.beside(heard_by_ear(0.8, 300), 3_200_000, &mut news);
        let yes = Told::Yes {
            at_us: 20,
            score: 0.95,
        };
        leads.told(yes, now, 3_700_000, &mut news);
        leads.told(opens(30), now, 5_000_000, &mut news);
        leads.told(Told::No { since_us: 30 }, now, 5_500_000, &mut news);
        assert!(!news.iter().any(|news| matches!(news, News::Half(_))));
        // Its last word comes behind the yes: called once. What begins behind it is another.
        let again = |hearing| NameHeard {
            hearing,
            ..heard_by_ear(0.8, 300)
        };
        leads.beside(again(3_600_000), 5_600_000, &mut news);
        assert!(!news.iter().any(|news| matches!(news, News::Half(_))));
        leads.beside(again(5_600_000), 6_000_000, &mut news);
        assert_eq!(news.pop(), Some(News::Half(again(5_600_000))));
        // It rests in the middle: today's ear counts whole again.
        news.clear();
        leads.told(opens(40), now, 7_000_000, &mut news);
        leads.beside(heard_by_ear(0.97, 300), 7_200_000, &mut news);
        leads.told(Told::Rests, now, 7_300_000, &mut news);
        assert_eq!(names(&news)[1].1, 0.0);
        assert_eq!(news[2..], [News::Name(heard_by_ear(0.97, 400)), News::Ends]);
    }

    #[test]
    fn a_hearing_of_todays_ear_is_told_to_its_end_and_from_where_the_pair_rests() {
        let mut tells = Tells::default();
        // Begun before the pair led: its last word comes all the same.
        assert!(tells.this(false, false) && tells.this(true, true));
        // Begun while it leads.
        assert!(!tells.this(false, true) && !tells.this(true, true));
        // The pair rests in its middle, and it is told from there on.
        assert!(!tells.this(false, true) && tells.this(false, false) && tells.this(true, true));
        assert!(!tells.this(true, true), "the next one is another");
    }

    #[test]
    fn only_a_yes_is_a_greeting() {
        let (mut leads, mut news, now) = (Leads::default(), Vec::new(), Instant::now());
        leads.told(Told::Hears, now, 1, &mut news);
        for verdict in [
            Told::Yes {
                at_us: 9,
                score: 0.9,
            },
            Told::No { since_us: 9 },
        ] {
            let opens = Told::Opens {
                since_us: 9,
                score: 0.3,
            };
            leads.told(opens, now, 10, &mut news);
            leads.told(verdict, now, 11, &mut news);
        }
        let greeted = |news: &News| match news {
            News::Name(name) => Some(name.greeted),
            _ => None,
        };
        let told: Vec<_> = news.iter().filter_map(greeted).collect();
        assert_eq!(told, [None, Some(true), None, None]);
    }

    /// A name under way as a rest ends: begun before the pair led, so that it heard the last of it at most.
    #[test]
    fn a_name_that_began_in_a_rest_counts_for_all_it_is_worth() {
        let now = Instant::now();
        let (mut leads, mut news) = (Leads::default(), Vec::new());
        leads.told(Told::Hears, now, 10_000_000, &mut news);
        news.clear();
        // Half a second behind the rest's end, sure: it began in the rest.
        let name = NameHeard {
            hearing: 10_300_000,
            ..heard_by_ear(0.944, 480)
        };
        leads.beside(name, 10_500_000, &mut news);
        assert_eq!(news, [News::Name(name)]);
        // The pair has it open and turns it down, as it heard no beginning: the same.
        news.clear();
        leads.told(
            Told::Opens {
                since_us: 10_600_000,
                score: 0.3,
            },
            now,
            10_700_000,
            &mut news,
        );
        leads.beside(
            NameHeard {
                hearing: 10_650_000,
                ..name
            },
            10_800_000,
            &mut news,
        );
        leads.told(
            Told::No {
                since_us: 10_600_000,
            },
            now,
            11_000_000,
            &mut news,
        );
        assert!(matches!(news.last(), Some(News::Name(name)) if name.score == 0.944));
        // Later the pair heard all of it: half sure, as ever.
        news.clear();
        leads.beside(
            NameHeard {
                hearing: 15_000_000,
                ..name
            },
            15_200_000,
            &mut news,
        );
        assert!(matches!(news[..], [News::Half(_)]));
    }

    #[test]
    fn a_hearing_that_todays_ear_is_telling_is_told_to_its_end_and_the_name_is_called_once() {
        let now = Instant::now();
        for (score, own, called_by_the_pair) in [
            (0.944, false, false),
            (0.7, false, true),
            (0.944, true, true),
        ] {
            let (mut leads, mut news) = (Leads::default(), Vec::new());
            leads.todays_is_open(true);
            leads.told(Told::Hears, now, 10_000_000, &mut news);
            leads.told(
                Told::Opens {
                    since_us: 10_000_000,
                    score: 0.4,
                },
                now,
                10_100_000,
                &mut news,
            );
            leads.told(
                Told::Yes {
                    at_us: 10_050_000,
                    score: 0.95,
                },
                now,
                10_200_000,
                &mut news,
            );
            assert_eq!(
                news,
                [News::Begins],
                "nothing of the pair's between today's"
            );
            news.clear();
            leads.tells_todays(&heard_by_ear(score, 400), own, 10_400_000, &mut news);
            let sure = names(&news).iter().any(|&(_, score, _)| score >= 0.9);
            assert_eq!(sure, called_by_the_pair);
        }
        // Today's ear was done and sure, and the pair says yes to the same sound a moment later: called already.
        let (mut leads, mut news) = (Leads::default(), Vec::new());
        leads.told(Told::Hears, now, 10_000_000, &mut news);
        leads.tells_todays(&heard_by_ear(0.944, 400), false, 10_400_000, &mut news);
        news.clear();
        leads.told(
            Told::Yes {
                at_us: 10_100_000,
                score: 0.95,
            },
            now,
            10_900_000,
            &mut news,
        );
        assert_eq!(names(&news), []);
        leads.told(
            Told::Yes {
                at_us: 13_000_000,
                score: 0.95,
            },
            now,
            13_800_000,
            &mut news,
        );
        assert_eq!(names(&news).len(), 1);
    }

    /// The pair says yes, the rest begins, and today's ear is only then done with the same word.
    #[test]
    fn a_name_the_pair_called_is_not_told_again_as_it_rests() {
        let now = Instant::now();
        let (mut leads, mut tells, mut news) = (Leads::default(), Tells::default(), Vec::new());
        leads.told(Told::Hears, now, 1_000_000, &mut news);
        let name = |hearing| NameHeard {
            hearing,
            ..heard_by_ear(0.944, 400)
        };
        assert!(
            !tells.this(false, leads.is_on()),
            "its first sign, while the pair leads"
        );
        let yes = Told::Yes {
            at_us: 20_100_000,
            score: 0.95,
        };
        leads.told(yes, now, 20_800_000, &mut news);
        leads.told(Told::Rests, now, 20_900_000, &mut news);
        assert!(tells.this(true, leads.is_on()) && leads.has_called(&name(20_000_000)));
        assert!(!leads.has_called(&name(23_000_000)), "the next one is told");
    }

    fn names(news: &[News]) -> Vec<(u64, f32, bool)> {
        let name = |news: &News| match news {
            News::Name(name) => Some((name.hearing, name.score, name.rising)),
            _ => None,
        };
        news.iter().filter_map(name).collect()
    }

    #[test]
    fn a_line_comes_back_as_it_went() {
        for told in [
            Told::Hears,
            Told::Rests,
            Told::Gone,
            Told::Opens {
                since_us: 7,
                score: 0.16,
            },
            Told::Yes {
                at_us: 7,
                score: 0.93,
            },
            Told::No { since_us: 7 },
        ] {
            assert_eq!(told.to_string().parse(), Ok(told));
        }
        assert!("yes 7".parse::<Told>().is_err());
        assert!("".parse::<Told>().is_err());
    }

    #[test]
    fn an_opening_has_one_verdict_and_a_later_yes_is_told_all_the_same() {
        let mut calls = Calls::default();
        let nobody = |_| false;
        let none = || std::iter::empty();
        let opens = calls.heard(none(), Some((10, 0.4)), false, nobody);
        assert_eq!(
            opens,
            [Told::Opens {
                since_us: 10,
                score: 0.4
            }]
        );
        assert!(
            calls
                .heard(none(), Some((10, 0.6)), true, nobody)
                .is_empty()
        );
        let no = || [(judged(Verdict::No, 0.3), 12, 15)].into_iter();
        assert_eq!(
            calls.heard(no(), Some((10, 0.6)), false, nobody),
            [Told::No { since_us: 10 }]
        );
        // Still open, and judged: only a yes is news.
        assert!(calls.heard(no(), Some((10, 0.6)), false, nobody).is_empty());
        let yes = || [(judged(Verdict::Yes, 0.5), 12, 15)].into_iter();
        let told = calls.heard(yes(), None, false, nobody);
        assert_eq!(
            told,
            [Told::Yes {
                at_us: 15,
                score: 0.9
            }]
        );
        // The next one opens again.
        assert_eq!(calls.heard(none(), Some((90, 0.2)), false, nobody).len(), 1);
        // Shut before any question was put.
        assert_eq!(
            calls.heard(none(), None, false, nobody),
            [Told::No { since_us: 90 }]
        );
    }

    #[test]
    fn its_own_word_is_no_call() {
        let mut calls = Calls::default();
        let own = |_| true;
        assert!(
            calls
                .heard(std::iter::empty(), Some((10, 0.4)), false, own)
                .is_empty()
        );
        let yes = [(judged(Verdict::Yes, 0.9), 10, 15)].into_iter();
        assert!(calls.heard(yes, Some((10, 0.4)), false, own).is_empty());
    }

    #[test]
    fn a_hearing_begins_at_its_first_sign_and_ends_with_how_sure_it_was_or_nothing() {
        let (mut leads, mut news, now) = (Leads::default(), Vec::new(), Instant::now());
        leads.told(
            Told::Opens {
                since_us: 1,
                score: 0.9,
            },
            now,
            2,
            &mut news,
        );
        assert!(news.is_empty(), "it doesn't lead yet");
        leads.told(Told::Hears, now, 3, &mut news);
        assert_eq!(news, [News::Begins]);
        leads.told(
            Told::Opens {
                since_us: 4,
                score: 0.9,
            },
            now,
            5,
            &mut news,
        );
        leads.told(
            Told::Yes {
                at_us: 4,
                score: 0.95,
            },
            now,
            6,
            &mut news,
        );
        leads.told(
            Told::Opens {
                since_us: 7,
                score: 0.2,
            },
            now,
            8,
            &mut news,
        );
        leads.told(Told::No { since_us: 7 }, now, 9, &mut news);
        // A yes to a second question: a hearing of its own.
        leads.told(
            Told::Yes {
                at_us: 7,
                score: 0.9,
            },
            now,
            10,
            &mut news,
        );
        let told = [
            (5, 0.5, true),
            (5, 0.95, false),
            (8, 0.2, true),
            (8, 0.0, false),
            (7, 0.9, false),
        ];
        assert_eq!(names(&news), told);
    }

    #[test]
    fn a_yes_says_where_the_name_is_whole_and_keeps_its_first_sign() {
        let (mut leads, mut news, now) = (Leads::default(), Vec::new(), Instant::now());
        leads.told(Told::Hears, now, 1, &mut news);
        let opens = Told::Opens {
            since_us: 9_000_000,
            score: 0.3,
        };
        leads.told(opens, now, 9_020_000, &mut news);
        let yes = Told::Yes {
            at_us: 9_400_000,
            score: 0.95,
        };
        leads.told(yes, now, 9_800_000, &mut news);
        let Some(News::Name(name)) = news.pop() else {
            panic!("no last word")
        };
        // A sleeping lamp reads the sound up to here for its name (`pai-hear`).
        assert_eq!(name.began_us(9_800_000), 9_400_000);
        assert_eq!(name.first_us(9_800_000), 9_020_000);
        // One with no opening told is a hearing of its own, by that very sound.
        let yes = Told::Yes {
            at_us: 11_000_000,
            score: 0.95,
        };
        leads.told(yes, now, 11_400_000, &mut news);
        let Some(News::Name(name)) = news.pop() else {
            panic!("no last word")
        };
        assert_eq!(name.first_us(11_400_000), name.hearing);
        assert_eq!(name.began_us(11_400_000), name.hearing);
    }

    #[test]
    fn a_pair_that_goes_or_falls_silent_leaves_nothing_open() {
        let begun = Instant::now();
        for (told, later) in [(Some(Told::Gone), 0), (Some(Told::Rests), 0), (None, 3)] {
            let (mut leads, mut news) = (Leads::default(), Vec::new());
            leads.told(Told::Hears, begun, 1, &mut news);
            leads.told(
                Told::Opens {
                    since_us: 2,
                    score: 0.4,
                },
                begun,
                3,
                &mut news,
            );
            news.clear();
            let now = begun + Duration::from_secs(later);
            if let Some(told) = told {
                leads.told(told, now, 4, &mut news);
            }
            leads.tick(now, 4, &mut news);
            assert_eq!(names(&news), [(3, 0.0, false)]);
            assert_eq!(news.last(), Some(&News::Ends));
            assert!(!leads.is_on());
        }
    }
}
