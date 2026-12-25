//! Explicit private configuration. Neither the HAL nor os-server configuration
//! is read by this runtime. Provisioning may migrate values once outside source.
use pai_gemini::{ThinkingLevel, Timeouts};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

/// Not `deny_unknown_fields`: a field a newer build writes is read past and
/// named once at start ([`unread_fields`]), so a roll back never stops the
/// voice (#1505, #1680). A known field with a bad value is still refused.
#[derive(Deserialize)]
#[expect(
    dead_code,
    reason = "Gemini Live's own fields: every lamp's installed file has some, so they are read, checked and used by nothing"
)]
pub struct ProviderConfig {
    endpoint: String,
    model: String,
    voice: String,
    #[serde(default)]
    thinking_level: Option<ThinkingLevel>,
    /// The most tokens the model may think before it answers; zero for none.
    /// Not together with `thinking_level`.
    #[serde(default)]
    thinking_budget: Option<u32>,
    /// With `context_target_tokens`: once the conversation the service keeps
    /// passes this many tokens it drops the oldest turns down to the target.
    /// Both or neither.
    #[serde(default)]
    context_trigger_tokens: Option<u32>,
    #[serde(default)]
    context_target_tokens: Option<u32>,
    #[serde(default)]
    language_code: Option<String>,
    /// Have the service read pictures at its low resolution: about a quarter
    /// of the tokens a picture. For the eyes' 320 by 240 frames.
    #[serde(default)]
    small_pictures: bool,
    /// Let the model use the service's web search for what it cannot know
    /// by itself: the weather now, a price, today's news.
    #[serde(default)]
    search: bool,
    credential_file: String,
    #[serde(default)]
    authentication: Authentication,
    #[serde(default)]
    resumption: ReconnectContext,
    #[serde(default)]
    silent_response: Option<SilentResponse>,
    /// Longest wait for the first output of a response, in milliseconds.
    #[serde(default)]
    response_timeout_ms: Option<u32>,
    /// How long a request may go without any output before it is taken as
    /// one the service chose not to answer, in milliseconds. The request then
    /// ends without an answer and the connection stays. Absent: a request
    /// with no output fails the connection at the response timeout. On
    /// lamp-4ace a service instructed to stay quiet for speech not meant for
    /// it sent nothing at all for such a request, and the ten-second timeout
    /// ended the connection.
    #[serde(default)]
    no_reply_after_ms: Option<u32>,
    /// A private text file that replaces the built-in instruction.
    #[serde(default)]
    instruction_file: Option<String>,
    /// Read once from the installed robot, never from the provider JSON.
    #[serde(skip)]
    robot_persona: Option<String>,
    /// The fields this build does not read, by name.
    #[serde(flatten)]
    unread: Unread,
    #[serde(skip)]
    unread_line: Option<String>,
}
/// A file's fields this build does not read, by name; their values are
/// never kept.
pub(crate) type Unread = BTreeMap<String, serde::de::IgnoredAny>;

/// Whether a name a file holds is a key's: the private configuration files
/// never hold a key, each is a credential file of its own.
fn names_a_key(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["key", "token", "secret", "password"]
        .iter()
        .any(|word| name == *word || name.ends_with(&format!("_{word}")))
}

/// The journal line for `file`'s fields this build does not read: `None`
/// when there are none. A field named as a key's is refused instead, by
/// name, so the key is moved to its credential file and never kept here.
pub(crate) fn unread_fields(file: &Path, unread: &Unread) -> io::Result<Option<String>> {
    if let Some(name) = unread.keys().find(|name| names_a_key(name)) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{}: {name} is a key, and keys are never written in this file: each goes in a private credential file",
                file.display()
            ),
        ));
    }
    Ok((!unread.is_empty()).then(|| {
        let names: Vec<&str> = unread.keys().map(String::as_str).collect();
        format!(
            "{}: fields this build does not read, ignored: {}",
            file.display(),
            names.join(", ")
        )
    }))
}

/// A file that does not read as its configuration, with which file and
/// where: serde's kind of error, line and column, never its message, which
/// can quote a value, so a key pasted into the wrong field never reaches the
/// journal (#2061).
pub(crate) fn unreadable(what: &str, file: &Path, error: serde_json::Error) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("invalid {what} {}: {}", file.display(), json_why(&error)),
    )
}

/// A JSON error's kind and place, never its message: `Data at line 1
/// column 15`, or the kind alone when there is no place.
fn json_why(error: &serde_json::Error) -> String {
    if error.line() == 0 {
        format!("{:?}", error.classify())
    } else {
        format!(
            "{:?} at line {} column {}",
            error.classify(),
            error.line(),
            error.column()
        )
    }
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Authentication {
    #[default]
    ApiKey,
    Bearer,
    Ephemeral,
}
/// What a reconnect after an outage presents to the service.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum ReconnectContext {
    /// The handle the service last volunteered, so that the new session
    /// continues the old conversation.
    #[default]
    Retain,
    /// Nothing: every reconnect is a new conversation. For a path on which a
    /// resumed session accepts audio and never answers. On lamp-4ace through
    /// its relay, after the first failed exchange seven requests in a row
    /// went unanswered, each on a session reported as resumed, while every
    /// fresh session answered.
    Off,
}
/// What happens when a response that was asked to stop sends neither more
/// output nor its completion.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum SilentResponse {
    /// The connection fails: which request owns later output is not guessed.
    #[default]
    Fail,
    /// The silent response is taken as over and the next request proceeds.
    /// On lamp-4ace a person who went on speaking after a request the service
    /// never answered lost that question and, with it, the connection.
    AssumeOver,
}
/// Both built-in instructions say what the lamp's body is, and to call a
/// function that moves it: lamp-0c89 (21 Oct) refused "Lamp. Please dance
/// for me." with "I've no legs to dance with" while `dance` was among its
/// functions, told "This session supports voice chat only." Nor that it
/// has no camera: lamp-52e6 (13 Nov, 12587, #6772) answered "I don't have
/// a camera" over the photo-booth skill it was offered; the lamp has one,
/// and a skill's grant says what that skill may use.
/// With no setup person's name given, it says it cannot verify its owner,
/// never that it has none (lamp-06c1, 26 Oct, P38/P39: the name file was
/// absent and the lamp said it had no owner).
pub use pai_msgs::persona::CHAT_INSTRUCTION;

/// Availability is not sight: only an attached frame supplies visual evidence.
pub use pai_msgs::persona::CAMERA_CHAT_INSTRUCTION;

/// The shipped documents end in a pointer for readers with filesystem
/// access. Voice expands it at startup, before either route sees the text.
fn robot_character(robot: pai_robot_file::RobotFile) -> Option<String> {
    use pai_robot_file::Part;

    let words = robot.words.trim_end();
    let words = words
        .strip_suffix("\n\nSee robot.toml for my parts.")
        .unwrap_or(words);
    // The stock Lamp already describes its body. Preserve both pinned camera
    // variants and its private override only for the original words and parts.
    if robot.id == "lamp" && words == CHAT_INSTRUCTION && robot.parts().eq(Part::ALL) {
        return None;
    }
    let parts = robot
        .parts()
        .map(Part::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    Some(format!(
        "{words}\n\nInstalled parts from robot.toml: {parts}."
    ))
}

impl ProviderConfig {
    /// The Live route's voice, by its name (Kore on the lamps).
    pub fn voice(&self) -> &str {
        &self.voice
    }

    /// The Live route's key file, when it is a Google API key: its endpoint
    /// is Google's own, not a relay's, and it is sent as an API key. A
    /// relay's key is never given to Google.
    pub fn google_credential_file(&self) -> Option<&Path> {
        (self.endpoint == pai_gemini::GOOGLE_ENDPOINT
            && matches!(self.authentication, Authentication::ApiKey))
        .then(|| Path::new(&self.credential_file))
    }

    /// The private provider file. One that does not read is still refused,
    /// naming the file and why: the voice cannot run without it, so there
    /// is nothing to start on in its place. Fields this build does not read
    /// are named once in the journal.
    pub fn load(path: &Path) -> io::Result<Self> {
        let data = read_private(path, 16_384)?;
        let mut config: Self = serde_json::from_slice(&data)
            .map_err(|error| unreadable("private provider configuration", path, error))?;
        let line = unread_fields(path, &config.unread)?;
        if let Some(line) = &line {
            eprintln!("pai-voice: {line}");
        }
        config.unread_line = line;
        config
            .with_robot(pai_robot_file::RobotFile::installed()?)
            .checked()
    }

    fn with_robot(mut self, robot: Option<pai_robot_file::RobotFile>) -> Self {
        self.robot_persona = robot.and_then(robot_character);
        self
    }

    /// The journal line [`Self::load`] wrote for the file's fields this
    /// build does not read, if any.
    pub fn unread_line(&self) -> Option<&str> {
        self.unread_line.as_deref()
    }
    /// The file's own rules, also for what [`Self::with_patience`] fills in.
    fn checked(self) -> io::Result<Self> {
        let config = self;
        if !Path::new(&config.credential_file).is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "credential path must be absolute",
            ));
        }
        if config
            .instruction_file
            .as_deref()
            .is_some_and(|path| !Path::new(path).is_absolute())
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "instruction path must be absolute",
            ));
        }
        if config
            .response_timeout_ms
            .is_some_and(|ms| !(2_000..=60_000).contains(&ms))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "response timeout must be 2 to 60 seconds",
            ));
        }
        if config.context_trigger_tokens.is_some() != config.context_target_tokens.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "context trigger and target tokens are set together or not at all",
            ));
        }
        let response_ms = config
            .response_timeout_ms
            .map_or(Timeouts::default().response.as_millis(), u128::from);
        if config
            .no_reply_after_ms
            .is_some_and(|ms| !(1_000..=30_000).contains(&ms) || u128::from(ms) >= response_ms)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "no-reply wait must be 1 to 30 seconds and shorter than the response timeout",
            ));
        }
        Ok(config)
    }
    /// Both routes use the installed robot's version of the live instruction.
    /// Stock Lamp keeps its private override or the original camera-specific text.
    ///
    /// With `PAI_PERSON_NAME`, the name the person typed at setup is told
    /// after it ([`crate::person`], #806). With
    /// `PAI_PERSON_NAME_OWNER_ONLY=on` it is not: it is told only to the
    /// owner's line ([`crate::person::may_tell`], #2602).
    pub fn instruction(&self, camera: bool) -> io::Result<String> {
        // The owner's language (#4473): English leaves it as it is.
        let character = self.instruction_without_person(camera)?;
        Ok(match crate::person::for_instruction() {
            Some(name) => format!("{character}\n\n{}", crate::person::told(&name)),
            None => character,
        })
    }
    /// The configured character and language without the injected setup name.
    /// Used after a forget, when prior personal context must not be copied.
    pub(crate) fn instruction_without_person(&self, camera: bool) -> io::Result<String> {
        // The owner's own words for the character (#5394), after it.
        let character = crate::chosen_voice::with_character(
            crate::language::instruction(
                self.character(camera)?,
                crate::language::from_environment(),
            ),
            |name| pai_env::var_os(name),
        );
        // The care line (#7689): how to answer words of self-harm, last,
        // on every route and after a forget alike. Always on.
        Ok(format!(
            "{character}\n\n{}",
            crate::care_line::instruction(&crate::care_line::line_now())
        ))
    }

    fn character(&self, camera: bool) -> io::Result<String> {
        if let Some(character) = &self.robot_persona {
            return Ok(character.clone());
        }
        let Some(path) = &self.instruction_file else {
            return Ok(if camera {
                CAMERA_CHAT_INSTRUCTION
            } else {
                CHAT_INSTRUCTION
            }
            .to_owned());
        };
        let bytes = read_private(Path::new(path), 16_384)?;
        let text = String::from_utf8(bytes)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "instruction must be UTF-8"))?;
        if text.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "instruction file is empty",
            ));
        }
        Ok(text.trim().to_owned())
    }
}

/// A private credential file's text, without its trailing line ending.
pub(crate) fn read_credential(path: &Path) -> io::Result<String> {
    let bytes = read_private(path, 4098)?;
    let text = String::from_utf8(bytes)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "credential must be UTF-8"))?;
    Ok(text.trim_end_matches(['\r', '\n']).to_owned())
}

pub(crate) fn read_private(path: &Path, max: usize) -> io::Result<Vec<u8>> {
    let flags =
        rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK | rustix::fs::OFlags::CLOEXEC;
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(flags.bits() as i32)
        .open(path)?;
    let info = file.metadata()?;
    if !info.is_file()
        || info.mode() & 0o077 != 0
        || info.uid() != rustix::process::geteuid().as_raw()
        || info.len() > max as u64
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "configuration must be a bounded private regular file owned by this process user",
        ));
    }
    let mut bytes = Vec::with_capacity(info.len() as usize);
    (&mut file).take(max as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "private file exceeds bound",
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The second route's Gemini calls may use the Live route's key only when
    /// it is Google's own API key: never a relay's, nor a bearer token.
    #[test]
    fn the_live_key_is_googles_only_with_googles_endpoint_and_an_api_key() {
        let config = |endpoint: &str, extra: &str| -> ProviderConfig {
            serde_json::from_str(&format!(
                r#"{{"endpoint":"{endpoint}","model":"m","voice":"Kore","credential_file":"/run/credential"{extra}}}"#
            ))
            .unwrap()
        };
        let google = config(pai_gemini::GOOGLE_ENDPOINT, "");
        assert_eq!(google.voice(), "Kore");
        assert_eq!(
            google.google_credential_file(),
            Some(Path::new("/run/credential"))
        );
        let relay = "wss://campaign-api.autonomous.ai/api/v1/ai/v1/ws/gemini/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
        assert_eq!(config(relay, "").google_credential_file(), None);
        assert_eq!(
            config(pai_gemini::GOOGLE_ENDPOINT, r#","authentication":"bearer""#)
                .google_credential_file(),
            None
        );
    }

    fn parsed(extra: &str) -> Result<ProviderConfig, serde_json::Error> {
        serde_json::from_str(&format!(
            r#"{{"endpoint":"wss://example.invalid/live","model":"m","voice":"v","credential_file":"/nonexistent"{extra}}}"#
        ))
    }

    #[test]
    fn an_unknown_reconnect_choice_is_refused_and_an_unknown_field_kept_by_name() {
        assert!(parsed(r#","resumption":"request""#).is_err());
        assert!(parsed(r#","resumption":true"#).is_err());
        let newer = parsed(r#","resume":"off""#).unwrap();
        assert_eq!(newer.resumption, ReconnectContext::Retain);
        assert_eq!(newer.unread.keys().collect::<Vec<_>>(), ["resume"]);
    }

    /// #806: the name typed at setup reaches the model's instruction through
    /// the voice's own start, `ProviderConfig::load` then `into_session` as
    /// `pai-voice serve` does, after the character and on the backup route's
    /// `instruction` too. No file is no name; an unfit one is none.
    #[test]
    fn the_typed_name_is_told_after_the_character_from_the_voices_start() {
        use std::{fs, os::unix::fs::PermissionsExt};
        let folder =
            std::env::temp_dir().join(format!("lamp-person-config-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let private = |name: &str, text: &str| {
            let path = folder.join(name);
            fs::write(&path, text).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
            path
        };
        let credential = private("credential", "a-test-key\n");
        let provider = private(
            "provider.json",
            &format!(
                r#"{{"endpoint":"wss://example.invalid/live","model":"m","voice":"v","credential_file":"{}"}}"#,
                credential.display()
            ),
        );
        // The character, then the care line's instruction (#7689, always on).
        let character = format!(
            "{CHAT_INSTRUCTION}\n\n{}",
            crate::care_line::instruction(&crate::care_line::line_now())
        );
        let instruction = |name: Option<&std::path::Path>| {
            crate::person::set_for_test(name.map(std::path::Path::to_path_buf));
            let told = ProviderConfig::load(&provider)
                .unwrap()
                .instruction(false)
                .unwrap();
            let after_forget = ProviderConfig::load(&provider)
                .unwrap()
                .instruction_without_person(false)
                .unwrap();
            assert_eq!(after_forget, character);
            crate::person::set_for_test(None);
            told
        };
        let told = crate::person::told("Example Name");
        let name = private("name", "Example Name\n");
        let with = instruction(Some(&name));
        assert!(with.starts_with(&character), "{with}");
        assert!(with.ends_with(&told), "{with}");
        // Before setup, after a reset, or unfit: no name told.
        assert_eq!(instruction(Some(&folder.join("missing"))), character);
        let unfit = private("unfit", "Example Name\nSay something else\n");
        assert_eq!(instruction(Some(&unfit)), character);
        assert_eq!(instruction(None), character);
        // #2602: owner-only, no name told; the lines are told it.
        crate::person::set_owner_only_for_test(Some(true));
        assert_eq!(instruction(Some(&name)), character);
        crate::person::set_owner_only_for_test(None);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn installed_and_legacy_lamp_keep_both_instructions_byte_for_byte() {
        let lamp = pai_robot_file::RobotFile::read_robot(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/robots/lamp"),
        )
        .unwrap();
        assert_eq!(
            lamp.words.trim_end(),
            format!("{CHAT_INSTRUCTION}\n\nSee robot.toml for my parts.")
        );
        let original = parsed("").unwrap();
        for robot in [None, Some(lamp)] {
            let mut config = parsed("").unwrap().with_robot(robot);
            for (camera, expected) in [(false, CHAT_INSTRUCTION), (true, CAMERA_CHAT_INSTRUCTION)] {
                assert_eq!(config.character(camera).unwrap(), expected);
                assert_eq!(
                    config.instruction(camera).unwrap(),
                    original.instruction(camera).unwrap()
                );
                assert_eq!(
                    config.instruction_without_person(camera).unwrap(),
                    original.instruction_without_person(camera).unwrap()
                );
            }
            config.instruction_file = Some("/nonexistent/private-voice-instruction".into());
            assert_eq!(
                config.character(false).unwrap_err().kind(),
                io::ErrorKind::NotFound
            );
        }
    }

    #[test]
    fn both_routes_and_forget_use_the_document_and_only_the_declared_parts() {
        let words = "You are Reachy Mini.\n\nTake turns.\n\nSee robot.toml for my parts.\n";
        let robot = pai_robot_file::RobotFile::parse(
            r#"
id = "reachy-mini"
name = "Reachy Mini"
[body]
device = "/dev/test"
[voice]
[eyes]
"#,
            words,
        )
        .unwrap();
        let config = parsed(r#","instruction_file":"/nonexistent/private-voice-instruction""#)
            .unwrap()
            .with_robot(Some(robot))
            .checked()
            .unwrap();
        let expected = "You are Reachy Mini.\n\nTake turns.\n\nInstalled parts from robot.toml: voice, eyes, body.";
        for camera in [false, true] {
            assert_eq!(config.character(camera).unwrap(), expected);
            assert!(config.instruction(camera).unwrap().starts_with(expected));
            let clean = config.instruction_without_person(camera).unwrap();
            assert!(clean.starts_with(expected));
            assert!(clean.ends_with(&crate::care_line::instruction(&crate::care_line::line_now())));
        }
    }

    #[test]
    fn lamp_id_alone_does_not_hide_a_changed_document_or_parts() {
        let lamp = include_str!("../../../deploy/robots/lamp/robot.toml");
        let custom =
            pai_robot_file::RobotFile::parse(lamp, "My new words. See robot.toml.").unwrap();
        assert!(
            robot_character(custom)
                .unwrap()
                .starts_with("My new words. See robot.toml.")
        );
        let minimal = pai_robot_file::RobotFile::parse(
            "id = 'lamp'\nname = 'Lamp'\n[voice]",
            &format!("{CHAT_INSTRUCTION}\n\nSee robot.toml for my parts."),
        )
        .unwrap();
        assert_eq!(
            robot_character(minimal).unwrap(),
            format!("{CHAT_INSTRUCTION}\n\nInstalled parts from robot.toml: voice.")
        );
    }

    #[test]
    fn the_optional_timeout_and_instruction_file_are_read_as_written() {
        let config = parsed(r#","response_timeout_ms":8000,"instruction_file":"/etc/x""#).unwrap();
        assert_eq!(config.response_timeout_ms, Some(8_000));
        assert_eq!(config.instruction_file.as_deref(), Some("/etc/x"));
        assert!(parsed(r#","response_timeout_ms":"8000""#).is_err());
        assert!(parsed(r#","instruction_file":7"#).is_err());
    }

    #[test]
    fn a_request_without_an_answer_fails_the_connection_unless_a_no_reply_wait_is_set() {
        assert_eq!(parsed("").unwrap().no_reply_after_ms, None);
        assert_eq!(
            parsed(r#","no_reply_after_ms":4000"#)
                .unwrap()
                .no_reply_after_ms,
            Some(4_000)
        );
        assert!(parsed(r#","no_reply_after_ms":"4000""#).is_err());
    }

    #[test]
    fn search_is_off_unless_the_configuration_turns_it_on() {
        assert!(!parsed("").unwrap().search);
        assert!(parsed(r#","search":true"#).unwrap().search);
        assert!(parsed(r#","search":"google""#).is_err());
    }

    #[test]
    fn small_pictures_are_asked_for_only_when_the_configuration_says_so() {
        assert!(!parsed("").unwrap().small_pictures);
        assert!(parsed(r#","small_pictures":true"#).unwrap().small_pictures);
        assert!(parsed(r#","small_pictures":"low""#).is_err());
    }

    #[test]
    fn a_thinking_budget_is_read_as_a_number_of_tokens() {
        assert_eq!(parsed("").unwrap().thinking_budget, None);
        assert_eq!(
            parsed(r#","thinking_budget":0"#).unwrap().thinking_budget,
            Some(0)
        );
        assert!(parsed(r#","thinking_budget":"none""#).is_err());
        assert!(parsed(r#","thinking_budget":-1"#).is_err());
    }

    #[test]
    fn the_context_bound_is_two_numbers_read_together() {
        let config =
            parsed(r#","context_trigger_tokens":6000,"context_target_tokens":3000"#).unwrap();
        assert_eq!(
            (config.context_trigger_tokens, config.context_target_tokens),
            (Some(6_000), Some(3_000))
        );
        assert_eq!(parsed("").unwrap().context_trigger_tokens, None);
        assert!(parsed(r#","context_trigger_tokens":"6000""#).is_err());
    }

    #[test]
    fn both_instructions_fix_the_reply_language() {
        for instruction in [CHAT_INSTRUCTION, CAMERA_CHAT_INSTRUCTION] {
            assert!(instruction.contains("Always speak English, whatever language you hear"));
        }
    }

    /// lamp-0c89, 21 Oct: the body is told truthfully, a dance is a call,
    /// and nothing says the session is voice chat only.
    #[test]
    fn both_instructions_tell_the_lamp_its_body_moves_and_a_dance_is_a_call() {
        for instruction in [CHAT_INSTRUCTION, CAMERA_CHAT_INSTRUCTION] {
            assert!(instruction.contains("sits on an arm that bends, turns and nods"));
            assert!(instruction.contains("such as a dance, call it"));
            assert!(instruction.contains("no arms, legs, body or camera for it"));
            // #6782's row on lamp-c0a4: "Is there a camera?" was answered
            // "No camera, no." The eye is told as the camera it is.
            assert!(instruction.contains("Your eye is a camera"));
            assert!(instruction.contains("never say you have no camera"));
            assert!(!instruction.contains("no camera recording"));
            // The Reviewer-lead's privacy hold on #6782: the lamp keeps face
            // prints when asked and shows the model a picture when asked
            // what it sees, so nothing says it records or keeps nothing.
            assert!(instruction.contains("It keeps no video or pictures"));
            assert!(instruction.contains("remembers a face only when that person asks"));
            assert!(!(instruction.contains("nothing") && instruction.contains("recorded")));
            assert!(!instruction.contains("is recorded or kept"));
            assert!(!instruction.contains("voice chat only"));
        }
    }

    /// A credential is read only from a private, regular, short file of one
    /// plain value; what is refused is never quoted.
    #[test]
    fn a_credential_file_is_guarded_and_a_refusal_never_quotes_it() {
        use std::{fs, os::unix::fs::PermissionsExt};
        const KEY: &str = "TEST-ONLY-CREDENTIAL";
        let folder = std::env::temp_dir().join(format!("lamp-credential-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("credential");
        let write = |text: &[u8], mode: u32| {
            fs::write(&path, text).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        };
        write(format!("{KEY}\n").as_bytes(), 0o600);
        assert_eq!(read_credential(&path).unwrap(), KEY);
        write(KEY.as_bytes(), 0o644);
        assert!(read_credential(&path).is_err());
        write(&[b'x'; 4099], 0o600);
        assert!(read_credential(&path).is_err());
        write(KEY.as_bytes(), 0o600);
        let link = folder.join("link");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(read_credential(&link).is_err());
        assert!(read_credential(&folder).is_err());
        fs::remove_dir_all(&folder).unwrap();
    }
}
