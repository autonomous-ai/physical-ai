//! The stand a person asked for by voice (`body/stand_asked`, #4135): a
//! share of the lamp's own factory stand, taken in place of
//! `--stand-share`. Every share lies on the way the body already rises, from
//! `--folded-arm` to `--stand`, so the tipping guard applies to it as to
//! rising. Read from the topic's kept value at most once a second: a person
//! asked it, and a second is soon enough.
//!
//! An app of the PhysicalAI SDK asks a height through `pai-bridge`, on the
//! same topic and with no lease. While an app's height holds, one asked by
//! anyone else (the stream's, a person's "sit down") waits, and is taken once
//! the app asks the stand as made (100) again: the SDK ranks above the
//! brain's moves (the PM's 20:58 on #12464, c7995310410, item 1; the laptop
//! Lead's two holds, c7995450078). The bus keeps one value, so the app's is
//! remembered here when another's comes after it.

use pai_bus::Bus;
use pai_msgs::StandAsked;
use std::time::{Duration, Instant};

const LOOK_EVERY: Duration = Duration::from_secs(1);

/// `pai-bridge`'s name on the bus, which an app's messages carry
/// (the SDK's `feeds::NAME`).
const BRIDGE: &str = "bridge";

/// The body's end of `body/stand_asked`.
pub struct StandIn {
    bus: Bus,
    looked: Option<Instant>,
    /// Asked by anyone but an app.
    share: Option<f32>,
    /// Asked by an app, under 100: it holds until the app asks 100.
    app: Option<f32>,
}

impl StandIn {
    pub fn on(bus: Bus) -> Self {
        Self {
            bus,
            looked: None,
            share: None,
            app: None,
        }
    }

    /// The share asked now, 0.01 to 1.0, if any: an app's while it holds.
    /// Never waits longer than a file read.
    pub fn share(&mut self) -> Option<f32> {
        let now = Instant::now();
        if self.looked.is_none_or(|at| now - at >= LOOK_EVERY) {
            self.looked = Some(now);
            match asked(&self.bus) {
                Some(Kept::Nothing) => (self.share, self.app) = (None, None),
                Some(Kept::App(share)) => self.app = share.filter(|share| *share < 1.0),
                Some(Kept::Other(share)) => self.share = share,
                None => {}
            }
        }
        self.app.or(self.share)
    }
}

/// What the topic keeps.
enum Kept {
    /// Nothing: the bus was made again at power-up.
    Nothing,
    /// An app's ask through `pai-bridge`; none if unparseable or out of
    /// range, which is no hold.
    App(Option<f32>),
    /// Anyone else's; none if unparseable or out of range (the lamp stands
    /// as made).
    Other(Option<f32>),
}

/// What the kept value asks; `None` when the bus could not be read just now,
/// so the last share read is kept rather than the arm heading toward full
/// height for a second (the Reviewer-lead's P3 on #4278).
fn asked(bus: &Bus) -> Option<Kept> {
    let Some(message) = bus.latest(StandAsked::TOPIC).ok()? else {
        return Some(Kept::Nothing);
    };
    let share = message
        .parse::<StandAsked>()
        .ok()
        .filter(|asked| asked.check().is_ok())
        .map(|asked| f32::from(asked.share) / 100.0);
    Some(if message.header.source == BRIDGE {
        Kept::App(share)
    } else {
        Kept::Other(share)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kept_share_is_asked_until_the_next_and_an_out_of_range_one_is_not() {
        let root = std::env::temp_dir().join(format!("lamp-body-stand-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut stand = StandIn::on(Bus::new(&root).unwrap());
        assert_eq!(stand.share(), None);
        let mut out = bus
            .publisher_declared(StandAsked::TOPIC, &StandAsked::declaration(), "skills")
            .unwrap();
        out.publish_json(1, &StandAsked { share: 60 }).unwrap();
        stand.looked = None;
        assert_eq!(stand.share(), Some(0.6));
        out.publish_json(2, &StandAsked { share: 101 }).unwrap();
        stand.looked = None;
        assert_eq!(stand.share(), None);
        out.publish_json(3, &StandAsked { share: 0 }).unwrap();
        stand.looked = None;
        assert_eq!(stand.share(), None);
        out.publish_json(4, &StandAsked { share: 30 }).unwrap();
        stand.looked = None;
        assert_eq!(stand.share(), Some(0.3));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// An app's height through `pai-bridge` holds: the stream's lower ask
    /// after it waits, and is taken once the app asks the stand as made.
    #[test]
    fn an_apps_height_holds_and_anothers_waits_until_the_app_lets_go() {
        let root = std::env::temp_dir().join(format!("lamp-body-stand-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut stand = StandIn::on(Bus::new(&root).unwrap());
        let mut app = bus
            .publisher_declared(StandAsked::TOPIC, &StandAsked::declaration(), BRIDGE)
            .unwrap();
        let mut skills = bus
            .publisher_declared(StandAsked::TOPIC, &StandAsked::declaration(), "skills")
            .unwrap();
        let mut ask = |out: &mut pai_bus::Publisher, seq, share| {
            out.publish_json(seq, &StandAsked { share }).unwrap();
            stand.looked = None;
            stand.share()
        };
        assert_eq!(ask(&mut skills, 1, 60), Some(0.6));
        assert_eq!(ask(&mut app, 1, 80), Some(0.8));
        // A person's "sit down" while the app holds: it waits.
        assert_eq!(ask(&mut skills, 2, 30), Some(0.8));
        // The app lets go: the sit, asked meanwhile, is taken.
        assert_eq!(ask(&mut app, 2, 100), Some(0.3));
        assert_eq!(ask(&mut skills, 3, 60), Some(0.6));
        let _ = std::fs::remove_dir_all(&root);
    }
}
