//! The robot's own agent at the run socket (contract 0.188, #12831): Hermes's
//! standing gateway, which a spoken task runs in. It holds no run's token, as
//! no owner's yes is asked for a task a person said aloud, so it is known by
//! its cgroup, which the kernel writes and it can't: everything in that unit
//! is the agent, a shell command it started too.
//!
//! It is given the robot's tools for an agent and nothing else of the door:
//! no grant, so no older op, whatever it asks ([`ONLY_TOOLS`]). A skill's
//! own run is not in this unit (pai-tasks runs it) and comes with its token.
use ring::digest::{SHA256, digest};

/// The unit a spoken task's agent runs in (`pai_update::hermes_gateway::UNIT`),
/// as its cgroup says it.
pub const CGROUP: &str = "/system.slice/pai-hermes-gateway.service";
/// Its name in the journal and in [`client`].
pub const NAME: &str = "robot-agent";
/// What it is told for any op that is not one of its tools.
pub const ONLY_TOOLS: &str = "the robot's own agent asks by its tools alone";

/// Whether a cgroup's text is the agent's unit, or a group under it.
pub fn is_agent(cgroup: &str) -> bool {
    cgroup.lines().any(|line| {
        let mut fields = line.splitn(3, ':');
        let (Some(_), Some(controllers), Some(path)) =
            (fields.next(), fields.next(), fields.next())
        else {
            return false;
        };
        (controllers.is_empty() || controllers == "name=systemd")
            && path
                .strip_prefix(CGROUP)
                .is_some_and(|below| below.is_empty() || below.starts_with('/'))
    })
}

/// Whether the peer with `pid` is the agent, read only from the process that
/// connected ([`crate::peer`]); never on anything unreadable. Call it
/// straight after the accept.
pub fn peer_is_agent(pid: Option<i32>) -> bool {
    // TRIAL BRANCH ONLY: the virtual lamp's table names its parts where no kernel does.
    if pai_bus::sim_units::SIM_PATHS
        && let (Some(pid), Ok(root)) = (pid, std::env::var("Q2_BUS_ROOT"))
        && let Ok(pid) = u32::try_from(pid)
    {
        let unit = pai_bus::sim_units::unit_of_part(std::path::Path::new(&root), pid);
        return unit.as_deref() == Some("pai-hermes-gateway.service");
    }
    crate::peer::cgroup_of(pid).is_some_and(|cgroup| is_agent(&cgroup))
}

/// The client id the agent is: `c_` and 16 hex, as an app's, of a text no app
/// or run is named by.
pub fn client() -> String {
    let sum = digest(&SHA256, NAME.as_bytes());
    let hex: String = sum.as_ref()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("c_{hex}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_gateways_own_unit_is_the_agent() {
        for agent in [
            "0::/system.slice/pai-hermes-gateway.service\n",
            "0::/system.slice/pai-hermes-gateway.service/shell\n",
            "12:cpu:/\n1:name=systemd:/system.slice/pai-hermes-gateway.service\n",
        ] {
            assert!(is_agent(agent), "{agent}");
        }
        for other in [
            "",
            "0::/",
            "0::/system.slice/pai-hermes-gateway.service.d\n",
            "0::/system.slice/pai-hermes-gateway.servicex\n",
            // A skill's run, and an app that named its folder so.
            "0::/pai.slice/pai-parts.slice/pai-tasks.service\n",
            "0::/pai.slice/pai-apps.slice/pai-app@x.service/system.slice/pai-hermes-gateway.service\n",
            // Another controller's group is not the unit's.
            "3:cpu:/system.slice/pai-hermes-gateway.service\n",
        ] {
            assert!(!is_agent(other), "{other}");
        }
        assert!(!peer_is_agent(None));
    }
}
