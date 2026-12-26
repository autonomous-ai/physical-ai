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
    /// Still out of place, but the body stopped asking.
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

    pub fn read(report: &Diagnostic) -> Option<Self> {
        if report.name != "body" {
            return None;
        }
        let value = report.values.iter().find(|v| v.key == Self::KEY)?;
        serde_json::from_str(&value.value).ok()
    }
}
