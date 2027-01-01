// SPDX-License-Identifier: GPL-3.0-only
//! The settings page's rows of the Runtime's settings: which show, in which group, and how
//! each is changed, as a pure function of what the reads left; and which words of the table
//! each part takes. `paint` puts them together and into the window.
//!
//! Which settings show, and in which group, is the Runtime's own (its tiers of the keys,
//! read in `acui-source`): this page keeps no list of keys. A key the words here have no
//! name for still shows, as an unnamed setting, and its name goes to the log. A key the
//! Runtime has no value of, which a key without a default has while the file does not name
//! it, shows as unset rather than not at all.
//!
//! Only an answer of the Runtime online counts: while none comes, none of its settings
//! shows, since an older read would pose as the present.
//!
//! Two settings are changed here. The quiet times of every account (UI-3e1-c), the one the
//! Runtime tiers everyday first, are no row but an editor heading that group, the same one as an
//! account's own quiet times have on its rules panel (`actions::host_quiet_view`): each time with
//! "delete", the form of one to add, "delete all" and "back to the file's setting". And how many
//! days an evidence frame nobody confirmed reading is kept, the one the Runtime tiers advanced and
//! takes while it runs: its row is a field and "save" (`actions::evidence_view`), in its place
//! among the others. Every other row says how its value is changed: in the configuration file
//! with a restart, by the installer, on the main page's rules panel of its account (UI-3e1-b: an
//! account's own quiet times and idle action, how long it has no task before that rests it at home,
//! while it does, whether the Runtime starts and watches the emulator of one bound by discovery,
//! and, while the Runtime declares the Lab's rows, the package it rests by, Workflow #526
//! standby), or not on this page for now. Each device's backends are changed in its group, below
//! the rows.
//!
//! Since Runtime 0.12.197 (`actingd-config` 76) a third group, the tier `developer`, shows only
//! while the developer declaration is made (`Ui::developer_switches_shown`); otherwise it is hidden
//! and its settings keep their values. Its keys are the adb gate's: the adb server's port, which
//! only the file changes at the next start, a line as any other; the gate's mode and its list of
//! programs let through, which the Runtime takes while it runs, each an editor in its row's place
//! (`GateView`, `actions::gate_mode_edit`, `actions::gate_allow_edit`), the list's entries added
//! from the gate's own rows of the programs it turned away. Beside them, how the gate stands and
//! whom it turned away, read from the runtime fact `provider.adb_gate`
//! (`acui_source::workbench::adb_gate`). The warning of a program it turned away is the ledger
//! window's, and for everyone.
//!
//! And what the start report of this owner epoch says of the settings changed while a Runtime
//! ran: which this start did not restore, and which it kept over a default that changed.
//!
//! And, under the Runtime, whether it is started again when it is gone without a formal close,
//! as the last run of `watchdog status` has it (`tools`): only shown, since registering the
//! task is an installation's step and no setting of the Runtime.
//!
//! And first, a table of the instances (#524 509m, Workflow #509 3.5): a row for each instance
//! the newest `Status` lists, in its order, a device that serves several applications as a line
//! of its own with them under it, as the left rail has them (`acui_source::workbench::matrix`).
//! A row has the instance's quiet times, whether the Runtime starts and watches its emulator, and
//! what it does when idle, each where the rows of its group were; and its touch and capture
//! backends where the snapshot names them (HS-U), each in a box of the backends that kind of
//! device has, with where its value comes from, and the device's newest self-check by the
//! entries its touch backend opens. A fixture names no backend, nor does a Runtime before
//! 0.12.39: those two cells are empty then, and that is no error. How the backends are changed
//! is `actions::backend_edit`'s, as before; the other cells are changed where they were. Whether
//! the emulator runs is the device's: said on the device's line, or the instance's own row.

use std::time::Duration;

use acui_source::workbench::backends::{
    switch_wait, CaptureBackend, CheckStatus, EntryCheck, InEffect, InstanceBackends, Through,
    TouchBackend, CLAIM_WAIT,
};
use acui_source::workbench::adb_gate::{GateMode, GateRead};
use acui_source::workbench::groups::Place;
use acui_source::workbench::matrix::{self, InstanceSettings, Reading};
use acui_source::workbench::rest_gap::{gap_shown, GapShown};
use acui_source::workbench::{
    ConfigRead, InstanceLive, ReportedName, ReportedSetting, SettingName, SettingRow,
    SettingSource, SettingTier, ShownValue, StartRead, UnreadRow, IDLE_AUTO, IDLE_CLOSE_APP,
    IDLE_NONE, IDLE_RETURN_HOME, IDLE_STOP_EMULATOR, PRIORITY_LOW, PRIORITY_NORMAL,
};

use super::actions::{
    self, Actions, BackendEdit, EvidenceView, GateAllowEdit, GateModeEdit, GateOffer, HostQuiet,
};
use super::model::{DeviceBusy, Link};
use super::tools::{LastShutdown, TaskState, ToolFailure, WatchdogRead};
use crate::install::ToolIssue;
use crate::strings::{fill, Labels};

/// The settings page's rows of the Runtime's settings now, or why there are none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingsView {
    /// No Runtime runs.
    NotRunning,
    /// None can be read now: it does not answer, no thread reads it, or this run has no
    /// state root (`paint`'s to tell).
    Unreachable,
    /// Root mode: the Runtime that runs is not the installation folder's, and nothing of it
    /// is read.
    NotThisRoot,
    /// Nothing has come back yet, or the Runtime answers and no fact snapshot of it has.
    Reading,
    /// The fact snapshot reads since the last that came failed.
    Failed,
    /// The snapshot that came reports no configuration at all.
    Unreported,
    Read {
        /// The quiet times of every account, heading the everyday group (UI-3e1-c).
        host_quiet: HostQuiet,
        daily: Vec<SettingLine>,
        /// The advanced rows before the field of the evidence days, when it shows, and
        /// those after it; all of them otherwise.
        advanced: Vec<SettingLine>,
        evidence: Option<EvidenceView>,
        advanced_after: Vec<SettingLine>,
        /// Runtime 0.12.197: the rows of the tier `developer` that are lines (the adb server's
        /// port, and the gate's two settings where they cannot be edited here), and the adb gate's
        /// editors and how it stands. The page shows them only with the developer declaration made
        /// (`Ui::developer_switches_shown`); otherwise they are hidden and keep their values.
        developer: Vec<SettingLine>,
        gate: GateView,
        /// The table of the instances, in the order of the newest `Status`.
        table: Vec<Place<TableRow>>,
        /// The instance ids of devices whose backends the snapshot names and the newest
        /// `Status` does not list: not shown, and said in the log.
        unlisted: Vec<String>,
        /// Rows of the snapshot that may be of a setting shown here and do not read: the
        /// window says how many, the log which and why.
        unread: Vec<UnreadRow>,
    },
}

/// Runtime 0.12.197: the adb gate among the developer settings: the editors of its two settings an
/// instruction changes, while their rows read and the Runtime takes a change of them; how it stands
/// and whom it refused (`provider.adb_gate`), with the port the adb server is configured on; and
/// what each refused program's row offers, in the fact's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateView {
    pub mode: Option<GateModeEdit>,
    pub allow: Option<GateAllowEdit>,
    pub read: GateRead,
    pub server_port: Option<i64>,
    pub offers: Vec<GateOffer>,
}

/// One device's group of its backends: its account's alias, what the snapshot says of them,
/// and how it can be changed now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendGroup {
    pub account: String,
    pub backends: InstanceBackends,
    pub edit: BackendEdit,
}

/// One instance's row of the table: its account's alias; its three settings the table has a
/// column for, each as its row of the page would be; its backends, where the snapshot names
/// them; and whether its emulator runs, as the newest `Status` last read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    pub account: String,
    pub quiet: Option<SettingLine>,
    pub start_emulator: Option<SettingLine>,
    pub idle: Option<SettingLine>,
    pub backends: Option<BackendGroup>,
    pub reading: Reading,
}

/// Which of a device's self-check entries a group says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckEntry {
    Touch,
    Capture,
    /// MuMu's own pair, which opens both at once.
    Nemu,
}

/// A device's newest self-check, of the entries its touch backend in effect opens: MuMu's own
/// pair under MuMu's own touch, else the touch and the capture backends' own. An entry another
/// configuration left is not said. When the newest of them was checked, if any says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfCheckView {
    pub entries: Vec<(CheckEntry, CheckStatus)>,
    pub at: Option<u64>,
}

pub fn selfcheck_of(backends: &InstanceBackends) -> SelfCheckView {
    let check = &backends.selfcheck;
    let nemu = backends
        .touch
        .as_ref()
        .is_some_and(|row| row.value == InEffect::Named(TouchBackend::Nemu));
    let entries: Vec<(CheckEntry, &EntryCheck)> = if nemu {
        check.nemu.iter().map(|entry| (CheckEntry::Nemu, entry)).collect()
    } else {
        let touch = check.input.iter().map(|entry| (CheckEntry::Touch, entry));
        touch.chain(check.capture.iter().map(|entry| (CheckEntry::Capture, entry))).collect()
    };
    SelfCheckView {
        at: entries.iter().filter_map(|(_, entry)| entry.checked_at).max(),
        entries: entries.into_iter().map(|(which, entry)| (which, entry.status.clone())).collect(),
    }
}

/// One row of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingLine {
    pub name: SettingName,
    /// The account of an instance's own setting: its alias, or its instance id when the
    /// newest `Status` does not list it.
    pub account: Option<String>,
    pub value: ShownValue,
    pub source: SettingSource,
    pub change: Change,
    /// An idle action that does nothing on its device (`ConfigRead::idle_inert`).
    pub inert: bool,
}

/// How a value is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The Runtime takes a change while it runs, and this page offers none for now.
    ViewOnly,
    /// Only the configuration file changes it, read when the Runtime starts.
    FileAndRestart,
    /// The installer sets it.
    Installer,
    /// The Runtime takes a change while it runs, and the main page's rules panel of the
    /// setting's account offers one (UI-3e1-b).
    OnMainPage,
}

/// `read` of the Runtime `link` names, unless the reads since failed (`failed`); its
/// instances' own settings by the accounts `instances` lists, in that order. The quiet times of
/// every account are their editor, with what `actions` left of it, and not a row. The evidence
/// days are a field while the Runtime takes a change of them and tiers them advanced, with
/// what `actions` left of it; otherwise a row as any other. Each device's group goes by what
/// else of that device is out from here, by its account (`busy`, `Model::device_busy`).
pub fn view(
    link: &Link,
    read: Option<&ConfigRead>,
    failed: bool,
    instances: &[InstanceLive],
    actions: &Actions,
    busy: &dyn Fn(&str) -> Option<DeviceBusy>,
) -> SettingsView {
    match link {
        Link::Online { .. } => {}
        Link::Unknown => return SettingsView::Reading,
        Link::Absent(_) => return SettingsView::NotRunning,
        Link::NotThisRoot => return SettingsView::NotThisRoot,
        Link::NoAnswer(_) | Link::Trouble(_) | Link::ThreadFailed => {
            return SettingsView::Unreachable
        }
    }
    if failed {
        return SettingsView::Failed;
    }
    let Some(read) = read else {
        return SettingsView::Reading;
    };
    let Some(settings) = &read.settings else {
        return SettingsView::Unreported;
    };
    let ids: Vec<&str> = instances.iter().map(|instance| instance.instance_id.as_str()).collect();
    let host_quiet = actions::host_quiet_view(settings, instances, actions);
    let (mut daily, mut advanced, mut advanced_after) = (Vec::new(), Vec::new(), Vec::new());
    let mut evidence = None;
    let (mut developer, mut gate_mode, mut gate_allow, mut server_port) =
        (Vec::new(), None, None, None);
    let grouped: Vec<(String, Option<String>)> = instances
        .iter()
        .map(|instance| {
            let id = instance.instance_id.clone();
            let group = read.device_groups.get(&id).cloned();
            (id, group)
        })
        .collect();
    let (placed, rest) = matrix::table(settings.rows(&ids), &grouped);
    let table = placed
        .into_iter()
        .map(|place| match place {
            Place::Alone(item) => Place::Alone(table_row(item, read, instances, actions, busy)),
            Place::Device { name, members } => Place::Device {
                name,
                members: members
                    .into_iter()
                    .map(|item| table_row(item, read, instances, actions, busy))
                    .collect(),
            },
        })
        .collect();
    for row in rest {
        // Its editor heads the everyday group in its place, so it is no row as well.
        if row.name == SettingName::QuietTimesHost {
            continue;
        }
        // Every instance has a row of it, and it counts only while its idle action uses it: of any
        // other it would say something of a rest that never comes.
        if row.name == SettingName::RestGap
            && row.instance.as_deref().is_some_and(|id| read.rest_gap(id).is_none())
        {
            continue;
        }
        let days = match row.value {
            ShownValue::Number(days) => Some(Some(days)),
            ShownValue::Unset => Some(None),
            ShownValue::Set
            | ShownValue::Flag(_)
            | ShownValue::Duration(_)
            | ShownValue::Word(_) => None,
        };
        let editable = row.name == SettingName::EvidenceMaxAgeDays
            && row.tier == SettingTier::Advanced
            && row.settable
            && evidence.is_none();
        if let (true, Some(days)) = (editable, days) {
            evidence = Some(actions::evidence_view(days, row.source, actions));
            continue;
        }
        // Runtime 0.12.197: the adb gate's two settings the Runtime takes a change of are its
        // editors, in their rows' place; the port only the file changes stays a line.
        if row.tier == SettingTier::Developer {
            match (&row.name, &row.value) {
                (SettingName::AdbServerPort, ShownValue::Number(port)) => server_port = Some(*port),
                (SettingName::AdbGateMode, ShownValue::Word(word))
                    if row.settable && gate_mode.is_none() =>
                {
                    gate_mode = Some(actions::gate_mode_edit(word, row.source, actions));
                    continue;
                }
                (SettingName::AdbGateAllow, _) if row.settable && gate_allow.is_none() => {
                    if let Some(list) = settings.gate_allow() {
                        gate_allow = Some(actions::gate_allow_edit(list, row.source, actions));
                        continue;
                    }
                }
                _ => {}
            }
        }
        let tier = row.tier;
        let line = line_of(row, read, instances);
        match tier {
            SettingTier::Daily => daily.push(line),
            SettingTier::Advanced if evidence.is_some() => advanced_after.push(line),
            SettingTier::Advanced => advanced.push(line),
            SettingTier::Developer => developer.push(line),
        }
    }
    let gate = GateView {
        offers: actions::gate_offers(&read.adb_gate, gate_allow.as_ref()),
        mode: gate_mode,
        allow: gate_allow,
        read: read.adb_gate.clone(),
        server_port,
    };
    let unlisted = read.backends.keys().filter(|id| !ids.contains(&id.as_str())).cloned().collect();
    let unread = settings.unread().to_vec();
    SettingsView::Read {
        host_quiet,
        daily,
        advanced,
        evidence,
        advanced_after,
        developer,
        gate,
        table,
        unlisted,
        unread,
    }
}

/// A row of the page as a line: with its account, and how it is changed. An account the newest
/// `Status` lists has a rules panel, fixtures' included; only one bound by discovery has its
/// emulator started by the Runtime, which no other may have on.
fn line_of(row: SettingRow, read: &ConfigRead, instances: &[InstanceLive]) -> SettingLine {
    let inert = row.name == SettingName::IdleAction
        && row.instance.as_deref().is_some_and(|id| read.idle_inert(id));
    let on_main_page = row.instance.as_deref().is_some_and(|id| {
        instances.iter().any(|instance| {
            instance.instance_id == id
                && match &row.name {
                    SettingName::QuietTimes | SettingName::IdleAction => true,
                    // Its panel has the field only while the idle action in effect uses it.
                    SettingName::RestGap => read.rest_gap(id).is_some_and(|gap| gap.changeable()),
                    // Workflow #526 standby: its panel has the section while the Runtime declares
                    // the Lab's rows (`super::standby`).
                    SettingName::StandbyPackage => {
                        acui_source::standby::offered(read.config_revision.as_ref().ok().copied())
                    }
                    SettingName::StartEmulator => instance.emulator_controls.start,
                    _ => false,
                }
        })
    });
    let account = row.instance.map(|id| account_of(instances, id));
    let change = change_of(&row.name, row.settable, on_main_page);
    SettingLine { name: row.name, account, value: row.value, source: row.source, change, inert }
}

/// `item`'s row of the table: its three cells as lines, its backends' group by what else of its
/// device is out from here (`busy`), and the newest `Status`'s reading of its emulator.
fn table_row(
    item: InstanceSettings,
    read: &ConfigRead,
    instances: &[InstanceLive],
    actions: &Actions,
    busy: &dyn Fn(&str) -> Option<DeviceBusy>,
) -> TableRow {
    let instance = instances.iter().find(|instance| instance.instance_id == item.instance_id);
    let account = instance.map_or_else(|| item.instance_id.clone(), |found| found.alias.clone());
    let backends = read.backends.get(&item.instance_id).map(|backends| BackendGroup {
        account: account.clone(),
        backends: backends.clone(),
        edit: actions::backend_edit(backends, actions, busy(account.as_str())),
    });
    let reading = instance.map_or(Reading::None, |found| {
        Reading::of(found.emulator_on, found.emulator_off)
    });
    let line = |row: Option<SettingRow>| row.map(|row| line_of(row, read, instances));
    TableRow {
        quiet: line(item.quiet),
        start_emulator: line(item.start_emulator),
        idle: line(item.idle),
        account,
        backends,
        reading,
    }
}

/// The account of an instance's own setting: its alias, or its instance id when the newest
/// `Status` does not list it.
fn account_of(instances: &[InstanceLive], id: String) -> String {
    instances
        .iter()
        .find(|instance| instance.instance_id == id)
        .map_or(id, |instance| instance.alias.clone())
}

/// What this owner epoch's start report says of the settings changed while a Runtime ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartView {
    /// Nothing to say: no Runtime answers, or none has come yet.
    Nothing,
    /// Every try of this epoch failed: whether any setting was reset is not known.
    Unreadable,
    Read {
        /// Not restored: an update or a rollback reset them.
        dropped: Vec<ReportedLine>,
        /// Kept over a default that changed.
        base_changed: Vec<ReportedLine>,
        /// The notice of the ones reset was read; the settings page still says them.
        acknowledged: bool,
    },
}

/// One setting a start report names, with the account of an instance's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportedLine {
    pub name: ReportedName,
    pub account: Option<ReportedAccount>,
}

/// The account of an instance's own setting a start report names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportedAccount {
    Alias(String),
    /// The newest `Status` does not list its instance: most likely one the configuration no
    /// longer has, which is one reason a setting is not restored. Its id is in the log.
    NotListed,
}

/// `read`, the start report of the Runtime `link` names, while it answers; `gave_up` when every
/// try of this epoch failed.
pub fn start_view(
    link: &Link,
    read: Option<&StartRead>,
    gave_up: bool,
    acknowledged: bool,
    instances: &[InstanceLive],
) -> StartView {
    if !matches!(link, Link::Online { .. }) {
        return StartView::Nothing;
    }
    let account = |id: &str| {
        instances
            .iter()
            .find(|instance| instance.instance_id == id)
            .map_or(ReportedAccount::NotListed, |instance| {
                ReportedAccount::Alias(instance.alias.clone())
            })
    };
    let lines = |settings: &[ReportedSetting]| -> Vec<ReportedLine> {
        settings
            .iter()
            .map(|setting| ReportedLine {
                name: setting.name.clone(),
                account: setting.instance.as_deref().map(account),
            })
            .collect()
    };
    match read {
        Some(read) => StartView::Read {
            dropped: lines(read.dropped.as_slice()),
            base_changed: lines(read.base_changed.as_slice()),
            acknowledged,
        },
        None if gave_up => StartView::Unreadable,
        None => StartView::Nothing,
    }
}

/// Whether the Runtime is started again when it is gone, as the settings page says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutostartView {
    /// This run has no state root, so nothing runs the root's Lab (`paint`'s to tell).
    Unreachable,
    /// A run is out, or about to be.
    Reading,
    /// The Runtime started again since the last answer, which is read again when the page is
    /// next gone to.
    LetGo,
    /// The task as the report has it; `warned` when the report says something else is wrong
    /// (a fatal hold, a start that failed, …), which the page only points at in the log.
    On { warned: bool },
    Off { warned: bool },
    /// The task is there, and turned off or not as it was set up: it may not start anything.
    Differs,
    /// It cannot be told: the run failed, or the watchdog could not read the task or the root.
    Unreadable,
    /// #524 510c: not read, an installer operation being under way at the root: at work, or
    /// left `unfinished`.
    InstallUnderWay { unfinished: bool },
    /// This run cannot tell where the root's Lab is: the settings file names no Runtime, or
    /// names one not laid out as an installation is.
    NoPaths,
    NotInstalledLayout,
}

/// What a run of `watchdog status` came to, as the settings page says it.
pub fn autostart_of(read: &WatchdogRead) -> AutostartView {
    match read {
        WatchdogRead::Report(report) => match report.task {
            TaskState::On => AutostartView::On { warned: report.says_wrong() },
            TaskState::Missing => AutostartView::Off { warned: report.says_wrong() },
            TaskState::Differs => AutostartView::Differs,
            TaskState::Unread => AutostartView::Unreadable,
        },
        WatchdogRead::NoTool(ToolIssue::NoActingdExe | ToolIssue::NoActingdConfig) => {
            AutostartView::NoPaths
        }
        WatchdogRead::NoTool(ToolIssue::NotUnderRuntime(_) | ToolIssue::OtherConfig { .. }) => {
            AutostartView::NotInstalledLayout
        }
        WatchdogRead::Failed(ToolFailure::InstallUnderWay { unfinished, .. }) => {
            AutostartView::InstallUnderWay { unfinished: *unfinished }
        }
        // Root mode: not run, the Runtime up not being the installation folder's.
        WatchdogRead::Failed(_) | WatchdogRead::NotThisRoot => AutostartView::Unreadable,
    }
}

/// The Lab's options are the installer's, whatever the Runtime takes; any other setting the
/// Runtime does not take while it runs is the file's; one it takes is changed on the main page
/// when its account's rules panel offers it (`on_main_page`).
fn change_of(name: &SettingName, settable: bool, on_main_page: bool) -> Change {
    match name {
        SettingName::LabAuthoring | SettingName::LabDebugging => Change::Installer,
        _ if !settable => Change::FileAndRestart,
        _ if on_main_page => Change::OnMainPage,
        _ => Change::ViewOnly,
    }
}

/// A setting's name; one without a name here says so.
pub fn name_words(labels: &Labels, name: &SettingName) -> &'static str {
    match name {
        SettingName::QuietTimesHost => labels.setting_quiet_host,
        SettingName::QuietTimes => labels.setting_quiet,
        SettingName::StartEmulator => labels.setting_start_emulator,
        SettingName::IdleAction => labels.setting_idle_action,
        SettingName::RestGap => labels.setting_rest_gap,
        SettingName::StandbyPackage => labels.setting_standby_package,
        SettingName::RestDeviceHere => labels.setting_rest_device_here,
        SettingName::MumuRoot => labels.setting_mumu_root,
        SettingName::EvidenceMaxAgeDays => labels.setting_evidence_days,
        SettingName::MemoryPriority => labels.setting_memory_priority,
        SettingName::IoPriority => labels.setting_io_priority,
        SettingName::LabAuthoring => labels.setting_lab_authoring,
        SettingName::LabDebugging => labels.setting_lab_debugging,
        SettingName::TouchBackend => labels.backend_touch,
        SettingName::CaptureBackend => labels.backend_capture,
        SettingName::HostNextStart => labels.setting_host_next_start,
        SettingName::AdbServerPort => labels.setting_adb_server_port,
        SettingName::AdbGateMode => labels.setting_adb_gate_mode,
        SettingName::AdbGateAllow => labels.setting_adb_gate_allow,
        SettingName::AdbGateCheckRegistration => labels.setting_adb_gate_registration,
        SettingName::Unnamed(_) => labels.setting_unnamed,
    }
}

/// Runtime 0.12.197: a mode of the adb gate in words (`contracts/runtime-config.md:2754-2756`).
pub fn gate_mode_words(labels: &Labels, mode: GateMode) -> &'static str {
    match mode {
        GateMode::Enforce => labels.gate_mode_enforce,
        GateMode::Observe => labels.gate_mode_observe,
        GateMode::Off => labels.gate_mode_off,
    }
}

/// #524 510a: who asked the Runtime to shut down, and when, in words: the source's name and the
/// actor's (a word without one as it is), the time asked, and the time it was closed when the
/// report read it.
pub fn stopped_by_words(labels: &Labels, by: &LastShutdown) -> String {
    let source = labels.source(&by.source);
    let actor = labels.actor(&by.actor);
    let asked = acui_rows::format_minute(by.requested_at_unix_ms);
    match by.completed_at_unix_ms {
        Some(done) => fill(
            labels.shutdown_by_done,
            &[source, actor, &asked, &acui_rows::format_minute(done)],
        ),
        None => fill(labels.shutdown_by, &[source, actor, &asked]),
    }
}

/// A touch backend's name, as the contract's table has it (HS-M 6).
pub fn touch_words(labels: &Labels, backend: TouchBackend) -> &'static str {
    match backend {
        TouchBackend::Acipb => labels.backend_acipb,
        TouchBackend::AdbInput => labels.backend_touch_adb,
        TouchBackend::MaaTouch => labels.backend_touch_maatouch,
        TouchBackend::Minitouch => labels.backend_touch_minitouch,
        TouchBackend::Nemu => labels.backend_nemu,
    }
}

/// A capture backend's name, likewise.
pub fn capture_words(labels: &Labels, backend: CaptureBackend) -> &'static str {
    match backend {
        CaptureBackend::Acipb => labels.backend_acipb,
        CaptureBackend::Adb => labels.backend_capture_adb,
        CaptureBackend::DroidCast => labels.backend_capture_droidcast,
        CaptureBackend::Nemu => labels.backend_nemu,
        CaptureBackend::Scrcpy => labels.backend_capture_scrcpy,
    }
}

/// A backend in effect in words: a word without a name here as it is written.
pub fn in_effect_words<T: Copy>(
    value: &InEffect<T>,
    words: impl Fn(T) -> &'static str,
) -> String {
    match value {
        InEffect::Named(backend) => words(*backend).to_owned(),
        InEffect::Word(word) => word.clone(),
    }
}

/// The way an online value came in.
pub fn through_words(labels: &Labels, through: Through) -> &'static str {
    match through {
        Through::CommandLine => labels.backend_through_cli,
        Through::Mcp => labels.backend_through_mcp,
        Through::Console => labels.backend_through_console,
        Through::Lab => labels.backend_through_lab,
        Through::Other => labels.backend_through_other,
    }
}

/// A length of time in words, as it is: in whole minutes, or with the seconds over them.
pub fn gap_words(labels: &Labels, shown: &GapShown) -> String {
    match shown {
        GapShown::Minutes(minutes) => fill(labels.gap_minutes, &[&minutes.to_string()]),
        GapShown::Exact { minutes, seconds } => {
            fill(labels.gap_exact, &[&minutes.to_string(), seconds])
        }
    }
}

/// A value in words: a list by whether it has entries, a length of time as it is, a key's own
/// words by what they mean, and any other word as written.
pub fn value_words(labels: &Labels, name: &SettingName, value: &ShownValue) -> String {
    match value {
        ShownValue::Unset => labels.setting_unset.to_owned(),
        ShownValue::Set => labels.setting_listed.to_owned(),
        ShownValue::Flag(true) => labels.setting_on.to_owned(),
        ShownValue::Flag(false) => labels.setting_off.to_owned(),
        ShownValue::Number(days) if *name == SettingName::EvidenceMaxAgeDays => {
            fill(labels.setting_days, &[&days.to_string()])
        }
        ShownValue::Number(number) => number.to_string(),
        ShownValue::Duration(ms) => gap_words(labels, &gap_shown(*ms)),
        ShownValue::Word(word) => match (name, word.as_str()) {
            (SettingName::IdleAction, IDLE_NONE) => labels.setting_idle_none.to_owned(),
            (SettingName::IdleAction, IDLE_CLOSE_APP) => labels.setting_idle_close_app.to_owned(),
            (SettingName::IdleAction, IDLE_STOP_EMULATOR) => {
                labels.setting_idle_stop_emulator.to_owned()
            }
            (SettingName::IdleAction, IDLE_AUTO) => labels.setting_idle_auto.to_owned(),
            (SettingName::IdleAction, IDLE_RETURN_HOME) => {
                labels.setting_idle_return_home.to_owned()
            }
            (SettingName::MemoryPriority | SettingName::IoPriority, PRIORITY_NORMAL) => {
                labels.setting_priority_normal.to_owned()
            }
            (SettingName::MemoryPriority | SettingName::IoPriority, PRIORITY_LOW) => {
                labels.setting_priority_low.to_owned()
            }
            (SettingName::AdbGateMode, word) if GateMode::named(word).is_some() => {
                GateMode::named(word).map_or(word, |mode| gate_mode_words(labels, mode)).to_owned()
            }
            (_, other) => other.to_owned(),
        },
    }
}

pub fn change_words(labels: &Labels, change: Change) -> &'static str {
    match change {
        Change::ViewOnly => labels.setting_view_only,
        Change::FileAndRestart => labels.setting_file_restart,
        Change::Installer => labels.setting_by_installer,
        Change::OnMainPage => labels.setting_on_main_page,
    }
}

/// When a change of it takes effect, as the Runtime's key table says (`runtime-config.md`);
/// nothing for a setting without a name here. Whether the emulator is started is read before
/// each automatic start by a Runtime that takes a change of it while it runs (`settable`, since
/// 0.12.39, Workflow #429 R-3), and when the Runtime starts by an older one.
/// An instance's two backends have nothing here: they are no row, and their group says when a
/// change of them takes effect, with the contract's seconds in it ([`backend_effect_words`]).
pub fn effect_words(labels: &Labels, name: &SettingName, settable: bool) -> Option<&'static str> {
    match name {
        SettingName::QuietTimesHost | SettingName::QuietTimes => Some(labels.setting_effect_round),
        // Workflow #526 standby: read at every idle check (Runtime 17677bc6
        // `contracts/runtime-config.md:2263`); so is rest here (Runtime 36e96c4a runtime-config
        // `effective.rs:1061-1070`: the host reads it at every idle check of a shared device).
        SettingName::IdleAction
        | SettingName::RestGap
        | SettingName::StandbyPackage
        | SettingName::RestDeviceHere => Some(labels.setting_effect_idle),
        SettingName::EvidenceMaxAgeDays => Some(labels.setting_effect_frames),
        SettingName::TouchBackend | SettingName::CaptureBackend | SettingName::HostNextStart => None,
        SettingName::StartEmulator if settable => Some(labels.setting_effect_autostart),
        SettingName::StartEmulator
        | SettingName::MumuRoot
        | SettingName::MemoryPriority
        | SettingName::IoPriority
        | SettingName::LabAuthoring
        | SettingName::LabDebugging
        // Runtime 0.12.197: read once, at the Runtime's start (`contracts/runtime-config.md:2585`).
        | SettingName::AdbServerPort => Some(labels.setting_effect_start),
        // The gate judges the next request by them, and only the file's hold across a restart
        // (`contracts/runtime-config.md:2586-2587, 2653-2659`).
        SettingName::AdbGateMode | SettingName::AdbGateAllow => Some(labels.setting_effect_gate),
        SettingName::AdbGateCheckRegistration => Some(labels.setting_effect_registration),
        SettingName::Unnamed(_) => None,
    }
}

/// When a change of a device's backends takes effect, under its group: at most the switch
/// claim's wait for a free device, and at most the client's whole wait for the switch
/// ([`CLAIM_WAIT`], [`switch_wait`]), each in whole seconds.
pub fn backend_effect_words(labels: &Labels) -> String {
    fill(labels.backend_effect, &[&whole_seconds(CLAIM_WAIT), &whole_seconds(switch_wait())])
}

/// That a switch of a device's backends is out, with the client's whole wait for it.
pub fn switching_words(labels: &Labels) -> String {
    fill(labels.backend_switching, &[&whole_seconds(switch_wait())])
}

/// A wait in whole seconds, rounded up.
fn whole_seconds(wait: Duration) -> String {
    wait.as_millis().div_ceil(1000).to_string()
}
