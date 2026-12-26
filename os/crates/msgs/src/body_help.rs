//! What a body waiting for help knows, carried in its existing diagnostic.
//! Words in the diagnostic are for older readers, never model input.
use crate::Diagnostic;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyPart {
    BaseYaw,
    Shoulder,
    Elbow,
    HeadRoll,
    HeadPitch,
    /// The fold as a whole, when no single motor was at fault.
    Arm,
    /// Setup is missing, not a joint fault.
    Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyNeed {
    GentlyCenter,
    HeadHeldUpNeedsSupport,
    GentlyFoldArm,
    ArmWrappedBringForwardThenGentlyFold,
    RecoveryStoppedGentlyFoldArm,
    ArmOffPathGentlyFoldThenPowerCycle,
    ArmFaultPowerCycle,
    ArmHotCoolBeforePowerCycle,
    SetUpHome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HelpState {
    Asking,
    /// Still out of place. The legacy announcement window has ended.
    Quiet,
    /// The body observed the cause of recovery, not who helped.
    PoseBackInRange,
    ArmFolded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyHelp {
    /// First observation in this episode on the boot's monotonic clock.
    pub since_us: u64,
    pub joint: BodyPart,
    pub need: BodyNeed,
    pub state: HelpState,
}

impl BodyHelp {
    pub const KEY: &str = "body_help";

    /// One current fact for both the world's account and the request for
    /// help. Recovery ends it. No words from the diagnostic enter the model.
    pub fn fact(&self) -> Option<String> {
        self.describe("Your")
    }

    /// The same fact when the lamp reports its own condition, including
    /// to the person reading the health summary.
    pub fn status(&self) -> Option<String> {
        self.describe("My")
    }

    fn describe(&self, whose: &str) -> Option<String> {
        use BodyNeed::*;
        use BodyPart::*;
        if matches!(
            self.state,
            HelpState::PoseBackInRange | HelpState::ArmFolded
        ) {
            return None;
        }
        let part = match self.joint {
            BaseYaw => "base",
            Shoulder => "shoulder",
            Elbow => "elbow",
            HeadRoll | HeadPitch => "head",
            Arm => "arm",
            Body => "body",
        };
        Some(match self.need {
            GentlyCenter => format!(
                "{whose} {part} is turned too far and needs a gentle turn back to the middle."
            ),
            HeadHeldUpNeedsSupport => format!(
                "{whose} head is tipped up and needs gentle support without pushing it down."
            ),
            GentlyFoldArm => format!(
                "{whose} {part} has not folded all the way. {whose} arm needs to be folded gently down."
            ),
            ArmWrappedBringForwardThenGentlyFold => format!(
                "{whose} {part} is bent too far back. {whose} arm needs to be brought gently forward before folding it down."
            ),
            RecoveryStoppedGentlyFoldArm => format!(
                "{whose} {part} stopped partway. {whose} arm needs to be folded gently down."
            ),
            ArmOffPathGentlyFoldThenPowerCycle => format!(
                "{whose} {part} is out of position. {whose} arm needs to be folded gently down before turning the whole lamp off and back on."
            ),
            ArmFaultPowerCycle => format!(
                "The lamp cannot stand because of its {part}. The whole lamp needs to be turned off and back on."
            ),
            ArmHotCoolBeforePowerCycle => format!(
                "{whose} {part} is hot. It must cool down before anyone turns the lamp off and back on."
            ),
            SetUpHome => format!(
                "{whose} resting position is missing. The lamp needs to be set up again to learn its resting position."
            ),
        })
    }

    pub fn read(report: &Diagnostic) -> Option<Self> {
        if report.name != "body" {
            return None;
        }
        let value = report.values.iter().find(|v| v.key == Self::KEY)?;
        serde_json::from_str(&value.value).ok()
    }
}
