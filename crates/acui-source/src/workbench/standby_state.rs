// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #526 standby read (Runtime 0.12.205, `runtime-client` 53; Runtime
//! `contracts/runtime-config.md`, "Reading the standby state"): how each application's standby stands
//! as the Runtime's idle check holds it in memory, read with the `Status` the cards are read by and
//! shown read-only. It is asked only of a Runtime whose own build manifest declares 53
//! ([`STANDBY_REVISION`], `takeover::ExpiryRead`): an earlier one ends the connection on the member.
//! Nothing here writes, and nothing of it is read from the device: `rested` says where the Runtime
//! left the application, not what its screen shows now, and a start knows of no rest.
//!
//! A status that asked and got none says why once (`standby_unread`, `idle_check_busy`). That says
//! nothing of the applications: what was shown stays ([`carry`]) beside a neutral note
//! ([`busy_note`]), and the next status asks again. It is never shown as not resting.

use actingcommand_contract::{InstanceStandby, RuntimeControlPlaneStatus, StandbyPlace, StandbyRest};
use acui_host::Said;

use super::InstanceLive;

/// The first `runtime-client` revision whose `Status` takes `with_standby` (Runtime 7cc0893a
/// `crates/actingcommand-contract/src/runtime.rs:286-288`; `contracts/runtime-config.md:2611`).
pub const STANDBY_REVISION: u64 = 53;

/// What an application rests on: its game's home screen, by the return-home package, or the last
/// screen of the standby package it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Home,
    Package(String),
}

/// Whether an application rests now (`rest.state`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rest {
    /// In use, or free and not rested yet, or rested at home and its device acted on since, or its
    /// idle action closed the application or stopped the emulator. The Runtime answers it too for an
    /// idle action that was not performed, which the contract does not list (Runtime 7cc0893a
    /// `crates/runtime-host/src/idle_action.rs:971-972, 1078-1082`).
    NotResting,
    /// Its device of several is being moved to it, and it rests next.
    Moving,
    /// A rest is under way: its package waits for the device or runs.
    Resting(Place),
    /// The rest's package ran to its end and left it there, and its device was not acted on since.
    Rested(Place),
    /// The one rest of this idle stretch is spent and did not get there.
    Missed,
}

/// The standby package the application names, set aside after `failures` rests on it in a row did
/// not complete: up to `until_unix_ms` its rests go home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetAside {
    pub package_id: String,
    pub failures: u32,
    pub until_unix_ms: u64,
}

/// The scheduler's plan as the latest idle check read it: when it was evaluated, and when the next
/// work is due (`evaluated_at_unix_ms` while it is due already; none while none with a time is).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub evaluated_at_unix_ms: u64,
    pub next_work_unix_ms: Option<u64>,
}

/// The member a device of several is told to rest on, the same on every member's row, and the move
/// to it while it is held back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRest {
    pub rests_on: String,
    pub held: Option<MoveHeld>,
}

/// A move of the device held back after `failures` moves in a row failed: until `until_unix_ms`,
/// or, without it, until the device's next work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveHeld {
    pub failures: u32,
    pub until_unix_ms: Option<u64>,
}

/// One application's standby, as its row of a `Status` answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standby {
    pub rest: Rest,
    pub set_aside: Option<SetAside>,
    pub plan: Option<Plan>,
    pub device: Option<DeviceRest>,
}

impl Standby {
    pub fn of(standby: &InstanceStandby) -> Self {
        let spot = |wire: &StandbyPlace| match wire {
            StandbyPlace::ReturnHome => Place::Home,
            StandbyPlace::Standby { package_id } => Place::Package(package_id.clone()),
        };
        Self {
            rest: match &standby.rest {
                StandbyRest::NotResting => Rest::NotResting,
                StandbyRest::Moving => Rest::Moving,
                StandbyRest::Resting { place: at } => Rest::Resting(spot(at)),
                StandbyRest::Rested { place: at } => Rest::Rested(spot(at)),
                StandbyRest::Missed => Rest::Missed,
            },
            set_aside: standby.set_aside.as_ref().map(|aside| SetAside {
                package_id: aside.package_id.clone(),
                failures: aside.failures,
                until_unix_ms: aside.until_unix_ms,
            }),
            plan: standby.plan.map(|plan| Plan {
                evaluated_at_unix_ms: plan.evaluated_at_unix_ms,
                next_work_unix_ms: plan.next_work_unix_ms,
            }),
            device: standby.device.as_ref().map(|device| DeviceRest {
                rests_on: device.rests_on.clone(),
                held: device.set_aside.map(|held| MoveHeld {
                    failures: held.failures,
                    until_unix_ms: held.until_unix_ms,
                }),
            }),
        }
    }
}

/// What one `Status` said of the standbys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StandbyAnswer {
    /// It did not ask: the Runtime's own manifest does not declare [`STANDBY_REVISION`], or its
    /// build was not verified, or no Status was read.
    #[default]
    NotAsked,
    /// It asked, and the idle check held them for as long as the status waited: no application has
    /// its standby in this status, which says nothing of them.
    Busy,
    /// It asked, and each application's is on its row.
    Read,
}

/// What `status` says of the standbys, `asked` or not.
pub fn answer(status: &RuntimeControlPlaneStatus, asked: bool) -> StandbyAnswer {
    match (asked, status.standby_unread()) {
        (false, _) => StandbyAnswer::NotAsked,
        (true, Some(_)) => StandbyAnswer::Busy,
        (true, None) => StandbyAnswer::Read,
    }
}

/// A status whose idle check was busy keeps what was shown: each application of `after` without a
/// standby takes the one its row of `before` had, matched by its id and alias, while both statuses
/// are of the same Runtime (`same_owner`). Any other answer changes nothing.
pub fn carry(came: StandbyAnswer, same_owner: bool, before: &[InstanceLive], after: &mut [InstanceLive]) {
    if came != StandbyAnswer::Busy || !same_owner {
        return;
    }
    for row in after.iter_mut().filter(|row| row.standby.is_none()) {
        row.standby = before
            .iter()
            .find(|old| old.instance_id == row.instance_id && old.alias == row.alias)
            .and_then(|old| old.standby.clone());
    }
}

/// What else the application's row of the same status says, which its standby is read beside: the
/// contract shows no `rested` while the application does something, is paused, all scheduling is
/// paused, or its emulator was last read as not running (`contracts/runtime-config.md:2646-2647`).
/// The Runtime does answer `rested` for an application at work that is still on its standby
/// package's screen (Runtime 7cc0893a `crates/runtime-host/src/idle_action.rs:1075-1077`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Beside {
    pub busy: bool,
    pub paused: bool,
    pub emulator_off: bool,
}

impl Beside {
    /// `row`'s, with `all_paused` while every application's scheduling is paused.
    pub fn of(row: &InstanceLive, all_paused: bool) -> Self {
        Self {
            busy: row.activity.is_some(),
            paused: all_paused || row.pause.is_some(),
            emulator_off: row.emulator_off.is_some(),
        }
    }
}

/// How the lines say a time and a standby package: the caller's own formats.
pub struct Say<'a> {
    pub time: &'a dyn Fn(u64) -> String,
    pub package: &'a dyn Fn(&str) -> String,
}

fn place(at: &Place, say: &Say<'_>) -> Said {
    match at {
        Place::Home => Said::new("主界面", "the home screen"),
        Place::Package(id) => {
            let name = (say.package)(id.as_str());
            Said::new(format!("待机包「{name}」的最后一屏"), format!("the last screen of the standby package “{name}”"))
        }
    }
}

/// Whether the application rests now, and on what; `set_aside` when the standby package it names
/// is set aside.
pub fn rest_line(rest: &Rest, set_aside: bool, beside: Beside, say: &Say<'_>) -> Said {
    match rest {
        Rest::NotResting => Said::new("待机：现在没在歇", "Standby: not resting now"),
        Rest::Moving => Said::new(
            "待机：正把设备切到这个应用，切好就歇",
            "Standby: moving the device to this app, to rest on it next",
        ),
        Rest::Resting(at) => {
            let at = place(at, say);
            Said::new(format!("待机：正在去{}歇着", at.zh), format!("Standby: on its way to rest on {}", at.en))
        }
        Rest::Rested(_) if beside.busy || beside.paused || beside.emulator_off => {
            let (zh, en) = if beside.busy {
                ("它正在忙", "it is busy")
            } else if beside.paused {
                ("它暂停着", "it is paused")
            } else {
                ("模拟器没开", "its emulator is off")
            };
            Said::new(format!("待机：{zh}，这时不说它歇没歇着"), format!("Standby: not said while {en}"))
        }
        Rest::Rested(at) => {
            let at = place(at, say);
            Said::new(
                format!("待机：歇在{}（Runtime 记下的位置，没有去看设备）", at.zh),
                format!("Standby: resting on {} (where the Runtime left it; the device is not looked at)", at.en),
            )
        }
        Rest::Missed if set_aside => Said::new(
            "待机：这段空闲没歇成；待机包搁置期过后可能再试，否则下次有活之前不再试",
            "Standby: this idle stretch's rest did not get there; it may try again once the standby package is no longer set aside, and otherwise not before the next work",
        ),
        Rest::Missed => Said::new(
            "待机：这段空闲没歇成，下次有活之前不再试",
            "Standby: this idle stretch's rest did not get there; none is tried before the next work",
        ),
    }
}

/// The standby package set aside, and until when.
pub fn set_aside_line(aside: &SetAside, say: &Say<'_>) -> Said {
    let name = (say.package)(aside.package_id.as_str());
    let until = (say.time)(aside.until_unix_ms);
    let failures = aside.failures;
    Said::new(
        format!("待机包「{name}」连续 {failures} 次没歇成，搁置到 {until}；这期间回主界面歇"),
        format!(
            "The standby package “{name}” is set aside until {until} after {failures} incomplete rest(s) in a row; until then it rests on the home screen"
        ),
    )
}

/// The next work the plan names, as of when it was evaluated; `paused` when work due may be held
/// back by a pause (`Beside::paused`).
pub fn plan_line(plan: &Plan, paused: bool, say: &Say<'_>) -> Said {
    let of = (say.time)(plan.evaluated_at_unix_ms);
    match plan.next_work_unix_ms {
        None => Said::new(
            format!("下一件活：排程里没有定了时间的（{of} 算的排程）"),
            format!("Next work: none with a time in the plan (plan of {of})"),
        ),
        Some(next) if next <= plan.evaluated_at_unix_ms && paused => Said::new(
            format!("下一件活：已到点，但暂停着，不一定马上跑（{of} 算的排程）"),
            format!("Next work: due, but it is paused, so it may not run now (plan of {of})"),
        ),
        Some(next) if next <= plan.evaluated_at_unix_ms => Said::new(
            format!("下一件活：已到点（{of} 算的排程）"),
            format!("Next work: due now (plan of {of})"),
        ),
        Some(next) => {
            let at = (say.time)(next);
            Said::new(format!("下一件活：{at}（{of} 算的排程）"), format!("Next work: {at} (plan of {of})"))
        }
    }
}

/// The member the application's device rests on, and the move to it held back.
pub fn device_line(device: &DeviceRest, say: &Say<'_>) -> Said {
    let alias = &device.rests_on;
    let (zh, en) = (format!("这台设备空闲时停在「{alias}」"), format!("This device rests on “{alias}”"));
    match device.held {
        None => Said::new(zh, en),
        Some(MoveHeld { failures, until_unix_ms: Some(until) }) => {
            let until = (say.time)(until);
            Said::new(
                format!("{zh}；切过去连续失败 {failures} 次，{until} 前不再切"),
                format!("{en}; moving to it failed {failures} time(s) in a row, not tried again before {until}"),
            )
        }
        Some(MoveHeld { failures, until_unix_ms: None }) => Said::new(
            format!("{zh}；切过去连续失败 {failures} 次，这段空闲不再切，等设备下次有活"),
            format!("{en}; moving to it failed {failures} time(s) in a row, given up until the device's next work"),
        ),
    }
}

/// A device of several that the Runtime tells to rest on no member.
pub fn no_device_line() -> Said {
    Said::new("Runtime 这会儿没让这台设备停在哪个应用上", "The Runtime directs this device to no app right now")
}

/// What a status whose idle check was busy says: nothing of the application; `kept` when the lines
/// shown are the last ones read.
pub fn busy_note(kept: bool) -> Said {
    if kept {
        Said::new(
            "这一轮空闲检查正忙，没读到待机状态；上面是上次读到的，下一轮再读",
            "The idle check was busy this round, so the standby state was not read; shown above is the last one read, read again next round",
        )
    } else {
        Said::new(
            "这一轮空闲检查正忙，没读到待机状态，下一轮再读",
            "The idle check was busy this round, so the standby state was not read; it is read again next round",
        )
    }
}

/// An application's standby in lines: whether it rests and on what, the standby package set aside
/// and until when, and the next work. The member its device rests on is [`device_line`]'s.
pub fn lines(standby: &Standby, beside: Beside, say: &Say<'_>) -> Vec<Said> {
    let mut said = vec![rest_line(&standby.rest, standby.set_aside.is_some(), beside, say)];
    said.extend(standby.set_aside.iter().map(|aside| set_aside_line(aside, say)));
    said.extend(standby.plan.iter().map(|plan| plan_line(plan, beside.paused, say)));
    said
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::Instant;

    use actingcommand_contract::{
        InstanceId, OwnerEpoch, RuntimeInstanceStatus, StandbyUnread,
    };
    use acui_host::Lang;
    use serde_json::json;

    use super::*;

    fn at_ms(ms: u64) -> String {
        format!("t{ms}")
    }

    fn by_id(id: &str) -> String {
        id.to_owned()
    }

    fn both(told: &[Said]) -> (Vec<&str>, Vec<&str>) {
        (
            told.iter().map(|said| said.in_lang(Lang::Zh)).collect(),
            told.iter().map(|said| said.in_lang(Lang::En)).collect(),
        )
    }

    /// The nine wire forms of the contract's own gate (Runtime 7cc0893a
    /// `crates/actingcommand-contract/src/runtime/gate_526_standby_read.rs`, `sr_c2`), each with its
    /// lines in both languages.
    #[test]
    fn the_contract_samples_read_as_their_lines_in_both_languages() {
        let say = Say { time: &at_ms, package: &by_id };
        let cases: [(serde_json::Value, &[&str], &[&str]); 9] = [
            (
                json!({"rest": {"state": "not_resting"}}),
                &["待机：现在没在歇"],
                &["Standby: not resting now"],
            ),
            (
                json!({"rest": {"state": "moving"}}),
                &["待机：正把设备切到这个应用，切好就歇"],
                &["Standby: moving the device to this app, to rest on it next"],
            ),
            (
                json!({"rest": {"state": "resting", "place": {"kind": "return_home"}}}),
                &["待机：正在去主界面歇着"],
                &["Standby: on its way to rest on the home screen"],
            ),
            (
                json!({"rest": {"state": "resting", "place": {"kind": "standby", "package_id": "neutral.standby"}}}),
                &["待机：正在去待机包「neutral.standby」的最后一屏歇着"],
                &["Standby: on its way to rest on the last screen of the standby package “neutral.standby”"],
            ),
            (
                json!({
                    "rest": {"state": "rested", "place": {"kind": "standby", "package_id": "neutral.standby"}},
                    "plan": {"evaluated_at_unix_ms": 1_000, "next_work_unix_ms": 9_000},
                }),
                &[
                    "待机：歇在待机包「neutral.standby」的最后一屏（Runtime 记下的位置，没有去看设备）",
                    "下一件活：t9000（t1000 算的排程）",
                ],
                &[
                    "Standby: resting on the last screen of the standby package “neutral.standby” (where the Runtime left it; the device is not looked at)",
                    "Next work: t9000 (plan of t1000)",
                ],
            ),
            (
                json!({"rest": {"state": "missed"}}),
                &["待机：这段空闲没歇成，下次有活之前不再试"],
                &["Standby: this idle stretch's rest did not get there; none is tried before the next work"],
            ),
            (
                json!({
                    "rest": {"state": "rested", "place": {"kind": "return_home"}},
                    "set_aside": {"package_id": "neutral.standby", "failures": 2, "until_unix_ms": 5_000},
                    "plan": {"evaluated_at_unix_ms": 1_000},
                }),
                &[
                    "待机：歇在主界面（Runtime 记下的位置，没有去看设备）",
                    "待机包「neutral.standby」连续 2 次没歇成，搁置到 t5000；这期间回主界面歇",
                    "下一件活：排程里没有定了时间的（t1000 算的排程）",
                ],
                &[
                    "Standby: resting on the home screen (where the Runtime left it; the device is not looked at)",
                    "The standby package “neutral.standby” is set aside until t5000 after 2 incomplete rest(s) in a row; until then it rests on the home screen",
                    "Next work: none with a time in the plan (plan of t1000)",
                ],
            ),
            (
                json!({
                    "rest": {"state": "not_resting"},
                    "device": {"rests_on": "node.b", "set_aside": {"failures": 1, "until_unix_ms": 7_000}},
                }),
                &["待机：现在没在歇", "这台设备空闲时停在「node.b」；切过去连续失败 1 次，t7000 前不再切"],
                &[
                    "Standby: not resting now",
                    "This device rests on “node.b”; moving to it failed 1 time(s) in a row, not tried again before t7000",
                ],
            ),
            (
                json!({"rest": {"state": "not_resting"}, "device": {"rests_on": "node.b", "set_aside": {"failures": 3}}}),
                &["待机：现在没在歇", "这台设备空闲时停在「node.b」；切过去连续失败 3 次，这段空闲不再切，等设备下次有活"],
                &[
                    "Standby: not resting now",
                    "This device rests on “node.b”; moving to it failed 3 time(s) in a row, given up until the device's next work",
                ],
            ),
        ];
        for (wire, zh, en) in cases {
            let read: InstanceStandby = serde_json::from_value(wire.clone()).expect("a contract sample");
            let standby = Standby::of(&read);
            let mut shown = lines(&standby, Beside::default(), &say);
            shown.extend(standby.device.iter().map(|device| device_line(device, &say)));
            let (shown_zh, shown_en) = both(&shown);
            assert_eq!(shown_zh, zh, "{wire}");
            assert_eq!(shown_en, en, "{wire}");
        }
    }

    #[test]
    fn rested_is_not_said_beside_work_a_pause_or_an_emulator_off_and_due_work_may_be_held() {
        let say = Say { time: &at_ms, package: &by_id };
        let rested = Rest::Rested(Place::Home);
        for (beside, zh, en) in [
            (Beside { busy: true, ..Beside::default() }, "待机：它正在忙，这时不说它歇没歇着", "Standby: not said while it is busy"),
            (Beside { paused: true, ..Beside::default() }, "待机：它暂停着，这时不说它歇没歇着", "Standby: not said while it is paused"),
            (
                Beside { emulator_off: true, ..Beside::default() },
                "待机：模拟器没开，这时不说它歇没歇着",
                "Standby: not said while its emulator is off",
            ),
        ] {
            let said = rest_line(&rested, false, beside, &say);
            assert_eq!((said.in_lang(Lang::Zh), said.in_lang(Lang::En)), (zh, en));
            // Only `rested` is held back: a rest under way is said as it is.
            let resting = rest_line(&Rest::Resting(Place::Home), false, beside, &say);
            assert_eq!(resting.in_lang(Lang::En), "Standby: on its way to rest on the home screen");
        }
        let missed = rest_line(&Rest::Missed, true, Beside::default(), &say);
        assert_eq!(missed.in_lang(Lang::Zh), "待机：这段空闲没歇成；待机包搁置期过后可能再试，否则下次有活之前不再试");
        assert_eq!(
            missed.in_lang(Lang::En),
            "Standby: this idle stretch's rest did not get there; it may try again once the standby package is no longer set aside, and otherwise not before the next work"
        );
        // Work due gives the evaluation's own time; under a pause it may not run.
        let due = Plan { evaluated_at_unix_ms: 4_000, next_work_unix_ms: Some(4_000) };
        let said = plan_line(&due, false, &say);
        assert_eq!((said.in_lang(Lang::Zh), said.in_lang(Lang::En)), ("下一件活：已到点（t4000 算的排程）", "Next work: due now (plan of t4000)"));
        let said = plan_line(&due, true, &say);
        assert_eq!(said.in_lang(Lang::Zh), "下一件活：已到点，但暂停着，不一定马上跑（t4000 算的排程）");
        assert_eq!(said.in_lang(Lang::En), "Next work: due, but it is paused, so it may not run now (plan of t4000)");
        let titled = |id: &str| format!("{id} (title)");
        let say = Say { time: &at_ms, package: &titled };
        let said = rest_line(&Rest::Resting(Place::Package("p".into())), false, Beside::default(), &say);
        assert_eq!(said.in_lang(Lang::Zh), "待机：正在去待机包「p (title)」的最后一屏歇着");
    }

    fn owner(n: u64) -> OwnerEpoch {
        serde_json::from_value(json!(format!("epoch_{n:032x}"))).expect("owner epoch")
    }

    fn instance(n: u64) -> InstanceId {
        serde_json::from_value(json!(format!("instance_{n:032x}"))).expect("instance id")
    }

    fn status(epoch: u64) -> RuntimeControlPlaneStatus {
        let row = |alias: &str, n: u64| {
            RuntimeInstanceStatus::new(alias, instance(n), false, 0, false, false, false).expect("instance status")
        };
        RuntimeControlPlaneStatus::new(owner(epoch), vec![row("app-a", 1), row("app-b", 2)]).expect("a status")
    }

    fn snapshot(answered: &RuntimeControlPlaneStatus, asked: bool) -> super::super::LiveSnapshot {
        super::super::live_snapshot(1, "epoch".into(), answered, Instant::now(), None, asked)
    }

    #[test]
    fn a_busy_idle_check_keeps_what_was_shown_and_never_reads_as_not_resting() {
        let standby = |wire| serde_json::from_value::<InstanceStandby>(wire).expect("a contract sample");
        let read = status(1).with_standby(BTreeMap::from([
            (instance(1), standby(json!({"rest": {"state": "rested", "place": {"kind": "return_home"}}}))),
            (instance(2), standby(json!({"rest": {"state": "missed"}}))),
        ]));
        let first = snapshot(&read, true);
        assert_eq!(first.standby, StandbyAnswer::Read);
        assert_eq!(first.instances[0].standby.as_ref().map(|s| &s.rest), Some(&Rest::Rested(Place::Home)));
        assert_eq!(first.instances[1].standby.as_ref().map(|s| &s.rest), Some(&Rest::Missed));

        // The contract's unread answer: no row has it, and the status says why once.
        let unread = status(1).with_standby_unread(StandbyUnread::IdleCheckBusy);
        let mut wire = serde_json::to_value(status(1)).expect("a status");
        wire["standby_unread"] = json!("idle_check_busy");
        assert_eq!(serde_json::from_value::<RuntimeControlPlaneStatus>(wire).expect("read back"), unread);
        let mut second = snapshot(&unread, true);
        assert_eq!(second.standby, StandbyAnswer::Busy);
        assert!(second.instances.iter().all(|row| row.standby.is_none()));
        carry(second.standby, true, &first.instances, &mut second.instances);
        let kept: Vec<_> = second.instances.iter().map(|row| row.standby.clone()).collect();
        let was: Vec<_> = first.instances.iter().map(|row| row.standby.clone()).collect();
        assert_eq!(kept, was);
        let note = busy_note(true);
        assert_eq!(note.in_lang(Lang::Zh), "这一轮空闲检查正忙，没读到待机状态；上面是上次读到的，下一轮再读");
        assert_eq!(
            note.in_lang(Lang::En),
            "The idle check was busy this round, so the standby state was not read; shown above is the last one read, read again next round"
        );
        for said in [busy_note(true), busy_note(false)] {
            assert!(!said.zh.contains("没在歇") && !said.en.contains("not resting"), "{said}");
        }

        // Another Runtime's rows keep nothing, and neither does a status that read them or did not ask.
        let mut other = snapshot(&unread, true);
        carry(other.standby, false, &first.instances, &mut other.instances);
        assert!(other.instances.iter().all(|row| row.standby.is_none()));
        let mut plain = snapshot(&status(1), false);
        assert_eq!(plain.standby, StandbyAnswer::NotAsked);
        carry(plain.standby, true, &first.instances, &mut plain.instances);
        assert!(plain.instances.iter().all(|row| row.standby.is_none()));
        assert_eq!(answer(&unread, false), StandbyAnswer::NotAsked);
    }

    #[test]
    fn a_device_told_nothing_says_so_and_a_busy_check_with_nothing_kept_says_only_that() {
        let said = no_device_line();
        assert_eq!(said.in_lang(Lang::Zh), "Runtime 这会儿没让这台设备停在哪个应用上");
        assert_eq!(said.in_lang(Lang::En), "The Runtime directs this device to no app right now");
        let said = busy_note(false);
        assert_eq!(said.in_lang(Lang::Zh), "这一轮空闲检查正忙，没读到待机状态，下一轮再读");
        assert_eq!(
            said.in_lang(Lang::En),
            "The idle check was busy this round, so the standby state was not read; it is read again next round"
        );
    }
}
