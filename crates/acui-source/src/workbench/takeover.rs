// SPDX-License-Identifier: GPL-3.0-only
//! Projection for the workbench's instance rows. Only the verified status read
//! with pause expiry may supply an owner. No command or resume authority here.
//! See contracts/scheduling-pause.md, "Persistence and expiry" and
//! "A battle that runs out", and lab-ops/src/takeover.rs, TakeoverId::of_hold.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use actingcommand_contract::outcome::{CauseRelation, Outcome};
use actingcommand_contract::{OwnerEpoch, RuntimeControlPlaneStatus, RuntimeInstanceStatus};
use actingcommand_runtime_client::RuntimeClient;

use super::TAKEOVER_RUNNING_OUT_PAUSE_REASON;
use crate::connected_build::{vouching_folder, ConnectedBuild};
use crate::{pause_stage, PauseStage, RuntimeFacts};

const EXPIRY_REVISION: u64 = 49;

/// What the Status lane asks beyond the pending move, by the verified build of the connected
/// Runtime: the pause deadlines (`runtime-client` 49) and the standbys (53,
/// [`super::standby_state::STANDBY_REVISION`]). A Runtime that declares neither is asked neither.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Asks {
    pub(super) expiry: bool,
    pub(super) standby: bool,
}

impl Asks {
    /// What the build `build` of the Runtime of `owner_epoch` is asked: nothing of another's.
    fn of(build: &ConnectedBuild, owner_epoch: &str) -> Self {
        let ours = build.epoch() == owner_epoch;
        Self {
            expiry: ours && build.includes_client(EXPIRY_REVISION),
            standby: ours && build.includes_client(super::standby_state::STANDBY_REVISION),
        }
    }

    pub(super) const fn any(self) -> bool {
        self.expiry || self.standby
    }

    /// The members asked, for the log.
    pub(super) const fn named(self) -> &'static str {
        match (self.expiry, self.standby) {
            (true, true) => "pause deadlines and standby",
            (true, false) => "pause deadlines",
            (false, true) => "standby",
            (false, false) => "nothing more",
        }
    }
}

/// A same-owner handshake can wrap a lost receipt header as unsupported.
/// Retain the original code, not the values or the transport's message.
pub(super) fn failure_codes(top: &str, outcome: &Outcome) -> String {
    match outcome
        .causes()
        .iter()
        .find(|link| link.relation().as_str() == CauseRelation::Related.as_str())
    {
        Some(link) => format!("{top} [related {}]", link.outcome().code().as_str()),
        None => top.to_owned(),
    }
}

/// Kept by the Status lane. A cached digest is reusable only after verifying
/// the listener, running image and manifest again on the current connection.
#[derive(Default)]
pub(super) struct ExpiryRead {
    build: Option<ConnectedBuild>,
    unsupported: Option<RuntimeFacts>,
    warning: Option<String>,
}

impl ExpiryRead {
    /// What the status of `client` asks beyond the pending move. Only while the run checks its
    /// Runtime against a root (`checked_root`: in root mode the root, from acui.toml a standard
    /// pair's) and every connection passes that check, and only by that root's own
    /// `runtime\BUILD-MANIFEST.json` for the connected process ([`vouching_folder`],
    /// [`ConnectedBuild::verify_in`]). Nothing is asked again of an owner that dropped it.
    pub(super) fn asks(
        &mut self,
        client: &RuntimeClient,
        checked_root: Option<&Path>,
        warn: &mut dyn FnMut(&str),
    ) -> Asks {
        let owner = RuntimeFacts::of(client.runtime_info());
        let folder = vouching_folder(checked_root, crate::CONNECTION_GUARD.get().is_some());
        let Some(folder) = folder.filter(|_| self.unsupported.as_ref() != Some(&owner)) else {
            return Asks::default();
        };
        self.unsupported = None;
        match ConnectedBuild::verify_in(client, self.build.as_ref(), &folder) {
            Ok(build) => {
                let ask = Asks::of(&build, &owner.owner_epoch);
                self.build = Some(build);
                self.warning = None;
                ask
            }
            Err(why) => {
                self.build = None;
                if self.warning.as_ref() != Some(&why) {
                    warn(&format!("Status without pause deadlines or standby: {why}"));
                    self.warning = Some(why);
                }
                Asks::default()
            }
        }
    }

    pub(super) fn lost(&mut self) {
        self.build = None;
    }

    pub(super) fn unsupported(&mut self, client: &RuntimeClient) {
        self.unsupported = Some(RuntimeFacts::of(client.runtime_info()));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Preparing(PauseStage),
    InControl,
    // A pause can also belong to an app beside the battle on this device.
    // This does not say that this application is in a battle or has a holder.
    Finishing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remaining {
    Active { phase: Phase, seconds: u64 },
    AwaitingStatus { finishing: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Takeover {
    phase: Phase,
    received: Instant,
    left: Duration,
}

/// Pair the observation directly with each row of this single snapshot.
/// The caller checks the connected build, PID, epoch and response before calling.
/// On an old or unverified path use None for requested_owner. Discard all old
/// projections when the connection is lost, including a same-owner reconnect.
pub(super) fn instances(
    status: &RuntimeControlPlaneStatus,
    requested_owner: Option<OwnerEpoch>,
) -> impl Iterator<Item = (&RuntimeInstanceStatus, Option<Takeover>)> {
    // Read the clocks here on the worker, not when the UI paints or the
    // request starts. The projection and the pause come from the same row.
    let received = Instant::now();
    let local_unix_ms = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok());
    project(status, requested_owner, received, local_unix_ms)
}

fn project(
    status: &RuntimeControlPlaneStatus,
    requested_owner: Option<OwnerEpoch>,
    received: Instant,
    local_unix_ms: Option<u64>,
) -> impl Iterator<Item = (&RuntimeInstanceStatus, Option<Takeover>)> {
    let sampled = status
        .source()
        .map(|source| source.sampled_completed_at_unix_ms);
    let clock = checked_clock(
        requested_owner == Some(status.owner_epoch()),
        sampled,
        local_unix_ms,
    );
    status.instances().iter().map(move |row| {
        let phase = row.pause().and_then(|pause| {
            Takeover::read(
                pause.pause_reason.as_str(),
                pause_stage(pause.stage),
                pause.expires_at_unix_ms,
                clock,
                received,
            )
        });
        (row, phase)
    })
}

// The console and local Runtime use the same wall clock. Do not add the
// transport delay back onto the deadline. Elapsed time on a snapshot is monotonic.
fn checked_clock(verified: bool, sampled: Option<u64>, local: Option<u64>) -> Option<u64> {
    let (sampled, local) = (sampled?, local?);
    (verified && sampled != 0 && local != 0).then_some(sampled.max(local))
}

impl Takeover {
    fn read(
        reason: &str,
        stage: PauseStage,
        expires: Option<u64>,
        clock: Option<u64>,
        received: Instant,
    ) -> Option<Self> {
        let expires = expires.filter(|value| *value != 0)?;
        let clock = clock?;
        let phase = if reason == TAKEOVER_RUNNING_OUT_PAUSE_REASON {
            if stage != PauseStage::Released {
                return None;
            }
            Phase::Finishing
        } else if reason == format!("lab-takeover-{expires}") {
            // A restored tool hold can be Stand. The mode alone cannot prove
            // that a person is operating the device.
            match stage {
                PauseStage::Released => Phase::InControl,
                PauseStage::Draining | PauseStage::Paused => Phase::Preparing(stage),
            }
        } else {
            return None;
        };
        Some(Self {
            phase,
            received,
            left: Duration::from_millis(expires.saturating_sub(clock)),
        })
    }

    pub fn remaining(self, now: Instant) -> Remaining {
        let left = self
            .left
            .saturating_sub(now.saturating_duration_since(self.received));
        if left.is_zero() {
            return Remaining::AwaitingStatus {
                finishing: self.phase == Phase::Finishing,
            };
        }
        Remaining::Active {
            phase: self.phase,
            seconds: left.as_secs() + u64::from(left.subsec_nanos() != 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unsupported_status_keeps_the_original_lost_header_code_only() {
        let top = "runtime_operation_unsupported";
        let outcome: Outcome = serde_json::from_value(serde_json::json!({
            "code": top, "category": "error", "values": {},
            "causes": [{
                "relation": "related", "code": "runtime_receipt_header_failed",
                "category": "error", "values": {"detail": "not for display"}
            }]
        }))
        .unwrap();
        assert_eq!(
            failure_codes(top, &outcome),
            "runtime_operation_unsupported [related runtime_receipt_header_failed]"
        );
        let plain = outcome.causes()[0].outcome();
        assert_eq!(
            failure_codes(plain.code().as_str(), plain),
            "runtime_receipt_header_failed"
        );
    }

    #[test]
    fn only_a_build_of_this_owner_that_declares_a_revision_is_asked_it() {
        let mut build = ConnectedBuild::sample("owner", 83);
        for (max, expiry, standby) in [
            (48, false, false),
            (49, true, false),
            (52, true, false),
            (53, true, true),
            (55, true, true),
        ] {
            build.client = max;
            assert_eq!(Asks::of(&build, "owner"), Asks { expiry, standby }, "{max}");
        }
        assert_eq!(Asks::of(&build, "another"), Asks::default());
        assert!(!Asks::default().any());
        assert_eq!(Asks { expiry: false, standby: true }.named(), "standby");
    }

    #[test]
    fn a_borrowed_pause_a_lookalike_and_an_unverified_read_show_no_operator() {
        let now = Instant::now();
        let clock = checked_clock(true, Some(1), Some(1));
        let read =
            |reason, expires| Takeover::read(reason, PauseStage::Released, expires, clock, now);
        for reason in [
            "lab-takeover-99",
            "lab-takeover-0100",
            "lab-takeover-+100",
            "lab-takeover-100 ",
            "lab-takeover-",
            "manual",
        ] {
            assert_eq!(read(reason, Some(100)), None);
        }
        assert_eq!(read("lab-takeover-100", None), None);
        assert_eq!(read("lab-takeover-0", Some(0)), None);
        assert_eq!(read(TAKEOVER_RUNNING_OUT_PAUSE_REASON, None), None);
        assert_eq!(
            Takeover::read(
                TAKEOVER_RUNNING_OUT_PAUSE_REASON,
                PauseStage::Draining,
                Some(100),
                clock,
                now
            ),
            None
        );
        assert_eq!(checked_clock(false, Some(1), Some(1)), None);
        assert_eq!(checked_clock(true, None, Some(1)), None);
        assert_eq!(checked_clock(true, Some(0), Some(1)), None);
        assert_eq!(checked_clock(true, Some(1), None), None);
        assert_eq!(
            Takeover::read(
                "lab-takeover-100",
                PauseStage::Released,
                Some(100),
                None,
                now
            ),
            None
        );
    }

    #[test]
    fn a_status_projects_each_pause_only_for_the_owner_asked_on_that_read() {
        use actingcommand_contract::{
            InstancePauseStage, InstancePauseState, RuntimeStateSource, SchedulingPauseMode,
            SchedulingPauseReason,
        };
        let owner = |n: u64| -> OwnerEpoch {
            serde_json::from_value(serde_json::json!(format!("epoch_{n:032x}"))).unwrap()
        };
        let row = |name: &str, id: u64, reason: &str, deadline| {
            let instance =
                serde_json::from_value(serde_json::json!(format!("instance_{id:032x}"))).unwrap();
            RuntimeInstanceStatus::new(name, instance, false, 0, false, false, false)
                .unwrap()
                .with_pause(Some(InstancePauseState {
                    revision: 2,
                    pause_reason: SchedulingPauseReason::new(reason).unwrap(),
                    since_unix_ms: 10,
                    stage: InstancePauseStage::Released,
                    pause_mode: Some(SchedulingPauseMode::Stand),
                    in_the_way: Vec::new(),
                    expires_at_unix_ms: deadline,
                }))
                .unwrap()
        };
        let status = RuntimeControlPlaneStatus::new(
            owner(1),
            vec![
                row("a", 1, "lab-takeover-3000", Some(3000)),
                row("b", 2, "lab-takeover-3000", None),
                row("c", 3, TAKEOVER_RUNNING_OUT_PAUSE_REASON, Some(4000)),
            ],
        )
        .unwrap();
        let now = Instant::now();
        let read = |status: &RuntimeControlPlaneStatus, requested| {
            project(status, requested, now, Some(1500))
                .map(|(instance, hold)| {
                    (
                        instance.instance_alias().to_owned(),
                        hold.map(|t| t.remaining(now)),
                    )
                })
                .collect::<Vec<_>>()
        };
        assert!(read(&status, Some(owner(1)))
            .iter()
            .all(|(_, t)| t.is_none()));
        let status = status
            .with_source(RuntimeStateSource {
                instance_facts: None,
                runtime_facts: None,
                ledger_committed_head: 5,
                sampled_started_at_unix_ms: 900,
                sampled_completed_at_unix_ms: 1000,
            })
            .unwrap();
        assert!(read(&status, None).iter().all(|(_, t)| t.is_none()));
        assert!(read(&status, Some(owner(2)))
            .iter()
            .all(|(_, t)| t.is_none()));
        assert_eq!(
            read(&status, Some(owner(1))),
            vec![
                (
                    "a".to_owned(),
                    Some(Remaining::Active {
                        phase: Phase::InControl,
                        seconds: 2
                    })
                ),
                ("b".to_owned(), None),
                (
                    "c".to_owned(),
                    Some(Remaining::Active {
                        phase: Phase::Finishing,
                        seconds: 3
                    })
                ),
            ]
        );
    }

    #[test]
    fn late_delivery_cannot_extend_the_hold_or_prove_the_device_resumed() {
        let now = Instant::now();
        let clock = checked_clock(true, Some(7_500), Some(8_000));
        let read =
            |stage| Takeover::read("lab-takeover-9001", stage, Some(9_001), clock, now).unwrap();
        for stage in [PauseStage::Draining, PauseStage::Paused] {
            assert_eq!(
                read(stage).remaining(now),
                Remaining::Active {
                    phase: Phase::Preparing(stage),
                    seconds: 2,
                }
            );
        }
        let control = read(PauseStage::Released);
        assert_eq!(
            control.remaining(now + Duration::from_secs(1)),
            Remaining::Active {
                phase: Phase::InControl,
                seconds: 1,
            }
        );
        assert_eq!(
            control.remaining(now + Duration::from_millis(1_001)),
            Remaining::AwaitingStatus { finishing: false }
        );
        let end = Takeover::read(
            TAKEOVER_RUNNING_OUT_PAUSE_REASON,
            PauseStage::Released,
            Some(9_001),
            clock,
            now,
        )
        .unwrap();
        assert_eq!(
            end.remaining(now),
            Remaining::Active {
                phase: Phase::Finishing,
                seconds: 2
            }
        );
        assert_eq!(
            end.remaining(now + Duration::from_secs(2)),
            Remaining::AwaitingStatus { finishing: true }
        );
        assert_eq!(checked_clock(true, Some(9_002), Some(8_000)), Some(9_002));
    }
}
