// SPDX-License-Identifier: GPL-3.0-only
//! #524 509z: where the emulator host program runs and where its next start belongs, as one status
//! read reports it (status member `emulator_host`, Runtime 0.12.114 HOSTDESK-1; contract
//! `runtime/emulator_host.rs:12-31` at 5a14adc3), read for the performance panel's
//! foreground/background choice. The setting is `emulator_host.next_start` (`foreground` or
//! `background`, default `foreground`), settable while the Runtime runs (runtime-config
//! `emulator_host.rs:8-10` at 5a14adc3), and taken at the next start decision that may place the
//! host program: it is started there when it does not run and replaced while no emulator runs
//! (`emulator_host.rs:19-22`; contract `runtime/emulator_host.rs:138-141`), so until every
//! emulator is fully closed it stays where it is. Nothing here is a person's words.
//!
//! FGBG-1 (Runtime 0.12.165, `runtime-client` [18, 25]; contract `runtime/emulator_host.rs:10-17`
//! at 04b2c8ce): the Runtime answers `emulator_host` on the console's connection too, from its
//! latest read, and `pending_move`, what the move waits for, only to a `Status` that asks it
//! (`with_pending_move`), which a console sends only to a Runtime whose manifest declares
//! `runtime-client` 25 or later (contract `runtime.rs:4287-4295`). `emulator_host.next_start` is
//! a daily key there (runtime-config `ui_tier.rs:80-81`).

use actingcommand_contract::{
    EmulatorHostHeldBy, EmulatorHostMismatch, EmulatorHostMovePhase, EmulatorHostPendingMove,
    EmulatorHostPlace, EmulatorHostStatus, EmulatorHostTarget,
};

/// The window station's default desktop, where the person works: the foreground. Its name is
/// `Default`, in any case, and `background_desktop` is never it (runtime-config
/// `emulator_host.rs:11-14, 85` at 5a14adc3).
const DEFAULT_DESKTOP: &str = "default";

/// Where the host program belongs and where it runs, of one status read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDesk {
    /// `emulator_host.next_start` in effect: the next start belongs in the background.
    pub next_background: bool,
    /// Where the host program runs now.
    pub now: HostNow,
    /// Why where it runs differs from the setting, when it does.
    pub mismatch: Option<HostMismatch>,
    /// What the move to the setting's desktop waits for, while the host program runs on the
    /// other one, when the read was asked it (`pending_move`).
    pub pending: Option<PendingMove>,
}

/// FGBG-1: what a move of the host program to the setting's desktop waits for (contract
/// `runtime/emulator_host.rs:48-65` at 04b2c8ce). It only shows: nothing holds or stops for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingMove {
    /// The applications whose emulator still runs, each with what holds it, as the read lists
    /// them.
    pub running: Vec<Holding>,
    /// Emulator windows that are no application's.
    pub unmanaged: u32,
}

/// One application whose emulator still runs, and what holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holding {
    pub alias: String,
    pub held_by: HeldBy,
}

/// What holds an application whose emulator runs (contract `runtime/emulator_host.rs:75-96` at
/// 04b2c8ce): the first that applies, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldBy {
    /// A person's or an agent's pause, the global pause, or a person's wait.
    Person,
    /// A tool's hold.
    Tool,
    /// An operator's, the Lab's or a client's claim, until its holder lets go.
    Operator,
    /// Its emulator is not started by the Runtime (`start_emulator` off).
    NotAutostarted,
    /// A run or the Runtime's own work, which ends by itself.
    Run,
    /// Nothing.
    Free,
}

/// Where the host program runs now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostNow {
    /// It does not run: no emulator is open.
    NotRunning,
    /// On the system's own desktop.
    Foreground,
    /// On the desktop `background` names.
    Background,
    /// On another desktop, by its name.
    Other(String),
    /// The read could not tell: its cause's word.
    Unreadable(String),
}

/// Why where the host program runs differs from the setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostMismatch {
    /// The host program runs on the other desktop: the setting is taken once every emulator is
    /// fully closed and starts again.
    HostOnOtherDesktop,
    /// An emulator's window is on the other desktop.
    EmulatorsOnOtherDesktop,
}

/// What `status` says of the host program.
pub fn host_desk(status: &EmulatorHostStatus) -> HostDesk {
    let now = match &status.placement.host {
        EmulatorHostPlace::NotRunning => HostNow::NotRunning,
        EmulatorHostPlace::OnDesktop { desktop } if desktop.eq_ignore_ascii_case(DEFAULT_DESKTOP) => {
            HostNow::Foreground
        }
        EmulatorHostPlace::OnDesktop { desktop } if *desktop == status.background_desktop => {
            HostNow::Background
        }
        EmulatorHostPlace::OnDesktop { desktop } => HostNow::Other(desktop.clone()),
        EmulatorHostPlace::Unreadable { cause, .. } => HostNow::Unreadable(cause.as_str().to_owned()),
    };
    HostDesk {
        next_background: status.next_start == EmulatorHostTarget::Background,
        now,
        mismatch: status.mismatch.map(|mismatch| match mismatch {
            EmulatorHostMismatch::HostOnOtherDesktop => HostMismatch::HostOnOtherDesktop,
            EmulatorHostMismatch::EmulatorsOnOtherDesktop => HostMismatch::EmulatorsOnOtherDesktop,
        }),
        pending: status.pending_move.as_ref().map(pending_move),
    }
}

/// What `pending` says the move waits for.
fn pending_move(pending: &EmulatorHostPendingMove) -> PendingMove {
    // Every phase there is: a phase a later Runtime adds is said here when the pin takes it.
    match pending.phase {
        EmulatorHostMovePhase::Waiting => {}
    }
    PendingMove {
        running: pending
            .running
            .iter()
            .map(|running| Holding {
                alias: running.alias.clone(),
                held_by: match running.held_by {
                    EmulatorHostHeldBy::Person => HeldBy::Person,
                    EmulatorHostHeldBy::Tool => HeldBy::Tool,
                    EmulatorHostHeldBy::Operator => HeldBy::Operator,
                    EmulatorHostHeldBy::NotAutostarted => HeldBy::NotAutostarted,
                    EmulatorHostHeldBy::Run => HeldBy::Run,
                    EmulatorHostHeldBy::Free => HeldBy::Free,
                },
            })
            .collect(),
        unmanaged: pending.unmanaged,
    }
}

/// The lowest `runtime-client` revision whose `Status` takes `with_pending_move` (FGBG-1).
pub const PENDING_MOVE_REVISION: u64 = 25;

/// The setting's value for `background`, as the configuration spells it.
pub fn next_start_word(background: bool) -> &'static str {
    if background {
        EmulatorHostTarget::Background.as_str()
    } else {
        EmulatorHostTarget::Foreground.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A status member of the shape the Runtime answers (5a14adc3), the names made up.
    fn status(host: serde_json::Value, next_start: &str, mismatch: Option<&str>) -> EmulatorHostStatus {
        let mut value = serde_json::json!({
            "observed_at_unix_ms": 1,
            "placement": {"host": host, "emulators": [], "service_duplicated": false},
            "next_start": next_start,
            "background_desktop": "desk-b",
        });
        if let Some(mismatch) = mismatch {
            value["mismatch"] = mismatch.into();
        }
        serde_json::from_value(value).expect("an emulator host status")
    }

    #[test]
    fn where_the_host_runs_is_told_by_its_desktop() {
        let on = |desktop: &str| serde_json::json!({"kind": "on_desktop", "desktop": desktop});
        assert_eq!(host_desk(&status(on("Default"), "foreground", None)).now, HostNow::Foreground);
        assert_eq!(host_desk(&status(on("desk-b"), "background", None)).now, HostNow::Background);
        assert_eq!(
            host_desk(&status(on("desk-c"), "foreground", None)).now,
            HostNow::Other("desk-c".to_owned())
        );
        let off = serde_json::json!({"kind": "not_running"});
        assert_eq!(host_desk(&status(off, "foreground", None)).now, HostNow::NotRunning);
        let unread = serde_json::json!({"kind": "unreadable", "cause": "host_without_window"});
        assert_eq!(
            host_desk(&status(unread, "foreground", None)).now,
            HostNow::Unreadable("host_without_window".to_owned())
        );
    }

    #[test]
    fn what_the_move_waits_for_is_kept_in_the_order_read() {
        let on = serde_json::json!({"kind": "on_desktop", "desktop": "Default"});
        let mut value = serde_json::to_value(status(on, "background", Some("host_on_other_desktop")))
            .expect("a status member");
        value["pending_move"] = serde_json::json!({
            "to": "background",
            "running": [
                {"alias": "app-b", "held_by": "run"},
                {"alias": "app-a", "held_by": "none"},
                {"alias": "app-c", "held_by": "not_autostarted"},
            ],
            "unmanaged": 2,
            "phase": "waiting",
        });
        let read: EmulatorHostStatus = serde_json::from_value(value).expect("a member with its move");
        let pending = host_desk(&read).pending.expect("the move");
        let held: Vec<(&str, HeldBy)> =
            pending.running.iter().map(|one| (one.alias.as_str(), one.held_by)).collect();
        assert_eq!(
            held,
            [("app-b", HeldBy::Run), ("app-a", HeldBy::Free), ("app-c", HeldBy::NotAutostarted)]
        );
        assert_eq!(pending.unmanaged, 2);
        let off = serde_json::json!({"kind": "not_running"});
        assert_eq!(host_desk(&status(off, "foreground", None)).pending, None);
    }

    #[test]
    fn the_setting_and_why_the_host_is_elsewhere_are_kept() {
        let on = serde_json::json!({"kind": "on_desktop", "desktop": "Default"});
        let desk = host_desk(&status(on, "background", Some("host_on_other_desktop")));
        assert!(desk.next_background);
        assert_eq!(desk.now, HostNow::Foreground);
        assert_eq!(desk.mismatch, Some(HostMismatch::HostOnOtherDesktop));
        assert_eq!(next_start_word(true), "background");
        assert_eq!(next_start_word(false), "foreground");
    }
}
