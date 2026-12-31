//! What parts of the lamp say of how things stand now, as they said it, and who has fallen silent (`signals.now`, contract 0.590). Judged nowhere here: a
//! word holds as long as its own topic promises, and who is silent the bus says.
use pai_bus::Notice;
use pai_msgs::head_settle::{ASKED_RADIANS, Head, head_by};
use pai_msgs::{
    ActHolds, ActNow, AirState, BodyLease, BodyNow, ExpressionState, GateMaySay, HeadSent,
    HearingWord, JointState, Light, LightShow, Moving, Online, Pause, SaidAt, SetupMeeting,
    SkillNow, SkillsChanged, SpeakerPlayed, SpeakerVolume, TaskStatus, VoiceCare, VoiceSaying,
    WorldNow,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// For how long a word of the joints is good, as the body says it (`body/joint_states`), and within which the arm moves if a joint stood elsewhere.
const JOINTS_US: u64 = 1_000_000;

#[derive(Debug, Default)]
pub(crate) struct NowSaid {
    now: WorldNow,
    /// The topics with no program there that writes them, and those with nothing for longer than was promised.
    gone: BTreeSet<&'static str>,
    late: BTreeSet<&'static str>,
    may_say_at: u64,
    /// The asks whose words a forget took, and when it did: a piece comes a second time with its end, and a word is read some time after it was heard.
    forgotten: VecDeque<String>,
    forgot_us: u64,
    /// Where the joints stood within the last second.
    second: VecDeque<(u64, Vec<f64>)>,
}

/// One newer goes on what was so, from when it was.
fn so(was: Option<Moving>, moves: bool, at_us: u64) -> Option<Moving> {
    let goes_on = was.filter(|was| was.moves == moves);
    goes_on.or(Some(Moving {
        moves,
        since_us: at_us,
    }))
}

fn keeps<T>(list: &mut Vec<T>, one: T) {
    list.push(one);
    if list.len() > WorldNow::PIECES_KEPT {
        list.remove(0);
    }
}

impl NowSaid {
    pub(crate) fn online(&mut self, it: Online, at_us: u64) {
        self.now.online = it.check().is_ok().then_some(SaidAt { at_us, it });
    }

    pub(crate) fn paused(&mut self, said: Pause) {
        self.now.paused = Some(said.paused);
    }

    pub(crate) fn acts(&mut self, it: ActNow, at_us: u64) {
        if it.check().is_ok() {
            self.now.acts = Some(SaidAt { at_us, it });
        }
    }

    pub(crate) fn tasks_hold(&mut self, said: ActHolds) {
        self.now.tasks_hold = Some(said);
    }

    pub(crate) fn agents(&mut self, said: TaskStatus) {
        self.now.agents = Some(said);
    }

    pub(crate) fn volume(&mut self, said: SpeakerVolume) {
        if said.check().is_ok() {
            self.now.volume = Some(said);
        }
    }

    /// How the skills stand, by the list they gave last: with nobody there to say that it changed, nobody knows.
    pub(crate) fn skills(&mut self, stand: Option<&BTreeMap<String, SkillNow>>) {
        let stand = stand.filter(|_| !self.is_silent(SkillsChanged::TOPIC));
        if self.now.skills.as_ref() != stand {
            self.now.skills = stand.cloned();
        }
    }

    pub(crate) fn lease(&mut self, it: BodyLease, at_us: u64) {
        if it.check().is_ok() {
            self.now.lease = Some(SaidAt { at_us, it });
        }
    }

    pub(crate) fn body(&mut self, it: BodyNow, at_us: u64) {
        if it.check().is_ok() {
            self.now.body = Some(SaidAt { at_us, it });
        }
    }

    pub(crate) fn may_say(&mut self, said: GateMaySay, at_us: u64) {
        if said.check().is_ok() {
            (self.now.may_say, self.may_say_at) = (Some(said), at_us);
        }
    }

    pub(crate) fn care(&mut self, said: VoiceCare) {
        if said.check().is_ok() {
            self.now.care = Some(said);
        }
    }

    pub(crate) fn light_kept(&mut self, it: Light, at_us: u64) {
        self.now.light_kept = Some(SaidAt { at_us, it });
    }

    pub(crate) fn light_drawn(&mut self, it: Light, at_us: u64) {
        self.now.light_drawn = Some(SaidAt { at_us, it });
    }

    pub(crate) fn most_light_asked(&mut self, at_ms: Option<u64>) {
        self.now.most_light_asked_ms = at_ms;
    }

    pub(crate) fn meeting(&mut self, said: SetupMeeting) {
        self.now.meeting = Some(said);
    }

    pub(crate) fn air(&mut self, it: AirState, at_us: u64) {
        self.now.air = Some(SaidAt { at_us, it });
    }

    pub(crate) fn asleep(&mut self, said: Option<bool>) {
        self.now.asleep = said;
    }

    /// One comes twice, the second time with where its sound ended.
    pub(crate) fn saying(&mut self, mut piece: VoiceSaying) {
        if piece.check().is_err() || self.forgotten.contains(&piece.of) {
            return;
        }
        if piece.private_read {
            piece.words.clear();
        }
        let known =
            (self.now.saying.iter_mut()).find(|known| known.of == piece.of && known.at == piece.at);
        match known {
            Some(known) => *known = piece,
            None => keeps(&mut self.now.saying, piece),
        }
    }

    pub(crate) fn word(&mut self, it: HearingWord, at_us: u64) {
        if it.check().is_ok() && it.word_us > self.forgot_us {
            keeps(&mut self.now.words, SaidAt { at_us, it });
        }
    }

    pub(crate) fn head_sent(&mut self, at_us: u64, look: Option<u32>) {
        self.now.head_sent = Some(HeadSent { at_us, look });
    }

    /// Whether the body's last word of its joints is good still. The bus calls it late after two of its periods, 200 ms: it is no silence yet (Reviewer 5 on #13392).
    fn joints_hold(&self, now_us: u64) -> bool {
        (self.second.back()).is_some_and(|(at_us, _)| now_us.saturating_sub(*at_us) <= JOINTS_US)
    }

    pub(crate) fn joints(&mut self, said: &JointState, at_us: u64) {
        if said.check().is_err() {
            return;
        }
        // Silent for longer than its word is good for: what it did meanwhile nobody knows.
        if !self.joints_hold(at_us) {
            (self.now.head, self.now.arm) = (None, None);
        }
        self.now.head = match head_by(said, true) {
            Head::Moving => so(self.now.head, true, at_us),
            Head::Stopped(_) => so(self.now.head, false, at_us),
            Head::Still(_) | Head::Absent => None,
        };
        self.second.retain(|(was_us, was)| {
            at_us.saturating_sub(*was_us) <= JOINTS_US && was.len() == said.position.len()
        });
        let elsewhere = |(_, was): &(u64, Vec<f64>)| {
            let mut each = was.iter().zip(&said.position);
            each.any(|(was, is)| (is - was).abs() >= ASKED_RADIANS)
        };
        self.now.arm = so(self.now.arm, self.second.iter().any(elsewhere), at_us);
        self.second.push_back((at_us, said.position.clone()));
    }

    /// What anybody said goes with a forget: the pieces of its answers and what was read of a sound.
    pub(crate) fn forget(&mut self, at_us: u64) {
        self.forgot_us = self.forgot_us.max(at_us);
        for piece in std::mem::take(&mut self.now.saying) {
            if !self.forgotten.contains(&piece.of) {
                self.forgotten.push_back(piece.of);
            }
        }
        while self.forgotten.len() > WorldNow::PIECES_KEPT {
            self.forgotten.pop_front();
        }
        self.now.words.clear();
    }

    /// Whether anybody says `topic` still, by the bus's word alone: `notices` are those of one look, whose messages were taken before. One that was gone
    /// and is back in it began anew, and what it has just said stands. `promises`: whether the topic declares how often it is said, unknown before anybody has
    /// said it. The bus takes the writer of one that doesn't for gone after a few seconds without a message, which is only that nothing happened: on the
    /// simulated lamp `hearing/line` was "gone" for 171 of 233 seconds (#13331). Its last word stands, as the bus keeps it.
    pub(crate) fn the_bus_says(
        &mut self,
        topic: &'static str,
        promises: Option<bool>,
        notices: &[Notice],
    ) {
        // Said every 20 ms, but only while something sounds: a pause between two words is no silence of whoever says it.
        let promises = promises.map(|promises| promises && topic != SpeakerPlayed::TOPIC);
        for notice in notices {
            match notice {
                Notice::SourceGone if promises == Some(false) => self.gone.remove(topic),
                Notice::SourceGone => self.gone.insert(topic),
                Notice::Late if promises == Some(false) => self.late.remove(topic),
                Notice::Late => self.late.insert(topic),
                Notice::SourceBack => self.gone.remove(topic),
                Notice::OnTime => self.late.remove(topic),
                _ => continue,
            };
        }
        let late = self.late.contains(topic) && topic != JointState::TOPIC;
        let silent = self.gone.contains(topic) || late;
        if silent && !notices.is_empty() {
            self.falls_silent(topic);
        }
    }

    /// Nobody says `topic` any more, by the bus's word.
    pub(crate) fn is_silent(&self, topic: &str) -> bool {
        self.gone.contains(topic) || self.late.contains(topic)
    }

    fn falls_silent(&mut self, topic: &str) {
        match topic {
            Online::TOPIC => self.now.online = None,
            ActNow::TOPIC => self.now.acts = None,
            BodyLease::TOPIC => self.now.lease = None,
            TaskStatus::TOPIC => self.now.agents = None,
            SpeakerVolume::TOPIC => self.now.volume = None,
            BodyNow::TOPIC => self.now.body = None,
            GateMaySay::TOPIC => self.now.may_say = None,
            VoiceCare::TOPIC => self.now.care = None,
            VoiceSaying::TOPIC => self.now.saying.clear(),
            ExpressionState::TOPIC => self.now.asleep = None,
            LightShow::TOPIC => self.now.most_light_asked_ms = None,
            JointState::TOPIC => {
                (self.now.head, self.now.arm) = (None, None);
                self.second.clear();
            }
            _ => {}
        }
    }

    pub(crate) fn at(&self, now_us: u64) -> WorldNow {
        let holds = |at: u64, within: std::time::Duration| {
            now_us.saturating_sub(at) <= within.as_micros() as u64
        };
        let mut now = self.now.clone();
        now.silent = self
            .gone
            .union(&self.late)
            .map(|topic| (*topic).to_owned())
            .collect();
        if !self.joints_hold(now_us) {
            (now.head, now.arm) = (None, None);
        }
        now.acts.take_if(|one| !holds(one.at_us, ActNow::LASTS));
        now.lease.take_if(|one| !holds(one.at_us, BodyLease::LASTS));
        now.body.take_if(|one| !holds(one.at_us, BodyNow::LASTS));
        let gate = holds(self.may_say_at, pai_msgs::GateSenses::LASTS);
        now.may_say.take_if(|_| !gate);
        let within = std::time::Duration::from_micros;
        for light in [&mut now.light_kept, &mut now.light_drawn] {
            light.take_if(|one| !holds(one.at_us, within(crate::view::LIGHT_US)));
        }
        now.air
            .take_if(|one| !holds(one.at_us, within(crate::view::AIR_US)));
        now
    }
}

#[cfg(test)]
mod skills_tests {
    use super::*;

    /// A gap that the bus calls late is no silence of the body's: it stands, or goes on with its move, since when it did. After a second without a word nobody
    /// knows, and what comes then is counted anew. A body that is gone is so at once.
    #[test]
    fn a_short_gap_in_the_joints_ends_no_move() {
        const MS: u64 = 1_000;
        let joints = |at: f64| JointState {
            name: ["base_yaw", "head_pitch", "head_roll"]
                .map(String::from)
                .to_vec(),
            position: vec![at, 0.0, 0.0],
            velocity: vec![0.0; 3],
            effort: vec![],
            commanded: vec![],
        };
        for moves in [false, true] {
            let by = if moves { 0.2 } else { 0.0 };
            for (gap_ms, goes_on) in [(220, true), (500, true), (990, true), (1_100, false)] {
                let mut said = NowSaid::default();
                for n in 0..5_u32 {
                    said.joints(&joints(f64::from(n) * by), u64::from(n) * 80 * MS);
                }
                let before = said.at(320 * MS);
                assert_eq!(before.arm.unwrap().moves, moves);
                said.the_bus_says(JointState::TOPIC, Some(true), &[Notice::Late]);
                let meanwhile = said.at((320 + gap_ms - 1) * MS);
                let known = (meanwhile.head, meanwhile.arm) == (before.head, before.arm);
                assert_eq!(known, goes_on, "{moves} {gap_ms}");
                said.the_bus_says(JointState::TOPIC, Some(true), &[Notice::OnTime]);
                said.joints(&joints(5.0 * by), (320 + gap_ms) * MS);
                let after = said.at((320 + gap_ms) * MS);
                assert_eq!((after.arm == before.arm), goes_on, "{moves} {gap_ms}");
                said.the_bus_says(JointState::TOPIC, Some(true), &[Notice::SourceGone]);
                assert!(said.at((321 + gap_ms) * MS).arm.is_none());
            }
        }
    }

    /// How the skills stand is known as long as they are there to say that it changed, and known again as they are back.
    #[test]
    fn how_the_skills_stand_is_known_while_they_are_there() {
        let mut said = NowSaid::default();
        said.skills(None);
        assert!(said.at(1).skills.is_none());
        let rests = SkillNow {
            camera_waits: true,
            ..SkillNow::default()
        };
        let stand = BTreeMap::from([("look-around".to_owned(), rests)]);
        let mut there = |notice: Option<Notice>| {
            said.the_bus_says(SkillsChanged::TOPIC, Some(true), &Vec::from_iter(notice));
            said.skills(Some(&stand));
            said.at(1).skills
        };
        assert_eq!(there(None).as_ref(), Some(&stand));
        assert_eq!(there(Some(Notice::SourceGone)), None);
        assert_eq!(there(None), None);
        assert_eq!(there(Some(Notice::SourceBack)).as_ref(), Some(&stand));
    }

    /// The lamp is quiet between two words, and whoever plays them is there.
    #[test]
    fn a_pause_between_two_words_is_no_silent_speaker() {
        let mut said = NowSaid::default();
        for notice in [Notice::Late, Notice::SourceGone] {
            said.the_bus_says(SpeakerPlayed::TOPIC, Some(true), &[notice]);
            assert!(!said.is_silent(SpeakerPlayed::TOPIC));
        }
        // Nor is whoever says a line only as somebody speaks; one whom nobody has heard yet is.
        let line = pai_msgs::HearingLine::TOPIC;
        said.the_bus_says(line, None, &[Notice::SourceGone]);
        assert!(said.is_silent(line));
        said.the_bus_says(line, Some(false), &[Notice::SourceBack]);
        said.the_bus_says(line, Some(false), &[Notice::SourceGone]);
        assert!(!said.is_silent(line));
    }
}
