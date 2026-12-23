//! The voice's route (lampOS#754): speech to text, a text model and speech,
//! in the `second` worker, `rig.provider` from the first turn.
//!
//! It is the lamp's only route since Gemini Live left the voice (23 Dec):
//! `PAI_VOICE_ROUTE` must be `second`, with `PAI_VOICE_SECOND_CONFIG`, and
//! a run asked for anything else, or for nothing, is refused before a worker
//! starts. A cached fixture's run (`directed-fixture`) has its own worker
//! and reads neither.
use super::*;
pub(super) use crate::second_provider::worker::RouteFlags;
#[cfg(test)]
use crate::second_provider::worker::{ChatRoute, SearchRoute, SpeechRoute};
use std::ffi::OsString;

pub(super) fn request_of(command: &ProviderInput) -> u64 {
    match command {
        ProviderInput::Start { request, .. }
        | ProviderInput::Audio { request, .. }
        | ProviderInput::End { request, .. }
        | ProviderInput::Called { request, .. }
        | ProviderInput::Voiced { request, .. }
        | ProviderInput::Paused { request, .. }
        | ProviderInput::PauseJoin { request, .. }
        | ProviderInput::StopWords { request, .. }
        | ProviderInput::CountOnly { request, .. }
        | ProviderInput::StepCall { request, .. }
        | ProviderInput::SetupInput { request, .. }
        | ProviderInput::Onboarding { request, .. }
        | ProviderInput::LampSaid { request, .. }
        | ProviderInput::TurnOpened { request, .. }
        | ProviderInput::LookHeld { request, .. }
        | ProviderInput::LookLetGo { request, .. }
        | ProviderInput::WalkUnderWay { request, .. }
        | ProviderInput::LongMakeHeard { request, .. }
        | ProviderInput::Written { request, .. }
        | ProviderInput::Reminder { request, .. } => *request,
    }
}

/// The configuration's path when the variable names one.
pub(super) fn configured(value: Option<OsString>) -> Option<PathBuf> {
    value.filter(|path| !path.is_empty()).map(PathBuf::from)
}

/// Which route is the lamp's voice, in the service's environment: `second`,
/// the only one. Unset, empty, `gemini` (Gemini Live, removed on 23 Dec) or
/// anything else is refused at start.
pub(super) const ROUTE_ENV: &str = "PAI_VOICE_ROUTE";

/// The worker a run starts in `rig.provider`.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Workers {
    /// `second`, or `provider` for a cached fixture's run.
    pub(super) role: &'static str,
    pub(super) arguments: Vec<String>,
}

/// The second route's worker, from the worker flags (`provider_arguments`),
/// its configuration and its switches; `only_voice` is always set.
pub(super) fn workers(
    provider: &[String],
    config: &Path,
    flags: RouteFlags,
) -> io::Result<Workers> {
    Ok(Workers {
        role: "second",
        arguments: arguments(
            provider,
            config,
            &RouteFlags {
                only_voice: true,
                ..flags
            },
        )?,
    })
}

/// The second route's configuration (`PAI_VOICE_SECOND_CONFIG`) when
/// [`ROUTE_ENV`] asks for it, or why the voice does not start. `serving` is
/// the service's run, or a bounded one with [`DIRECTED_SECOND_ENV`].
pub(super) fn route(
    route: Option<OsString>,
    second_config: Option<OsString>,
    serving: bool,
) -> std::result::Result<PathBuf, String> {
    let second_config_env = crate::second_config::SECOND_CONFIG_ENV;
    match route.as_deref().map(std::ffi::OsStr::to_str) {
        Some(Some("second")) if !serving => Err(format!(
            "{ROUTE_ENV}=second is for the service (`pai-voice serve`) only, or a directed run with {DIRECTED_SECOND_ENV}=on: this run does not start"
        )),
        Some(Some("second")) => configured(second_config).ok_or_else(|| {
            format!(
                "{ROUTE_ENV}=second needs {second_config_env}, the second route's configuration: the voice does not start"
            )
        }),
        None | Some(Some("" | "gemini")) => Err(format!(
            "{ROUTE_ENV} must be second: the Gemini Live route was removed, and the voice does not start without a route"
        )),
        Some(_) => Err(format!(
            "{ROUTE_ENV} must be second, not {:?}: the voice does not start",
            route.as_deref().unwrap_or_default()
        )),
    }
}

/// Exactly `on`: a bounded `directed` run takes `PAI_VOICE_ROUTE=second` as
/// the service does, so a test kit records its `--diagnostics` on the
/// product's route. Off unless set, and the run is then refused; the
/// service is unchanged by it.
pub(super) const DIRECTED_SECOND_ENV: &str = "PAI_VOICE_DIRECTED_SECOND";

/// What the journal says at a `directed` run's start on the second route.
pub(super) const DIRECTED_SECOND_LINE: &str = "pai-voice: diagnostic run (PAI_VOICE_DIRECTED_SECOND=on): a bounded directed run on the second route, which records audio with --diagnostics; not the service";

/// [`route`], from this process's environment: the service's for a
/// continuous run, and a bounded one's with [`DIRECTED_SECOND_ENV`] `on`.
pub(super) fn route_from_environment(continuous: bool) -> io::Result<PathBuf> {
    route(
        var_os(ROUTE_ENV),
        var_os(crate::second_config::SECOND_CONFIG_ENV),
        continuous || var_os(DIRECTED_SECOND_ENV).as_deref() == Some("on".as_ref()),
    )
    .map_err(|why| io::Error::new(io::ErrorKind::InvalidInput, why))
}

/// The second route's own switches (`PAI_SECOND_*`), from this process's
/// environment; a wrong value refused.
pub(super) fn route_flags_from_environment() -> io::Result<RouteFlags> {
    RouteFlags::from_values(var_os).map_err(|why| io::Error::new(io::ErrorKind::InvalidInput, why))
}

#[cfg(test)]
thread_local! {
    /// The routes' variables as a test sets them, in place of the
    /// process's own; `None`: the process's.
    pub(super) static TEST_ENVIRONMENT: std::cell::RefCell<Option<Vec<(&'static str, OsString)>>> =
        const { std::cell::RefCell::new(None) };
}

/// One of the routes' variables.
fn var_os(name: &str) -> Option<OsString> {
    #[cfg(test)]
    if let Some(set) = TEST_ENVIRONMENT.with(|set| set.borrow().clone()) {
        return set
            .into_iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value);
    }
    pai_env::var_os(name)
}

/// What the journal says at the service's start.
pub(super) const SECOND_ONLY_LINE: &str = "pai-voice: the voice route is second only (PAI_VOICE_ROUTE=second): speech to text, a text model and speech answer every turn";

/// The `worker second` arguments: the voice's configuration first, then the
/// second route's, then the route's own flags (`RouteFlags`), then the flags
/// `provider_arguments` gave.
pub(super) fn arguments(
    provider: &[String],
    second_config: &Path,
    route: &RouteFlags,
) -> io::Result<Vec<String>> {
    let (config, flags) = provider
        .split_first()
        .ok_or_else(|| io::Error::other("provider arguments lack a configuration"))?;
    let second_config = second_config
        .to_str()
        .ok_or_else(|| io::Error::other("second route configuration path must be UTF-8"))?;
    let mut arguments = vec![config.clone(), second_config.to_owned()];
    arguments.extend(route.flags().into_iter().map(str::to_owned));
    arguments.extend(flags.iter().cloned());
    Ok(arguments)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_are_both_configurations_the_routes_flags_and_the_workers() {
        let provider: Vec<String> = ["/etc/provider.json", "--thread-file", "/t", "--tools"]
            .map(String::from)
            .to_vec();
        let second = Path::new("/etc/second.json");
        assert_eq!(
            arguments(&provider, second, &RouteFlags::default()).unwrap(),
            [
                "/etc/provider.json",
                "/etc/second.json",
                "--thread-file",
                "/t",
                "--tools"
            ]
        );
        let all = RouteFlags {
            wait_cue: true,
            down_line: true,
            only_voice: true,
            chat: Some(ChatRoute::DeepSeek),
            speech: Some(SpeechRoute::Gemini),
            search: Some(SearchRoute::DeepSeek),
        };
        let given = arguments(&provider, second, &all).unwrap();
        assert_eq!(
            given[..9],
            [
                "/etc/provider.json",
                "/etc/second.json",
                "--wait-cue",
                "--down-line",
                "--only-voice",
                "--deepseek-chat",
                "--gemini-speech",
                "--deepseek-search",
                "--thread-file"
            ]
        );
        // The worker takes back exactly what was given, the rest left.
        let (taken, rest) = RouteFlags::take(&given[2..]);
        assert_eq!(taken, all);
        assert_eq!(rest, ["--thread-file", "/t", "--tools"]);
        // Every chat and search choice goes and comes back as itself.
        for chat in [ChatRoute::DeepSeek, ChatRoute::Agent] {
            for search in [None, Some(SearchRoute::DeepSeek), Some(SearchRoute::Exa)] {
                let route = RouteFlags {
                    chat: Some(chat),
                    search,
                    ..RouteFlags::default()
                };
                let given = arguments(&provider, second, &route).unwrap();
                assert_eq!(RouteFlags::take(&given[2..]).0, route);
            }
        }
        assert!(configured(None).is_none());
        assert!(configured(Some(OsString::new())).is_none());
        assert_eq!(
            configured(Some("/etc/second.json".into())),
            Some(PathBuf::from("/etc/second.json"))
        );
    }

    /// Only `second` with its configuration starts the voice. Unset, empty
    /// and `gemini` say that Gemini Live was removed; any other name, and
    /// `second` without its file or in a bounded run, are refused too.
    #[test]
    fn only_second_with_its_configuration_starts_the_voice() {
        let config = || Some(OsString::from("/etc/second.json"));
        assert_eq!(
            route(Some("second".into()), config(), true),
            Ok(PathBuf::from("/etc/second.json"))
        );
        for none in [None, Some(OsString::new()), Some("gemini".into())] {
            for serving in [true, false] {
                let why = route(none.clone(), config(), serving).unwrap_err();
                assert_eq!(
                    why,
                    "PAI_VOICE_ROUTE must be second: the Gemini Live route was removed, and the voice does not start without a route"
                );
            }
        }
        for missing in [None, Some(OsString::new())] {
            let why = route(Some("second".into()), missing, true).unwrap_err();
            assert!(
                why.contains("PAI_VOICE_ROUTE=second needs PAI_VOICE_SECOND_CONFIG"),
                "{why}"
            );
        }
        for wrong in ["Second", "gemini-live", "live", "on", " second"] {
            assert_eq!(
                route(Some(wrong.into()), config(), true).unwrap_err(),
                format!("PAI_VOICE_ROUTE must be second, not {wrong:?}: the voice does not start")
            );
        }
        let why = route(Some("second".into()), config(), false).unwrap_err();
        assert!(why.contains("for the service"), "{why}");
    }

    /// `PAI_VOICE_DIRECTED_SECOND=on` lets a bounded run take
    /// `PAI_VOICE_ROUTE=second`; unset or any other value refuses it, and it
    /// changes nothing for the service.
    #[test]
    fn a_directed_run_takes_the_second_route_only_with_its_switch_on() {
        let with = |set: &[(&'static str, &str)], continuous: bool| {
            TEST_ENVIRONMENT.with(|environment| {
                *environment.borrow_mut() =
                    Some(set.iter().map(|(k, v)| (*k, OsString::from(*v))).collect())
            });
            let route = route_from_environment(continuous);
            TEST_ENVIRONMENT.with(|environment| *environment.borrow_mut() = None);
            route.map_err(|why| why.to_string())
        };
        let second = [
            (ROUTE_ENV, "second"),
            (crate::second_config::SECOND_CONFIG_ENV, "/etc/second.json"),
        ];
        let config = PathBuf::from("/etc/second.json");
        for switch in [None, Some(""), Some("On"), Some("1"), Some("yes")] {
            let mut set = second.to_vec();
            set.extend(switch.map(|value| (DIRECTED_SECOND_ENV, value)));
            assert!(
                with(&set, false)
                    .unwrap_err()
                    .contains("PAI_VOICE_ROUTE=second is for the service")
            );
            assert_eq!(with(&set, true), Ok(config.clone()));
        }
        let mut on = second.to_vec();
        on.push((DIRECTED_SECOND_ENV, "on"));
        assert_eq!(with(&on, false), Ok(config.clone()));
        assert_eq!(with(&on, true), Ok(config));
    }

    /// The second route's worker is always told it is the only voice.
    #[test]
    fn the_worker_is_the_second_routes_told_it_is_the_only_voice() {
        let provider: Vec<String> = ["/etc/provider.json", "--tools"].map(String::from).to_vec();
        let given = workers(
            &provider,
            Path::new("/etc/second.json"),
            RouteFlags {
                wait_cue: true,
                speech: Some(SpeechRoute::Gemini),
                ..RouteFlags::default()
            },
        )
        .unwrap();
        assert_eq!(given.role, "second");
        assert_eq!(
            given.arguments,
            [
                "/etc/provider.json",
                "/etc/second.json",
                "--wait-cue",
                "--only-voice",
                "--gemini-speech",
                "--tools"
            ]
        );
    }

    /// The switches are read by their words and off unset or empty;
    /// anything else is refused at start, the removed `gemini` and
    /// `openrouter` among them. The wait's sound and the down line are
    /// always on.
    #[test]
    fn the_second_routes_switches_are_read_and_a_wrong_one_refused() {
        let flags = |pairs: &'static [(&'static str, &'static str)]| {
            RouteFlags::from_values(|name| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| OsString::from(*value))
            })
        };
        let always = RouteFlags {
            wait_cue: true,
            down_line: true,
            ..RouteFlags::default()
        };
        assert_eq!(flags(&[]), Ok(always));
        assert_eq!(
            flags(&[
                ("PAI_SECOND_CHAT", "deepseek"),
                ("PAI_SECOND_SEARCH", "deepseek"),
            ]),
            Ok(RouteFlags {
                chat: Some(ChatRoute::DeepSeek),
                search: Some(SearchRoute::DeepSeek),
                ..always
            })
        );
        assert_eq!(
            flags(&[("PAI_SECOND_SEARCH", "exa")]).map(|f| f.search),
            Ok(Some(SearchRoute::Exa))
        );
        for (name, value, words) in [
            ("PAI_SECOND_CHAT", "on", "deepseek, agent"),
            ("PAI_SECOND_CHAT", "gemini", "deepseek, agent"),
            ("PAI_SECOND_CHAT", "openrouter", "deepseek, agent"),
            ("PAI_SECOND_CHAT", "DeepSeek", "deepseek, agent"),
            ("PAI_SECOND_SEARCH", "google", "deepseek, exa"),
            ("PAI_SECOND_SEARCH", "openrouter", "deepseek, exa"),
        ] {
            let why =
                RouteFlags::from_values(|asked| (asked == name).then(|| OsString::from(value)))
                    .unwrap_err();
            assert_eq!(
                why,
                format!("{name} is {words} or nothing, not {value:?}: the voice does not start")
            );
        }
    }
}
