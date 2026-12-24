//! A forget starts the next chat from static instructions and this question.
//! No copied memory, prior exchange, tool payload, reasoning or picture survives.

#[cfg(test)]
mod tests {
    use super::*;

    /// Thirteen's P2-1 on #5942: a rule's and a face's forget keep their
    /// built-in names and outcomes, which alone back a forget said done
    /// (`action_claim::forgot_in`).
    #[test]
    fn a_rule_or_face_forget_keeps_its_name_and_outcome() {
        let kept = status(
            crate::rules::FORGET_RULE,
            &json!({"forgotten": true, "note": "Stop following it from now on."}),
        );
        assert_eq!(
            kept,
            json!({"tool": crate::rules::FORGET_RULE, "outcome": {"forgotten": true}})
        );
        let kept = status(
            crate::known_faces::FORGET,
            &json!({"error": crate::known_faces::NOT_THEIRS}),
        );
        assert_eq!(
            kept,
            json!({"tool": crate::known_faces::FORGET, "outcome": {"error": true}})
        );
    }

    /// The Reviewer-lead's and Jarvis's P3s on #8680: a done forget's
    /// backing keeps `already` and backs the claim check, and a forget run
    /// later in the turn starts its chat without it, since no forget ran on
    /// the yes; `status` never keeps `already` from a call's own answer.
    #[test]
    fn a_done_forgets_backing_is_no_call_of_the_turn() {
        let backing = done_already();
        assert_eq!(
            backing,
            json!({"tool": crate::remember::FORGET,
                "outcome": {"forgotten": true, "already": true}})
        );
        assert!(crate::action_claim::forgot_in(std::slice::from_ref(
            &backing
        )));
        let ran = status(
            crate::remember::FORGET,
            &json!({"forgotten": false, "already": true}),
        );
        assert!(ran["outcome"].get("already").is_none(), "{ran}");
        let question = Message::user("Yes. Forget the red bike too.");
        let chat = context(
            "instructions",
            &question,
            &[backing.clone(), ran.clone()],
            0,
        );
        let said = chat[1].content.as_ref().and_then(Value::as_str).unwrap();
        assert!(!said.contains("already"), "{said}");
        assert!(
            said.contains(&serde_json::to_string(&[&ran]).unwrap()),
            "{said}"
        );
        // A face forget after the backing is still told as the face's.
        let face = status(crate::known_faces::FORGET, &json!({"ok": true}));
        let chat = context("instructions", &question, &[face, backing], 0);
        let said = chat[1].content.as_ref().and_then(Value::as_str).unwrap();
        assert!(said.starts_with("A face forget call"), "{said}");
    }

    /// C134: a refusal that asked which keeps that flag, never its note,
    /// past the after-forget chat reset, and the chat says what it means:
    /// ask which, do not call forget again.
    #[test]
    fn a_forget_that_asked_which_stays_asked_past_the_reset() {
        for refused in [
            crate::remember::forget_which(true),
            crate::remember::forget_which(false),
            crate::remember::forget_nothing_mentioned(),
        ] {
            let kept = status(crate::remember::FORGET, &refused);
            assert_eq!(
                kept,
                json!({"tool": crate::remember::FORGET,
                    "outcome": {"forgotten": false, "asked_which": true}})
            );
        }
        // Not on another tool's answer, nor a plain refusal.
        assert!(
            status(crate::remember::REMEMBER, &json!({"ask_which": true}))["outcome"]
                .get("asked_which")
                .is_none()
        );
        assert!(
            status(crate::remember::FORGET, &json!({"forgotten": false}))["outcome"]
                .get("asked_which")
                .is_none()
        );
        let question = Message::user("Lamp, forget that.");
        let chat = context(
            "instructions",
            &question,
            &[status(
                crate::remember::FORGET,
                &crate::remember::forget_which(true),
            )],
            0,
        );
        let said = chat[1].content.as_ref().and_then(Value::as_str).unwrap();
        assert!(said.contains(r#""asked_which":true"#), "{said}");
        assert!(
            said.contains("asked_which=true means nothing was removed")
                && said.contains("do not call forget again in this turn"),
            "{said}"
        );
        // The refusal's words never pass the reset.
        assert!(!said.contains("graduation date"), "{said}");
    }

    /// `PAI_MEMORY_FORGET_NEVER_KEPT` (#9695): a forget told "never kept"
    /// keeps that flag, never its note, past the reset, and only then is the
    /// chat told what it means. Without it the chat is as before.
    #[test]
    fn a_forget_told_never_kept_stays_never_kept_past_the_reset() {
        use crate::remember::never_kept;
        let told = json!({"forgotten": false, never_kept::FLAG: true, "note": never_kept::NOTE});
        let kept = status(crate::remember::FORGET, &told);
        assert_eq!(
            kept,
            json!({"tool": crate::remember::FORGET,
                "outcome": {"forgotten": false, "never_kept": true}})
        );
        assert!(
            status(crate::remember::REMEMBER, &told)["outcome"]
                .get(never_kept::FLAG)
                .is_none()
        );
        let question = Message::user("Lamp, forget the note about my toy boat.");
        let chat = context("instructions", &question, &[kept], 0);
        let said = chat[1].content.as_ref().and_then(Value::as_str).unwrap();
        assert!(said.ends_with(never_kept::OUTCOME), "{said}");
        assert!(
            !said.contains("toy boat") && !said.contains(never_kept::NOTE),
            "{said}"
        );
        let asked = status(
            crate::remember::FORGET,
            &crate::remember::forget_which(true),
        );
        let before = context("instructions", &question, &[asked], 0);
        let said = before[1].content.as_ref().and_then(Value::as_str).unwrap();
        assert!(!said.contains("never_kept"), "{said}");
    }

    /// Twelve's P3 4 on #7928 (#7767): a consent the forget left as a kept
    /// no passes as `"kept as a no"`, and is no incomplete step.
    #[test]
    fn a_consent_kept_as_a_no_passes_and_is_no_failed_step() {
        let result = json!({"forgotten":true,"everything":true,
            "sound_consent_result":"cleared",
            "face_expression_consent_result":"kept as a no"});
        let kept = status("forget_everything", &result);
        assert_eq!(
            kept["outcome"]["face_expression_consent_result"],
            "kept as a no"
        );
        assert_eq!(kept["outcome"]["everything"], true);
    }

    #[test]
    fn cleanup_outcome_status_timing() {
        let result = json!({"forgotten":true,"everything":false,
            "room_memory_result":"uncertain", "sound_consent_result":"uncertain",
            "face_expression_consent_result":"cleared"});
        let mut samples = Vec::new();
        for _ in 0..1001 {
            let start = std::time::Instant::now();
            let kept = status("forget_everything", &result);
            samples.push(start.elapsed().as_nanos());
            assert_eq!(kept["outcome"]["everything"], false);
        }
        let first = samples.remove(0);
        samples.sort_unstable();
        eprintln!(
            "forget_cleanup_status_timing {}",
            json!({
                "boundary":"status entry to sanitized outcome; three cleanup fields",
                "first_ns":first,"repeated_count":1000,
                "p50_ns":samples[499],"p95_ns":samples[949],"max_ns":samples[999],
                "target_ns":1_000_000,
                "limits":"host debug build; deletion, IPC, process startup, model and lamp excluded"
            })
        );
    }

    #[test]
    fn cleanup_outcomes_keep_only_fixed_states_and_never_upgrade_partial_results() {
        for field in [
            "room_memory_result",
            "sound_consent_result",
            "face_expression_consent_result",
        ] {
            for (value, expected) in [
                (json!("cleared"), "cleared"),
                (json!("kept"), "kept"),
                (json!("uncertain"), "uncertain"),
                (json!("private canary"), "uncertain"),
                (json!({"path":"private canary"}), "uncertain"),
                (Value::Null, "uncertain"),
            ] {
                let mut result = json!({"forgotten":true,"everything":true});
                result[field] = value;
                let kept = status("forget_everything", &result);
                assert_eq!(kept["outcome"][field], expected);
                assert_eq!(kept["outcome"]["everything"], expected == "cleared");
                assert!(!kept.to_string().contains("private canary"));
                result["everything"] = json!(false);
                assert_eq!(
                    status("forget_everything", &result)["outcome"]["everything"],
                    false
                );
                assert!(
                    status("forget_everything", &json!({}))["outcome"]
                        .get(field)
                        .is_none()
                );
                assert!(status("recall", &result)["outcome"].get(field).is_none());
            }
        }
    }

    #[test]
    fn deletion_step_warnings_survive_without_their_payloads() {
        // These are the producers' returned shapes. In particular, a failed
        // reminder cancellation leaves everything=true in the original result.
        for (field, value, key) in [
            (
                "reminders",
                json!(crate::tools::schedule_whose::REMINDERS_KEPT),
                "reminders_result",
            ),
            ("name", json!(crate::person::NAME_KEPT), "setup_name_result"),
            (
                "place",
                json!(crate::owner_place::PLACE_KEPT),
                "place_result",
            ),
        ] {
            let mut result = json!({"forgotten": true, "everything": true,
                "about": "secret orchid", "note": "secret orchid"});
            result[field] = value;
            let kept = status(crate::remember::FORGET_EVERYTHING, &result);
            assert_eq!(kept["outcome"][key], "kept", "{kept}");
            assert_eq!(kept["outcome"]["forgotten"], true);
            assert_eq!(kept["outcome"]["everything"], false);
            let encoded = kept.to_string();
            assert!(!encoded.contains("secret orchid"));
            assert!(!encoded.contains(result[field].as_str().unwrap()));

            // A new/invalid result must stay uncertain, not be silently lost
            // or repeat arbitrary words from a tool result.
            result[field] = json!("secret orchid");
            let uncertain = status(crate::remember::FORGET_EVERYTHING, &result);
            assert_eq!(uncertain["outcome"][key], "uncertain");
            assert_eq!(uncertain["outcome"]["everything"], false);
            assert!(!uncertain.to_string().contains("secret orchid"));
        }
    }

    #[test]
    fn confirmed_and_unreported_deletion_steps_stay_distinct() {
        let kept = status(
            crate::remember::FORGET_EVERYTHING,
            &json!({"forgotten": true, "everything": true,
                "name": "forgotten too", "place": "forgotten too",
                "reminders": {"cancelled": 2, "items": ["secret orchid"]}}),
        );
        assert_eq!(
            kept["outcome"],
            json!({"forgotten": true, "everything": true,
            "setup_name_result": "forgotten", "place_result": "forgotten",
            "reminders_result": "cancelled"})
        );
        assert!(!kept.to_string().contains("secret orchid"));
        let absent = status("forget_everything", &json!({"forgotten": true}));
        for key in ["setup_name_result", "place_result", "reminders_result"] {
            assert!(absent["outcome"].get(key).is_none());
        }
        // Other calls' name/place fields are not deletion outcomes.
        let other = status(
            "recall",
            &json!({"name": "secret orchid", "place": "secret orchid"}),
        );
        assert_eq!(other["outcome"], json!({}));
    }

    #[test]
    fn existing_kept_parts_also_preclude_an_everything_claim() {
        for fields in [
            json!({"setup_name": crate::remember::SETUP_NAME_KEPT}),
            json!({"face": crate::remember::MEMORY_FACE_KEPT}),
            json!({"face_note": "secret orchid"}),
        ] {
            let mut result = json!({"forgotten": true, "everything": true});
            result
                .as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            let kept = status("forget_everything", &result);
            assert_eq!(kept["outcome"]["everything"], false);
            assert!(!kept.to_string().contains("secret orchid"));
        }
    }

    #[test]
    fn partial_room_forget_and_unknown_tool_names_are_content_free() {
        let result = json!({"forgotten": true, "all": false, "scope": "room",
            "missed": "secret orchid", "left": 2, "about": "secret orchid"});
        let kept = status("forget", &result);
        assert_eq!(
            kept["outcome"],
            json!({"forgotten": true, "all": false,
            "scope": "room", "some_subjects_not_found": true, "some_items_left": true})
        );
        assert!(!kept.to_string().contains("secret orchid"));
        let unknown = status("secret_orchid", &json!({"error": "secret orchid"}));
        assert_eq!(
            unknown,
            json!({"tool": "other_call", "outcome": {"error": true}})
        );
        let empty = status("forget", &json!({"forgotten": false, "scope": "room"}));
        assert_eq!(
            empty["outcome"],
            json!({"forgotten": false, "scope": "room"})
        );
    }

    #[test]
    fn partial_and_uncertain_results_keep_no_personal_payload() {
        let result = json!({
            "forgotten": true,
            "everything": false,
            "face": crate::remember::MEMORY_FACE_KEPT,
            "setup_name": crate::remember::SETUP_NAME_KEPT,
            "about": "secret orchid",
            "note": "secret orchid",
            "error": "secret orchid",
            "source_id": 17,
        });
        let kept = status(crate::remember::FORGET_EVERYTHING, &result);
        assert_eq!(
            kept["outcome"],
            json!({
                "forgotten": true, "everything": false, "face_forgotten": false,
                "setup_name_kept": true, "error": true,
            })
        );
        assert!(!kept.to_string().contains("secret orchid"));
        assert!(kept.get("source_id").is_none());
        assert_eq!(status("forget", &json!({}))["outcome"], json!({}));
        assert_eq!(
            status(
                "forget_everything",
                &json!({
                    "forgotten": false, "face": "forgotten too"
                })
            )["outcome"],
            json!({"forgotten": false, "face_forgotten": true})
        );
    }
}

#[cfg(test)]
mod face_context_tests {
    use super::*;

    /// Fresh-process host bookkeeping only; excludes tool execution and model I/O.
    #[test]
    #[ignore = "manual face context reset latency measurement"]
    fn face_forget_context_reset_timing() {
        let result = json!({"ok": true, "everything": false,
            "memory": crate::remember::FACE_MEMORY_PARTIAL,
            "room_memory_result": "kept", "sound_consent_result": "uncertain",
            "face_expression_consent_result": "cleared"});
        let question = Message::user("Forget my face.");
        let mut samples = Vec::new();
        for _ in 0..101 {
            let began = std::time::Instant::now();
            let outcome = status(crate::known_faces::FORGET, &result);
            let fresh =
                std::hint::black_box(context("Static instructions", &question, &[outcome], 1));
            samples.push(began.elapsed().as_nanos());
            assert_eq!(fresh.len(), 3);
        }
        let first = samples.remove(0);
        samples.sort_unstable();
        println!(
            "face_forget_context_timing {}",
            json!({
                "boundary": "receipt sanitizer entry to fresh context vector",
                "first_ns": first, "repeated_p95_ns": samples[94],
                "repeated_max_ns": samples[99], "repeated_count": 100,
                "target_ns": 1_000_000,
            })
        );
    }

    #[test]
    fn face_forget_context_receipts_preserve_steps_without_private_payloads() {
        let partial_memory = "Their face and primary memory are forgotten, but not all related cleanup was confirmed. Tell them which fixed cleanup outcomes are kept or uncertain; do not say everything was forgotten.";
        let result = json!({
            "ok": true,
            "everything": false,
            "memory": partial_memory,
            "note": crate::known_faces::FORGOTTEN_SOME_KEPT_APART,
            "room_memory_result": "kept",
            "sound_consent_result": "uncertain",
            "face_expression_consent_result": "cleared",
            "name": "private result canary",
            "private": "private result canary",
        });
        let kept = status(crate::known_faces::FORGET, &result);
        assert_eq!(kept["outcome"]["face_forgotten"], true);
        assert_eq!(kept["outcome"]["primary_memory_result"], "forgotten");
        assert_eq!(kept["outcome"]["old_face_records_kept_apart"], true);
        assert_eq!(kept["outcome"]["everything"], false);
        for field in [
            "room_memory_result",
            "sound_consent_result",
            "face_expression_consent_result",
        ] {
            assert_eq!(kept["outcome"][field], result[field]);
        }
        assert!(!kept.to_string().contains("private result canary"));
        assert!(kept["outcome"].get("memory").is_none());
        assert!(kept["outcome"].get("note").is_none());
    }

    #[test]
    fn face_forget_context_receipts_do_not_invent_memory_or_complete_deletion() {
        let absent = status(
            crate::known_faces::FORGET,
            &json!({"ok": true, "everything": true}),
        );
        assert_eq!(absent["outcome"]["face_forgotten"], true);
        assert!(absent["outcome"].get("primary_memory_result").is_none());
        assert_ne!(absent["outcome"]["everything"], true);
        let refused = status(crate::known_faces::FORGET, &json!({"ok": false}));
        assert_eq!(refused["outcome"]["face_forgotten"], false);
        let missing = status(crate::known_faces::FORGET, &json!({}));
        assert!(missing["outcome"].get("face_forgotten").is_none());
        for value in [
            json!("private result canary"),
            json!({"name": "private result canary"}),
            Value::Null,
            json!(crate::remember::FACE_MEMORY_KEPT),
        ] {
            let kept = status(
                crate::known_faces::FORGET,
                &json!({"ok": true, "memory": value, "note": "private result canary", "sound_consent_result": "private result canary"}),
            );
            assert_eq!(kept["outcome"]["primary_memory_result"], "uncertain");
            assert_eq!(kept["outcome"]["sound_consent_result"], "uncertain");
            assert_eq!(kept["outcome"]["face_cleanup_uncertain"], true);
            assert_ne!(kept["outcome"]["everything"], true);
            assert!(!kept.to_string().contains("private result canary"));
        }
        let complete = status(
            crate::known_faces::FORGET,
            &json!({"ok": true, "memory": "forgotten too"}),
        );
        assert_eq!(complete["outcome"]["primary_memory_result"], "forgotten");
        assert!(complete["outcome"].get("everything").is_none());
    }
}
