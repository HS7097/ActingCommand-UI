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

use actingcommand_contract::{
    EmulatorHostMismatch, EmulatorHostPlace, EmulatorHostStatus, EmulatorHostTarget,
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
    }
}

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
