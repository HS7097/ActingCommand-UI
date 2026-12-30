// SPDX-License-Identifier: GPL-3.0-only
//! The launcher's one `up` through the installation's Lab. The installer owns its attempts;
//! even a lost answer never authorizes a second launch. Runtime a32c9b8d
//! crates/lab-rescue/src/install/{deploy.rs:1176,2531, launch.rs:83,432}.

use std::path::{Path, PathBuf};
use std::time::Duration;

use acui_host::child::OnTimeout;
use acui_host::lab::{actinglab, lab, words, Answer};
use acui_host::Said;
use serde_json::Value;

use crate::RuntimeFacts;

/// The Lab's answer, separate from the identity the console probes afterwards.
pub struct Start {
    pub result: Result<RuntimeFacts, Failure>,
    pub log: Option<PathBuf>,
    pub detail: String,
    pub checks_failed: bool,
    pub caveat: bool,
}

pub enum Failure {
    /// A refusal with no launch left running. Only an explicit terminal outcome of the
    /// last attempt can offer the existing unlock procedure.
    Refused { terminal: Option<String> },
    Unconfirmed,
}

/// Same start budget as the wizard. Leave an unfinished installation operation alone.
pub fn up(root: &Path) -> Result<Start, Said> {
    // The Lab chooses the installation by its *resolved* executable. A linked tools folder
    // or a kept build can otherwise start a different installation than the one we probed
    // (Runtime a32c9b8d crates/lab-ops/src/locate.rs:132,268).
    let unresolved = |error| {
        Said::new("无法核实启动工具的位置", "Cannot verify the location of the startup tool")
            .with(error)
    };
    let canonical = root.canonicalize().map_err(unresolved)?;
    let program = actinglab(root).canonicalize().map_err(unresolved)?;
    if program != actinglab(&canonical)
        || canonical.parent().is_some_and(|dir| dir.ends_with("install/builds"))
    {
        return Err(Said::new(
            "启动工具不属于所选安装，未启动",
            "The startup tool does not belong to the selected installation. Nothing was started",
        ).with(program.display()));
    }
    let reply = lab(root, &words(&["up"]), Duration::from_secs(25 * 60), OnTimeout::Leave)?;
    Ok(read(reply))
}

fn read(reply: Answer) -> Start {
    let mut start = Start {
        result: Err(Failure::Unconfirmed),
        log: None,
        detail: reply.reason(),
        checks_failed: false,
        caveat: !reply.stderr.trim().is_empty(),
    };
    let Some(line) = &reply.line else {
        return start;
    };
    let launched = &line["start"];
    start.log = launched["log"].as_str().filter(|p| !p.is_empty()).map(PathBuf::from);
    let values = &line["outcome"]["values"];
    if values["operation"] != "install_start" {
        return start;
    }
    if !reply.ok() {
        if reply.outcome.code.as_deref() == Some("install_command_refused")
            && matches!(reply.outcome.category.as_deref(), Some("error" | "fatal"))
            && (launched.is_null() || launched["left_running"] == false)
        {
            let terminal = launched["attempts"].as_array().and_then(|attempts| attempts.last())
                .and_then(|last| last["terminal"].as_str()).map(str::to_owned);
            if let Some(code) = &terminal {
                start.detail.push_str(&format!(" · terminal: {code}"));
            }
            start.result = Err(Failure::Refused { terminal });
        }
        return start;
    }
    let ready = &launched["ready"];
    let Some(pid) = ready["pid"].as_u64().and_then(|pid| u32::try_from(pid).ok()) else {
        return start;
    };
    let Some(epoch) = ready["owner_epoch"].as_str() else {
        return start;
    };
    if reply.outcome.code.as_deref() != Some("install_command_done")
        || reply.outcome.category.as_deref() != Some("success")
        || launched["left_running"] != false || pid == 0 || epoch.is_empty()
        || values["pid"] != pid || values["owner_epoch"] != epoch
    {
        start.detail.push_str(" · inconsistent start receipt");
        return start;
    }
    // A Start, unlike a deployment, can finish with exit 0 and failed post-start checks.
    let Some(checks) = line["post_check"]["checks"].as_array().filter(|rows| !rows.is_empty()) else {
        start.detail.push_str(" · missing post_check.checks");
        return start;
    };
    let mut failed = Vec::new();
    for row in checks {
        let (Some(id), Some(blocking)) = (row["id"].as_str(), row["fail_class"].as_bool()) else {
            start.detail.push_str(" · invalid post_check row");
            return start;
        };
        match row["result"].as_str() {
            Some("pass" | "not_evaluated") => {}
            Some("fail") => {
                if blocking {
                    failed.push(id);
                }
                start.caveat = true;
                start.detail.push_str(&format!(" · post_check: {id}"));
            }
            _ => {
                start.detail.push_str(" · invalid post_check result");
                return start;
            }
        }
    }
    if line["post_check"]["failed"] != serde_json::json!(failed) {
        start.detail.push_str(" · post_check.failed disagrees with checks");
        return start;
    }
    start.checks_failed = !failed.is_empty();
    start.caveat |= line["outcome"]["causes"].as_array().is_some_and(|rows| !rows.is_empty());
    start.result = Ok(RuntimeFacts { pid, owner_epoch: epoch.to_owned() });
    start
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn answer(line: Value, code: i32) -> Start {
        read(Answer {
            command: "up".to_owned(),
            code: Some(code),
            outcome: acui_host::child::outcome_of(&line),
            line: Some(line),
            stdout: String::new(),
            stderr: String::new(),
            held: false,
        })
    }

    #[test]
    fn online_and_a_failed_check_are_both_reported_even_on_exit_zero() {
        let mut line = json!({
            "outcome": {"code": "install_command_done", "category": "success",
                "values": {"operation": "install_start", "pid": 19, "owner_epoch": "first"}},
            "start": {"ready": {"pid": 19, "owner_epoch": "first"}, "left_running": false},
            "post_check": {"checks": [{"id": "bindings", "result": "fail", "fail_class": true}],
                           "failed": ["bindings"]}
        });
        let start = answer(line.clone(), 0);
        assert!(matches!(start.result, Ok(RuntimeFacts { pid: 19, .. })));
        assert!(start.checks_failed);
        line["post_check"]["failed"] = json!([]);
        assert!(matches!(answer(line.clone(), 0).result, Err(Failure::Unconfirmed)));
        line["post_check"]["checks"][0]["fail_class"] = json!(false);
        let warning = answer(line.clone(), 0);
        assert!(warning.result.is_ok() && warning.caveat && !warning.checks_failed);
        line["start"]["ready"]["owner_epoch"] = json!("another");
        assert!(matches!(answer(line, 0).result, Err(Failure::Unconfirmed)));
    }

    #[test]
    fn an_earlier_attempt_cannot_offer_unlock_for_a_start_left_running() {
        let line = json!({
            "outcome": {"code": "install_command_refused", "category": "error",
                        "values": {"operation": "install_start"}},
            "start": {"left_running": true, "attempts": [
                {"terminal": "owner_resource_unconfirmed"}, {"terminal": null}
            ]}
        });
        assert!(matches!(answer(line, 1).result, Err(Failure::Unconfirmed)));
    }
}
