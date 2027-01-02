// SPDX-License-Identifier: GPL-3.0-only
//! What the panel "add an instance" offers to do after an add, and when it can be pressed (Workflow
//! #492 slice E3): pure decisions on what the console holds ([`Recovery`]), for the two runs of
//! `add_instance`, `run_finish` and `run_release`. A press of either changes the installation, so
//! what makes a button show, and what lets it be pressed, is held by the tests here.
//!
//! One thing is offered at a time ([`Recovery::offered`]): the operation stopped half-way finished
//! first, since the Lab refuses to release a hold beside one, else the other applications released.
//! A fresh read alone is enough to offer either, whoever pressed before and whether this console
//! ran since: an operation of the panel's own it finds unfinished (`add_instance::panel_runs`: an
//! add, or a release of an add's hold), or an add's hold it finds left. It can be pressed only on
//! the newest read, with nothing out and nothing pressed since ([`Recovery::ready`]).
//!
//! Beside them, slice E4: "Hold to Undo This Add", `add_instance::run_remove` of the application
//! the last add of this console wrote into the configuration, which the console itself keeps; when
//! it can be held is [`Recovery::undo_ready`].

use std::path::PathBuf;

use crate::add_instance::{panel_runs, same_runtime, stopped_add, HotOnly, LabLook, LeftAdd, Panel, Pending, Release, RuntimeNow};

/// What the console holds of the panel as it decides.
#[derive(Debug, Clone, Copy)]
pub struct Recovery<'a> {
    /// An add, a release or a finish is out.
    pub running: bool,
    /// A read is out.
    pub reading: bool,
    /// One of the panel's buttons was pressed since the newest read came.
    pub stale: bool,
    /// The newest read; `None` when none came, or it failed.
    pub read: Option<&'a Panel>,
    /// The hold that the last add said stays, or that a release was pressed for.
    pub hold: Option<&'a Release>,
    /// The operation that a run of this console answered interrupted, or that a finish was pressed
    /// for.
    pub interrupted: Option<&'a str>,
}

/// What is left to do after an add, as its button sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// The other applications released from this hold (`add_instance::run_release`).
    Release(Release),
    /// This operation, stopped half-way, finished (`add_instance::run_finish`).
    Finish(String),
}

/// Why what is offered cannot be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoverOff {
    /// An add, a release or a finish is out: the panel says what it does.
    Running,
    Reading,
    /// This console starts the Runtime, or unlocks it.
    Starting,
    /// The Runtime that runs is not this installation's.
    OtherRoot,
    /// A release with the Runtime not running.
    Stopped,
    /// A release with a Runtime that does not answer.
    Silent,
    /// One of the panel's buttons was pressed since the newest read came.
    Stale,
    /// The newest read failed.
    Unread,
    /// A release, and the Runtime did not answer yet at the newest read.
    Changed,
    /// The newest read could not tell what is left.
    Untold,
    /// The undo, and the newest read found an installer operation not wrapped up, or one that may
    /// still run: the Lab removes nothing beside one.
    Unfinished,
    /// The undo, and the newest read's configuration no longer has the application.
    Gone,
    /// The undo, and the newest read's Lab does not list `--hot-only` on `instance remove`: the
    /// console undoes an add only by the removal that never restarts the Runtime and names no way
    /// that does (Runtime 70ec0553 `contracts/lab-operations.json:4311-4317`).
    NotHotOnly,
}

impl<'a> Recovery<'a> {
    /// What the panel offers to do after an add, if anything.
    pub fn offered(&self) -> Option<Act> {
        let finish = self.finish_offer().map(Act::Finish);
        finish.or_else(|| self.release_offer().map(Act::Release))
    }

    /// The newest read, when it came and nothing was pressed since.
    fn fresh(&self) -> Option<&'a Panel> {
        self.read.filter(|_| !self.stale)
    }

    /// The operation to finish: the add the newest read found interrupted; else what that read finds
    /// stopped half-way, or ended and not wrapped up, which the Lab's `op resume` does, when it is an
    /// operation of the panel's own (`panel_runs`: an add, or a release of an add's hold, whoever ran
    /// it and whether this console was opened again since; `read_left` names no add left beside an
    /// unfinished release, and the Lab releases nothing beside one, so it is offered by the read
    /// alone) or the one a run here answered interrupted. One that runs or may run is not offered.
    /// With something pressed since that read, or a read that cannot tell, the one a run here
    /// answered interrupted.
    fn finish_offer(&self) -> Option<String> {
        let known = self.interrupted.map(str::to_owned);
        let Some(panel) = self.fresh() else {
            return known;
        };
        if let Ok(Some(LeftAdd::Interrupted { operation_id, .. })) = &panel.left {
            return Some(operation_id.clone());
        }
        match &panel.pending {
            Ok(Pending::StoppedHalfway { operation, journal } | Pending::Ended { operation, journal }) => {
                if panel_runs(operation, journal) {
                    return Some(operation.operation_id.clone());
                }
                known.filter(|id| *id == operation.operation_id)
            }
            Ok(Pending::None | Pending::Running { .. } | Pending::MaybeRunning { .. } | Pending::Changing) => None,
            Err(_) => known,
        }
    }

    /// The hold to release: the one the newest read found, shown by the Runtime or, with the Runtime
    /// stopped, left by the add's journal; its new application, when the read names none, as the add
    /// that just ended named it. With something pressed since that read, or a read that cannot tell
    /// (it failed, or the Runtime did not answer), the one the add that just ended said stays.
    fn release_offer(&self) -> Option<Release> {
        let known = self.hold.cloned();
        let Some(panel) = self.fresh() else {
            return known;
        };
        let mut release = match &panel.left {
            Ok(Some(LeftAdd::FailedStopped { journal, .. })) => {
                // `read_left` names it only once the journal reads so.
                let reason = stopped_add(journal).ok().flatten()?.hold?;
                Release { reason, new_alias: None }
            }
            Ok(Some(left)) => left.release()?,
            Ok(None) if matches!(panel.runtime, RuntimeNow::Online(_)) => return None,
            Ok(None) | Err(_) => return known,
        };
        if release.new_alias.is_none() {
            release.new_alias =
                known.filter(|known| known.reason == release.reason).and_then(|known| known.new_alias);
        }
        Some(release)
    }

    /// Whether `act` can be pressed now, with the Runtime as `runtime` says, and the root's Lab that
    /// runs it: on the newest read, with no read and no run out and nothing pressed since, what is
    /// left told by that read; a release only while the Runtime answers and answered at that read. A
    /// finish may run with the Runtime stopped: the Lab decides by the operation, which may have
    /// stopped it.
    pub fn ready(&self, act: &Act, runtime: &RuntimeNow) -> Result<PathBuf, RecoverOff> {
        if self.running {
            return Err(RecoverOff::Running);
        }
        if self.reading {
            return Err(RecoverOff::Reading);
        }
        match (runtime, act) {
            (RuntimeNow::Starting, _) => return Err(RecoverOff::Starting),
            (RuntimeNow::NotThisRoot, _) => return Err(RecoverOff::OtherRoot),
            (RuntimeNow::Online(_), _) | (_, Act::Finish(_)) => {}
            (RuntimeNow::Stopped, Act::Release(_)) => return Err(RecoverOff::Stopped),
            (
                RuntimeNow::Unknown | RuntimeNow::NoAnswer | RuntimeNow::Trouble | RuntimeNow::ThreadFailed,
                Act::Release(_),
            ) => return Err(RecoverOff::Silent),
        }
        if self.stale {
            return Err(RecoverOff::Stale);
        }
        let Some(panel) = self.read else {
            return Err(RecoverOff::Unread);
        };
        let told = match act {
            Act::Release(_) if !matches!(panel.runtime, RuntimeNow::Online(_)) => {
                return Err(RecoverOff::Changed);
            }
            Act::Release(_) => panel.left.is_ok(),
            Act::Finish(_) => panel.pending.is_ok(),
        };
        match panel.lab.program() {
            Some(program) if told => Ok(program.to_path_buf()),
            _ => Err(RecoverOff::Untold),
        }
    }

    /// Whether "Hold to Undo This Add" of `alias` can be held now, with the Runtime as `runtime`
    /// says, and the root's Lab that runs it. As a release: on the newest read, with no read and no
    /// run out and nothing pressed since, and only while the Runtime answers, as the same owner that
    /// read found (`add_instance::same_runtime`: its pid and owner epoch, which `--hot-only` pins
    /// too), since the Lab removes an application only from a running Runtime and without a restart.
    /// And that read must show the configuration still having `alias` (once removed, or once a
    /// removal interrupted swapped the file, there is nothing left to undo), no installer operation
    /// not wrapped up or under way (the Lab refuses beside one), and a Lab that lists `--hot-only` on
    /// `instance remove`. A read that could not tell any of it, or did not find the root's Lab, lets
    /// nothing be held.
    pub fn undo_ready(&self, alias: &str, runtime: &RuntimeNow) -> Result<PathBuf, RecoverOff> {
        if self.running {
            return Err(RecoverOff::Running);
        }
        if self.reading {
            return Err(RecoverOff::Reading);
        }
        match runtime {
            RuntimeNow::Online(_) => {}
            RuntimeNow::Starting => return Err(RecoverOff::Starting),
            RuntimeNow::NotThisRoot => return Err(RecoverOff::OtherRoot),
            RuntimeNow::Stopped => return Err(RecoverOff::Stopped),
            RuntimeNow::Unknown | RuntimeNow::NoAnswer | RuntimeNow::Trouble | RuntimeNow::ThreadFailed => {
                return Err(RecoverOff::Silent)
            }
        }
        if self.stale {
            return Err(RecoverOff::Stale);
        }
        let Some(panel) = self.read else {
            return Err(RecoverOff::Unread);
        };
        if !same_runtime(&panel.runtime, runtime) {
            return Err(RecoverOff::Changed);
        }
        let config = panel.config.as_ref().map_err(|_| RecoverOff::Untold)?;
        if !config.taken.contains(alias) {
            return Err(RecoverOff::Gone);
        }
        match &panel.pending {
            Ok(Pending::None) => {}
            Ok(_) => return Err(RecoverOff::Unfinished),
            Err(_) => return Err(RecoverOff::Untold),
        }
        let LabLook::Found(found) = &panel.lab else {
            return Err(RecoverOff::Untold);
        };
        match &found.hot_only {
            Ok(HotOnly { remove: true, .. }) => Ok(found.program.clone()),
            Ok(HotOnly { remove: false, .. }) => Err(RecoverOff::NotHotOnly),
            Err(_) => Err(RecoverOff::Untold),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::add_instance::{LabFound, Online, Operation, RootConfig, Said, SeenPause};
    use serde_json::{json, Value};

    const HOLD: &str = "lab-instance-5";
    const PROGRAM: &str = "tools/actinglab.exe";

    fn untold() -> Said {
        Said::new("没读到", "not read")
    }

    /// The Runtime answering as the owner of `epoch`.
    fn online_as(epoch: &str) -> RuntimeNow {
        RuntimeNow::Online(Online {
            pid: 7,
            epoch: epoch.to_owned(),
            idle_action: Ok("none".to_owned()),
            pauses: Ok(vec![SeenPause { alias: Some("beta".to_owned()), reason: HOLD.to_owned() }]),
        })
    }

    fn online() -> RuntimeNow {
        online_as("epoch-1")
    }

    /// Every state in which the Runtime is there for all the console knows, and does not answer.
    fn silent() -> [RuntimeNow; 4] {
        [RuntimeNow::Unknown, RuntimeNow::NoAnswer, RuntimeNow::Trouble, RuntimeNow::ThreadFailed]
    }

    /// A read that found the Runtime as `runtime`, an add left as `left`, and the unfinished
    /// operation as `pending`.
    fn panel(runtime: RuntimeNow, left: Result<Option<LeftAdd>, Said>, pending: Result<Pending, Said>) -> Panel {
        Panel {
            root: PathBuf::from("root"),
            path: None,
            route: None,
            runtime,
            lab: LabLook::Found(LabFound {
                program: PathBuf::from(PROGRAM),
                lacking: Ok(Vec::new()),
                starts_paused: Ok(true),
                hot_only: Ok(HotOnly { add: true, remove: true }),
            }),
            install: Err(untold()),
            activity: Err(untold()),
            pending,
            config: Err(untold()),
            emulators: Err(untold()),
            games: Err(untold()),
            notes: Vec::new(),
            left,
            gates: Vec::new(),
        }
    }

    fn operation(id: &str) -> Operation {
        Operation { operation_id: id.to_owned(), kind: "config_replace".to_owned(), result: None }
    }

    fn halfway(id: &str) -> Pending {
        Pending::StoppedHalfway { operation: operation(id), journal: Value::Null }
    }

    fn interrupted(id: &str) -> LeftAdd {
        LeftAdd::Interrupted { operation_id: id.to_owned(), journal: Value::Null }
    }

    /// The hold as a running Runtime shows it, with no journal that names the application.
    fn hold_left() -> LeftAdd {
        LeftAdd::HoldLeft { reason: HOLD.to_owned(), add: None, release: None, new_paused: None }
    }

    /// The hold as the journal of an add leaves it with the Runtime stopped: both starts ended, the
    /// former file back in place.
    fn stopped_left() -> LeftAdd {
        let journal = json!({
            "inputs": {"hold": HOLD, "instance_add": {"alias": "alpha-3"}},
            "s0": {"head": 41},
            "steps": [{"kind": "swap_file", "state": "undone"}],
            "rollback": {"reversed_at_unix_ms": 6},
            "result": {"values": {"install_refusal": "runtime_start_failed"}}
        });
        LeftAdd::FailedStopped { operation_id: "op-7".to_owned(), journal }
    }

    fn release(alias: Option<&str>) -> Release {
        Release { reason: HOLD.to_owned(), new_alias: alias.map(str::to_owned) }
    }

    /// The newest read `read`, nothing out, nothing pressed since, nothing known of a run here.
    fn on(read: Option<&Panel>) -> Recovery<'_> {
        Recovery { running: false, reading: false, stale: false, read, hold: None, interrupted: None }
    }

    fn program() -> Result<PathBuf, RecoverOff> {
        Ok(PathBuf::from(PROGRAM))
    }

    #[test]
    fn a_hold_the_runtime_shows_is_offered_and_can_be_released_while_it_answers() {
        let read = panel(online(), Ok(Some(hold_left())), Ok(Pending::None));
        let act = Act::Release(release(None));
        assert_eq!(on(Some(&read)).offered(), Some(act.clone()));
        assert_eq!(on(Some(&read)).ready(&act, &online()), program());

        // The add that just ended names its new application, for the same hold alone.
        let known = release(Some("alpha-3"));
        let named = Recovery { hold: Some(&known), ..on(Some(&read)) };
        assert_eq!(named.offered(), Some(Act::Release(release(Some("alpha-3")))));
        let other = Release { reason: "lab-instance-4".to_owned(), new_alias: Some("alpha-2".to_owned()) };
        let unnamed = Recovery { hold: Some(&other), ..on(Some(&read)) };
        assert_eq!(unnamed.offered(), Some(act));
    }

    #[test]
    fn with_the_runtime_stopped_a_release_waits_for_it_and_a_finish_does_not() {
        let read = panel(RuntimeNow::Stopped, Ok(Some(stopped_left())), Ok(Pending::None));
        let act = Act::Release(release(None));
        assert_eq!(on(Some(&read)).offered(), Some(act.clone()));
        assert_eq!(on(Some(&read)).ready(&act, &RuntimeNow::Stopped), Err(RecoverOff::Stopped));
        // Started since that read: it has to be read again first.
        assert_eq!(on(Some(&read)).ready(&act, &online()), Err(RecoverOff::Changed));

        let read = panel(RuntimeNow::Stopped, Ok(Some(interrupted("op-9"))), Ok(halfway("op-9")));
        let act = Act::Finish("op-9".to_owned());
        assert_eq!(on(Some(&read)).offered(), Some(act.clone()));
        assert_eq!(on(Some(&read)).ready(&act, &RuntimeNow::Stopped), program());
    }

    #[test]
    fn a_runtime_that_does_not_answer_now_or_did_not_at_the_read_lets_nothing_be_released() {
        let act = Act::Release(release(None));
        let read = panel(online(), Ok(Some(hold_left())), Ok(Pending::None));
        for runtime in silent() {
            assert_eq!(on(Some(&read)).ready(&act, &runtime), Err(RecoverOff::Silent), "{runtime:?}");
        }
        // Silent at the read: the hold the last add named is still offered, and not to be pressed
        // even once the Runtime answers.
        let known = release(Some("alpha-3"));
        for runtime in silent() {
            let read = panel(runtime.clone(), Ok(None), Ok(Pending::None));
            let state = Recovery { hold: Some(&known), ..on(Some(&read)) };
            assert_eq!(state.offered(), Some(Act::Release(known.clone())), "{runtime:?}");
            assert_eq!(state.ready(&Act::Release(known.clone()), &online()), Err(RecoverOff::Changed), "{runtime:?}");
        }
    }

    #[test]
    fn a_read_that_finds_nothing_left_offers_nothing_whatever_the_last_add_said() {
        let known = release(Some("alpha-3"));
        let read = panel(online(), Ok(None), Ok(Pending::None));
        let state = Recovery { hold: Some(&known), interrupted: Some("op-9"), ..on(Some(&read)) };
        assert_eq!(state.offered(), None);
        assert_eq!(on(Some(&read)).offered(), None);
        assert_eq!(on(None).offered(), None, "nothing read, nothing known");
    }

    #[test]
    fn nothing_can_be_pressed_after_a_press_until_another_read() {
        let known = release(Some("alpha-3"));
        // The read before the press still shows the hold, and the operation: neither is taken.
        let read = panel(online(), Ok(Some(hold_left())), Ok(Pending::None));
        let state = Recovery { stale: true, hold: Some(&known), ..on(Some(&read)) };
        let act = state.offered().expect("what the press was for");
        assert_eq!(act, Act::Release(known.clone()));
        assert_eq!(state.ready(&act, &online()), Err(RecoverOff::Stale));

        let read = panel(online(), Ok(Some(interrupted("op-9"))), Ok(halfway("op-9")));
        let state = Recovery { stale: true, interrupted: Some("op-9"), ..on(Some(&read)) };
        let act = state.offered().expect("what the press was for");
        assert_eq!(act, Act::Finish("op-9".to_owned()));
        for runtime in [online(), RuntimeNow::Stopped] {
            assert_eq!(state.ready(&act, &runtime), Err(RecoverOff::Stale), "{runtime:?}");
        }
        // Released or finished since: nothing known is left, and the old read offers nothing.
        assert_eq!(Recovery { stale: true, ..on(Some(&read)) }.offered(), None);
    }

    #[test]
    fn a_read_that_failed_leaves_what_the_last_run_said_and_lets_nothing_be_pressed() {
        let known = release(Some("alpha-3"));
        let state = Recovery { hold: Some(&known), ..on(None) };
        assert_eq!(state.offered(), Some(Act::Release(known.clone())));
        assert_eq!(state.ready(&Act::Release(known.clone()), &online()), Err(RecoverOff::Unread));
        let state = Recovery { interrupted: Some("op-9"), ..on(None) };
        let act = Act::Finish("op-9".to_owned());
        assert_eq!(state.offered(), Some(act.clone()));
        assert_eq!(state.ready(&act, &RuntimeNow::Stopped), Err(RecoverOff::Unread));

        // A read that came and could not tell this one thing is no better.
        let read = panel(online(), Err(untold()), Err(untold()));
        let state = Recovery { hold: Some(&known), ..on(Some(&read)) };
        assert_eq!(state.offered(), Some(Act::Release(known.clone())));
        assert_eq!(state.ready(&Act::Release(known.clone()), &online()), Err(RecoverOff::Untold));
        let state = Recovery { interrupted: Some("op-9"), ..on(Some(&read)) };
        assert_eq!(state.offered(), Some(act.clone()));
        assert_eq!(state.ready(&act, &online()), Err(RecoverOff::Untold));
        // Nor is one that did not find the root's Lab.
        let mut read = panel(online(), Ok(Some(hold_left())), Ok(Pending::None));
        read.lab = LabLook::Missing(Vec::new());
        assert_eq!(on(Some(&read)).ready(&Act::Release(release(None)), &online()), Err(RecoverOff::Untold));
    }

    #[test]
    fn an_unfinished_operation_is_finished_before_any_hold_is_released() {
        let known = release(Some("alpha-3"));
        // The add itself, found by the read.
        let read = panel(online(), Ok(Some(interrupted("op-9"))), Ok(halfway("op-9")));
        let state = Recovery { hold: Some(&known), ..on(Some(&read)) };
        assert_eq!(state.offered(), Some(Act::Finish("op-9".to_owned())));
        // A release this console ran, interrupted itself, with the hold still shown.
        let read = panel(online(), Ok(Some(hold_left())), Ok(halfway("op-8")));
        let state = Recovery { hold: Some(&known), interrupted: Some("op-8"), ..on(Some(&read)) };
        assert_eq!(state.offered(), Some(Act::Finish("op-8".to_owned())));
        // Both known from the runs here, with no read since.
        let state = Recovery { stale: true, hold: Some(&known), interrupted: Some("op-8"), ..on(Some(&read)) };
        assert_eq!(state.offered(), Some(Act::Finish("op-8".to_owned())));
    }

    #[test]
    fn an_operation_that_runs_or_may_run_or_is_another_is_not_offered_to_be_finished() {
        let running = Pending::Running { operation: operation("op-9"), journal: Value::Null };
        let unsure = Pending::MaybeRunning { operation: operation("op-9"), journal: Value::Null, hosts: vec![8] };
        for pending in [running, unsure, Pending::Changing, Pending::None, halfway("op-10")] {
            let read = panel(online(), Ok(None), Ok(pending.clone()));
            let state = Recovery { interrupted: Some("op-9"), ..on(Some(&read)) };
            assert_eq!(state.offered(), None, "{pending:?}");
        }
        for left in [
            LeftAdd::Running { operation_id: Some("op-9".to_owned()) },
            LeftAdd::Unsure { operation_id: Some("op-9".to_owned()), why: untold() },
        ] {
            let read = panel(online(), Ok(Some(left.clone())), Ok(Pending::Changing));
            assert_eq!(on(Some(&read)).offered(), None, "{left:?}");
        }
        // Ended and only not wrapped up: the Lab's `op resume` does that.
        let ended = Pending::Ended { operation: operation("op-9"), journal: Value::Null };
        let read = panel(online(), Ok(None), Ok(ended));
        let state = Recovery { interrupted: Some("op-9"), ..on(Some(&read)) };
        assert_eq!(state.offered(), Some(Act::Finish("op-9".to_owned())));
    }

    #[test]
    fn nothing_can_be_pressed_while_something_is_out_or_the_runtime_is_not_settled() {
        let held = panel(online(), Ok(Some(hold_left())), Ok(Pending::None));
        let stopped = panel(online(), Ok(Some(interrupted("op-9"))), Ok(halfway("op-9")));
        let cases = [(&held, Act::Release(release(None))), (&stopped, Act::Finish("op-9".to_owned()))];
        for (read, act) in &cases {
            let idle = on(Some(*read));
            assert_eq!(idle.ready(act, &online()), program(), "{act:?}");
            for (state, runtime, off) in [
                (Recovery { running: true, ..idle }, online(), RecoverOff::Running),
                (Recovery { reading: true, ..idle }, online(), RecoverOff::Reading),
                (idle, RuntimeNow::Starting, RecoverOff::Starting),
                (idle, RuntimeNow::NotThisRoot, RecoverOff::OtherRoot),
            ] {
                assert_eq!(state.ready(act, &runtime), Err(off), "{act:?}");
            }
        }
    }

    /// `read` with a configuration that has the aliases `aliases`.
    fn with_config(mut read: Panel, aliases: &[&str]) -> Panel {
        read.config = Ok(RootConfig {
            document: Value::Null,
            taken: aliases.iter().map(|alias| (*alias).to_owned()).collect(),
            bindings: Vec::new(),
            packs_root: None,
            idle_action: Ok("none".to_owned()),
            unfit: None,
        });
        read
    }

    #[test]
    fn the_undo_is_held_only_on_a_fresh_read_with_the_runtime_answering_and_the_application_still_there() {
        const ADDED: &str = "alpha-3";
        let read = with_config(panel(online(), Ok(None), Ok(Pending::None)), &["beta", ADDED]);
        let idle = on(Some(&read));
        assert_eq!(idle.undo_ready(ADDED, &online()), program());
        // Nothing out, nothing pressed since, the Runtime answering now.
        for (state, runtime, off) in [
            (Recovery { running: true, ..idle }, online(), RecoverOff::Running),
            (Recovery { reading: true, ..idle }, online(), RecoverOff::Reading),
            (Recovery { stale: true, ..idle }, online(), RecoverOff::Stale),
            (idle, RuntimeNow::Starting, RecoverOff::Starting),
            (idle, RuntimeNow::NotThisRoot, RecoverOff::OtherRoot),
            (idle, RuntimeNow::Stopped, RecoverOff::Stopped),
        ] {
            assert_eq!(state.undo_ready(ADDED, &runtime), Err(off), "{off:?}");
        }
        for runtime in silent() {
            assert_eq!(idle.undo_ready(ADDED, &runtime), Err(RecoverOff::Silent), "{runtime:?}");
        }

        // Gone from the configuration: removed, or its file swapped by an undo stopped half-way.
        assert_eq!(idle.undo_ready("alpha-4", &online()), Err(RecoverOff::Gone));
        let swapped = with_config(panel(online(), Ok(None), Ok(halfway("op-9"))), &["beta"]);
        assert_eq!(on(Some(&swapped)).undo_ready(ADDED, &online()), Err(RecoverOff::Gone));
        // An operation not wrapped up, under way or that may be: the Lab removes nothing beside one.
        let running = Pending::Running { operation: operation("op-9"), journal: Value::Null };
        let unsure = Pending::MaybeRunning { operation: operation("op-9"), journal: Value::Null, hosts: vec![8] };
        let ended = Pending::Ended { operation: operation("op-9"), journal: Value::Null };
        for pending in [halfway("op-9"), running, unsure, ended, Pending::Changing] {
            let read = with_config(panel(online(), Ok(None), Ok(pending.clone())), &[ADDED]);
            assert_eq!(on(Some(&read)).undo_ready(ADDED, &online()), Err(RecoverOff::Unfinished), "{pending:?}");
        }

        // A read that failed, found the Runtime silent or stopped, could not tell, or found no Lab.
        assert_eq!(on(None).undo_ready(ADDED, &online()), Err(RecoverOff::Unread));
        for runtime in [RuntimeNow::Stopped, RuntimeNow::NoAnswer] {
            let read = with_config(panel(runtime.clone(), Ok(None), Ok(Pending::None)), &[ADDED]);
            assert_eq!(on(Some(&read)).undo_ready(ADDED, &online()), Err(RecoverOff::Changed), "{runtime:?}");
        }
        let unread = panel(online(), Ok(None), Ok(Pending::None));
        assert_eq!(on(Some(&unread)).undo_ready(ADDED, &online()), Err(RecoverOff::Untold), "no configuration read");
        let unread = with_config(panel(online(), Ok(None), Err(untold())), &[ADDED]);
        assert_eq!(on(Some(&unread)).undo_ready(ADDED, &online()), Err(RecoverOff::Untold), "no op status read");
        let mut lost = with_config(panel(online(), Ok(None), Ok(Pending::None)), &[ADDED]);
        lost.lab = LabLook::Missing(Vec::new());
        assert_eq!(on(Some(&lost)).undo_ready(ADDED, &online()), Err(RecoverOff::Untold), "no Lab found");
    }

    /// `read` with its Lab's `--hot-only` rows as `hot_only`.
    fn with_hot_only(mut read: Panel, hot_only: Result<HotOnly, Said>) -> Panel {
        if let LabLook::Found(found) = &mut read.lab {
            found.hot_only = hot_only;
        }
        read
    }

    #[test]
    fn the_undo_is_held_only_for_the_owner_that_read_found_and_only_with_hot_only() {
        const ADDED: &str = "alpha-3";
        let read = with_config(panel(online(), Ok(None), Ok(Pending::None)), &[ADDED]);
        assert_eq!(on(Some(&read)).undo_ready(ADDED, &online_as("epoch-1")), program());
        // Restarted since that read, or another process: another owner, read again first.
        assert_eq!(on(Some(&read)).undo_ready(ADDED, &online_as("epoch-2")), Err(RecoverOff::Changed));
        let mut other_pid = online();
        if let RuntimeNow::Online(seen) = &mut other_pid {
            seen.pid = 8;
        }
        assert_eq!(on(Some(&read)).undo_ready(ADDED, &other_pid), Err(RecoverOff::Changed));
        // A Lab whose instance remove takes no `--hot-only`: no undo from here.
        for rows in [HotOnly { add: true, remove: false }, HotOnly { add: false, remove: false }] {
            let old = with_hot_only(read.clone(), Ok(rows));
            assert_eq!(on(Some(&old)).undo_ready(ADDED, &online()), Err(RecoverOff::NotHotOnly), "{rows:?}");
        }
        // Its rows not read: not known.
        let unread = with_hot_only(read.clone(), Err(untold()));
        assert_eq!(on(Some(&unread)).undo_ready(ADDED, &online()), Err(RecoverOff::Untold));
        // The add's own switch is not asked of the undo.
        let remove_only = with_hot_only(read, Ok(HotOnly { add: false, remove: true }));
        assert_eq!(on(Some(&remove_only)).undo_ready(ADDED, &online()), program());
    }

    /// `release-hold <reason>` as the Lab journals it (Runtime 8be4a82e
    /// `crates/lab-rescue/src/install/deploy.rs:3052-3074`): its own operation, the hold its input,
    /// its one step begun and not ended.
    fn release_journal(reason: &str) -> Value {
        json!({
            "kind": "release_hold",
            "inputs": {"hold": reason},
            "steps": [{"n": 1, "kind": "release_hold", "state": "started", "evidence": null}],
            "undo": null,
            "finished_at_unix_ms": null
        })
    }

    fn release_operation(id: &str) -> Operation {
        Operation { operation_id: id.to_owned(), kind: "release_hold".to_owned(), result: None }
    }

    #[test]
    fn a_fresh_read_alone_offers_to_finish_a_release_left_unfinished_whoever_pressed_it() {
        // The console that pressed "Release the Other Applications" is gone, or never was this one:
        // nothing is known of a run here. The read finds the release stopped half-way (or ended and
        // not wrapped up) and the Runtime still showing the hold, which `read_left` does not name
        // beside an unfinished operation that is no add.
        let act = Act::Finish("op-8".to_owned());
        for pending in [
            Pending::StoppedHalfway { operation: release_operation("op-8"), journal: release_journal(HOLD) },
            Pending::Ended { operation: release_operation("op-8"), journal: release_journal(HOLD) },
        ] {
            let read = panel(online(), Ok(None), Ok(pending.clone()));
            assert_eq!(on(Some(&read)).offered(), Some(act.clone()), "{pending:?}");
            assert_eq!(on(Some(&read)).ready(&act, &online()), program(), "{pending:?}");
            // Finished before any release: a hold the console still remembers waits behind it.
            let known = release(Some("alpha-3"));
            assert_eq!(Recovery { hold: Some(&known), ..on(Some(&read)) }.offered(), Some(act.clone()), "{pending:?}");
            // Pressed since that read: nothing known here, nothing offered until another read.
            assert_eq!(Recovery { stale: true, ..on(Some(&read)) }.offered(), None, "{pending:?}");
        }
        // With the Runtime stopped too: the Lab decides by the operation.
        let stopped = Pending::StoppedHalfway { operation: release_operation("op-8"), journal: release_journal(HOLD) };
        let read = panel(RuntimeNow::Stopped, Ok(None), Ok(stopped));
        assert_eq!(on(Some(&read)).offered(), Some(act.clone()));
        assert_eq!(on(Some(&read)).ready(&act, &RuntimeNow::Stopped), program());
        // Once it is finished, a hold the read still shows is offered to be released, by the read
        // alone as well.
        let read = panel(online(), Ok(Some(hold_left())), Ok(Pending::None));
        assert_eq!(on(Some(&read)).offered(), Some(Act::Release(release(None))));

        // An add's operation ended and not wrapped up is the panel's own too.
        let add = json!({"kind": "config_replace", "inputs": {"hold": HOLD, "instance_add": {"alias": "alpha-3"}}});
        let read = panel(online(), Ok(None), Ok(Pending::Ended { operation: operation("op-9"), journal: add }));
        assert_eq!(on(Some(&read)).offered(), Some(Act::Finish("op-9".to_owned())));
        // So is an undo of an add stopped half-way ("Hold to Undo This Add", an `instance remove`).
        let removal = json!({"kind": "config_replace", "inputs": {"hold": "instance.removing", "instance_remove": {"alias": "alpha-3"}}});
        let read = panel(online(), Ok(None), Ok(Pending::StoppedHalfway { operation: operation("op-10"), journal: removal }));
        assert_eq!(on(Some(&read)).offered(), Some(Act::Finish("op-10".to_owned())));

        // Not the panel's, or not settled: another hold's release, an operation of another kind, one
        // whose journal does not read, and a release that runs or may run.
        let update = Operation { operation_id: "op-8".to_owned(), kind: "update".to_owned(), result: None };
        for pending in [
            Pending::StoppedHalfway { operation: release_operation("op-8"), journal: release_journal("lab-deploy-5") },
            Pending::StoppedHalfway { operation: update, journal: release_journal(HOLD) },
            Pending::StoppedHalfway { operation: release_operation("op-8"), journal: json!({"kind": "release_hold"}) },
            Pending::Running { operation: release_operation("op-8"), journal: release_journal(HOLD) },
            Pending::MaybeRunning { operation: release_operation("op-8"), journal: release_journal(HOLD), hosts: vec![8] },
        ] {
            let read = panel(online(), Ok(None), Ok(pending.clone()));
            assert_eq!(on(Some(&read)).offered(), None, "{pending:?}");
        }
    }
}
