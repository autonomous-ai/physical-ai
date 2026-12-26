//! The skill owns its time. The schedule owns the occurrence and receipt.
//! Matching by name and declared time keeps both through a reload or boot.
use super::*;
use pai_msgs::SkillTime;
use std::collections::BTreeMap;

impl Content {
    pub(super) fn installed(&self) -> bool {
        matches!(self, Self::Installed { .. })
    }
}

impl Item {
    pub(super) fn work(&self) -> Value {
        match &self.text {
            Content::Installed { skill, .. } => json!({
                "skill":skill, "words":format!("Run the scheduled skill {skill}."),
                "cause":format!("installed-{}-{}",self.id,self.delivery)
            }),
            Content::Skill {
                skill,
                words,
                cause,
                ..
            } => json!({
                "skill":skill, "words":words, "cause":cause
            }),
            other => json!(other),
        }
    }
}

impl<P: Persistence> Engine<P> {
    pub(crate) fn code_skills(&mut self, code: &BTreeSet<String>) {
        self.code_skills.clone_from(code);
    }

    pub(crate) fn unplaced_count(&self) -> usize {
        self.unplaced.len()
    }

    pub(super) fn active(&self, item: &Item) -> bool {
        !item.ended() && self.available(item)
    }

    pub(super) fn available(&self, item: &Item) -> bool {
        // A pending run can survive a reboot with an untrusted clock.
        // Wait for the date before handing out a bounded repeat again.
        (self.pages_live || !item.text.installed())
            && (item.text.until().is_none() || self.last_clock.wall_trusted)
    }

    /// A missing answer pauses these starts. Only a complete list can
    /// withdraw one. Never take out a schedule a person set in conversation.
    pub fn installed(
        &mut self,
        pages: Option<&BTreeMap<String, SkillTime>>,
        now: &ClockSample,
    ) -> Result<(), Error> {
        self.pages_live = false;
        self.unplaced.clear();
        self.code_skills.clear();
        let Some(pages) = pages else { return Ok(()) };
        self.follow_zone();
        if self.no_wall_clock || !now.wall_trusted {
            return Ok(());
        }
        let mut remaining = pages.clone();
        let mut next = self.state.clone();
        next.items.retain(|item| {
            let Content::Installed { skill, schedule } = &item.text else {
                return true;
            };
            if remaining.get(skill) == Some(schedule) {
                remaining.remove(skill);
                true
            } else {
                false
            }
        });
        let mut changed = next.items.len() != self.state.items.len();
        for (skill, schedule) in remaining {
            if next.items.len() + next.unread.len() >= MAX_ITEMS {
                self.unplaced.push(skill);
                continue;
            }
            let when = time::skill_when(&schedule).map_err(bad_time)?;
            let deadline = time::resolve(&when, now, &self.zone).map_err(bad_time)?;
            let id = next.next_id;
            next.next_id = id
                .checked_add(1)
                .ok_or_else(|| err("full", "Schedule identifiers are exhausted."))?;
            next.items.push(Item {
                id,
                text: Content::Installed { skill, schedule },
                created_unix_ms: now.unix_ms,
                request_id: format!("installed-{id}"),
                deadline,
                // Placed on a clock that is set, or not at all.
                guessed: false,
                snooze: None,
                snooze_guessed: false,
                delivery: 1,
                pending: None,
                missed: None,
                person: None,
                // Set only once the time of day is known.
                guessed: false,
                snooze_guessed: false,
            });
            changed = true;
        }
        if changed {
            next.revision = next
                .revision
                .checked_add(1)
                .ok_or_else(|| err("full", "Schedule revision is exhausted."))?;
            next.last_receipt = None;
            self.save(next)?;
        }
        self.pages_live = true;
        Ok(())
    }
}
