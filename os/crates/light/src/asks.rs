//! What is asked of the light, and what is shown for it: `light/command` and
//! `light/request` in, `light/show` and `light/outranked` out.
use crate::{SOURCE, requests::Requests};
use pai_bus::{Bus, Publisher, Subscriber};
use pai_msgs::{Light, LightOutranked, LightRequest, LightShow};
use std::{
    io,
    os::fd::{AsFd, BorrowedFd},
    time::Duration,
};

/// At most this many messages of a topic are taken in one look, so that a
/// flood of one never holds the other back.
const MOST_AT_ONCE: usize = 8;

/// What was read and what was not, for `diagnostics`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub commands: u64,
    pub requests: u64,
    pub unreadable: u64,
    /// A message that could not be sent.
    pub unsaid: u64,
}

/// The light as asked for: the person's own, and the requests over it.
pub struct Asks {
    commands: Subscriber,
    asked: Subscriber,
    show: Publisher,
    outranked: Publisher,
    requests: Requests,
    /// The person's own light and its wall-clock stamp, once asked for.
    person: Option<(Light, u64)>,
    /// What was last said on `light/show`, and when.
    said: Option<(LightShow, u64)>,
    pub counts: Counts,
}

impl Asks {
    /// The asks on `bus`, whose claims are on the monotonic clock `clock_id`
    /// (the host's boot). The person's light begins as the one last asked
    /// for, if the bus keeps it.
    pub fn on(bus: &Bus, clock_id: &str) -> io::Result<Self> {
        let commands = bus.subscribe_typed(Light::TOPICS[0], SOURCE, Light::TYPE)?;
        let asked = bus.subscribe_typed(LightRequest::TOPIC, SOURCE, LightRequest::TYPE)?;
        let mut show =
            bus.publisher_declared(LightShow::TOPIC, &LightShow::declaration(), SOURCE)?;
        show.expires_after(Some(Duration::from_millis(LightShow::LASTS_MS)));
        let outranked = bus.publisher_declared(
            LightOutranked::TOPIC,
            &LightOutranked::declaration(),
            SOURCE,
        )?;
        let last = bus.latest(Light::TOPICS[0]).ok().flatten();
        let person = last.and_then(|message| {
            let light = message.parse::<Light>().ok()?;
            light.check().ok()?;
            Some((light, message.header.at_unix_ms))
        });
        Ok(Self {
            commands,
            asked,
            show,
            outranked,
            requests: Requests::new(clock_id),
            person,
            said: None,
            counts: Counts::default(),
        })
    }

    /// The sockets to wait on for the next ask.
    pub fn sockets(&self) -> [BorrowedFd<'_>; 2] {
        [self.commands.as_fd(), self.asked.as_fd()]
    }

    /// Take what was asked since the last look, at `now_us` on the claims'
    /// clock, tell each asker that lost, and say what is shown: when it
    /// changes and once a second.
    pub fn look(&mut self, now_us: u64) {
        // The newest wall-clock stamp of a person's light read in this look,
        // if one was: a light read is the person asking, whatever its stamp
        // says after the clock was set back.
        let mut person_in_look: Option<u64> = None;
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.commands.recv(Duration::ZERO) else {
                break;
            };
            let Some(light) = message
                .parse::<Light>()
                .ok()
                .filter(|light| light.check().is_ok())
            else {
                self.counts.unreadable += 1;
                continue;
            };
            let at = message.header.at_unix_ms;
            self.counts.commands += 1;
            self.person = Some((light, at));
            person_in_look = Some(person_in_look.map_or(at, |newest| newest.max(at)));
        }
        if person_in_look.is_some() {
            self.requests.person_asked(now_us);
        }
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.asked.recv(Duration::ZERO) else {
                break;
            };
            let Ok(request) = message.parse::<LightRequest>() else {
                self.counts.unreadable += 1;
                continue;
            };
            if message.expired {
                continue;
            }
            self.counts.requests += 1;
            // Sent at or before a person's light read in this same look: a
            // tie goes to the person. Wall clocks order only what one look
            // reads, so a clock set back cannot hold a later request off;
            // across looks, reading order is.
            let before_person = person_in_look.is_some_and(|at| message.header.at_unix_ms <= at);
            self.requests.take(request, now_us, before_person);
        }
        let (outranked, unsaid) = (&mut self.outranked, &mut self.counts.unsaid);
        self.requests.outranked(now_us, |source, by| {
            let told = LightOutranked {
                source: source.to_owned(),
                by: by.to_owned(),
            };
            *unsaid += u64::from(outranked.publish_json(now_us, &told).is_err());
        });
        self.say(now_us);
    }

    fn say(&mut self, now_us: u64) {
        let (request, taken_at_us) = self
            .requests
            .shown_taken(now_us)
            .map(|(request, at)| (request.clone(), at))
            .unzip();
        let (person, person_at_ms) = self.person.clone().unzip();
        let show = LightShow {
            person,
            person_at_ms,
            request,
            taken_at_us,
        };
        if self.said.as_ref().is_some_and(|(said, at)| {
            *said == show && now_us.saturating_sub(*at) < LightShow::EVERY_MS * 1_000
        }) {
            return;
        }
        self.counts.unsaid += u64::from(self.show.publish_json(now_us, &show).is_err());
        self.said = Some((show, now_us));
    }

    /// How long nothing is due after `now_us` unless something is asked: until
    /// the next claim lapses, or the light is to be said again.
    pub fn rest(&self, now_us: u64) -> Duration {
        let say = self
            .said
            .as_ref()
            .map_or(now_us, |(_, at)| at + LightShow::EVERY_MS * 1_000);
        let lapse = self.requests.next_lapse(now_us).unwrap_or(u64::MAX);
        Duration::from_micros(say.min(lapse).saturating_sub(now_us))
    }
}
