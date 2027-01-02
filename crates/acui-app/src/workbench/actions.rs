// SPDX-License-Identifier: GPL-3.0-only
//! What the workbench's top bar writes: "pause all", "put all on duty" and the
//! performance preset.
//!
//! A press takes a ticket for its slot, one out per slot, and the buttons are off
//! meanwhile. It goes out once, on a thread of its own, over a fresh person's
//! connection. Whatever comes back, nothing is sent again by itself: the event loop
//! takes the answer only with the ticket still out, counts a write for the reads
//! (`super::wrote`, which is what lets go of a read begun before it), and shows the
//! newest reads. A restart lets go of every ticket: what was out then may or may not
//! have happened, and the next `Status` says which. Every answer goes in the log,
//! from the thread, so one that lands after the event loop is not lost.
//!
//! The two slots may both be out at once, so each keeps what its last press came to,
//! and the window says both: an answer of one never hides what the other said.
//!
//! Putting all on duty lifts exactly the pause the newest `Status` showed, by its
//! owner epoch and revision (`resume_paused`), and only one a person may lift here
//! (`lifter`): the rest stay off and say who lifts them. A pause another tool set
//! takes two presses, and the first only asks; one pressed here takes one.
//!
//! Each account's card has a button of its own (`account_view`), on the same terms as the top
//! bar's pause and resume but under a ticket of that account's, one out per account: with no
//! pause of its own, "pause this account" sends that instance's pause with this console's own
//! reason (`pause_account`); under the one this console set there, in any stage, "resume this
//! account" lifts exactly the pause the newest `Status` showed, by its owner epoch and revision
//! (`resume_paused`), at one press. A pause of the account another tool set gets no button on
//! the card, which says who lifts it; the ledger window resumes those it may.
//!
//! Both pauses are a person's (Runtime 0.12.73, #480 PG-2c): nothing but a person's resume lifts
//! one once it is recorded. A pause of an account answers at the latest at the end of its
//! caller's time, perhaps still on its way, and then says what was in the way; or that a resume
//! or a shutdown came during its stages; and an answer that its stages failed is no pause lifted
//! (`PauseOutcome`). A resume of an account says, by its receipt's cause (Runtime 0.12.74, #480
//! PG-2d), when nothing connected: its pause had not finished up, or the account is an iOS handset
//! this Runtime has no backend for (`resumed_device`).
//!
//! A pause whose answer said nothing, of every account or of one, is not left at that
//! (UI-PF1): the `Status` reads after it are watched for the pause of its scope (`PauseWatch`,
//! `pause_verdict`), and its line says so meanwhile. Its stage says what came of it, not a time:
//! a pause shown holding, the global one or one of an account with its device handed back,
//! holds, confirmed late; one still draining or handing its device back is watched on, as the
//! Runtime moves it on by itself to held or leaves it so until a person resumes it, and at ten
//! minutes from the press is said to be still on its way, as the card shows, neither confirmed nor
//! failed; one shown gone after a read showed it held and was lifted later, by a person's resume;
//! and none shown did not hold only once three reads landed after the answer and the Runtime's own
//! time to record one has passed since the press, or ten minutes have. Each read after a verdict is watched too, until one says it holds,
//! another party's pause shows there (only the console's own reason counts as the press's), it is
//! gone after a read showed it, or ten minutes from the press end it: a pause said not to hold that
//! a read shows after all is confirmed late, or watched again while on its way, and one still on
//! its way that a read shows held or gone is said so, each with a line in the log. Once the watch
//! is over, a read that shows otherwise takes back a line saying the pause did not hold, was
//! lifted later or is still on its way. Nothing is sent again by itself, and a resume whose answer
//! said nothing is said as it was.
//!
//! Picking a preset, or going back to the file's setting, is one change of settings
//! (`ConfigFlow`). It names the version of the newest snapshot, and only a snapshot or an
//! answer that it took moves that version. An answer that says nothing, or that another
//! end got there first, leaves the writes off until a snapshot read after it has come,
//! and only then says what became of it, so a person decides on what they see. Leaving a
//! learning mode the file holds takes two presses, as lifting another tool's pause does.
//!
//! How many tasks run at once has a stepper under the presets. Typing and its two buttons
//! change only a draft, and only "apply" sends it, as one more change of settings: an empty
//! draft goes back to the file's setting, a whole number is sent as it is, with no range
//! here (the Runtime's refusal says it), and anything else is not sent. The draft stays
//! while nothing changed, and goes once what it asked for may have happened: with the
//! snapshot read after an answer that says it did, or after one that says nothing, when that
//! snapshot shows another version.
//!
//! The settings page's field of how many days an evidence frame nobody confirmed reading is
//! kept is one more of the same: a draft of its own, and "save" sends it as "apply" does the
//! stepper's. It is a change of settings like the top bar's, so one of them is out at a time
//! and each waits for the snapshot the others wait for; but what it came to is said on a line
//! of its own (`Field`), so neither answer hides the other's.
//!
//! The settings page's group of each device's touch and capture backends (HS-U) is one more:
//! its boxes change a draft of that device's own, and "apply" sends the device's two backend
//! keys that change, one or both, as one change of settings (`Field::Backends`), which
//! switches that device before the Runtime answers. MuMu's own touch goes only with MuMu's own
//! capture: picking it brings that capture along, and picking another capture under it asks
//! which touch goes along before both are sent. "Use the file's value" sends a clear, which is
//! a switch as well. The answer takes as long as the switch, at most the client's whole wait
//! (the contract's `BACKEND_SWITCH_WAIT_MS` and the io timeout, `backends::switch_wait`), and its
//! group says it is switching meanwhile; what it came to is said on a line of its own, naming
//! the account. An answer lost is no other change's (`Reread::Switch`): the device may still be
//! switching, and the settings' version moves only at the switch's end, so nothing is judged
//! until a `Status` shows the switch over, and then a snapshot read after that `Status` says
//! what came of it, with the device's self-check as it then stands. Nothing is sent again by
//! itself, whatever comes back.
//!
//! An account's rules (UI-3e1-b), on the main page's panel in its picture's place, are more of
//! the same: its own quiet times, its idle action and, of a discovery-bound MuMu instance, whether
//! the Runtime starts and watches its emulator (`rules_view`). Each press sends one change of one
//! key of that account's at once, from no draft, as one more change of settings (`Field::Rules`):
//! one of them is out at a time with every other, and while any change of settings is out or
//! awaits its snapshot, a switch of backends included, the panel changes nothing. Its lines speak
//! of the account last written from it (`Actions::rules_target`), as the backends' line does of
//! its device. A quiet time is added or deleted by sending the account's whole list again, derived
//! from the newest snapshot's rows and based on its version; so once any change of settings is
//! taken, nothing is derived from the rows until a snapshot read after it has come
//! (`Actions::rows_behind`): the version its answer names stands in for the snapshot's meanwhile,
//! and the rows are still of before it, so a list derived from them would undo that change and
//! the Runtime would take it. Deleting every quiet time takes two presses. A time typed into the
//! form to add that does not say a day and two times of day, or whose end is its start, or a list
//! too long for one value or that the Runtime's parser does not take, is said there and not sent;
//! a whole day is only what the form's "whole day" box asks for, 0:00 to 0:00 the next day of each
//! day ticked (UI-3e1-c), and its two times are not read then. That check is the form's alone: a
//! whole day already in a list goes back as it is with every other change of it. A delete that
//! leaves a list still too long for one value is said on the quiet times' line, and not sent.
//! Stopping the emulator when idle cannot be picked here (the owner's ruling 157), and the emulator's
//! start is not turned off, nor gone back to the file's value, while the idle action in effect
//! stops the emulator, which the Runtime takes only with it on: the person changes the idle action
//! first. While the idle action in effect rests at home, how long the account has no task before it
//! does (Workflow #526) is a field in whole minutes with "save", a draft of that account's own as
//! the evidence days' field has one (`GapDraft`), and "back to the file's setting"; what it asks for
//! is checked by the pinned crate before it goes (`rest_gap`), and one that will not do is said on
//! its line and not sent.
//!
//! The quiet times of every account (UI-3e1-c), first in the settings page's everyday group, are
//! changed as an account's own are, by the same form and the same presses (`QuietTarget` says
//! which editor a press is of, `QuietOf` whose list it sends), as one more change of settings with
//! a line of its own (`Field::HostQuiet`, `host_quiet_view`): one out at a time with every other,
//! derived from the rows and so held while they are behind, and while it is out every account's
//! panel holds as for any other change. The one form is of one list at a time; going to another
//! page lets go of it, and a `Status` read lets go only of an account's. Deleting all of them asks
//! first as well, and that question goes with any other press of its editor, any change of
//! settings sent, another page or owner epoch, or no `Status`; and for good, as an account's does,
//! once a read leaves its "delete all" not pressable: one that came back later would ask about
//! what may no longer hold.
//!
//! `view`, `preset_view`, `evidence_view`, `backend_edit`, `rules_view` and `host_quiet_view` are
//! pure functions of what the reads and the presses left, without words; `paint` makes the words.

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::time::{Duration, Instant};

use acui_rows::local_utc_offset_minutes;
use acui_model::device_resume::ResumeChain;
use acui_source::workbench::adb_gate::{
    self, AllowEntry, AllowNotSent, AllowRead, GateMode, GateRead,
};
use acui_source::workbench::backends::{
    BackendChange, BackendRefusal, BackendRow, BackendTarget, BackendWhy, CaptureBackend,
    DeviceKind, FailedStep, InEffect, InstanceBackends, SwitchSeen, SwitchVersion, TouchBackend,
    UnconfirmedSwitch,
};
use acui_source::workbench::groups::Place;
use acui_source::workbench::rest_gap::{GapProblem, GapTyped, RestGap};
use acui_source::workbench::rest_member::Outcome as RestOutcome;
use acui_source::workbench::rules::{
    IdleChoice, IdleNow, IdleOffer, NewWeekly, QuietNotSent, QuietOf, QuietRead, RuleSetting,
};
use acui_source::workbench::{
    configure, pause_account, pause_global, pause_verdict, ActivityKind, ConfigEdit, ConfigOutcome,
    ConfigRead, ConfigRefusal, InstanceLive, Obstacle, PauseOutcome, PauseSeen, PauseVerdict,
    PresetMember, PresetSetting, RefusalWhy, SettingSource, SettingValue, SettingsRead,
    ACCOUNT_PAUSE_SETTLES, CONSOLE_PAUSE_ACCOUNT, CONSOLE_PAUSE_ALL, GLOBAL_PAUSE_SETTLES,
};
use acui_source::{
    resume_paused, resumed_device, ClientFailure, PauseFact, PauseStage, PauseTarget,
    ResumeCause, ResumeOutcome, ResumedDevice,
};

use super::model::{DeviceBusy, Link, Page};
use super::read::panic_message;
use super::settings::{BackendGroup, GateView, SettingsView};
use super::{failure_line, paint};
use crate::identity;
use crate::launcher::spawn_worker;
use crate::ledger::resume::{lifter, Lifter, ResumeElsewhere};
use crate::report;
use crate::ui::{self, Ui};

pub mod rest_member;

/// The presets of the Runtime's defaults file, which have words here, in the order
/// they are shown: from least to most held back, not the table's order by name. Any
/// other preset a configuration file names follows, by its own name.
pub const PRESET_STANDARD: &str = "standard";
pub const PRESET_ADAPTIVE: &str = "adaptive";
pub const PRESET_LIGHT: &str = "light";
const PRESET_ORDER: [&str; 3] = [PRESET_STANDARD, PRESET_ADAPTIVE, PRESET_LIGHT];

/// A pause already holds: it keeps its reason, and this press set nothing.
const ALREADY_PAUSED: &str = "scheduling_already_paused";
/// The pause a press named is no longer the one that holds.
const PAUSE_MOVED: [&str; 3] = [
    "scheduling_pause_revision_mismatch",
    "scheduling_pause_owner_epoch_mismatch",
    "scheduling_not_paused",
];
/// The client's own: a Runtime that does not know the condition lifted nothing.
const RUNTIME_OPERATION_UNSUPPORTED: &str = "runtime_operation_unsupported";

/// What a write applies to. UI-3d and 3e1 add an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Scope {
    Global,
}

/// What kind of write it is. Pausing and resuming are one kind: an answer still out
/// leaves it open whether the other makes sense yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Scheduling,
    Settings,
}

const GLOBAL_SCHEDULING: (Scope, Kind) = (Scope::Global, Kind::Scheduling);
const GLOBAL_SETTINGS: (Scope, Kind) = (Scope::Global, Kind::Settings);

/// Where a change of settings was asked for, which is where what it came to is said: the
/// top bar's presets and stepper, the settings page's field of the evidence days, its
/// group of one device's backends (`Actions::backend_said_of` names which), one of an
/// account's rules on the main page's rules panel (UI-3e1-b), or the settings page's quiet
/// times of every account (UI-3e1-c), which speak of no account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    TopBar,
    EvidenceDays,
    Backends,
    Rules(RuleItem),
    HostQuiet,
    /// Runtime 0.12.197: the adb gate's two settings an instruction changes, `adb_gate.mode` and
    /// `adb_gate.allow`, among the developer settings of the settings page, on a line of their own.
    AdbGate,
}

/// Which of an account's rules a change from its rules panel is of. The account is not part
/// of it: the line of each speaks of the account last written from the panel, as the
/// backends' line does of its device, so that `Field` stays a plain value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuleItem {
    /// Its own quiet times.
    Quiet,
    /// What is done with it when it has no task soon.
    Idle,
    /// How long it has no task before it rests at home.
    RestGap,
    /// The one application a shared device rests on, or follow its foreground.
    RestMember,
    /// Whether the Runtime starts and watches its emulator.
    Start,
}

/// Which of the two editors of quiet times a press is of (UI-3e1-c): an account's own, on the
/// rules panel of the account whose picture shows, or every account's, on the settings page.
/// Both are the window's one component with one form; only whose list it is differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuietTarget {
    Account,
    Host,
}

/// The line what a press came to is said on: one for pausing and resuming, and one for each
/// field a change of settings is asked from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SaidAt {
    Scheduling,
    Settings(Field),
}

/// The name of one press's request: an answer counts only under the ticket still out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket(u64);

/// Which button was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Write {
    PauseAll,
    ResumeAll,
    /// A change of settings asked from `field`, based on this version of them when there
    /// is one.
    Configure { based_on: Option<u64>, field: Field },
}

impl Write {
    /// Its thread's name, also what its lines in the technical log are under.
    fn thread(self) -> &'static str {
        match self {
            Self::PauseAll => "acui-act-pause",
            Self::ResumeAll => "acui-act-resume",
            Self::Configure { .. } => CONFIG_THREAD,
        }
    }

    fn slot(self) -> (Scope, Kind) {
        match self {
            Self::PauseAll | Self::ResumeAll => GLOBAL_SCHEDULING,
            Self::Configure { .. } => GLOBAL_SETTINGS,
        }
    }

    fn said_at(self) -> SaidAt {
        match self {
            Self::PauseAll | Self::ResumeAll => SaidAt::Scheduling,
            Self::Configure { field, .. } => SaidAt::Settings(field),
        }
    }

    /// Whether it is a switch of a device's backends.
    fn switches_backends(self) -> bool {
        matches!(self, Self::Configure { field: Field::Backends, .. })
    }
}

/// Which of an account card's own buttons was pressed (`account_view`). The account is not
/// part of it: each account's presses are kept by its alias (`Actions::accounts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountWrite {
    /// "Pause this account".
    Pause,
    /// "Resume this account".
    Resume,
}

impl AccountWrite {
    /// Its thread's name, also what its lines in the technical log are under.
    fn thread(self) -> &'static str {
        match self {
            Self::Pause => "acui-act-pause-account",
            Self::Resume => "acui-act-resume-account",
        }
    }
}

/// What the last press of an account card's own button came to, before its words: the top
/// bar's pause and resume come to the same (`Said`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountSaid {
    Sending(AccountWrite),
    Paused,
    /// The pause holds and was still on its way at the end of its caller's time: where it stood,
    /// and what was in the way then (`PauseOutcome::Standing`). No failure. Said until a read shows
    /// the pause handed back, or, of a Runtime that answers its mode (0.12.75 on), until the next
    /// read shows it, whose stage and words the card's main line says instead (`status_read`).
    PauseStanding { stage: Option<PauseStage>, in_the_way: Option<Vec<Obstacle>> },
    /// A person's resume lifted the pause during its stages: none holds now. No failure.
    PauseLifted,
    /// The Runtime shut down during its stages: the pause is kept until the next start. No
    /// failure.
    PauseKept,
    /// Its stages failed, which lifts nothing of a person's pause: `code` is the Runtime's own,
    /// shown as it gave it, with its words.
    PauseFailed { code: String },
    /// A pause of the account already holds: it keeps its reason, and this press set nothing.
    AlreadyPaused,
    /// The pause is lifted; `cause` is the receipt's, which says why nothing connected, and
    /// `device_failure` the self-check's `failure_code`, which never rolls the resume back: a
    /// reconnect that failed, or why none ran (`resumed_device`).
    Resumed { cause: Option<ResumeCause>, device_failure: Option<String> },
    /// The pause was changed or lifted elsewhere: nothing was lifted here.
    PauseMoved,
    /// `code` is the Runtime's own, shown as it gave it, with its words.
    Refused { write: AccountWrite, code: String },
    /// A Runtime that cannot lift a pause on condition.
    Unsupported,
    /// A resume whose answer said nothing; a pause's is watched instead (`PauseWatching`).
    Unconfirmed,
    /// A pause whose answer said nothing: the `Status` reads after it are watched for the
    /// account's pause (`PauseWatch`), none having said yet what came of it, or one having shown
    /// it on its way again after it was said not to hold.
    PauseWatching,
    /// They showed it holding, its device handed back: confirmed late.
    PauseLate,
    /// They showed none in the reads and the time it is watched for: it was never recorded, did
    /// not hold, and can be pressed again. The reads after are watched until ten minutes from the
    /// press; past that, one showing a pause there takes the line back.
    PauseNotHeld,
    /// They showed it and then no more: it held, and a person's resume lifted it later, as
    /// nothing else lifts a person's pause. No failure; the watch ends, and a read showing a pause
    /// there takes the line back.
    PauseLiftedLater,
    /// They showed it still draining or handing its device back ten minutes after the press
    /// (`pause_watch_minutes`), which ends the watch: neither confirmed nor failed, as the card
    /// shows. A read showing it handed back or gone takes the line back.
    PauseStillStaging,
    /// No connection: nothing was sent. In root mode, because the Runtime up is not the
    /// installation folder's (`not_this_root`, `identity::not_this_root`).
    NotSent { not_this_root: bool },
    /// The system refused the thread: nothing was sent. The error is the system's.
    NoThread { error: String },
    /// A press was out across a restart.
    Restarted,
}

/// One account's: the press of its card's own button out, if any, with when it was pressed, what
/// the last came to, and the pause whose answer said nothing while the reads after it are watched.
#[derive(Debug, Clone, Default)]
struct AccountSlot {
    out: Option<(Ticket, AccountWrite, Instant)>,
    said: Option<AccountSaid>,
    watch: Option<PauseWatch>,
}

/// A pause whose answer said nothing, of every account or of one, watched by the `Status` reads
/// after it (`pause_verdict`): its press's ticket, for the log; when it was pressed, which its
/// times are from; whether a read showed a pause of its scope; how many reads have landed since
/// that answer, when the watch began; and what the last of them came to. It is kept past a
/// verdict that the pause did not hold or is still on its way, so that a later read showing
/// otherwise says so, but never past `pause_watch_minutes` from the press; one that holds ends it,
/// and so do another party's pause there, which only the press's own reason is not
/// (`PauseSeen::of`), and a pause lifted after a read showed it, which no later read brings back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PauseWatch {
    ticket: Ticket,
    pressed: Instant,
    shown: bool,
    reads: u32,
    verdict: PauseVerdict,
}

impl PauseWatch {
    /// The watch of the pause pressed at `pressed` under `ticket`, as its answer that said
    /// nothing lands.
    fn new(ticket: Ticket, pressed: Instant) -> Self {
        Self { ticket, pressed, shown: false, reads: 0, verdict: PauseVerdict::Watching }
    }

    /// One more `Status` read, landed at `now` and showing `seen` of the pause's scope, the
    /// Runtime showing such a pause within `settles`: what the reads so far come to. A verdict
    /// other than the last goes in the log under `thread`, naming the press's ticket and `alias`,
    /// the account's, as its answer did: what the last one was, what this read showed, and how
    /// long after the press. One that holds, that was lifted later, or that is watched again, goes
    /// quietly; one that does not hold, or is still on its way at the end, as the problem it is,
    /// the one still on its way with what this read said its latest check read in its way
    /// (`in_the_way`; `None`: the status answers none, a Runtime before 0.12.75). It moves no
    /// verdict.
    fn read(
        &mut self,
        seen: PauseSeen,
        in_the_way: Option<&[Obstacle]>,
        now: Instant,
        settles: Duration,
        thread: &str,
        alias: Option<&str>,
    ) -> PauseVerdict {
        self.reads = self.reads.saturating_add(1);
        let watched = now.saturating_duration_since(self.pressed);
        let verdict = pause_verdict(seen, self.shown, self.reads, watched, settles);
        self.shown |= matches!(seen, PauseSeen::Staging | PauseSeen::Holds);
        let was = std::mem::replace(&mut self.verdict, verdict);
        if verdict == was {
            return verdict;
        }
        let of = match alias {
            Some(alias) => format!("ticket {} of {alias}", self.ticket.0),
            None => format!("ticket {}", self.ticket.0),
        };
        let before = match was {
            PauseVerdict::Watching => "unconfirmed",
            PauseVerdict::NotHeld => "unconfirmed and said not to hold",
            PauseVerdict::StillStaging => "unconfirmed and said still on its way",
            // A pause that holds, another party's, or one lifted later ends the watch.
            PauseVerdict::Held => "unconfirmed and said paused",
            PauseVerdict::Overtaken => "unconfirmed and left to another party's pause",
            PauseVerdict::LiftedLater => "unconfirmed and said lifted later",
        };
        let (then, said) = match verdict {
            PauseVerdict::Held => ("seen paused", "confirmed late"),
            PauseVerdict::NotHeld => ("not seen paused", "did not hold"),
            PauseVerdict::LiftedLater => ("seen paused and gone again", "held, lifted later"),
            PauseVerdict::StillStaging => {
                ("still draining or handing its device back", "left to the card")
            }
            PauseVerdict::Watching => ("seen on its way again", "watched again"),
            PauseVerdict::Overtaken => ("seen paused by another party", "left to the card"),
        };
        let then = match verdict {
            PauseVerdict::StillStaging => {
                format!("{then} (in the way at its last check: {})", last_check_words(in_the_way))
            }
            _ => then.to_owned(),
        };
        let reads = match self.reads {
            1 => "1 read".to_owned(),
            reads => format!("{reads} reads"),
        };
        let seconds = watched.as_secs();
        let line = format!(
            "{of}: {before}, then {then} after {reads}, {seconds} s after the press: {said}"
        );
        match verdict {
            PauseVerdict::Held
            | PauseVerdict::LiftedLater
            | PauseVerdict::Watching
            | PauseVerdict::Overtaken => report::log_quiet(thread, &line),
            PauseVerdict::NotHeld | PauseVerdict::StillStaging => report::log(thread, &line),
        }
        verdict
    }

    /// Whether the watch is over once a read at `now` came to `verdict`: a pause that holds,
    /// another party's pause there, a pause lifted after a read showed it, or
    /// `pause_watch_minutes` of the settings file (`acui_model::tuning`, ten unless it says
    /// otherwise) since the press ends it, the last verdict standing.
    fn over(&self, verdict: PauseVerdict, now: Instant) -> bool {
        matches!(
            verdict,
            PauseVerdict::Held | PauseVerdict::Overtaken | PauseVerdict::LiftedLater
        ) || now.saturating_duration_since(self.pressed) >= acui_model::tuning::get().pause_watch()
    }
}

const CONFIG_THREAD: &str = "acui-act-config";
/// What the technical log's lines about the settings page's boxes are under, as `paint`'s.
const SETTINGS_LOG: &str = "acui-settings";
/// And those about the rules panel's.
const RULES_LOG: &str = "acui-rules";

/// Where a change of settings stands, on top of the ticket that says one is out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum ConfigFlow {
    #[default]
    Idle,
    /// The first press on a preset that leaves the learning mode the file holds asked
    /// about this preset.
    Confirming { name: String },
    /// One asked from `field` is out.
    InFlight(Field),
    /// The writes stay off until a snapshot read after the answer to the one asked from
    /// `field` has come.
    Rereading(Reread, Field),
}

impl ConfigFlow {
    /// The field of the change out or awaiting its snapshot.
    fn field(&self) -> Option<Field> {
        match self {
            Self::InFlight(field) | Self::Rereading(_, field) => Some(*field),
            Self::Idle | Self::Confirming { .. } => None,
        }
    }

    /// Whether a change of settings can go out now: none is out or awaits its snapshot.
    fn open(&self) -> bool {
        matches!(self, Self::Idle | Self::Confirming { .. })
    }
}

/// Why a snapshot is awaited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reread {
    /// The settings had moved on, and nothing changed.
    Conflict,
    /// Nothing says what became of the change based on this version.
    Unconfirmed { based_on: Option<u64> },
    /// Nothing says what became of a switch of a device's backends, which may still go on
    /// (`Actions::switch` holds it): a snapshot judges it only once a `Status` shows it over.
    Switch,
}

/// What the last press of a slot came to, before its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Sending(Write),
    PauseApplied,
    /// A person's resume lifted the pause while its stages still ran: none holds now. A global
    /// pause has no stages, so 0.12.73 and 0.12.74 never answer it so; it is read as an account's
    /// is.
    PauseLifted,
    /// The Runtime answered that the pause failed, which lifts nothing of a person's pause:
    /// `code` is the Runtime's own, for its words.
    PauseFailed { code: String },
    AlreadyPaused,
    Resumed,
    /// The pause was changed or lifted elsewhere: nothing was lifted here.
    PauseMoved,
    /// `code` is the Runtime's own, for its words.
    Refused { write: Write, code: String },
    /// A Runtime that cannot lift a pause on condition.
    Unsupported,
    /// "Put all on duty" whose answer said nothing; that of "pause all" is watched instead
    /// (`PauseWatching`).
    Unconfirmed,
    /// "Pause all" whose answer said nothing: the `Status` reads after it are watched for the
    /// global pause (`PauseWatch`). It has no stage, so it is never still on its way.
    PauseWatching,
    /// They showed it: confirmed late.
    PauseLate,
    /// They showed none in the reads and the time it is watched for: it did not hold, and can be
    /// pressed again. The reads after are still watched.
    PauseNotHeld,
    /// No connection: nothing was sent. In root mode, because the Runtime up is not the
    /// installation folder's (`not_this_root`, `identity::not_this_root`).
    NotSent { not_this_root: bool },
    /// The system refused the thread: nothing was sent. The error is the system's.
    NoThread { error: String },
    /// A write was out across a restart.
    Restarted,
    /// The settings changed as asked. What is shown of them is still a read's.
    ConfigApplied,
    /// Nothing changed, for this reason; any other refusal is `Refused`.
    ConfigRefused(RefusalWhy),
    /// The table read no longer has the preset pressed: nothing was sent.
    PresetGone,
    /// A snapshot is awaited (`ConfigFlow::Rereading`).
    Rereading(Reread),
    /// A snapshot came: the settings had moved on, and it shows how.
    ConflictRefreshed,
    /// A snapshot came, at the version the change was based on: it did not happen.
    NotApplied,
    /// A snapshot came at another version: the settings changed, perhaps by this press.
    UnconfirmedChanged,
    /// A snapshot came without a version to judge by.
    UnconfirmedSeeNow,
    /// "Apply" found no whole number in the stepper's field: nothing was sent.
    NotWhole,
    /// A quiet time's "delete" left a list still longer than one value of a setting may be:
    /// nothing was sent. "Add" says the same in its form (`FormProblem::TooBig`).
    QuietTooBig,
    /// Runtime 0.12.197: the adb gate's list with a program added would be longer than one value
    /// of a setting may be: nothing was sent.
    GateListTooBig,
    /// "Save" of how long an account has no task before it rests at home found what it holds would
    /// not do: nothing was sent.
    GapNotSent(GapProblem),
    /// The Runtime refused a change of a device's backends, and said more of it than its class.
    BackendRefused(BackendRefusal),
    /// A device's "use the file's value" changed the settings as asked: the file's value is in
    /// effect. Its receipt is the same whether the device switched or not: the Runtime switches
    /// nothing when the file's value is the one already in effect.
    BackToFile,
    /// A snapshot came after a `Status` showed an unconfirmed switch over: what its version
    /// says of it, and the device's backends and self-check as that snapshot has them.
    SwitchOver { version: SwitchVersion, now: Option<InstanceBackends> },
}

/// One device's draft of its backends: what its boxes were set to, which is not in effect.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct BackendDraft {
    touch: Option<TouchBackend>,
    /// The capture picked. MuMu's own touch picked brings MuMu's own capture along whatever
    /// this says, and taking another touch again shows this once more.
    capture: Option<CaptureBackend>,
    /// The touch picked in the question a capture under MuMu's own touch asks.
    asked: Option<TouchBackend>,
    /// A switch of this device was taken since: the draft shows until the snapshot read after
    /// that answer, and is not sent meanwhile.
    applied: bool,
}

impl BackendDraft {
    fn is_empty(&self) -> bool {
        self.touch.is_none() && self.capture.is_none()
    }
}

// What the form's two fields hold as it opens: a night, as text in them, not a hint over an
// empty field, so that ticking a day and pressing "add" adds what they show: `quiet_form_start` and
// `quiet_form_end` of the settings file (`acui_model::tuning`), 23:00 and 07:00 unless it says
// otherwise.

/// The form of a quiet time to add, of one list at a time, an account's own on its rules panel or
/// every account's on the settings page: what its boxes and its two fields hold, which is not in
/// effect. Closed while it has no owner.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct QuietForm {
    /// The list it is open for.
    owner: Option<QuietOf>,
    /// The days the time starts on, `days[0]` Monday through `days[6]` Sunday.
    days: [bool; 7],
    /// Its start and end, hours and minutes: `quiet_form_start` and `quiet_form_end` as it
    /// opens, then as typed.
    start: String,
    end: String,
    /// "Whole day": each day ticked from 0:00 to 0:00 the next day, the two times not read. Not
    /// ticked as it opens.
    whole_day: bool,
    /// What the last "add" found in it, which nothing was sent for; it goes once the form is
    /// changed.
    problem: Option<FormProblem>,
    /// What it says was sent, and nothing yet says it was not taken: taken, or perhaps taken
    /// (`Said::UnconfirmedChanged`), it goes, so that it is not added twice.
    adding: bool,
}

impl QuietForm {
    /// The form as the editor of the list `of` shows it: none while it is not open for that list.
    fn view(&self, of: &QuietOf) -> Option<QuietFormView> {
        (self.owner.as_ref() == Some(of)).then(|| QuietFormView {
            days: self.days,
            start: self.start.clone(),
            end: self.end.clone(),
            whole_day: self.whole_day,
            problem: self.problem,
        })
    }
}

/// A switch whose answer was lost, and whether a `Status` showed it over since.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingSwitch {
    switch: UnconfirmedSwitch,
    over: bool,
}

/// What a field holds that is not yet in effect: as typed, or as a step left it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Draft {
    text: String,
    /// A change of settings asked from this field was taken since, this draft or another (a
    /// preset's, for the stepper): it shows until the snapshot read after that answer, which
    /// shows what holds instead, and is not sent meanwhile.
    applied: bool,
}

/// What the field of how long an account has no task before it rests at home holds that is not yet
/// in effect, with the account's instance: it is of no other.
#[derive(Debug, Clone, PartialEq, Eq)]
struct GapDraft {
    owner: String,
    draft: Draft,
}

/// What a draft asks for.
enum Typed {
    /// The configuration file's value.
    Empty,
    Whole(i64),
    /// Not sent.
    NotWhole,
}

impl Typed {
    fn of(text: &str) -> Self {
        let text = text.trim();
        if text.is_empty() {
            Self::Empty
        } else {
            text.parse::<i64>().map_or(Self::NotWhole, Self::Whole)
        }
    }
}

/// The workbench's writes, on the event loop only.
#[derive(Default)]
pub struct Actions {
    issued: u64,
    out: BTreeMap<(Scope, Kind), Ticket>,
    /// When "pause all" out was pressed: an answer that says nothing is watched from then.
    pause_sent: Option<Instant>,
    /// "Pause all" whose answer said nothing, while the reads after it are watched.
    pause_watch: Option<PauseWatch>,
    /// The pause a first press asks to confirm.
    confirming: Option<PauseTarget>,
    flow: ConfigFlow,
    /// The stepper's, of how many tasks run at once.
    draft: Option<Draft>,
    /// The settings page's, of the evidence days.
    evidence_draft: Option<Draft>,
    /// The rules panel's, of how long its account has no task before it rests at home.
    gap_draft: Option<GapDraft>,
    /// The settings page's, of each device's backends, by instance id.
    backend_drafts: BTreeMap<String, BackendDraft>,
    /// The switch of backends out: what it was sent to, and when it was pressed, which an
    /// answer that says nothing makes an `UnconfirmedSwitch` of; and whether it was a "use the
    /// file's value", which a change taken is said as.
    backend_out: Option<(BackendTarget, Instant, bool)>,
    /// The instance id of the device the backends' line speaks of: the last one switched.
    backend_said_of: Option<String>,
    /// The switch whose answer was lost, while `ConfigFlow::Rereading(Reread::Switch, _)`.
    switch: Option<PendingSwitch>,
    /// What the last press said on each line came to: only its own press, answer or read
    /// changes it.
    said: BTreeMap<SaidAt, Said>,
    /// The instance id of the account the rules' lines speak of: the last one a rule was
    /// written for from its panel, or whose "delete" was stopped here (`Said::QuietTooBig`).
    /// Another account's lets go of every line of the one before (`Actions::rules_speak_of`).
    rules_target: Option<String>,
    /// The form of a quiet time to add, of an account's own list or of every account's.
    quiet_form: QuietForm,
    /// The instance id of the account whose first press of "delete all" its quiet times asked.
    rules_confirm: Option<String>,
    rest_review: Option<rest_member::Review>,
    /// The first press of "delete all" of every account's quiet times asked (UI-3e1-c), on the
    /// same terms as `rules_confirm`: it counts only while "delete all" can be pressed, and goes
    /// for good once a read leaves it not pressable (`Model::rules_reviewed`).
    host_confirm: bool,
    /// A change of settings was taken, from wherever, and no snapshot read after it has come:
    /// the rows shown are of before it, whatever version its answer named, and nothing derived
    /// from them goes out meanwhile. Only the rules' changes, and those of every account's quiet
    /// times, are derived from them: the others name their keys outright.
    rows_behind: bool,
    /// Each account card's own button, by alias: one press out per account, its tickets of the
    /// same count as the top bar's.
    accounts: BTreeMap<String, AccountSlot>,
    /// #524 509x: a device row's "resume the whole device" under way, its members one after
    /// another (`device_resume_pressed`; why, at `acui_model::device_resume`).
    resume_chain: Option<ResumeChain>,
}

impl Actions {
    /// A new ticket, unless one of its slot is out. Its slot's confirmation ends here.
    fn begin(&mut self, write: Write) -> Option<Ticket> {
        let slot = write.slot();
        if self.out.contains_key(&slot) {
            return None;
        }
        self.issued += 1;
        let ticket = Ticket(self.issued);
        self.out.insert(slot, ticket);
        match write {
            Write::PauseAll | Write::ResumeAll => {
                self.confirming = None;
                // Whatever this press comes to, the reads watched for the last pause no longer
                // say it.
                self.pause_watch = None;
                self.pause_sent = (write == Write::PauseAll).then(Instant::now);
            }
            Write::Configure { field, .. } => {
                self.flow = ConfigFlow::InFlight(field);
                self.rest_review = None;
                // Whatever change goes out, "delete all" asked about quiet times as they were,
                // an account's own or every account's.
                self.rules_confirm = None;
                self.host_confirm = false;
            }
        }
        self.said.insert(write.said_at(), Said::Sending(write));
        Some(ticket)
    }

    /// An answer: whether `ticket` was the one out, which is all that makes it count.
    /// A change of settings that needs a read before anything more goes out says so.
    fn settle(&mut self, write: Write, ticket: Ticket, said: Said) -> bool {
        let slot = write.slot();
        if self.out.get(&slot) != Some(&ticket) {
            return false;
        }
        self.out.remove(&slot);
        let mut said = said;
        if write == Write::PauseAll {
            said = self.pause_settled(ticket, said);
        }
        if let Write::Configure { based_on, field } = write {
            if field == Field::Backends {
                said = self.backends_settled(based_on, said);
            }
            self.flow = match said {
                Said::Rereading(reread) => ConfigFlow::Rereading(reread, field),
                _ => ConfigFlow::Idle,
            };
            // What changed may have changed what the field's draft asked for: from the top
            // bar, a preset included.
            if said == Said::ConfigApplied {
                if let Some(draft) = self.draft_mut(field) {
                    draft.applied = true;
                }
            }
            // Taken, the rows read before it are behind, whatever its field, and whether or not
            // its answer named a version (a Runtime before 0.12.36 names none, and checks none).
            if matches!(said, Said::ConfigApplied | Said::BackToFile)
                || field == Field::Rules(RuleItem::RestMember)
            {
                self.rows_behind = true;
            }
            if matches!(field, Field::Rules(RuleItem::Quiet) | Field::HostQuiet) {
                self.quiet_settled(&said);
            }
        }
        self.said.insert(write.said_at(), said);
        true
    }

    /// "Pause all" answered: one that said nothing is watched by the `Status` reads after it,
    /// counted from now and timed from when it was pressed (`PauseWatch`); any other answer is
    /// said as it is. With no press to time it from (this program lost track of it), it is said
    /// as it was before, and the log says why.
    fn pause_settled(&mut self, ticket: Ticket, said: Said) -> Said {
        match (said, self.pause_sent.take()) {
            (Said::Unconfirmed, Some(pressed)) => {
                self.pause_watch = Some(PauseWatch::new(ticket, pressed));
                Said::PauseWatching
            }
            (Said::Unconfirmed, None) => {
                report::log(
                    Write::PauseAll.thread(),
                    &format!(
                        "ticket {}: unconfirmed, and this console no longer holds when it was \
                         pressed: not watched",
                        ticket.0
                    ),
                );
                Said::Unconfirmed
            }
            (said, _) => said,
        }
    }

    /// `write` of the card of the account `alias` pressed: a new ticket, unless one of that
    /// account's is out. What it came to is, for now, that it is being sent; the reads watched for
    /// a pause before it no longer say it.
    fn account_begin(&mut self, alias: &str, write: AccountWrite) -> Option<Ticket> {
        let slot = self.accounts.entry(alias.to_owned()).or_default();
        if slot.out.is_some() {
            return None;
        }
        self.issued += 1;
        let ticket = Ticket(self.issued);
        slot.out = Some((ticket, write, Instant::now()));
        slot.said = Some(AccountSaid::Sending(write));
        slot.watch = None;
        Some(ticket)
    }

    /// An answer of the account `alias`'s press: whether `ticket` was the one out for it,
    /// which is all that makes it count. A pause whose answer said nothing is watched by the
    /// `Status` reads after it, counted from now and timed from when it was pressed
    /// (`PauseWatch`).
    fn account_settle(&mut self, alias: &str, ticket: Ticket, said: AccountSaid) -> bool {
        let Some(slot) = self.accounts.get_mut(alias) else {
            return false;
        };
        let Some((out, write, pressed)) = slot.out else {
            return false;
        };
        if out != ticket {
            return false;
        }
        let (said, watch) = match (write, said) {
            (AccountWrite::Pause, AccountSaid::Unconfirmed) => {
                (AccountSaid::PauseWatching, Some(PauseWatch::new(ticket, pressed)))
            }
            (_, said) => (said, None),
        };
        *slot = AccountSlot { out: None, said: Some(said), watch };
        true
    }

    /// Whether a press of the card of the account `alias` is out.
    fn account_out(&self, alias: &str) -> bool {
        self.accounts.get(alias).is_some_and(|slot| slot.out.is_some())
    }

    /// What the last press of the card of the account `alias` came to, if one was pressed this
    /// epoch.
    pub fn account_said(&self, alias: &str) -> Option<&AccountSaid> {
        self.accounts.get(alias)?.said.as_ref()
    }

    /// A change of the quiet times answered: a time added that was taken leaves the form, closed,
    /// so that it is not added twice; one a snapshot is to judge waits for it; any other answer
    /// says it was not taken, and the form keeps what it holds.
    fn quiet_settled(&mut self, said: &Said) {
        if !self.quiet_form.adding {
            return;
        }
        match said {
            Said::ConfigApplied | Said::BackToFile => self.quiet_form = QuietForm::default(),
            Said::Rereading(_) => {}
            _ => self.quiet_form.adding = false,
        }
    }

    /// A switch of backends answered: the device's draft was taken when the switch was; an
    /// answer that says nothing is held as the switch it may still be. With no switch to hold
    /// (this program lost track of what it sent), it is judged as any other change's, said in
    /// the log as the fault it is.
    fn backends_settled(&mut self, based_on: Option<u64>, said: Said) -> Said {
        let out = self.backend_out.take();
        match (said, out) {
            (Said::ConfigApplied, Some((target, _, to_file))) => {
                if let Some(draft) = self.backend_drafts.get_mut(target.instance_id()) {
                    draft.applied = true;
                }
                if to_file {
                    Said::BackToFile
                } else {
                    Said::ConfigApplied
                }
            }
            (Said::Rereading(Reread::Switch), Some((target, sent, _))) => {
                let switch = UnconfirmedSwitch::new(&target, based_on, sent);
                self.switch = Some(PendingSwitch { switch, over: false });
                Said::Rereading(Reread::Switch)
            }
            (Said::Rereading(Reread::Switch), None) => {
                report::log(
                    CONFIG_THREAD,
                    "an unconfirmed switch of backends whose target this console no longer \
                     holds: judged by the settings' version, as any other change",
                );
                Said::Rereading(Reread::Unconfirmed { based_on })
            }
            // The Runtime refused it (#524 509m): the boxes go back to what is in effect, and
            // the line says why. Nothing is sent again.
            (
                said @ (Said::Refused { .. } | Said::ConfigRefused(_) | Said::BackendRefused(_)),
                Some((target, _, _)),
            ) => {
                self.backend_drafts.remove(target.instance_id());
                said
            }
            (said, _) => said,
        }
    }

    fn draft_mut(&mut self, field: Field) -> Option<&mut Draft> {
        match field {
            Field::TopBar => self.draft.as_mut(),
            Field::EvidenceDays => self.evidence_draft.as_mut(),
            // Each device's own, by its instance (`backends_settled`).
            Field::Backends => None,
            // Of the account the change was sent for, not of one whose panel was opened since.
            Field::Rules(RuleItem::RestGap) => {
                let target = self.rules_target.as_deref();
                self.gap_draft
                    .as_mut()
                    .filter(|held| Some(held.owner.as_str()) == target)
                    .map(|held| &mut held.draft)
            }
            // Any other rule's change is sent as it is pressed, from no draft, and so is one of
            // every account's quiet times.
            Field::Rules(_) | Field::HostQuiet | Field::AdbGate => None,
        }
    }

    /// Whether the field of how long an account has no task before it rests holds a draft.
    pub fn gap_drafted(&self) -> bool {
        self.gap_draft.is_some()
    }

    /// That draft goes, and with it why it was not sent, if its line says so.
    pub fn gap_undraft(&mut self) {
        self.gap_draft = None;
        self.gap_unsaid();
    }

    /// Its line no longer says why what the field held was not sent: it holds something else.
    fn gap_unsaid(&mut self) {
        let at = SaidAt::Settings(Field::Rules(RuleItem::RestGap));
        if matches!(self.said.get(&at), Some(Said::GapNotSent(_))) {
            self.said.remove(&at);
        }
    }

    /// Another owner epoch: no ticket holds across it, and no line says anything of
    /// the old one but, on its own, that a write was out or had not been settled. The
    /// drafts go too: what holds is to be seen afresh.
    pub fn new_epoch(&mut self) {
        let mut said = BTreeMap::new();
        if self.out.contains_key(&GLOBAL_SCHEDULING) {
            said.insert(SaidAt::Scheduling, Said::Restarted);
        }
        if let Some(field) = self.flow.field() {
            said.insert(SaidAt::Settings(field), Said::Restarted);
        }
        // The backends' line names its device while it says the restart.
        if !said.contains_key(&SaidAt::Settings(Field::Backends)) {
            self.backend_said_of = None;
        }
        // So do the rules' lines their account.
        if !said.keys().any(|at| matches!(at, SaidAt::Settings(Field::Rules(_)))) {
            self.rules_target = None;
        }
        self.out.clear();
        // A pause watched is of the old epoch's reads, as its line is.
        self.pause_sent = None;
        self.pause_watch = None;
        self.confirming = None;
        self.flow = ConfigFlow::Idle;
        self.draft = None;
        self.evidence_draft = None;
        self.gap_draft = None;
        self.backend_drafts.clear();
        self.backend_out = None;
        self.switch = None;
        self.said = said;
        self.rest_review = None;
        self.quiet_form = QuietForm::default();
        self.rules_confirm = None;
        self.host_confirm = false;
        // The snapshots of this epoch are all to come.
        self.rows_behind = false;
        // An account's card says only that its press was out; whatever else it said goes, and so
        // does a pause it watched.
        self.accounts.retain(|_, slot| slot.out.is_some());
        for slot in self.accounts.values_mut() {
            *slot = AccountSlot { out: None, said: Some(AccountSaid::Restarted), watch: None };
        }
        // A whole device's resume still to go is of the old epoch's pauses: none of it goes.
        self.resume_chain = None;
    }

    /// Another account's picture shown, another page gone to, or the rules panel closed: the form
    /// of a quiet time to add goes, whatever it held and whichever list it was of, and so do what
    /// was typed of how long an account has no task before it rests, and the confirmations "delete
    /// all" asked, an account's and every account's (UI-3e1-c).
    pub fn rules_reset(&mut self) {
        self.rest_review = None;
        self.quiet_form = QuietForm::default();
        self.gap_undraft();
        self.rules_confirm = None;
        self.host_confirm = false;
    }

    /// The rules panel shows the account of `instance`, if any, as a `Status` read leaves it: a
    /// form, a draft or a confirmation of another account goes, as when another is picked. A form
    /// of every account's quiet times, which is of no account, stays.
    pub fn rules_follow(&mut self, instance: Option<&str>) {
        if self.rest_review.as_ref().is_some_and(|review| Some(review.owner.as_str()) != instance) {
            self.rest_review = None;
        }
        if self.gap_draft.as_ref().is_some_and(|held| Some(held.owner.as_str()) != instance) {
            self.gap_undraft();
        }
        let other = matches!(
            &self.quiet_form.owner,
            Some(QuietOf::Instance(owner)) if Some(owner.as_str()) != instance
        );
        if other {
            self.quiet_form = QuietForm::default();
        }
        if self.rules_confirm.is_some() && self.rules_confirm.as_deref() != instance {
            self.rules_confirm = None;
        }
    }

    /// What the last change of `item` of the account of `instance` from its rules panel came to,
    /// if one was pressed this epoch: only while that account is the one the rules' lines speak
    /// of. Once another account's rule is written, the list this one's panel shows is what came
    /// of its own (D-7).
    pub fn rules_said(&self, instance: &str, item: RuleItem) -> Option<&Said> {
        if self.rules_target.as_deref() != Some(instance) {
            return None;
        }
        self.said.get(&SaidAt::Settings(Field::Rules(item)))
    }

    /// The rules' lines speak of the account of `instance` from now on: what they said of
    /// another goes.
    fn rules_speak_of(&mut self, instance: &str) {
        if self.rules_target.as_deref() != Some(instance) {
            self.said.retain(|at, _| !matches!(at, SaidAt::Settings(Field::Rules(_))));
            self.rules_target = Some(instance.to_owned());
        }
    }

    /// The instance id of the account whose "delete all" quiet times asked to confirm.
    pub fn rules_confirm(&self) -> Option<&str> {
        self.rules_confirm.as_deref()
    }

    /// The confirmation "delete all" asked goes: it can no longer be pressed.
    pub fn rules_unconfirm(&mut self) {
        self.rules_confirm = None;
    }

    /// Whether "delete all" of every account's quiet times asked to confirm (UI-3e1-c).
    pub fn host_confirm(&self) -> bool {
        self.host_confirm
    }

    /// The confirmation "delete all" of every account's quiet times asked goes: it can no longer
    /// be pressed.
    pub fn host_unconfirm(&mut self) {
        self.host_confirm = false;
    }

    /// Whether a change of settings was taken and the rows shown are of before it
    /// (`Actions::rows_behind`).
    pub fn rows_behind(&self) -> bool {
        self.rows_behind
    }

    /// The device a switch of backends sent from here may be acting on now, by instance id: the
    /// one out, or the one whose answer was lost while no `Status` has shown it over. Not one
    /// shown over that awaits its snapshot, nor a change that met the settings moved on, which
    /// switched nothing (`Model::device_busy`).
    pub fn switching(&self) -> Option<&str> {
        match &self.flow {
            ConfigFlow::InFlight(Field::Backends) => {
                self.backend_out.as_ref().map(|(target, _, _)| target.instance_id())
            }
            ConfigFlow::Rereading(Reread::Switch, _) => self
                .switch
                .as_ref()
                .filter(|pending| !pending.over)
                .map(|pending| pending.switch.instance_id()),
            _ => None,
        }
    }

    /// A fact snapshot that counts: of this epoch, and read after any write that landed.
    /// That is what a change of settings left waiting was waiting for, and what a draft
    /// that was applied waited for. A confirmation goes when what it asks about is no
    /// longer so. The rows are no longer behind, and a rule's line that its change was taken
    /// goes, as does that of every account's quiet times: the panel and the page show what holds
    /// now.
    pub fn snapshot_read(&mut self, read: &ConfigRead) {
        self.rows_behind = false;
        self.said.retain(|at, said| {
            !(matches!(at, SaidAt::Settings(Field::Rules(_) | Field::HostQuiet))
                && matches!(said, Said::ConfigApplied | Said::BackToFile))
        });
        for draft in [&mut self.draft, &mut self.evidence_draft] {
            if draft.as_ref().is_some_and(|draft| draft.applied) {
                *draft = None;
            }
        }
        if self.gap_draft.as_ref().is_some_and(|held| held.draft.applied) {
            self.gap_draft = None;
        }
        // A device's draft goes with the switch taken, and with the device's group.
        self.backend_drafts
            .retain(|instance, draft| !draft.applied && read.backends.contains_key(instance));
        match &self.flow {
            ConfigFlow::Rereading(reread, field) => {
                let (reread, field) = (*reread, *field);
                let said = match reread {
                    Reread::Conflict => Said::ConflictRefreshed,
                    Reread::Unconfirmed { based_on } => match (read.version, based_on) {
                        (None, _) => Said::UnconfirmedSeeNow,
                        (Some(now), Some(based_on)) if now == based_on => Said::NotApplied,
                        (Some(_), _) => Said::UnconfirmedChanged,
                    },
                    Reread::Switch => {
                        self.switch_judged(read, field);
                        return;
                    }
                };
                // The settings changed, perhaps by this press: what shows is what holds.
                if said == Said::UnconfirmedChanged {
                    match field {
                        Field::TopBar => self.draft = None,
                        Field::EvidenceDays => self.evidence_draft = None,
                        // Only when the switch's target was lost (`backends_settled`).
                        Field::Backends => {
                            if let Some(instance) = &self.backend_said_of {
                                self.backend_drafts.remove(instance);
                            }
                        }
                        // A time added that may have been taken is not added twice, to an
                        // account's own list or to every account's.
                        Field::Rules(RuleItem::Quiet) | Field::HostQuiet
                            if self.quiet_form.adding =>
                        {
                            self.quiet_form = QuietForm::default();
                        }
                        Field::Rules(RuleItem::RestGap) => {
                            if self.draft_mut(field).is_some() {
                                self.gap_draft = None;
                            }
                        }
                        Field::Rules(_) | Field::HostQuiet | Field::AdbGate => {}
                    }
                }
                // Whatever came of it, no time added is out any more.
                if matches!(field, Field::Rules(RuleItem::Quiet) | Field::HostQuiet) {
                    self.quiet_form.adding = false;
                }
                let from = match field {
                    Field::Rules(_) => format!("{field:?} of instance {:?}", self.rules_target),
                    Field::TopBar
                    | Field::EvidenceDays
                    | Field::Backends
                    | Field::HostQuiet
                    | Field::AdbGate => format!("{field:?}"),
                };
                log_verdict(reread, &from, read.version, &said);
                self.said.insert(SaidAt::Settings(field), said);
                self.flow = ConfigFlow::Idle;
            }
            ConfigFlow::Confirming { name } => {
                let still_asked = read.preset.as_ref().is_ok_and(|preset| {
                    preset.file_holds_full() && preset.names().any(|known| known == name.as_str())
                });
                if !still_asked {
                    self.flow = ConfigFlow::Idle;
                }
            }
            ConfigFlow::Idle | ConfigFlow::InFlight(_) => {}
        }
    }

    /// A snapshot that counts while an unconfirmed switch is awaited: nothing yet while no
    /// `Status` has shown it over, since the settings' version moves only at its end; once one
    /// has, this snapshot was read after it, and what it says of the switch is said, with the
    /// device's self-check as it has it. A switch nobody holds is this program's fault: said in
    /// the log, and the line says to go by what shows.
    fn switch_judged(&mut self, read: &ConfigRead, field: Field) {
        let Some(pending) = &self.switch else {
            report::log(
                CONFIG_THREAD,
                "a switch's verdict was awaited with no switch held: nothing more is awaited",
            );
            self.said.insert(SaidAt::Settings(field), Said::UnconfirmedSeeNow);
            self.flow = ConfigFlow::Idle;
            return;
        };
        if !pending.over {
            return;
        }
        let verdict = pending.switch.verdict(read);
        let instance = pending.switch.instance_id().to_owned();
        // The settings changed, perhaps by this switch: what shows is what holds.
        if verdict.version == SwitchVersion::Changed {
            self.backend_drafts.remove(&instance);
        }
        let line = format!(
            "snapshot read after the unconfirmed switch of instance {instance} was over, \
             version now {:?}: {verdict:?}",
            read.version,
        );
        report::log(CONFIG_THREAD, &line);
        let said = Said::SwitchOver { version: verdict.version, now: verdict.now };
        self.said.insert(SaidAt::Settings(field), said);
        self.switch = None;
        self.flow = ConfigFlow::Idle;
    }

    /// A `Status` read that counts, landed at `now` with these `instances`. A confirmation is
    /// of one pause, and goes with it. A pause whose answer said nothing is watched by it
    /// (`PauseWatch`), and its line says what the reads so far came to, this one's verdict over
    /// an earlier one's, until a pause that holds, another party's pause there, a pause gone after
    /// a read showed it or the end of the watch ends it (`PauseWatch::over`); after that, a read
    /// showing otherwise takes back a line saying it did not hold, was lifted later or is still on
    /// its way. A line saying a press worked goes once `Status` says otherwise: the reads begun
    /// before that press were let go, so this says someone changed it since. So does one saying a
    /// pause was confirmed late, which is said only once it holds, handed back: a read showing it
    /// gone after that says someone lifted it. A pause of an account that answered still on its
    /// way is said to hold once a read shows its device handed back: what was in its way is over;
    /// or, from a Runtime that answers the pause's mode (0.12.75 on), once a read shows it at all:
    /// the card's main line then says where it stands and what is in its way, as that read has it.
    /// Whether it shows an unconfirmed switch over: then the writes are to be counted once more
    /// (`super::wrote`), so that the snapshot that judges it is read after this.
    pub fn status_read(
        &mut self,
        global: Option<&PauseFact>,
        instances: &[InstanceLive],
        now: Instant,
    ) -> bool {
        if self.confirming.as_ref() != global.map(|pause| &pause.target) {
            self.confirming = None;
        }
        // "Pause all" whose answer said nothing, by the global pause this read shows.
        let thread = Write::PauseAll.thread();
        let seen = PauseSeen::of(global, CONSOLE_PAUSE_ALL);
        // The global pause has no stage, so is never still on its way, nor anything in its way.
        let verdict = self
            .pause_watch
            .as_mut()
            .map(|watch| watch.read(seen, None, now, GLOBAL_PAUSE_SETTLES, thread, None));
        match verdict {
            Some(PauseVerdict::Held) => {
                self.said.insert(SaidAt::Scheduling, Said::PauseLate);
            }
            Some(PauseVerdict::NotHeld) => {
                self.said.insert(SaidAt::Scheduling, Said::PauseNotHeld);
            }
            // The global pause has no stage, and is never shown on its way.
            Some(PauseVerdict::Watching | PauseVerdict::StillStaging) => {
                self.said.insert(SaidAt::Scheduling, Said::PauseWatching);
            }
            // Another party's global pause: the top bar says whose it is. Never lifted later: a
            // read that shows the global pause shows it holding, which ends the watch; were it,
            // the top bar shows that none holds.
            Some(PauseVerdict::Overtaken | PauseVerdict::LiftedLater) => {
                self.said.remove(&SaidAt::Scheduling);
            }
            None => {}
        }
        if let (Some(verdict), Some(watch)) = (verdict, self.pause_watch) {
            if watch.over(verdict, now) {
                self.pause_watch = None;
            }
        }
        // "Did not hold" says no global pause holds now: once the watch is over, one that holds
        // after all takes it back, as it does a lift's line.
        let overtaken = match self.said.get(&SaidAt::Scheduling) {
            Some(Said::PauseApplied | Said::PauseLate) => global.is_none(),
            Some(Said::Resumed | Said::PauseNotHeld | Said::PauseLifted) => global.is_some(),
            _ => false,
        };
        if overtaken {
            self.said.remove(&SaidAt::Scheduling);
        }
        // So does an account card's, by the account's own pause, which first says what came of a
        // pause of the account whose answer said nothing.
        let thread = AccountWrite::Pause.thread();
        for (alias, slot) in &mut self.accounts {
            let live = instances.iter().find(|instance| instance.alias == *alias);
            let pause = live.and_then(|instance| instance.pause.as_ref());
            // What the instance does now, by the status's `activity`: the line of a resume that
            // connected nothing is over once it starts its emulator or runs.
            let doing = live.and_then(|instance| instance.activity.as_ref()).map(|now| now.kind);
            let seen = PauseSeen::of(pause, CONSOLE_PAUSE_ACCOUNT);
            // What this read says is in its way, for the log only; of a Runtime that answers the
            // mode (0.12.75 on), else none answered.
            let in_the_way = pause
                .filter(|pause| pause.mode.is_some())
                .map(|pause| pause.in_the_way.as_slice());
            let verdict = slot.watch.as_mut().map(|watch| {
                let alias = Some(alias.as_str());
                watch.read(seen, in_the_way, now, ACCOUNT_PAUSE_SETTLES, thread, alias)
            });
            match verdict {
                Some(PauseVerdict::Held) => slot.said = Some(AccountSaid::PauseLate),
                Some(PauseVerdict::NotHeld) => slot.said = Some(AccountSaid::PauseNotHeld),
                Some(PauseVerdict::LiftedLater) => slot.said = Some(AccountSaid::PauseLiftedLater),
                Some(PauseVerdict::StillStaging) => {
                    slot.said = Some(AccountSaid::PauseStillStaging);
                }
                Some(PauseVerdict::Watching) => slot.said = Some(AccountSaid::PauseWatching),
                // Another party's pause of the account: its card says whose it is.
                Some(PauseVerdict::Overtaken) => slot.said = None,
                None => {}
            }
            if let (Some(verdict), Some(watch)) = (verdict, slot.watch) {
                if watch.over(verdict, now) {
                    slot.watch = None;
                }
            }
            let paused = pause.is_some();
            let released = matches!(pause.and_then(|pause| pause.stage), Some(PauseStage::Released));
            // This console's own pause of the account, of a Runtime that answers its mode (0.12.75
            // on): the status says where it stands and what its latest check read in its way, for
            // every observer, and the card's main line says both (`card::said`).
            let answered = pause
                .is_some_and(|pause| pause.reason == CONSOLE_PAUSE_ACCOUNT && pause.mode.is_some());
            // A pause that answered still on its way holds as any other once its device is handed
            // back: what it said was in its way is over. Where the status answers the mode, at
            // once: the receipt's reading, of the end of its caller's time, gives way to the
            // status's, and the line says only that it holds. The log keeps the receipt's.
            let standing = matches!(slot.said, Some(AccountSaid::PauseStanding { .. }));
            if standing && (released || answered) {
                slot.said = Some(AccountSaid::Paused);
            }
            // "Did not hold" and "lifted later" say the account is not paused now, and "still
            // pausing" that its pause is still on its way: once the watch is over, a read that
            // shows otherwise takes either back, as one does a lift's line. A resume that found the
            // account's first-start pause not applied yet left it paused by that one: only a read
            // showing no pause takes that line back.
            let overtaken = match &slot.said {
                Some(
                    AccountSaid::Paused
                    | AccountSaid::PauseLate
                    | AccountSaid::PauseStanding { .. }
                    | AccountSaid::PauseKept,
                ) => !paused,
                Some(AccountSaid::Resumed { cause, device_failure }) => {
                    match resumed_device(cause.as_ref(), device_failure.as_deref()) {
                        ResumedDevice::HeldAgain => !paused,
                        // Its emulator was off: over once the instance does anything, its
                        // emulator's start or the startup run among them.
                        ResumedDevice::EmulatorNotRunning => paused || doing.is_some(),
                        // Its reconnect waits for the device: over once the instance does
                        // anything, its startup run after the reconnect among them.
                        ResumedDevice::ReconnectDeferred => paused || doing.is_some(),
                        // Its reconnect failed: over once a run is on the device, which connected
                        // it after all.
                        ResumedDevice::ReconnectFailed(_) => paused || doing.is_some_and(runs),
                        _ => paused,
                    }
                }
                Some(
                    AccountSaid::PauseNotHeld
                    | AccountSaid::PauseLiftedLater
                    | AccountSaid::PauseLifted,
                ) => paused,
                Some(AccountSaid::PauseStillStaging) => !paused || released,
                _ => false,
            };
            if overtaken {
                slot.said = None;
            }
        }
        self.switch_seen(instances, now)
    }

    /// What a `Status` says of the unconfirmed switch awaited, if one is and it may still go
    /// on: whether it shows it over now.
    fn switch_seen(&mut self, instances: &[InstanceLive], now: Instant) -> bool {
        if !matches!(self.flow, ConfigFlow::Rereading(Reread::Switch, _)) {
            return false;
        }
        let Some(pending) = self.switch.as_mut().filter(|pending| !pending.over) else {
            return false;
        };
        let instance = pending.switch.instance_id().to_owned();
        match pending.switch.seen(now, instances) {
            SwitchSeen::MayGoOn => false,
            SwitchSeen::Over => {
                pending.over = true;
                report::log_quiet(
                    CONFIG_THREAD,
                    &format!(
                        "the unconfirmed switch of instance {instance} is over, as a Status \
                         shows: what came of it is read next"
                    ),
                );
                true
            }
            SwitchSeen::Unlisted => {
                pending.over = true;
                report::log(
                    CONFIG_THREAD,
                    &format!(
                        "the Status lists no instance {instance}, whose switch is unconfirmed: \
                         taken as over, in a state this console does not know"
                    ),
                );
                true
            }
        }
    }

    /// No `Status` answers: nothing to confirm against, and no rules panel to press; nor is
    /// "delete all" of every account's quiet times confirmed against what holds now.
    pub fn status_lost(&mut self) {
        self.rest_review = None;
        self.confirming = None;
        self.rules_confirm = None;
        self.host_confirm = false;
        if matches!(self.flow, ConfigFlow::Confirming { .. }) {
            self.flow = ConfigFlow::Idle;
        }
    }

    /// A press found nothing to send.
    fn preset_gone(&mut self) {
        self.flow = ConfigFlow::Idle;
        self.said.insert(SaidAt::Settings(Field::TopBar), Said::PresetGone);
    }
}

/// What the snapshot awaited after an answer came to, into the log as well: the window's
/// line goes with the next press of its field, the log's stays. Only the settings having
/// moved on, which changed nothing, is no problem. `from` names the field, and a rule's
/// account.
fn log_verdict(reread: Reread, from: &str, version: Option<u64>, said: &Said) {
    let line =
        format!("snapshot read after {reread:?} from {from}, version now {version:?}: {said:?}");
    match said {
        Said::ConflictRefreshed => report::log_quiet(CONFIG_THREAD, &line),
        _ => report::log(CONFIG_THREAD, &line),
    }
}

/// "Put all on duty" now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeEntry {
    /// Nothing to lift here now: no pause, a write out, no Runtime, or one only
    /// someone else lifts (`ActionsView::holding`).
    Off,
    /// A pause pressed here: one press lifts it.
    OnePress(PauseTarget),
    /// A pause another tool set: the first press asks.
    TwoSteps(PauseTarget),
    /// The first press asked, about this pause and its reason as written.
    Confirming { target: PauseTarget, reason: String },
}

/// The top bar's writes as they stand.
#[derive(Debug, Clone)]
pub struct ActionsView {
    pub can_pause: bool,
    pub resume: ResumeEntry,
    /// Who lifts the global pause, while one holds.
    pub holding: Option<Lifter>,
    /// What the last press came to: of "pause all" or "put all on duty", of a change of
    /// settings from the top bar, and of one from the evidence days' field, each on its own
    /// line.
    pub scheduling_said: Option<Said>,
    pub settings_said: Option<Said>,
    pub evidence_said: Option<Said>,
    /// And of the last switch of a device's backends, on a line of its own that names the
    /// device's account: its alias, `None` when the newest `Status` does not list it.
    pub backends_said: Option<Said>,
    pub backends_account: Option<String>,
    /// And of the last change of the adb gate's settings (Runtime 0.12.197), among the developer
    /// settings.
    pub gate_said: Option<Said>,
    /// Accounts under a pause of their own, which lifting the global one leaves, by alias (#524
    /// 509x: named, not counted), and whether any of those is one only whoever set it lifts
    /// (`Lifter::Setter`).
    pub still_paused: Vec<String>,
    pub setter_holds: bool,
    /// How many accounts still finish a scheduled run. `None` when that cannot be told:
    /// no answer of `Status` carries a version to judge it by, but the activity that is
    /// counted and the settings' version both came in 0.12.36 (R-0b, R-4), so a fact
    /// snapshot of this Runtime with a version says its `Status` names activities, and
    /// a count of none means none.
    pub finishing: Option<usize>,
    /// A snapshot is awaited before anything more is saved, and none can come: the reads
    /// fail, or no Runtime answers (the same epoch answering again reads one). On the line
    /// of the field whose change awaits it. Not while an unconfirmed switch may still go on,
    /// which no snapshot judges yet: its line keeps saying that.
    pub reread_failed: Option<Field>,
}

/// `config_failed`: the fact snapshot reads since the last one that came did not succeed.
/// Not online, nothing records a failed read, so the link says it. `elsewhere`: the pauses
/// the settings file leaves to whoever set them.
pub fn view(
    link: &Link,
    global: Option<&PauseFact>,
    instances: &[InstanceLive],
    actions: &Actions,
    config: Option<&ConfigRead>,
    config_failed: bool,
    elsewhere: &ResumeElsewhere,
) -> ActionsView {
    let online = matches!(link, Link::Online { .. });
    let open = online && !actions.out.contains_key(&GLOBAL_SCHEDULING);
    let resume = match global {
        Some(pause) if open && lifter(pause, elsewhere) == Lifter::Window => {
            if actions.confirming.as_ref() == Some(&pause.target) {
                ResumeEntry::Confirming {
                    target: pause.target.clone(),
                    reason: pause.reason.clone(),
                }
            } else if pause.reason == CONSOLE_PAUSE_ALL {
                ResumeEntry::OnePress(pause.target.clone())
            } else {
                ResumeEntry::TwoSteps(pause.target.clone())
            }
        }
        _ => ResumeEntry::Off,
    };
    let paused = || instances.iter().filter_map(|instance| instance.pause.as_ref());
    ActionsView {
        can_pause: open && global.is_none(),
        resume,
        holding: global.map(|pause| lifter(pause, elsewhere)),
        scheduling_said: actions.said.get(&SaidAt::Scheduling).cloned(),
        settings_said: actions.said.get(&SaidAt::Settings(Field::TopBar)).cloned(),
        evidence_said: actions.said.get(&SaidAt::Settings(Field::EvidenceDays)).cloned(),
        backends_said: actions.said.get(&SaidAt::Settings(Field::Backends)).cloned(),
        gate_said: actions.said.get(&SaidAt::Settings(Field::AdbGate)).cloned(),
        backends_account: actions.backend_said_of.as_ref().and_then(|id| {
            instances
                .iter()
                .find(|instance| instance.instance_id == *id)
                .map(|instance| instance.alias.clone())
        }),
        still_paused: instances
            .iter()
            .filter(|instance| instance.pause.is_some())
            .map(|instance| instance.alias.clone())
            .collect(),
        setter_holds: paused().any(|pause| lifter(pause, elsewhere) == Lifter::Setter),
        finishing: config.is_some_and(|read| read.version.is_some()).then(|| {
            instances
                .iter()
                .filter(|instance| {
                    instance
                        .activity
                        .as_ref()
                        .is_some_and(|activity| activity.kind == ActivityKind::PolicyRun)
                })
                .count()
        }),
        reread_failed: match actions.flow {
            ConfigFlow::Rereading(Reread::Switch, _)
                if actions.switch.as_ref().is_some_and(|pending| !pending.over) =>
            {
                None
            }
            ConfigFlow::Rereading(_, field) if config_failed || !online => Some(field),
            _ => None,
        },
    }
}

/// An account card's own button now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountEntry {
    /// None: no Runtime answers, or the account's own pause is another's, which the card says who
    /// lifts.
    Off,
    /// "Pause this account", and whether it can be pressed now.
    Pause { offered: bool },
    /// "Resume this account": of the pause this console set there, as the newest `Status`
    /// showed it, in whatever stage, and whether it can be pressed now.
    Resume { target: PauseTarget, offered: bool },
}

/// An account card's own button, and what its last press came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountView {
    pub entry: AccountEntry,
    pub said: Option<AccountSaid>,
    /// The newest `Status` shows a global pause, which a lift of the account's own leaves: a
    /// resume said done then says that the account is still not scheduled, as the top bar's
    /// says the pauses that still hold (`resume_all_still_paused`).
    pub global_holds: bool,
}

/// The card's own button of `instance`, an account of the newest `Status` while it answers:
/// with no pause of its own, "pause this account"; under this console's own (its reason, and
/// one only whoever set it lifts by the settings file is not this console's to lift), in any
/// stage, "resume this account"; under any other, none. This console's own is a person's pause,
/// which the Runtime resumes while it still drains or hands the device back too (Runtime 0.12.73;
/// runtime-host `host/policy_dispatch.rs` 1242-1280, `check_resumable`, at 945727d4), without
/// a reconnect then (5317-5428), unless the instance is fenced or its hand-back has begun
/// closing the device session (5174-5196, 5330-5353), when the resume reconnects it; an iOS
/// handset's resume never connects anything, a fenced one's neither (Runtime 0.12.74,
/// 5197-5210). The receipt's cause says which of these came of it (`resumed_device`). The card's
/// main line still says which stage it is in, and, of a Runtime that answers it (0.12.75 on),
/// what the pause's latest check read in its way. Either can
/// be pressed while no press of that account is out. A fixture is offered the pause too: the
/// Runtime's refusal says why not. `global_holds`: that `Status` shows a global pause.
pub fn account_view(
    instance: &InstanceLive,
    actions: &Actions,
    elsewhere: &ResumeElsewhere,
    global_holds: bool,
) -> AccountView {
    let offered = !actions.account_out(&instance.alias);
    let entry = match &instance.pause {
        None => AccountEntry::Pause { offered },
        Some(pause)
            if pause.reason == CONSOLE_PAUSE_ACCOUNT
                && lifter(pause, elsewhere) == Lifter::Window =>
        {
            AccountEntry::Resume { target: pause.target.clone(), offered }
        }
        Some(_) => AccountEntry::Off,
    };
    AccountView { entry, said: actions.account_said(&instance.alias).cloned(), global_holds }
}

/// An account no `Status` answers about now: no button, and what its last press came to; no
/// global pause known.
pub fn account_down_view(alias: &str, actions: &Actions) -> AccountView {
    AccountView {
        entry: AccountEntry::Off,
        said: actions.account_said(alias).cloned(),
        global_holds: false,
    }
}

/// The top bar's performance preset now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetView {
    /// No Runtime answers, or no fact snapshot of this one has come yet.
    NotRead,
    /// The read failed, or what it read tells no preset. There is no second table here
    /// to show instead.
    Unreadable,
    Read {
        options: Vec<PresetOption>,
        state: PresetState,
        /// Whether a change of settings can go out now.
        can_write: bool,
        /// Whether a setting of a preset holds an online value, which the file's replaces.
        back_to_file: bool,
        /// The preset a first press asks to confirm.
        confirming: Option<String>,
        /// How many tasks run at once; `None` when the snapshot does not name it.
        stepper: Option<StepperView>,
    },
}

/// The stepper of how many tasks run at once. It is pressed when a change of settings can
/// go out (`PresetView::Read::can_write`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepperView {
    /// The value in effect, `None` when it has none (no limit), and where it comes from.
    pub value: Option<SettingValue>,
    pub source: SettingSource,
    /// What the field holds instead of the value, as typed or stepped to.
    pub draft: Option<String>,
    /// Whether "apply" would change anything: an empty draft only over an online value,
    /// which it drops, a whole number only when it is not the value in effect. Text that is
    /// no whole number may be pressed, to be told so; a draft already applied may not.
    pub can_apply: bool,
    /// Whether the value is an online one, which going back to the file drops.
    pub back_to_file: bool,
}

fn stepper_view(members: &[PresetMember], draft: Option<&Draft>) -> Option<StepperView> {
    let member =
        members.iter().find(|member| member.setting == PresetSetting::MaxConcurrentRuns)?;
    let online = member.source == SettingSource::Online;
    let value = match member.value {
        Some(SettingValue::Number(runs)) => Some(runs),
        Some(SettingValue::Flag(_) | SettingValue::Word(_)) | None => None,
    };
    Some(StepperView {
        value: member.value.clone(),
        source: member.source,
        draft: draft.map(|draft| draft.text.clone()),
        can_apply: changes_anything(draft, value, online),
        back_to_file: online,
    })
}

/// Whether sending `draft` would change a value `value` from `online` or not: an empty draft
/// only over an online value, which it drops; a whole number only when it is not the value
/// in effect. Text that is no whole number may be pressed, to be told so; a draft already
/// applied may not.
fn changes_anything(draft: Option<&Draft>, value: Option<i64>, online: bool) -> bool {
    draft.is_some_and(|draft| {
        !draft.applied
            && match Typed::of(&draft.text) {
                Typed::Empty => online,
                Typed::Whole(number) => value != Some(number),
                Typed::NotWhole => true,
            }
    })
}

/// The settings page's field of how many days an evidence frame nobody confirmed reading is
/// kept. "Save" goes by the same rules as the stepper's "apply"; both can be pressed when a
/// change of settings can go out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceView {
    /// The value in effect, `None` when it has none, and where it comes from.
    pub days: Option<i64>,
    pub source: SettingSource,
    /// What the field holds instead of the value, as typed.
    pub draft: Option<String>,
    /// Whether a change of settings can go out now.
    pub can_write: bool,
    /// Whether "save" would change anything (`changes_anything`).
    pub can_save: bool,
}

/// The evidence days in effect, `days` from `source`, as the field shows them with what the
/// presses left.
pub fn evidence_view(days: Option<i64>, source: SettingSource, actions: &Actions) -> EvidenceView {
    let draft = actions.evidence_draft.as_ref();
    EvidenceView {
        days,
        source,
        draft: draft.map(|draft| draft.text.clone()),
        can_write: actions.flow.open(),
        can_save: changes_anything(draft, days, source == SettingSource::Online),
    }
}

/// Runtime 0.12.197: the settings page's editor of `adb_gate.mode`, among the developer settings
/// (`contracts/runtime-config.md:2586`): its three words, each pressed sends it at once, from no
/// draft, as the idle action's choices are, and "back to the file's setting".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateModeEdit {
    /// The mode in effect; `None` for a word this console has no name for (`word`).
    pub now: Option<GateMode>,
    pub word: String,
    pub source: SettingSource,
    /// Whether a change of settings can go out now.
    pub can_write: bool,
    /// The value is an online one, which going back to the file drops.
    pub back_to_file: bool,
}

pub fn gate_mode_edit(word: &str, source: SettingSource, actions: &Actions) -> GateModeEdit {
    GateModeEdit {
        now: GateMode::named(word),
        word: word.to_owned(),
        source,
        can_write: actions.flow.open(),
        back_to_file: source == SettingSource::Online,
    }
}

/// Its editor of `adb_gate.allow` (`contracts/runtime-config.md:2587`): the programs on it, each
/// with "remove"; a program is added from the gate's own row of it, a refused one's "let it
/// through" ([`GateOffer`]); and "back to the file's setting". A change is the whole list sent
/// again, derived from the newest snapshot's row, so, as every account's quiet times, not while
/// the rows are behind a change taken (`Actions::rows_behind`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateAllowEdit {
    pub list: AllowRead,
    pub source: SettingSource,
    /// Whether a change can go out now: none is out or awaited, the rows are not behind, and the
    /// list reads.
    pub can_write: bool,
    pub back_to_file: bool,
}

pub fn gate_allow_edit(list: &AllowRead, source: SettingSource, actions: &Actions) -> GateAllowEdit {
    GateAllowEdit {
        list: list.clone(),
        source,
        can_write: actions.flow.open()
            && !actions.rows_behind
            && matches!(list, AllowRead::Read(_)),
        back_to_file: source == SettingSource::Online,
    }
}

/// What a refused program's row of the gate offers (`adb_gate::entry_of`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateOffer {
    /// Nothing the list can do: it is an adb, or was refused for another reason, or the gate could
    /// not tell its path or digest.
    Nothing,
    /// It is on the list now, as its row writes it.
    Listed,
    /// "Let it through": its entry, and whether it can be pressed now.
    Allow { entry: AllowEntry, enabled: bool },
}

/// The offer of each refused row of `gate`, in its order, by the list `allow` as it is edited.
pub fn gate_offers(gate: &GateRead, allow: Option<&GateAllowEdit>) -> Vec<GateOffer> {
    let GateRead::Read(fact) = gate else {
        return Vec::new();
    };
    fact.refused
        .iter()
        .map(|row| {
            let Some(entry) = adb_gate::entry_of(row) else {
                return GateOffer::Nothing;
            };
            match allow {
                Some(GateAllowEdit { list: AllowRead::Read(list), .. })
                    if adb_gate::listed(list, &entry) =>
                {
                    GateOffer::Listed
                }
                Some(edit) => GateOffer::Allow { entry, enabled: edit.can_write },
                None => GateOffer::Allow { entry, enabled: false },
            }
        })
        .collect()
}

/// What the settings page's group of one device's backends offers now: each box's choices and
/// the one it shows, whether it can be changed, "use the file's value", the pair, the question,
/// "apply", and where the group stands. Its words are `paint`'s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendEdit {
    /// `None`: that row does not read, and the group does not show it.
    pub touch: Option<RowEdit<TouchBackend>>,
    pub capture: Option<RowEdit<CaptureBackend>>,
    /// MuMu's own touch is picked over another capture in effect: both change together.
    pub paired: bool,
    /// A capture picked under MuMu's own touch in effect would leave that touch without its
    /// pair: which touch goes with it is asked before both are sent, and "apply" is off.
    pub question: Option<Question>,
    /// What "apply" sends, while it would change anything and can be pressed.
    pub apply: Option<(BackendChange<TouchBackend>, BackendChange<CaptureBackend>)>,
    pub state: GroupState,
}

/// One of a device's two boxes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowEdit<T> {
    pub choices: Vec<Choice<T>>,
    /// The choice shown: the draft's, else the one in effect.
    pub shown: usize,
    /// The choice of what is in effect, when the box has it.
    in_effect: Option<usize>,
    /// The box shows another than what is in effect.
    pub drafted: bool,
    /// The box can be changed now.
    pub enabled: bool,
    /// "Use the file's value", while the value in effect is an online one.
    pub file_value: Option<UseFileValue>,
}

impl<T: Copy> RowEdit<T> {
    /// What picking the choice at `index` leaves the box's draft: `Some(None)` for what is in
    /// effect, `None` for a choice the box does not have.
    fn pick(&self, index: i32) -> Option<Option<T>> {
        let index = usize::try_from(index).ok()?;
        let choice = self.choices.get(index)?;
        if Some(index) == self.in_effect {
            return Some(None);
        }
        Some(match choice {
            Choice::Backend(backend) => Some(*backend),
            Choice::Word(_) => None,
        })
    }
}

/// One choice of a box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice<T> {
    Backend(T),
    /// What is in effect, a word of the key's range without a name here, as it is written:
    /// picking it keeps it.
    Word(String),
}

impl<T: PartialEq> Choice<T> {
    fn is(&self, now: &InEffect<T>) -> bool {
        match (self, now) {
            (Self::Backend(choice), InEffect::Named(now)) => choice == now,
            (Self::Word(choice), InEffect::Word(now)) => choice == now,
            (Self::Backend(_), InEffect::Word(_)) | (Self::Word(_), InEffect::Named(_)) => false,
        }
    }
}

/// "Use the file's value" of one row: the clear it sends, of that row's key alone, or of both
/// (`both`) when clearing it alone might leave MuMu's own touch without MuMu's own capture, or
/// the file's value under the other online one does not read. Whether it can be pressed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UseFileValue {
    pub both: bool,
    pub touch: BackendChange<TouchBackend>,
    pub capture: BackendChange<CaptureBackend>,
    pub enabled: bool,
}

/// The question a capture picked under MuMu's own touch asks: which touch goes with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// Every touch backend of the device but MuMu's own.
    pub choices: Vec<TouchBackend>,
    pub picked: Option<usize>,
    /// What "apply both" sends, once a touch is picked and it can be pressed.
    pub apply: Option<(BackendChange<TouchBackend>, BackendChange<CaptureBackend>)>,
}

/// Where a device's group stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupState {
    /// Its boxes can be changed.
    Open,
    /// Its kind of device does not read: shown only.
    KindUnread,
    /// One of its rows does not read: shown only.
    RowUnread,
    /// Its switch is out.
    Switching,
    /// Its switch's answer was lost: it may still go on, or (`over`) a `Status` showed it over
    /// and the snapshot that tells what came of it is awaited.
    Unconfirmed { over: bool },
    /// The settings had moved on when it was sent: a snapshot is awaited.
    Rereading,
    /// An operation of the device is out from the main page (UI-3e1-a): no switch meanwhile.
    Rescuing,
    /// A refresh of its account's picture is out: no switch meanwhile.
    Refreshing,
    /// Another change of settings is out or awaits its snapshot.
    OtherWrite,
}

/// The group of `backends` as the presses left it. A box offers the backends its kind of
/// device has, and what is in effect first when that is none of them; a box set to what is in
/// effect asks for nothing. MuMu's own touch picked leaves its capture only MuMu's own. "Apply"
/// sends what the boxes ask for, one key or both, unless a capture picked under MuMu's own touch
/// in effect waits for the question's touch. A draft whose switch was taken is not sent again.
/// Nothing is sent while another work of the same device is out from here (`device`,
/// `Model::device_busy`).
pub fn backend_edit(
    backends: &InstanceBackends,
    actions: &Actions,
    device: Option<DeviceBusy>,
) -> BackendEdit {
    let state = group_state(backends, actions, device);
    let open = state == GroupState::Open;
    let draft = actions.backend_drafts.get(backends.instance_id());
    let sendable = open && !draft.is_some_and(|draft| draft.applied);
    let kind = backends.kind.as_ref().ok().copied();
    let touch_offered = kind.map_or_else(Vec::new, DeviceKind::touch_backends);
    let (touch_choices, touch_wanted) = match &backends.touch {
        Some(row) => {
            let choices = choices(touch_offered.clone(), &row.value);
            let wanted = draft
                .and_then(|draft| draft.touch)
                .filter(|touch| changes(&choices, &row.value, *touch));
            (Some(choices), wanted)
        }
        None => (None, None),
    };
    let nemu_picked = touch_wanted == Some(TouchBackend::Nemu);
    let (capture_choices, capture_wanted) = match &backends.capture {
        Some(row) if nemu_picked => {
            let choices = vec![Choice::Backend(CaptureBackend::Nemu)];
            let wanted = Some(CaptureBackend::Nemu)
                .filter(|capture| changes(&choices, &row.value, *capture));
            (Some(choices), wanted)
        }
        Some(row) => {
            let offered = kind.map_or_else(Vec::new, DeviceKind::capture_backends);
            let choices = choices(offered, &row.value);
            let wanted = draft
                .and_then(|draft| draft.capture)
                .filter(|capture| changes(&choices, &row.value, *capture));
            (Some(choices), wanted)
        }
        None => (None, None),
    };
    let touch_change = touch_wanted.map_or(BackendChange::Keep, BackendChange::To);
    let capture_change = capture_wanted.map_or(BackendChange::Keep, BackendChange::To);
    let nemu_touch_now = backends
        .touch
        .as_ref()
        .is_some_and(|row| row.value == InEffect::Named(TouchBackend::Nemu));
    let unpaired = touch_wanted.is_none()
        && nemu_touch_now
        && capture_wanted.is_some_and(|capture| capture != CaptureBackend::Nemu);
    let (touch_file, capture_file) = use_file_value(backends, open);
    let touch = backends.touch.as_ref().zip(touch_choices).map(|(row, choices)| {
        row_edit(choices, &row.value, touch_wanted, open && row.settable, touch_file)
    });
    let capture = backends.capture.as_ref().zip(capture_choices).map(|(row, choices)| {
        row_edit(choices, &row.value, capture_wanted, open && row.settable, capture_file)
    });
    let question = unpaired.then(|| {
        let choices: Vec<TouchBackend> = touch_offered
            .iter()
            .copied()
            .filter(|touch| *touch != TouchBackend::Nemu)
            .collect();
        let asked = draft.and_then(|draft| draft.asked).filter(|asked| choices.contains(asked));
        Question {
            picked: asked.and_then(|asked| choices.iter().position(|touch| *touch == asked)),
            apply: asked
                .filter(|_| sendable)
                .map(|asked| (BackendChange::To(asked), capture_change)),
            choices,
        }
    });
    let anything = touch_wanted.is_some() || capture_wanted.is_some();
    BackendEdit {
        touch,
        capture,
        paired: nemu_picked && capture_wanted == Some(CaptureBackend::Nemu),
        question,
        apply: (sendable && anything && !unpaired).then_some((touch_change, capture_change)),
        state,
    }
}

/// The choices of a box: the backends `offered`, after what is in effect when that is none of
/// them, a word without a name here included.
fn choices<T: Copy + PartialEq>(offered: Vec<T>, now: &InEffect<T>) -> Vec<Choice<T>> {
    let mut choices = Vec::new();
    match now {
        InEffect::Named(backend) if !offered.contains(backend) => {
            choices.push(Choice::Backend(*backend));
        }
        InEffect::Word(word) => choices.push(Choice::Word(word.clone())),
        InEffect::Named(_) => {}
    }
    choices.extend(offered.into_iter().map(Choice::Backend));
    choices
}

/// Whether a box asking for `wanted` changes anything: a backend it offers, not the one in
/// effect.
fn changes<T: Copy + PartialEq>(choices: &[Choice<T>], now: &InEffect<T>, wanted: T) -> bool {
    choices.contains(&Choice::Backend(wanted)) && *now != InEffect::Named(wanted)
}

fn row_edit<T: Copy + PartialEq>(
    choices: Vec<Choice<T>>,
    now: &InEffect<T>,
    wanted: Option<T>,
    enabled: bool,
    file_value: Option<UseFileValue>,
) -> RowEdit<T> {
    let in_effect = choices.iter().position(|choice| choice.is(now));
    let drafted = wanted.and_then(|wanted| {
        choices.iter().position(|choice| *choice == Choice::Backend(wanted))
    });
    RowEdit {
        shown: drafted.or(in_effect).unwrap_or(0),
        drafted: drafted.is_some(),
        choices,
        in_effect,
        enabled,
        file_value,
    }
}

/// Whether "Use the file's value" on a row of the group of `backends` switches the backend whose
/// open `failed`: what the rescue bar asks before it points to it for a fence a switch lifts
/// (#402 HS-5c, `Model::rescue_view`). The touch for the touch's open, the capture for the
/// capture's, either for MuMu's own pair, which is both. Each row's offer is the group's own
/// (`use_file_value`): it clears that row, and the other too when it clears both. A cleared row
/// switches when the file's value under it is not the one in effect, or does not read; a clear
/// back to the same values the Runtime commits at once, with no switch, and the fence stays.
pub fn file_value_switches(backends: &InstanceBackends, failed: &FailedStep) -> bool {
    let (Some(touch), Some(capture)) = (&backends.touch, &backends.capture) else {
        return false;
    };
    let (touch_offer, capture_offer) = use_file_value(backends, true);
    [touch_offer, capture_offer].into_iter().flatten().any(|offer| {
        let touch_switched =
            matches!(offer.touch, BackendChange::BackToFile) && file_value_differs(touch);
        let capture_switched =
            matches!(offer.capture, BackendChange::BackToFile) && file_value_differs(capture);
        match failed {
            FailedStep::TouchOpen => touch_switched,
            FailedStep::CaptureOpen => capture_switched,
            FailedStep::NemuOpen => touch_switched || capture_switched,
            FailedStep::TouchCheck | FailedStep::CaptureCheck | FailedStep::Other(_) => false,
        }
    })
}

/// Whether clearing `row`'s online value brings back another backend than the one in effect:
/// the file's value under it is not that one, or does not read.
fn file_value_differs<T: PartialEq>(row: &BackendRow<T>) -> bool {
    row.online.as_ref().and_then(|online| online.file_value.as_ref()) != Some(&row.value)
}

/// "Use the file's value" of each row whose value is an online one. Clearing only the one
/// online row brings back the file's pair, which actingd checked. With both online, clearing
/// one leaves the other's online value beside the first's file value: when that could leave
/// MuMu's own touch without MuMu's own capture, or the file's value under it does not read,
/// both are cleared.
fn use_file_value(
    backends: &InstanceBackends,
    open: bool,
) -> (Option<UseFileValue>, Option<UseFileValue>) {
    let (Some(touch), Some(capture)) = (&backends.touch, &backends.capture) else {
        return (None, None);
    };
    let touch_online = touch.source == SettingSource::Online;
    let capture_online = capture.source == SettingSource::Online;
    let nemu_touch = InEffect::Named(TouchBackend::Nemu);
    let nemu_capture = InEffect::Named(CaptureBackend::Nemu);
    let touch_file = touch.online.as_ref().and_then(|online| online.file_value.as_ref());
    let capture_file = capture.online.as_ref().and_then(|online| online.file_value.as_ref());
    let touch_alone = !capture_online
        || touch_file.is_some_and(|file| *file != nemu_touch || capture.value == nemu_capture);
    let capture_alone = !touch_online
        || capture_file.is_some_and(|file| touch.value != nemu_touch || *file == nemu_capture);
    let touch_offer = touch_online.then(|| UseFileValue {
        both: !touch_alone,
        touch: BackendChange::BackToFile,
        capture: if touch_alone { BackendChange::Keep } else { BackendChange::BackToFile },
        enabled: open && touch.settable && (touch_alone || capture.settable),
    });
    let capture_offer = capture_online.then(|| UseFileValue {
        both: !capture_alone,
        touch: if capture_alone { BackendChange::Keep } else { BackendChange::BackToFile },
        capture: BackendChange::BackToFile,
        enabled: open && capture.settable && (capture_alone || touch.settable),
    });
    (touch_offer, capture_offer)
}

/// Where the group of `backends` stands: its own switch out or awaited first, then what keeps
/// it shown only, then the device's operation or its picture's refresh out from here
/// (`device`), then another change of settings out. Of a switch, `device` names only this
/// group's own, which the first already said.
fn group_state(
    backends: &InstanceBackends,
    actions: &Actions,
    device: Option<DeviceBusy>,
) -> GroupState {
    let ours = actions.flow.field() == Some(Field::Backends)
        && actions.backend_said_of.as_deref() == Some(backends.instance_id());
    if ours {
        match actions.flow {
            ConfigFlow::InFlight(_) => return GroupState::Switching,
            ConfigFlow::Rereading(Reread::Switch, _) => {
                let over = actions.switch.as_ref().is_some_and(|pending| pending.over);
                return GroupState::Unconfirmed { over };
            }
            ConfigFlow::Rereading(..) => return GroupState::Rereading,
            ConfigFlow::Idle | ConfigFlow::Confirming { .. } => {}
        }
    }
    if backends.kind.is_err() {
        GroupState::KindUnread
    } else if backends.target().is_none() {
        GroupState::RowUnread
    } else if let Some(DeviceBusy::Rescue(_)) = device {
        GroupState::Rescuing
    } else if device == Some(DeviceBusy::Refresh) {
        GroupState::Refreshing
    } else if !actions.flow.open() {
        GroupState::OtherWrite
    } else {
        GroupState::Open
    }
}

/// One preset of the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetOption {
    pub name: String,
    pub current: bool,
}

/// What is in effect, the first that applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetState {
    Named(String),
    /// No preset, and the configuration file holds the learning mode.
    CustomFileFull,
    /// No preset, and the configuration file names how many tasks run at once.
    CustomFileConcurrency,
    /// No preset otherwise: every setting as it is in effect.
    Custom(Vec<PresetMember>),
}

/// `read` of the Runtime `link` names, unless the reads since failed (`failed`): an
/// older preset would pose as the present.
pub fn preset_view(
    link: &Link,
    read: Option<&ConfigRead>,
    failed: bool,
    actions: &Actions,
) -> PresetView {
    if !matches!(link, Link::Online { .. }) {
        return PresetView::NotRead;
    }
    if failed {
        return PresetView::Unreadable;
    }
    let Some(read) = read else {
        return PresetView::NotRead;
    };
    let Ok(preset) = &read.preset else {
        return PresetView::Unreadable;
    };
    let mut options: Vec<PresetOption> = preset
        .names()
        .map(|name| PresetOption {
            name: name.to_owned(),
            current: preset.current.as_deref() == Some(name),
        })
        .collect();
    options.sort_by_key(|option| {
        PRESET_ORDER
            .iter()
            .position(|name| *name == option.name)
            .unwrap_or(PRESET_ORDER.len())
    });
    let state = match &preset.current {
        Some(name) => PresetState::Named(name.clone()),
        None if preset.file_holds_full() => PresetState::CustomFileFull,
        None if preset.file_fixes_concurrency() => PresetState::CustomFileConcurrency,
        None => PresetState::Custom(preset.members.clone()),
    };
    let (can_write, confirming) = match &actions.flow {
        ConfigFlow::Idle => (true, None),
        ConfigFlow::Confirming { name } => (true, Some(name.clone())),
        ConfigFlow::InFlight(_) | ConfigFlow::Rereading(..) => (false, None),
    };
    let back_to_file = preset.members.iter().any(|member| member.source == SettingSource::Online);
    let stepper = stepper_view(&preset.members, actions.draft.as_ref());
    PresetView::Read { options, state, can_write, back_to_file, confirming, stepper }
}

/// An account's rules panel now, before its words (`Model::rules_view`). Nothing an older
/// snapshot said of the rules shows while the reads fail, as on the settings page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulesView {
    /// No fact snapshot of this owner epoch has come yet.
    Reading,
    /// The snapshot reads since the last one that came failed. `rereading`: a change of this
    /// account's rules awaits a snapshot that does not come, so what became of it is not known.
    ReadFailed { rereading: bool },
    /// The snapshot that came reports no configuration at all.
    Unreported,
    Read(AccountRules),
}

/// The rules of one account the newest `Status` lists, as the newest snapshot has them and the
/// presses left them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRules {
    /// The account's instance, which every change of its rules names.
    pub instance_id: String,
    /// Why none of them can be changed now, if anything holds them all.
    pub hold: Option<RulesHold>,
    pub quiet: QuietRule,
    /// The quiet times of every account, the host's own list, which the panel only says it has
    /// or not, pointing at the settings page that changes them (UI-3e1-c); or that it does not
    /// read (why, for the log once).
    pub host_quiet: QuietRead,
    pub idle: IdleRule,
    /// How long it has no task before it rests at home, while the idle action in effect uses it
    /// (Workflow #526): none otherwise.
    pub gap: Option<GapRule>,
    /// Of an account whose emulator the Runtime starts, which only a discovery-bound MuMu
    /// instance's is (`InstanceLive::emulator_controls`): none of any other, which cannot have it
    /// on.
    pub start: Option<StartRule>,
    /// Workflow #526 standby: its Runtime declares the revision whose Lab names the package an idle
    /// application rests by (`acui_source::standby::offered`), so the panel has that section
    /// (`super::standby`); not while what it declares does not read.
    pub standby: bool,
    /// External runners L1: its Runtime declares the revision whose Lab attaches each external
    /// runner to one application (`acui_source::runner_change::attach_offered`), so the panel has the
    /// section of the runners attached to this one (`super::runners`); not while what it declares
    /// does not read.
    pub runners: bool,
}

/// Why no rule of an account can be changed now, the first that holds in this order; then each
/// rule's own row says whether the Runtime takes a change of it while it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RulesHold {
    /// A switch of a device's backends is out or awaits its snapshot, which every other change
    /// of settings waits for (HS-U, D-19): its device's account, `None` when the newest
    /// `Status` does not list it.
    Switching { account: Option<String> },
    /// A change of one of this account's own rules is out or awaits its snapshot: its line says
    /// so.
    OwnWrite,
    /// Another change of settings is out or awaits its snapshot: another account's rule, the
    /// top bar's, the evidence days', or one of every account's quiet times.
    OtherWrite,
    /// A change of settings was taken and no snapshot read after it has come (`rows_behind`).
    RowsBehind,
}

/// A list of quiet times as its editor offers it: an account's own on its rules panel, or every
/// account's on the settings page (`HostQuiet`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuietRule {
    /// Its list in effect, where it comes from and whether the Runtime takes a change of it; or
    /// that it does not read, which is shown so and never changed (why, for the log once).
    pub read: QuietRead,
    /// A change can be sent now: nothing holds the rules (or every account's quiet times), and
    /// the list reads and is settable.
    pub can_write: bool,
    /// "Back to the file's setting", while the list in effect is an online one.
    pub back_to_file: bool,
    /// "Delete all" can be pressed: a change can be sent, and there is a time to delete.
    pub can_clear: bool,
    /// Its first press asked, and it can still be pressed.
    pub confirming: bool,
    /// The form of a time to add, while it is open for this list.
    pub form: Option<QuietFormView>,
    /// What the last change of it from here came to: of an account's, while this account was the
    /// last one written; one taken only until a snapshot read after it shows the list.
    pub said: Option<Said>,
}

/// The list read, with whether a change can be sent now (`open`), whether its "delete all" asked
/// (`asked`), its form while open for it and what its last change came to, as its editor offers it.
fn quiet_rule(
    read: QuietRead,
    open: bool,
    asked: bool,
    form: Option<QuietFormView>,
    said: Option<Said>,
) -> QuietRule {
    let (can_write, back_to_file, any) = match &read {
        QuietRead::Read { list, source, settable } => {
            (open && *settable, *source == SettingSource::Online, !list.is_empty())
        }
        QuietRead::Unread(_) => (false, false, false),
    };
    let can_clear = can_write && any;
    QuietRule {
        read,
        can_write,
        back_to_file,
        can_clear,
        confirming: can_clear && asked,
        form,
        said,
    }
}

/// The form of a quiet time to add, as its editor shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuietFormView {
    /// The days it starts on, `days[0]` Monday through `days[6]` Sunday.
    pub days: [bool; 7],
    pub start: String,
    pub end: String,
    /// "Whole day" is ticked: the two fields are greyed out and not read.
    pub whole_day: bool,
    /// Why the last "add" sent nothing, until the form is changed.
    pub problem: Option<FormProblem>,
}

/// Why "add" sent nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormProblem {
    /// No day is ticked.
    NoDay,
    /// A time is not hours and minutes of a day.
    NotTime,
    /// "Whole day" is not ticked, and the end is the start (UI-3e1-c): a whole day is only what
    /// that box asks for.
    SameTimes,
    /// The list with it is longer than one value of a setting may be.
    TooBig,
    /// The Runtime's own parser does not take the list with it: most likely more times than a
    /// list holds (the log says why).
    NotTaken,
}

/// The settings page's quiet times of every account (UI-3e1-c), first in its everyday group:
/// why none can be changed now, if anything holds them (never `RulesHold::OwnWrite` but while a
/// change of them is out or awaits its snapshot, which their line says), and the list as its
/// editor offers it, on the same terms as an account's own on its rules panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostQuiet {
    pub hold: Option<RulesHold>,
    pub quiet: QuietRule,
}

/// An account's idle action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdleRule {
    /// The action in effect, where it comes from and whether the Runtime takes a change of it;
    /// `None` when it does not read: shown so, never changed.
    pub now: Option<RuleSetting<IdleNow>>,
    /// Which choices it is offered, by its device and its Runtime (Workflow #526).
    pub offer: IdleOffer,
    /// Why what the Runtime declares does not read, while it does not: for the log.
    pub declared_unread: Option<String>,
    /// Why what it drives is not known, while it is not: for the log.
    pub drives_unread: Option<String>,
    /// A change can be sent now: nothing holds the rules, and it reads and is settable. Any
    /// choice offered replaces stopping the emulator, which is not one here.
    pub can_write: bool,
    /// "Back to the file's setting", while the action in effect is an online one.
    pub back_to_file: bool,
    /// The account drives no device of its own: the Runtime's idle check passes it over, so an
    /// action does nothing for it (D-12).
    pub no_device: bool,
    /// A pause holds it, its own or every account's: no idle action is taken meanwhile.
    pub paused: bool,
    /// What the last change of it from here came to, as of `QuietRule::said`.
    pub said: Option<Said>,
}

/// How long an account has no task before it rests at home, as its field offers it. "Save" goes by
/// the same rules as the evidence days'.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GapRule {
    /// The value in effect, why it cannot be changed here when it cannot, and what it cannot exceed.
    pub gap: RestGap,
    /// What the field holds instead of the value, as typed.
    pub draft: Option<String>,
    /// A change can be sent now: nothing holds the rules, and the Runtime takes one.
    pub can_write: bool,
    /// Whether "save" would change anything, or say why not (`RestGap::changes`).
    pub can_save: bool,
    /// "Back to the file's setting", while the value in effect is an online one.
    pub back_to_file: bool,
    /// What the last change of it from here came to, as of `QuietRule::said`.
    pub said: Option<Said>,
}

/// Whether the Runtime starts and watches an account's emulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartRule {
    /// Whether it is on in effect, from where and whether the Runtime takes a change of it;
    /// `None` when it does not read: shown so, never changed.
    pub now: Option<RuleSetting<bool>>,
    /// A change can be sent now: nothing holds the rules, and it reads and is settable.
    pub can_write: bool,
    /// The idle action in effect stops the emulator, which the Runtime takes only with this on:
    /// "off" and "back to the file's setting" are not offered, and the idle action is the
    /// person's to change first (D-11).
    pub held_on: bool,
    /// "Back to the file's setting", while the value in effect is an online one.
    pub back_to_file: bool,
    /// What the last change of it from here came to, as of `QuietRule::said`.
    pub said: Option<Said>,
}

/// The rules of `instance`, an account of `instances`, the newest `Status`'s, as `read` has
/// them unless the reads since failed (`failed`), and as the presses left them; `paused` when a
/// pause holds it, its own or every account's. Nothing holds them but another change of settings
/// out or awaited and rows behind a change taken: not the account's device, its gate, its doing
/// or a pause (v11 B.2 H3).
pub fn rules_view(
    read: Option<&ConfigRead>,
    failed: bool,
    instance: &InstanceLive,
    instances: &[InstanceLive],
    paused: bool,
    actions: &Actions,
) -> RulesView {
    let id = instance.instance_id.as_str();
    let ours = actions.rules_target.as_deref() == Some(id);
    if failed {
        let rereading = ours && matches!(actions.flow, ConfigFlow::Rereading(_, Field::Rules(_)));
        return RulesView::ReadFailed { rereading };
    }
    let Some(read) = read else {
        return RulesView::Reading;
    };
    let Some(settings) = &read.settings else {
        return RulesView::Unreported;
    };
    let hold = rules_hold(ours, instances, actions);
    let open = hold.is_none();
    let said = |item: RuleItem| actions.rules_said(id, item).cloned();
    let quiet = quiet_rule(
        settings.quiet(id),
        open,
        actions.rules_confirm.as_deref() == Some(id),
        actions.quiet_form.view(&QuietOf::Instance(id.to_owned())),
        said(RuleItem::Quiet),
    );
    let idle_now = settings.idle(id);
    let stops_emulator =
        idle_now.as_ref().is_some_and(|now| now.value == IdleNow::StopEmulator);
    let offer = read.idle_offer(id);
    let idle = IdleRule {
        offer,
        declared_unread: read.config_revision.as_ref().err().cloned(),
        drives_unread: read.drives(id).err(),
        can_write: open && idle_now.as_ref().is_some_and(|now| now.settable),
        back_to_file: idle_now.as_ref().is_some_and(|now| now.source == SettingSource::Online),
        no_device: !instance.physical,
        paused,
        said: said(RuleItem::Idle),
        now: idle_now,
    };
    let gap = read.rest_gap(id).map(|gap| {
        let held = actions.gap_draft.as_ref().filter(|held| held.owner == id);
        let draft = held.map(|held| &held.draft);
        GapRule {
            can_write: open && gap.changeable(),
            can_save: draft.is_some_and(|draft| !draft.applied && gap.changes(&draft.text)),
            back_to_file: gap.online(),
            draft: draft.map(|draft| draft.text.clone()),
            said: said(RuleItem::RestGap),
            gap,
        }
    });
    let start = instance.emulator_controls.start.then(|| {
        let now = settings.start_row(id);
        StartRule {
            can_write: open && now.as_ref().is_some_and(|now| now.settable),
            held_on: stops_emulator,
            back_to_file: now.as_ref().is_some_and(|now| now.source == SettingSource::Online),
            said: said(RuleItem::Start),
            now,
        }
    });
    RulesView::Read(AccountRules {
        instance_id: id.to_owned(),
        hold,
        quiet,
        host_quiet: settings.host_quiet(),
        idle,
        gap,
        start,
        standby: acui_source::standby::offered(read.config_revision.as_ref().ok().copied()),
        runners: acui_source::runner_change::attach_offered(read.config_revision.as_ref().ok().copied()),
    })
}

/// Why no rule can be changed now (`RulesHold`), `ours` when the rules' lines speak of the
/// account the panel shows. A change of every account's quiet times is another's.
fn rules_hold(ours: bool, instances: &[InstanceLive], actions: &Actions) -> Option<RulesHold> {
    settings_hold(|field| ours && matches!(field, Field::Rules(_)), instances, actions)
}

/// Why a change of settings derived from the rows cannot go out now (`RulesHold`): `own` says
/// which field's change out or awaited is the editor's own, which its line says. The global
/// ticket of settings is out exactly while the flow is not open, and its field says whose it is.
fn settings_hold(
    own: impl Fn(Field) -> bool,
    instances: &[InstanceLive],
    actions: &Actions,
) -> Option<RulesHold> {
    let hold = match actions.flow.field() {
        Some(Field::Backends) => {
            let account = actions.backend_said_of.as_ref().and_then(|of| {
                instances
                    .iter()
                    .find(|instance| instance.instance_id == *of)
                    .map(|instance| instance.alias.clone())
            });
            RulesHold::Switching { account }
        }
        Some(field) if own(field) => RulesHold::OwnWrite,
        Some(
            Field::Rules(_)
            | Field::TopBar
            | Field::EvidenceDays
            | Field::HostQuiet
            | Field::AdbGate,
        ) => RulesHold::OtherWrite,
        None if actions.rows_behind => RulesHold::RowsBehind,
        None => return None,
    };
    Some(hold)
}

/// The settings page's quiet times of every account, as `settings`, the newest snapshot's unless
/// the reads since failed, has them and the presses left them (UI-3e1-c): held as an account's
/// rules are, by any other change of settings out or awaited and by rows behind one taken, a
/// switch of backends naming its device's account of `instances`; its own change out or awaited
/// says so on its own line (`Field::HostQuiet`), which no account's change touches.
pub fn host_quiet_view(
    settings: &SettingsRead,
    instances: &[InstanceLive],
    actions: &Actions,
) -> HostQuiet {
    let hold = settings_hold(|field| field == Field::HostQuiet, instances, actions);
    let quiet = quiet_rule(
        settings.host_quiet(),
        hold.is_none(),
        actions.host_confirm,
        actions.quiet_form.view(&QuietOf::Host),
        actions.said.get(&SaidAt::Settings(Field::HostQuiet)).cloned(),
    );
    HostQuiet { hold, quiet }
}

/// What a write's thread hands back.
enum Written {
    Pause(PauseOutcome),
    Resume(ResumeOutcome),
    Config(ConfigOutcome),
    Rest(RestOutcome),
    /// The write panicked: whether it got out is not known.
    Panicked(String),
    NoThread(String),
}

impl Written {
    fn said(self, write: Write) -> Said {
        match self {
            Self::Rest(RestOutcome::Confirmed { .. }) => Said::ConfigApplied,
            Self::Rest(RestOutcome::Unverified(_)) => Said::UnconfirmedSeeNow,
            Self::Rest(RestOutcome::Changed(_)) => Said::NotSent { not_this_root: false },
            Self::Rest(RestOutcome::Unchanged) => Said::NotApplied,
            Self::Rest(RestOutcome::Rejected(ConfigOutcome::Unconfirmed(_))) => Said::Unconfirmed,
            Self::Rest(RestOutcome::Rejected(outcome)) => Self::Config(outcome).said(write),
            // A global pause has no stages: 0.12.73 and 0.12.74 answer it with no cause, and one
            // still on its way or kept at a shutdown would hold all the same.
            Self::Pause(
                PauseOutcome::Applied { .. }
                | PauseOutcome::Standing { .. }
                | PauseOutcome::KeptAtShutdown { .. },
            ) => Said::PauseApplied,
            Self::Pause(PauseOutcome::LiftedByResume { .. }) => Said::PauseLifted,
            Self::Pause(PauseOutcome::Failed(failure)) => {
                Said::PauseFailed { code: refusal(&failure).to_owned() }
            }
            Self::Pause(PauseOutcome::Refused(failure)) => {
                let code = refusal(&failure);
                if code == ALREADY_PAUSED {
                    Said::AlreadyPaused
                } else {
                    Said::Refused { write, code: code.to_owned() }
                }
            }
            Self::Resume(ResumeOutcome::Resumed { .. }) => Said::Resumed,
            Self::Resume(ResumeOutcome::Refused(failure)) => {
                let code = refusal(&failure);
                if failure.code == RUNTIME_OPERATION_UNSUPPORTED {
                    Said::Unsupported
                } else if PAUSE_MOVED.contains(&code) {
                    Said::PauseMoved
                } else {
                    Said::Refused { write, code: code.to_owned() }
                }
            }
            Self::Pause(PauseOutcome::NotSent(failure))
            | Self::Resume(ResumeOutcome::NotSent(failure)) => {
                Said::NotSent { not_this_root: identity::not_this_root(&failure) }
            }
            Self::Pause(PauseOutcome::Unconfirmed(_))
            | Self::Resume(ResumeOutcome::Unconfirmed(_)) => Said::Unconfirmed,
            Self::Config(ConfigOutcome::Applied { .. }) => Said::ConfigApplied,
            Self::Config(ConfigOutcome::Conflict { .. }) => Said::Rereading(Reread::Conflict),
            // What a refusal of a switch says of the backends comes before its class.
            Self::Config(ConfigOutcome::Refused(ConfigRefusal { backend: Some(backend), .. }))
                if write.switches_backends() =>
            {
                Said::BackendRefused(backend)
            }
            Self::Config(ConfigOutcome::Refused(refused)) => match refused.why {
                RefusalWhy::Other => {
                    Said::Refused { write, code: refusal(&refused.failure).to_owned() }
                }
                why => Said::ConfigRefused(why),
            },
            Self::Config(ConfigOutcome::NotSent(failure)) => {
                Said::NotSent { not_this_root: identity::not_this_root(&failure) }
            }
            // A switch may still go on: only a `Status` that shows it over lets a snapshot
            // judge it. The thread's panic too, which brings no answer at all.
            Self::Config(ConfigOutcome::Unconfirmed(_)) | Self::Panicked(_) => match write {
                Write::Configure { field: Field::Rules(RuleItem::RestMember), .. } => Said::Unconfirmed,
                Write::Configure { field: Field::Backends, .. } => Said::Rereading(Reread::Switch),
                Write::Configure { based_on, .. } => {
                    Said::Rereading(Reread::Unconfirmed { based_on })
                }
                Write::PauseAll | Write::ResumeAll => Said::Unconfirmed,
            },
            Self::NoThread(error) => Said::NoThread { error },
        }
    }

    /// The settings' version a change of them answered with.
    fn applied_version(&self) -> Option<u64> {
        match self {
            Self::Rest(RestOutcome::Confirmed { version }) => Some(*version),
            Self::Config(ConfigOutcome::Applied { version }) => *version,
            _ => None,
        }
    }

    /// Into the technical log: what went as it should, and the refusals that only
    /// say the state moved on, without lighting up the log's place on the windows;
    /// the rest as the problems they are.
    fn log(&self, write: Write, ticket: Ticket) {
        let prefix = format!("ticket {}", ticket.0);
        match self {
            Self::Rest(RestOutcome::Confirmed { version }) => report::log_quiet(
                write.thread(),
                &format!("{prefix}: rest member confirmed by snapshot at version {version}"),
            ),
            Self::Rest(RestOutcome::Unchanged) => {
                report::log_quiet(write.thread(), &format!("{prefix}: same rest member; not sent"));
            }
            Self::Rest(RestOutcome::Changed(why)) => {
                report::log(write.thread(), &format!("{prefix}: rest member not sent: {}", why.line()));
            }
            Self::Rest(RestOutcome::Unverified(why)) => report::log(
                write.thread(),
                &format!("{prefix}: rest member not verified, not sent again: {}", why.line()),
            ),
            Self::Rest(RestOutcome::Rejected(outcome)) => {
                Self::Config(outcome.clone()).log(write, ticket);
            }
            Self::Pause(
                outcome @ (PauseOutcome::Applied { .. }
                | PauseOutcome::Standing { .. }
                | PauseOutcome::LiftedByResume { .. }
                | PauseOutcome::KeptAtShutdown { .. }),
            ) => report::log_quiet(write.thread(), &format!("{prefix}: {}", took_line(outcome))),
            // A global resume carries no cause; one that did is written, by its code.
            Self::Resume(ResumeOutcome::Resumed { revision, cause, .. }) => report::log_quiet(
                write.thread(),
                &match cause {
                    None => format!("{prefix}: resumed at revision {revision}"),
                    Some(cause) => format!(
                        "{prefix}: resumed at revision {revision}, with a cause the top bar does \
                         not read: {}",
                        cause.as_str()
                    ),
                },
            ),
            Self::Pause(PauseOutcome::Failed(failure)) => report::log(
                write.thread(),
                &format!("{prefix}: failed; whether a pause holds, the status tells: {}", failure_line(failure)),
            ),
            Self::Pause(PauseOutcome::Refused(failure))
            | Self::Resume(ResumeOutcome::Refused(failure)) => {
                let code = refusal(failure);
                let line = format!("{prefix}: refused: {}", failure_line(failure));
                if code == ALREADY_PAUSED || PAUSE_MOVED.contains(&code) {
                    report::log_quiet(write.thread(), &line);
                } else {
                    report::log(write.thread(), &line);
                }
            }
            Self::Pause(PauseOutcome::NotSent(failure))
            | Self::Resume(ResumeOutcome::NotSent(failure))
            | Self::Config(ConfigOutcome::NotSent(failure)) => report::log(
                write.thread(),
                &format!("{prefix}: not sent: {}", failure_line(failure)),
            ),
            Self::Config(ConfigOutcome::Applied { version }) => report::log_quiet(
                write.thread(),
                &format!("{prefix}: settings changed, version {version:?}"),
            ),
            Self::Config(ConfigOutcome::Conflict { current }) => report::log_quiet(
                write.thread(),
                &format!("{prefix}: settings moved on, version now {current:?}; nothing changed"),
            ),
            Self::Config(ConfigOutcome::Refused(refused)) => {
                let mut line = format!(
                    "{prefix}: refused: {}, key {:?}, {:?}",
                    failure_line(&refused.failure),
                    refused.key,
                    refused.why,
                );
                // The backends' part, the receipt's whole outcome with it; a request that mixed
                // in anything else is this console's own fault.
                if let Some(backend) = &refused.backend {
                    line.push_str(&format!(
                        "; backends: {:?}, not restored {:?}; outcome: {}",
                        backend.why,
                        backend.not_restored,
                        backend.line(),
                    ));
                    if backend.why == Some(BackendWhy::NotAlone) {
                        line.push_str(
                            "; this console's own fault: its switch mixed in another setting or \
                             another instance's",
                        );
                    }
                }
                report::log(write.thread(), &line);
            }
            Self::Config(ConfigOutcome::Unconfirmed(failure)) if write.switches_backends() => {
                report::log(
                    write.thread(),
                    &format!(
                        "{prefix}: switch unconfirmed, not sent again; the device may still be \
                         switching, so a Status is to show it over first: {}",
                        failure_line(failure)
                    ),
                );
            }
            Self::Pause(PauseOutcome::Unconfirmed(failure))
            | Self::Resume(ResumeOutcome::Unconfirmed(failure))
            | Self::Config(ConfigOutcome::Unconfirmed(failure)) => report::log(
                write.thread(),
                &format!("{prefix}: unconfirmed, not sent again: {}", failure_line(failure)),
            ),
            Self::Panicked(message) => report::log(
                write.thread(),
                &format!("{prefix}: panicked, unconfirmed, not sent again: {message}"),
            ),
            Self::NoThread(error) => {
                report::log(write.thread(), &format!("{prefix}: no thread, not sent: {error}"));
            }
        }
    }
}

/// What the log says of a pause the Runtime answered `Completed`, after its ticket, the top bar's
/// and a card's alike: its revision and, when the receipt said more, what: still on its way at the
/// end of its caller's time, and where it stood and what was in the way; lifted by a resume or
/// kept at a shutdown, and where it stood; or a cause this console does not read, by its code.
fn took_line(outcome: &PauseOutcome) -> String {
    match outcome {
        PauseOutcome::Applied { revision, cause: None } => format!("paused at revision {revision}"),
        PauseOutcome::Applied { revision, cause: Some(code) } => {
            format!("paused at revision {revision}, with a cause this console does not read: {code}")
        }
        PauseOutcome::Standing { revision, stage, in_the_way } => format!(
            "paused at revision {revision}, still on its way at the end of its caller's time, \
             in stage {}; in the way: {}",
            stage_word(*stage),
            in_the_way_words(in_the_way.as_deref()),
        ),
        PauseOutcome::LiftedByResume { revision, stage } => format!(
            "paused at revision {revision}, and lifted by a resume in stage {}: none holds now",
            stage_word(*stage)
        ),
        PauseOutcome::KeptAtShutdown { revision, stage } => format!(
            "paused at revision {revision}, and kept at the Runtime's shutdown in stage {}: the \
             next start restores it",
            stage_word(*stage)
        ),
        // No pause the Runtime took: each has a line of its own.
        PauseOutcome::Refused(failure)
        | PauseOutcome::Failed(failure)
        | PauseOutcome::NotSent(failure)
        | PauseOutcome::Unconfirmed(failure) => failure_line(failure),
    }
}

/// An instance pause's stage as the wire spells it, for the log; one the receipt carried none of
/// this build reads, so.
fn stage_word(stage: Option<PauseStage>) -> &'static str {
    match stage {
        Some(PauseStage::Draining) => "draining",
        Some(PauseStage::Paused) => "paused",
        Some(PauseStage::Released) => "released",
        None => "not read",
    }
}

/// What was in a pause's way, by its words, for the log.
fn in_the_way_words(in_the_way: Option<&[Obstacle]>) -> String {
    match in_the_way {
        None => "not read".to_owned(),
        Some([]) => "nothing".to_owned(),
        Some(words) => words.iter().map(|word| word.as_str()).collect::<Vec<_>>().join(", "),
    }
}

/// What a `Status` said the latest check of a pause still on its way read in its way, by its
/// words, for the log (`PauseWatch::read`): none answered is not nothing in the way
/// (`contracts/scheduling-pause.md` 842-849 at 945727d4), and a Runtime before 0.12.75 answers
/// none at all (`None`).
fn last_check_words(in_the_way: Option<&[Obstacle]>) -> String {
    match in_the_way {
        None => "not answered by this Runtime".to_owned(),
        Some([]) => "none answered".to_owned(),
        Some(words) => words.iter().map(|word| word.as_str()).collect::<Vec<_>>().join(", "),
    }
}

/// A cause of a resume's receipt this console does not read (`ResumeCause::Other`), for the end
/// of a log line: its code; nothing for any other.
fn unread_cause(cause: Option<&ResumeCause>) -> String {
    match cause {
        Some(ResumeCause::Other(code)) => {
            format!(", with a cause this console does not read: {code}")
        }
        _ => String::new(),
    }
}

/// Whether an instance doing `kind` runs something on its device: a scheduled or direct run, or
/// the Runtime's own (its startup flow among them), each of which needs the device connected.
fn runs(kind: ActivityKind) -> bool {
    matches!(kind, ActivityKind::PolicyRun | ActivityKind::DirectRun | ActivityKind::HostRun)
}

/// The code a refusal is known by: the host's own when the receipt names it, which
/// is the one that says why; else the class, else the client's.
fn refusal(failure: &ClientFailure) -> &str {
    failure
        .host
        .as_ref()
        .map(|(code, _)| code.as_str())
        .or(failure.runtime_code.as_deref())
        .unwrap_or(failure.code)
}

/// The "pause all" button. The press may land after the read that turned it off.
pub fn pause_pressed(ui: &Ui) {
    let can_pause = ui.model.borrow().actions_view().can_pause;
    if can_pause {
        send(ui, Write::PauseAll, |root| Written::Pause(pause_global(root)));
    }
}

/// The "put all on duty" button: at once, or the first of two presses.
pub fn resume_pressed(ui: &Ui) {
    let entry = ui.model.borrow().actions_view().resume;
    match entry {
        ResumeEntry::OnePress(target) => send_resume(ui, target),
        ResumeEntry::TwoSteps(target) => {
            ui.model.borrow_mut().actions_mut().confirming = Some(target);
            paint::actions(ui);
        }
        ResumeEntry::Confirming { .. } | ResumeEntry::Off => {}
    }
}

/// The confirming press: of the pause the first press asked about, if it still is the
/// one that holds, since a `Status` that says otherwise ended the confirmation.
pub fn resume_confirmed(ui: &Ui) {
    let entry = ui.model.borrow().actions_view().resume;
    if let ResumeEntry::Confirming { target, .. } = entry {
        send_resume(ui, target);
    }
}

fn send_resume(ui: &Ui, target: PauseTarget) {
    send(ui, Write::ResumeAll, move |root| Written::Resume(resume_paused(root, &target)));
}

/// A card's "pause this account": the pause of that account alone, as "pause all" is the
/// global one. The press may land after the read that turned it off.
pub fn account_pause_pressed(ui: &Ui, alias: &str) {
    let entry = ui.model.borrow().account_entry(alias);
    if matches!(entry, Some(AccountEntry::Pause { offered: true })) {
        let instance_alias = alias.to_owned();
        send_account(ui, alias, AccountWrite::Pause, move |root| {
            AccountWritten::Pause(pause_account(root, &instance_alias))
        });
    }
}

/// A card's "resume this account": the conditional lift of exactly the pause the newest
/// `Status` showed there, as "put all on duty" lifts the global one. At one press, with no
/// confirmation: this console set that pause itself (`account_view`), so there is no other
/// tool's pause to ask about, and the condition keeps it from lifting any other. Whether it was
/// offered, and so sent.
pub fn account_resume_pressed(ui: &Ui, alias: &str) -> bool {
    let entry = ui.model.borrow().account_entry(alias);
    let Some(AccountEntry::Resume { target, offered: true }) = entry else {
        return false;
    };
    send_account(ui, alias, AccountWrite::Resume, move |root| {
        AccountWritten::Resume(resume_paused(root, &target))
    })
}

/// A device row's "pause the whole device" (#524 509d): this console's own pause of each of its
/// members, one after another, each as its card's press, so only a member that card offers the
/// pause now (one still scheduled, with no press out) is sent for. The Runtime pauses accounts
/// and all, never a device. A member that is refused stays scheduled and the others stay paused:
/// nothing is rolled back, its card says why, and the device row says which did not take.
pub fn device_pause_pressed(ui: &Ui, name: &str) {
    let members = ui.model.borrow().device_members(name);
    for alias in members {
        account_pause_pressed(ui, &alias);
    }
}

/// A device row's "resume the whole device": the lift of this console's own pause of each member,
/// each as its card's press; a member under another's pause keeps it, which the row says.
///
/// #524 509x: one member after another, each once the one before has answered (`ResumeChain`),
/// never at once: each lift's reconnect waits for the device for 3 s at most, and members sent
/// together waited for each other's. A member its card no longer offers the resume when its turn
/// comes is passed over. A member refused stays paused, the others stay resumed: nothing is rolled
/// back, its card says why, and the device row names it and why (`DeviceView::not_resumed`).
/// The device's pause is never sent this way: a pause waits for no claim of the device.
pub fn device_resume_pressed(ui: &Ui, name: &str) {
    if ui.model.borrow_mut().actions_mut().resume_chain.is_some() {
        return;
    }
    let members = ui.model.borrow().device_members(name);
    resume_next(ui, ResumeChain::new(members));
}

/// The chain's next member its card offers the resume now, sent, the chain held while its answer
/// is waited for; one whose send issued no ticket is passed over as not offered; none left, no
/// chain.
fn resume_next(ui: &Ui, mut chain: ResumeChain) {
    loop {
        let next = {
            let model = ui.model.borrow();
            chain.next(|alias| {
                matches!(model.account_entry(alias), Some(AccountEntry::Resume { offered: true, .. }))
            })
        };
        let Some(alias) = next else {
            ui.model.borrow_mut().actions_mut().resume_chain = None;
            return;
        };
        // Held before the send: a send that cannot start a thread answers at once, which takes
        // the chain on from there (`resume_chain_on`).
        ui.model.borrow_mut().actions_mut().resume_chain = Some(chain.clone());
        if account_resume_pressed(ui, &alias) {
            return;
        }
        chain.landed(&alias);
    }
}

/// An answer of a card's resume landed for `alias`: when it is the one a whole device's resume
/// waits for, that resume goes on with its next member.
fn resume_chain_on(ui: &Ui, alias: &str) {
    let chain = {
        let mut model = ui.model.borrow_mut();
        let actions = model.actions_mut();
        let waited_for = actions.resume_chain.as_mut().is_some_and(|chain| chain.landed(alias));
        if waited_for {
            actions.resume_chain.take()
        } else {
            None
        }
    };
    if let Some(chain) = chain {
        resume_next(ui, chain);
    }
}

/// What the thread of an account card's press hands back.
enum AccountWritten {
    Pause(PauseOutcome),
    Resume(ResumeOutcome),
    /// The write panicked: whether it got out is not known.
    Panicked(String),
    NoThread(String),
}

impl AccountWritten {
    /// As `Written::said` has it of the top bar's pause and resume.
    fn said(self, write: AccountWrite) -> AccountSaid {
        match self {
            Self::Pause(PauseOutcome::Applied { .. }) => AccountSaid::Paused,
            Self::Pause(PauseOutcome::Standing { stage, in_the_way, .. }) => {
                AccountSaid::PauseStanding { stage, in_the_way }
            }
            Self::Pause(PauseOutcome::LiftedByResume { .. }) => AccountSaid::PauseLifted,
            Self::Pause(PauseOutcome::KeptAtShutdown { .. }) => AccountSaid::PauseKept,
            Self::Pause(PauseOutcome::Failed(failure)) => {
                AccountSaid::PauseFailed { code: refusal(&failure).to_owned() }
            }
            Self::Pause(PauseOutcome::Refused(failure)) => {
                let code = refusal(&failure);
                if code == ALREADY_PAUSED {
                    AccountSaid::AlreadyPaused
                } else {
                    AccountSaid::Refused { write, code: code.to_owned() }
                }
            }
            Self::Resume(ResumeOutcome::Resumed { cause, device_failure, .. }) => {
                AccountSaid::Resumed { cause, device_failure }
            }
            Self::Resume(ResumeOutcome::Refused(failure)) => {
                let code = refusal(&failure);
                if failure.code == RUNTIME_OPERATION_UNSUPPORTED {
                    AccountSaid::Unsupported
                } else if PAUSE_MOVED.contains(&code) {
                    AccountSaid::PauseMoved
                } else {
                    AccountSaid::Refused { write, code: code.to_owned() }
                }
            }
            Self::Pause(PauseOutcome::NotSent(failure))
            | Self::Resume(ResumeOutcome::NotSent(failure)) => {
                AccountSaid::NotSent { not_this_root: identity::not_this_root(&failure) }
            }
            Self::Pause(PauseOutcome::Unconfirmed(_))
            | Self::Resume(ResumeOutcome::Unconfirmed(_))
            | Self::Panicked(_) => AccountSaid::Unconfirmed,
            Self::NoThread(error) => AccountSaid::NoThread { error },
        }
    }

    /// Into the technical log, naming the account, as `Written::log` does the top bar's: what
    /// went as it should, a pause still on its way, lifted or kept during its stages, a lift that
    /// found the account held again or its device held by a player, one whose receipt says why
    /// nothing connected (its pause not finished up, or an iOS handset), and the refusals that only
    /// say the state moved on quietly; the rest, a pause whose stages failed and a reconnect that
    /// failed after a lift included, as the problems they are. A cause of a lift's receipt this
    /// console does not read is written by its code.
    fn log(&self, alias: &str, write: AccountWrite, ticket: Ticket) {
        let thread = write.thread();
        let prefix = format!("ticket {} of {alias}", ticket.0);
        match self {
            Self::Pause(
                outcome @ (PauseOutcome::Applied { .. }
                | PauseOutcome::Standing { .. }
                | PauseOutcome::LiftedByResume { .. }
                | PauseOutcome::KeptAtShutdown { .. }),
            ) => report::log_quiet(thread, &format!("{prefix}: {}", took_line(outcome))),
            Self::Pause(PauseOutcome::Failed(failure)) => report::log(
                thread,
                &format!("{prefix}: failed; whether a pause holds, the status tells: {}", failure_line(failure)),
            ),
            Self::Resume(ResumeOutcome::Resumed { revision, cause, device_failure }) => {
                let unread = unread_cause(cause.as_ref());
                match resumed_device(cause.as_ref(), device_failure.as_deref()) {
                    ResumedDevice::Fine => report::log_quiet(
                        thread,
                        &format!("{prefix}: resumed at revision {revision}{unread}"),
                    ),
                    ResumedDevice::WithoutReconnect => report::log_quiet(
                        thread,
                        &format!(
                            "{prefix}: resumed at revision {revision}; its pause had not \
                             finished up, so nothing reconnected: \
                             scheduling_resume_without_reconnect"
                        ),
                    ),
                    ResumedDevice::WithoutBackend => report::log_quiet(
                        thread,
                        &format!(
                            "{prefix}: resumed at revision {revision}; an iOS handset, which \
                             this Runtime has no backend for, so nothing connected: \
                             scheduling_resume_without_backend"
                        ),
                    ),
                    ResumedDevice::ReconnectDeferred => report::log_quiet(
                        thread,
                        &format!(
                            "{prefix}: resumed at revision {revision}; another application \
                             of the device held it, so its reconnect follows once the device \
                             is free: scheduling_resume_reconnect_deferred"
                        ),
                    ),
                    ResumedDevice::HeldAgain => report::log_quiet(
                        thread,
                        &format!(
                            "{prefix}: resumed, and held again by its first-start pause at \
                             revision {revision}, not applied before: \
                             dispatch_paused_instance{unread}"
                        ),
                    ),
                    ResumedDevice::PlayerHolds => report::log_quiet(
                        thread,
                        &format!(
                            "{prefix}: resumed at revision {revision}; a player holds the \
                             device, so nothing reconnected: player_hold_active{unread}"
                        ),
                    ),
                    ResumedDevice::EmulatorNotRunning => report::log_quiet(
                        thread,
                        &format!(
                            "{prefix}: resumed at revision {revision}; its emulator is not \
                             running, so nothing connected: instance_not_running{unread}"
                        ),
                    ),
                    ResumedDevice::ReconnectFailed(code) => report::log(
                        thread,
                        &format!(
                            "{prefix}: resumed at revision {revision}; the device's reconnect \
                             failed: {code}{unread}"
                        ),
                    ),
                }
            }
            Self::Pause(PauseOutcome::Refused(failure))
            | Self::Resume(ResumeOutcome::Refused(failure)) => {
                let code = refusal(failure);
                let line = format!("{prefix}: refused: {}", failure_line(failure));
                if code == ALREADY_PAUSED || PAUSE_MOVED.contains(&code) {
                    report::log_quiet(thread, &line);
                } else {
                    report::log(thread, &line);
                }
            }
            Self::Pause(PauseOutcome::NotSent(failure))
            | Self::Resume(ResumeOutcome::NotSent(failure)) => {
                report::log(thread, &format!("{prefix}: not sent: {}", failure_line(failure)));
            }
            Self::Pause(PauseOutcome::Unconfirmed(failure))
            | Self::Resume(ResumeOutcome::Unconfirmed(failure)) => report::log(
                thread,
                &format!("{prefix}: unconfirmed, not sent again: {}", failure_line(failure)),
            ),
            Self::Panicked(message) => report::log(
                thread,
                &format!("{prefix}: panicked, unconfirmed, not sent again: {message}"),
            ),
            Self::NoThread(error) => {
                report::log(thread, &format!("{prefix}: no thread, not sent: {error}"));
            }
        }
    }
}

/// One press of an account card's own button, once, on a thread of its own, under a ticket of
/// that account's, as `send` sends the top bar's: a thread the system refuses is the press's
/// answer at once, in red, and a panic in the write is an answer as well. Whether a ticket was
/// issued, and so an answer is to land (#524 509x: what a whole device's resume waits for).
fn send_account(
    ui: &Ui,
    alias: &str,
    write: AccountWrite,
    work: impl FnOnce(&Path) -> AccountWritten + Send + 'static,
) -> bool {
    let Ok(launcher) = &ui.launcher else {
        return false;
    };
    let Some(ticket) = ui.model.borrow_mut().actions_mut().account_begin(alias, write) else {
        return false;
    };
    let root = launcher.state_root.clone();
    let worker_alias = alias.to_owned();
    let spawned = spawn_worker(write.thread(), move || {
        let alias = worker_alias;
        let written = match catch_unwind(AssertUnwindSafe(|| work(&root))) {
            Ok(written) => written,
            Err(panic) => AccountWritten::Panicked(panic_message(&*panic)),
        };
        written.log(&alias, write, ticket);
        report::post(write.thread(), move || {
            if let Some(ui) = ui::current() {
                account_landed(&ui, &alias, write, ticket, written);
            }
        });
    });
    match spawned {
        Ok(()) => paint::cards(ui),
        Err(error) => {
            let written = AccountWritten::NoThread(error.to_string());
            written.log(alias, write, ticket);
            account_landed(ui, alias, write, ticket, written);
        }
    }
    true
}

/// An account's answer, on the event loop, as `landed` takes the top bar's: one whose ticket a
/// restart let go changes nothing shown, and only the log had it.
fn account_landed(
    ui: &Ui,
    alias: &str,
    write: AccountWrite,
    ticket: Ticket,
    written: AccountWritten,
) {
    let said = written.said(write);
    let counted = ui.model.borrow_mut().actions_mut().account_settle(alias, ticket, said);
    if counted {
        super::wrote(ui);
        paint::cards(ui);
        if write == AccountWrite::Resume {
            resume_chain_on(ui, alias);
        }
    } else {
        report::log_quiet(
            write.thread(),
            &format!(
                "ticket {} of {alias}: its answer came after a restart, and counts for nothing",
                ticket.0
            ),
        );
        // #524 509x: a whole device's resume waiting for this account stops here, so that no
        // press of it is held up for good. A restart has let it go already (`new_epoch`); this
        // holds whatever else made the answer not count.
        if write == AccountWrite::Resume {
            let mut model = ui.model.borrow_mut();
            let actions = model.actions_mut();
            if actions.resume_chain.as_ref().and_then(ResumeChain::waits_for) == Some(alias) {
                actions.resume_chain = None;
                report::log_quiet(
                    write.thread(),
                    &format!("the whole device's resume waiting for {alias} stops"),
                );
            }
        }
    }
    ui.paint_log_notes();
}

/// A preset's segment: at once, or, leaving the learning mode the file holds, the first
/// of two presses. The press may land after the read that made it the one in effect.
pub fn preset_pressed(ui: &Ui, name: &str) {
    let view = ui.model.borrow().preset_view();
    let PresetView::Read { options, state, can_write: true, .. } = view else {
        return;
    };
    if options.iter().any(|option| option.current && option.name == name) {
        return;
    }
    if matches!(state, PresetState::CustomFileFull) {
        ui.model.borrow_mut().actions_mut().flow = ConfigFlow::Confirming { name: name.to_owned() };
        paint::preset(ui);
    } else {
        send_preset(ui, name);
    }
}

/// The confirming press: of the preset the first press asked about, if a snapshot since
/// has not ended the confirmation.
pub fn preset_confirmed(ui: &Ui) {
    let view = ui.model.borrow().preset_view();
    if let PresetView::Read { can_write: true, confirming: Some(name), .. } = view {
        send_preset(ui, &name);
    }
}

/// The "back to the file's setting" button.
pub fn back_to_file_pressed(ui: &Ui) {
    let view = ui.model.borrow().preset_view();
    if matches!(view, PresetView::Read { can_write: true, back_to_file: true, .. }) {
        send_config(ui, ConfigEdit::preset_back_to_file(), Field::TopBar);
    }
}

/// #524 509z: the performance panel's "emulators run in the foreground / background": the
/// setting `emulator_host.next_start`, taken at the host program's next start, written as any of
/// the panel's settings, so at most one write is out at a time and none while one is
/// (`PresetView::can_write`). A pick of the setting in effect sends nothing; nothing is queued.
pub fn host_picked(ui: &Ui, background: bool) {
    let (writable, now) = {
        let model = ui.model.borrow();
        let writable = matches!(model.preset_view(), PresetView::Read { can_write: true, .. });
        (writable, model.host_desk().map(|host| host.next_background))
    };
    if writable && now.is_some_and(|now| now != background) {
        send_config(ui, ConfigEdit::host_next_start(background), Field::TopBar);
    }
}

/// The stepper's field as the person typed it: the draft, whatever it says.
pub fn concurrency_edited(ui: &Ui, text: &str) {
    ui.model.borrow_mut().actions_mut().draft =
        Some(Draft { text: text.to_owned(), applied: false });
    paint::preset(ui);
}

/// One of the stepper's buttons: one off or one on, from the whole number the field holds,
/// else from the value in effect, else from none. Only the draft changes: there is no range
/// here to stop at.
pub fn concurrency_stepped(ui: &Ui, step: i32) {
    let view = ui.model.borrow().preset_view();
    let PresetView::Read { can_write: true, stepper: Some(stepper), .. } = view else {
        return;
    };
    let typed = stepper.draft.as_deref().map(Typed::of);
    let from = match (typed, stepper.value) {
        (Some(Typed::Whole(runs)), _) | (_, Some(SettingValue::Number(runs))) => runs,
        _ => 0,
    };
    let text = from.saturating_add(i64::from(step)).to_string();
    ui.model.borrow_mut().actions_mut().draft = Some(Draft { text, applied: false });
    paint::preset(ui);
}

/// The stepper's "apply": what the draft asks for, once, or, when it is no whole number,
/// nothing but saying so.
pub fn concurrency_apply(ui: &Ui) {
    let view = ui.model.borrow().preset_view();
    let PresetView::Read { can_write: true, stepper: Some(stepper), .. } = view else {
        return;
    };
    if !stepper.can_apply {
        return;
    }
    let Some(draft) = stepper.draft else {
        return;
    };
    match Typed::of(&draft) {
        Typed::Empty => send_config(ui, ConfigEdit::concurrent_runs_back_to_file(), Field::TopBar),
        Typed::Whole(runs) => send_config(ui, ConfigEdit::concurrent_runs(runs), Field::TopBar),
        Typed::NotWhole => not_whole(ui, Field::TopBar),
    }
}

/// A field's text that is no whole number: nothing is sent, and its line says so.
fn not_whole(ui: &Ui, field: Field) {
    ui.model.borrow_mut().actions_mut().said.insert(SaidAt::Settings(field), Said::NotWhole);
    repaint(ui);
}

/// The stepper's "back to the file's setting": its one setting only.
pub fn concurrency_back_to_file(ui: &Ui) {
    let view = ui.model.borrow().preset_view();
    let offered = matches!(
        view,
        PresetView::Read {
            can_write: true,
            stepper: Some(StepperView { back_to_file: true, .. }),
            ..
        }
    );
    if offered {
        send_config(ui, ConfigEdit::concurrent_runs_back_to_file(), Field::TopBar);
    }
}

/// The evidence days' field as the person typed it: the draft, whatever it says.
pub fn evidence_edited(ui: &Ui, text: &str) {
    ui.model.borrow_mut().actions_mut().evidence_draft =
        Some(Draft { text: text.to_owned(), applied: false });
    paint::settings(ui);
}

/// The evidence days' "save": what the draft asks for, once, as the stepper's "apply" sends
/// its own; an empty draft goes back to the file's value, or the default.
pub fn evidence_save(ui: &Ui) {
    let view = ui.model.borrow().settings_view();
    let SettingsView::Read { evidence: Some(evidence), .. } = view else {
        return;
    };
    if !(evidence.can_write && evidence.can_save) {
        return;
    }
    let Some(draft) = evidence.draft else {
        return;
    };
    match Typed::of(&draft) {
        Typed::Empty => {
            send_config(ui, ConfigEdit::evidence_days_back_to_file(), Field::EvidenceDays);
        }
        Typed::Whole(days) => send_config(ui, ConfigEdit::evidence_days(days), Field::EvidenceDays),
        Typed::NotWhole => not_whole(ui, Field::EvidenceDays),
    }
}

/// The adb gate's editors among the developer settings as they stand, while the settings page
/// shows them: the developer declaration made (`Ui::developer_switches_shown`).
fn gate_shown(ui: &Ui) -> Option<GateView> {
    if !ui.developer_switches_shown() {
        return None;
    }
    let view = ui.model.borrow().settings_view();
    let SettingsView::Read { gate, .. } = view else {
        return None;
    };
    Some(gate)
}

/// One of `adb_gate.mode`'s words pressed, once, unless it is the one in effect.
pub fn gate_mode_picked(ui: &Ui, mode: GateMode) {
    let picked = gate_shown(ui)
        .and_then(|gate| gate.mode)
        .is_some_and(|edit| edit.can_write && edit.now != Some(mode));
    if picked {
        send_config(ui, ConfigEdit::adb_gate_mode(mode), Field::AdbGate);
    } else {
        paint::settings(ui);
    }
}

/// The mode's "back to the file's setting", once: the file's, or the default, `enforce`.
pub fn gate_mode_back_to_file(ui: &Ui) {
    let offered = gate_shown(ui)
        .and_then(|gate| gate.mode)
        .is_some_and(|edit| edit.can_write && edit.back_to_file);
    if offered {
        send_config(ui, ConfigEdit::adb_gate_mode_back_to_file(), Field::AdbGate);
    } else {
        paint::settings(ui);
    }
}

/// A program's "remove" from the list: the list without the one at `index`, every other as it is,
/// sent once as a whole list. One of an entry the list has not is this program's fault, in the log.
pub fn gate_allow_remove(ui: &Ui, index: i32) {
    let Some(list) = gate_list(ui) else {
        paint::settings(ui);
        return;
    };
    match usize::try_from(index).ok().and_then(|index| adb_gate::without(&list, index)) {
        Some(rest) => send_gate_list(ui, &rest),
        None => {
            let line = format!("adb gate: remove pressed on entry {index}, which its list has not");
            report::log(CONFIG_THREAD, &line);
            paint::settings(ui);
            ui.paint_log_notes();
        }
    }
}

/// A refused program's "let it through": the list with its entry added, just as its row writes it,
/// an entry of the same path with another digest giving way to it, sent once as a whole list.
pub fn gate_allow_add(ui: &Ui, index: i32) {
    let offer = gate_shown(ui).and_then(|gate| {
        let at = usize::try_from(index).ok()?;
        gate.offers.into_iter().nth(at)
    });
    let (Some(GateOffer::Allow { entry, enabled: true }), Some(list)) = (offer, gate_list(ui))
    else {
        paint::settings(ui);
        return;
    };
    match adb_gate::with_added(&list, &entry) {
        Some(added) => send_gate_list(ui, &added),
        // On the list already: nothing to send.
        None => paint::settings(ui),
    }
}

/// The list's "back to the file's setting", once: the file's list, or the default, nobody.
pub fn gate_allow_back_to_file(ui: &Ui) {
    let offered = gate_shown(ui)
        .and_then(|gate| gate.allow)
        .is_some_and(|edit| edit.can_write && edit.back_to_file);
    if offered {
        send_config(ui, ConfigEdit::adb_gate_allow_back_to_file(), Field::AdbGate);
    } else {
        paint::settings(ui);
    }
}

/// The list in effect, while a change of it can go out.
fn gate_list(ui: &Ui) -> Option<Vec<AllowEntry>> {
    match gate_shown(ui)?.allow? {
        GateAllowEdit { list: AllowRead::Read(list), can_write: true, .. } => Some(list),
        GateAllowEdit { .. } => None,
    }
}

/// One change of the list, checked by the Runtime's parser first: one it does not take back as
/// made is this console's fault, in the log, and one too long for a value is said on the gate's
/// line; neither is sent.
fn send_gate_list(ui: &Ui, list: &[AllowEntry]) {
    match ConfigEdit::adb_gate_allow(list) {
        Ok(edit) => send_config(ui, edit, Field::AdbGate),
        Err(AllowNotSent::TooBig) => {
            let at = SaidAt::Settings(Field::AdbGate);
            ui.model.borrow_mut().actions_mut().said.insert(at, Said::GateListTooBig);
            repaint(ui);
        }
        Err(AllowNotSent::NotTaken(why)) => {
            report::log(CONFIG_THREAD, &format!("adb gate: the list was not sent: {why}"));
            paint::settings(ui);
            ui.paint_log_notes();
        }
    }
}

/// The settings page's group of one device's backends as it stands, by its instance id.
fn backend_group(ui: &Ui, instance: &str) -> Option<BackendGroup> {
    let view = ui.model.borrow().settings_view();
    let SettingsView::Read { table, .. } = view else {
        return None;
    };
    table
        .into_iter()
        .flat_map(|place| match place {
            Place::Alone(row) => vec![row],
            Place::Device { members, .. } => members,
        })
        .filter_map(|row| row.backends)
        .find(|group| group.backends.instance_id() == instance)
}

/// A device's touch box set to the choice at `index`: its draft, whatever it was. A question a
/// capture asked goes with it: the touch picked here answers it. A pick on a box that is not
/// open changes nothing, and the box goes back to what it shows; one of a choice the box does
/// not have is this program's fault as well, in the log.
pub fn backend_touch_picked(ui: &Ui, instance: &str, index: i32) {
    let picked = backend_group(ui, instance)
        .and_then(|group| group.edit.touch)
        .filter(|row| row.enabled)
        .map(|row| row.pick(index));
    match picked {
        Some(Some(touch)) => backend_draft(ui, instance, |draft| {
            draft.touch = touch;
            draft.asked = None;
        }),
        Some(None) => unoffered(instance, "touch", index),
        None => {}
    }
    paint::settings(ui);
}

/// The same of a device's capture box. A question it asked before goes with it.
pub fn backend_capture_picked(ui: &Ui, instance: &str, index: i32) {
    let picked = backend_group(ui, instance)
        .and_then(|group| group.edit.capture)
        .filter(|row| row.enabled)
        .map(|row| row.pick(index));
    match picked {
        Some(Some(capture)) => backend_draft(ui, instance, |draft| {
            draft.capture = capture;
            draft.asked = None;
        }),
        Some(None) => unoffered(instance, "capture", index),
        None => {}
    }
    paint::settings(ui);
}

/// The question's box set to the choice at `index`, the first being "pick one".
pub fn backend_asked(ui: &Ui, instance: &str, index: i32) {
    let picked = backend_group(ui, instance)
        .filter(|group| group.edit.state == GroupState::Open)
        .and_then(|group| group.edit.question)
        .map(|question| match usize::try_from(index) {
            Ok(0) => Some(None),
            Ok(at) => question.choices.get(at - 1).copied().map(Some),
            Err(_) => None,
        });
    match picked {
        Some(Some(asked)) => backend_draft(ui, instance, |draft| draft.asked = asked),
        Some(None) => unoffered(instance, "question's touch", index),
        None => {}
    }
    paint::settings(ui);
}

/// "Apply": what the boxes ask for, once.
pub fn backend_apply(ui: &Ui, instance: &str) {
    let Some(group) = backend_group(ui, instance) else {
        return;
    };
    if let Some((touch, capture)) = group.edit.apply {
        send_backends(ui, &group.backends, touch, capture);
    }
}

/// "Apply both": the question's touch with the capture that asked it, once.
pub fn backend_apply_both(ui: &Ui, instance: &str) {
    let Some(group) = backend_group(ui, instance) else {
        return;
    };
    if let Some((touch, capture)) = group.edit.question.and_then(|question| question.apply) {
        send_backends(ui, &group.backends, touch, capture);
    }
}

/// "Cancel" on the question: the device's draft goes, and its boxes show what is in effect.
pub fn backend_cancel(ui: &Ui, instance: &str) {
    ui.model.borrow_mut().actions_mut().backend_drafts.remove(instance);
    paint::settings(ui);
}

/// "Use the file's value" of the touch row, or of the capture row: its clear, once, and the
/// other's with it when the offer says both.
pub fn backend_file_value(ui: &Ui, instance: &str, touch_row: bool) {
    let Some(group) = backend_group(ui, instance) else {
        return;
    };
    let offer = if touch_row {
        group.edit.touch.and_then(|row| row.file_value)
    } else {
        group.edit.capture.and_then(|row| row.file_value)
    };
    if let Some(offer) = offer.filter(|offer| offer.enabled) {
        send_backends(ui, &group.backends, offer.touch, offer.capture);
    }
}

/// A device's draft, changed; one that asks for nothing goes. Whatever it asks for now was not
/// taken yet.
fn backend_draft(ui: &Ui, instance: &str, change: impl FnOnce(&mut BackendDraft)) {
    let mut model = ui.model.borrow_mut();
    let drafts = &mut model.actions_mut().backend_drafts;
    let draft = drafts.entry(instance.to_owned()).or_default();
    change(draft);
    draft.applied = false;
    let empty = draft.is_empty();
    if empty {
        drafts.remove(instance);
    }
}

/// A box's pick of a choice it does not have: the box went out of step with what it shows.
fn unoffered(instance: &str, which: &str, index: i32) {
    let line =
        format!("instance {instance}: the {which} box picked choice {index}, which it has not");
    report::log(SETTINGS_LOG, &line);
}

/// One switch of the device `backends` reads: what is sent goes in the log first, keys and
/// all, as any change of settings (`send_config`). The device and when it was pressed are kept
/// for the answer: an answer that says nothing is judged as that switch's. So is whether it only
/// goes back to the file's values, which a change taken is said as.
fn send_backends(
    ui: &Ui,
    backends: &InstanceBackends,
    touch: BackendChange<TouchBackend>,
    capture: BackendChange<CaptureBackend>,
) {
    let instance = backends.instance_id();
    let Some(target) = backends.target() else {
        let line = format!("instance {instance}: no switch of its backends can be sent");
        report::log(CONFIG_THREAD, &line);
        return;
    };
    let Some(edit) = ConfigEdit::backends(&target, touch, capture) else {
        let line = format!("instance {instance}: a switch that changes nothing; not sent");
        report::log(CONFIG_THREAD, &line);
        return;
    };
    let to_file =
        !matches!(touch, BackendChange::To(_)) && !matches!(capture, BackendChange::To(_));
    {
        let mut model = ui.model.borrow_mut();
        let actions = model.actions_mut();
        actions.backend_said_of = Some(instance.to_owned());
        actions.backend_out = Some((target, Instant::now(), to_file));
    }
    send_config(ui, edit, Field::Backends);
}

/// The rescue bar's "auto rules": the rules panel opens in the picture's place, or closes, which
/// lets go of its form and its confirmation asked. Open, it stays so across accounts and pages.
pub fn rules_toggled(ui: &Ui) {
    ui.model.borrow_mut().rules_toggled();
    paint::rescue(ui);
}

/// The rules of the account whose picture shows, as its open panel offers them now: none while
/// the panel is closed or has no rules to change. Every press goes by this, recomputed, so one
/// that lands after its button went off sends nothing.
fn rules_shown(ui: &Ui) -> Option<AccountRules> {
    let model = ui.model.borrow();
    if !model.rules_open() {
        return None;
    }
    let alias = model.picture_account()?;
    match model.rules_view(alias)? {
        RulesView::Read(rules) => Some(rules),
        RulesView::Reading | RulesView::ReadFailed { .. } | RulesView::Unreported => None,
    }
}

/// A press on the rules panel other than the confirmation's: that confirmation goes first,
/// whatever this press comes to. Then the rules as `rules_shown` has them.
fn rules_pressed(ui: &Ui) -> Option<AccountRules> {
    {
        let mut model = ui.model.borrow_mut();
        let actions = model.actions_mut();
        actions.rules_confirm = None;
        actions.rest_review = None;
    }
    rules_shown(ui)
}

/// One editor of quiet times as it offers them now: whose list, and what a press of it may do.
struct QuietNow {
    of: QuietOf,
    quiet: QuietRule,
}

/// The editor `target` names as it offers its list now (UI-3e1-c): an account's own, of the rules
/// panel as `rules_shown` has it; every account's, of the settings page while it shows and its
/// settings read (`Model::settings_view`). Every press goes by this, recomputed, so one that lands
/// after its button went off sends nothing.
fn quiet_shown(ui: &Ui, target: QuietTarget) -> Option<QuietNow> {
    match target {
        QuietTarget::Account => rules_shown(ui).map(|rules| QuietNow {
            of: QuietOf::Instance(rules.instance_id),
            quiet: rules.quiet,
        }),
        QuietTarget::Host => {
            let model = ui.model.borrow();
            if model.page() != Page::Settings {
                return None;
            }
            match model.settings_view() {
                SettingsView::Read { host_quiet, .. } => {
                    Some(QuietNow { of: QuietOf::Host, quiet: host_quiet.quiet })
                }
                SettingsView::NotRunning
                | SettingsView::NotThisRoot
                | SettingsView::Unreachable
                | SettingsView::Reading
                | SettingsView::Failed
                | SettingsView::Unreported => None,
            }
        }
    }
}

/// A press on an editor of quiet times other than its confirmation's: that confirmation goes
/// first, whatever this press comes to. Then the editor as `quiet_shown` has it.
fn quiet_pressed(ui: &Ui, target: QuietTarget) -> Option<QuietNow> {
    unconfirm_quiet(ui, target);
    quiet_shown(ui, target)
}

/// The confirmation the editor `target`'s "delete all" asked goes: it can no longer be pressed.
fn unconfirm_quiet(ui: &Ui, target: QuietTarget) {
    let mut model = ui.model.borrow_mut();
    let actions = model.actions_mut();
    match target {
        QuietTarget::Account => actions.rules_confirm = None,
        QuietTarget::Host => actions.host_confirm = false,
    }
}

/// The page of the editor `target`, painted again: the rescue bar with its rules panel, or the
/// settings page.
fn quiet_paint(ui: &Ui, target: QuietTarget) {
    match target {
        QuietTarget::Account => paint::rescue(ui),
        QuietTarget::Host => paint::settings(ui),
    }
}

/// "Add a time…": the form of a quiet time to add opens for the list the editor `target` shows,
/// while it reads and the Runtime takes a change of it: no day ticked, "whole day" not ticked,
/// and its fields holding `quiet_form_start` and `quiet_form_end`. One open for it already stays
/// as it is; one closed by a time added opens so again.
pub fn quiet_form_opened(ui: &Ui, target: QuietTarget) {
    let shown = quiet_pressed(ui, target);
    if let Some(shown) = shown.filter(|shown| {
        matches!(shown.quiet.read, QuietRead::Read { settable: true, .. })
    }) {
        let mut model = ui.model.borrow_mut();
        let form = &mut model.actions_mut().quiet_form;
        if form.owner.as_ref() != Some(&shown.of) {
            *form = QuietForm {
                owner: Some(shown.of),
                start: acui_model::tuning::get().quiet_form_start(),
                end: acui_model::tuning::get().quiet_form_end(),
                ..QuietForm::default()
            };
        }
    }
    quiet_paint(ui, target);
}

/// The form's box of the day at `day`, `0` Monday through `6` Sunday, ticked or not. One of a day
/// the form has not is this program's fault, in the log.
pub fn quiet_day_toggled(ui: &Ui, target: QuietTarget, day: i32, on: bool) {
    let Some(day) = usize::try_from(day).ok().filter(|day| *day < 7) else {
        let line = format!("the quiet time form's box of day {day} was ticked, which it has not");
        report::log(RULES_LOG, &line);
        quiet_paint(ui, target);
        ui.paint_log_notes();
        return;
    };
    quiet_form_changed(ui, target, |form| form.days[day] = on);
}

/// The form's start as the person typed it, whatever it says.
pub fn quiet_start_edited(ui: &Ui, target: QuietTarget, text: &str) {
    quiet_form_changed(ui, target, |form| form.start = text.to_owned());
}

/// And its end.
pub fn quiet_end_edited(ui: &Ui, target: QuietTarget, text: &str) {
    quiet_form_changed(ui, target, |form| form.end = text.to_owned());
}

/// The form's "whole day" ticked or not (UI-3e1-c): ticked, its two fields are greyed out and
/// not read, and "add" asks for each day ticked from 0:00 to 0:00 the next day.
pub fn quiet_whole_day_toggled(ui: &Ui, target: QuietTarget, on: bool) {
    quiet_form_changed(ui, target, |form| form.whole_day = on);
}

/// The form open for the list the editor `target` shows, changed: what it says is not checked
/// yet, so the problem the last "add" found goes. A change of a form not open for that list
/// changes nothing, and the editor goes back to what it shows.
fn quiet_form_changed(ui: &Ui, target: QuietTarget, change: impl FnOnce(&mut QuietForm)) {
    if let Some(shown) = quiet_pressed(ui, target) {
        let mut model = ui.model.borrow_mut();
        let form = &mut model.actions_mut().quiet_form;
        if form.owner.as_ref() == Some(&shown.of) {
            change(&mut *form);
            form.problem = None;
        }
    }
    quiet_paint(ui, target);
}

/// The form's "add": the list the editor `target` shows with a weekly time of the days ticked,
/// sent once, as a whole list (`ConfigEdit::quiet_times`): with "whole day" ticked, each from 0:00
/// to 0:00 the next day (`NewWeekly::whole_days`), the two fields not read; else between the two
/// times typed, of this computer's clock. No day ticked, a time that is not hours and minutes, an
/// end the same as the start without "whole day" (UI-3e1-c), a list too long, or one the
/// Runtime's parser does not take, sends nothing, and the form says why. Only the time added is
/// held to that: the list's own entries, whole days included, go back as they are.
pub fn quiet_add(ui: &Ui, target: QuietTarget) {
    let Some(shown) = quiet_pressed(ui, target) else {
        quiet_paint(ui, target);
        return;
    };
    let of = &shown.of;
    let (QuietRead::Read { list, .. }, true, Some(form)) =
        (&shown.quiet.read, shown.quiet.can_write, shown.quiet.form.as_ref())
    else {
        quiet_paint(ui, target);
        return;
    };
    let new = if !form.days.contains(&true) {
        return quiet_problem(ui, target, of, FormProblem::NoDay);
    } else if form.whole_day {
        NewWeekly::whole_days(form.days)
    } else {
        match (minute_of(&form.start), minute_of(&form.end)) {
            (Some(start_minute), Some(end_minute)) if start_minute == end_minute => {
                return quiet_problem(ui, target, of, FormProblem::SameTimes);
            }
            (Some(start_minute), Some(end_minute)) => {
                NewWeekly { days: form.days, start_minute, end_minute }
            }
            _ => return quiet_problem(ui, target, of, FormProblem::NotTime),
        }
    };
    let Some(list) = list.with_weekly(&new, local_utc_offset_minutes(), paint::now_ms()) else {
        return quiet_problem(ui, target, of, FormProblem::NoDay);
    };
    match ConfigEdit::quiet_times(&list) {
        Ok(edit) => {
            {
                let mut model = ui.model.borrow_mut();
                let form = &mut model.actions_mut().quiet_form;
                form.problem = None;
                form.adding = true;
            }
            send_quiet(ui, of, edit);
        }
        Err(QuietNotSent::TooBig) => quiet_problem(ui, target, of, FormProblem::TooBig),
        Err(QuietNotSent::NotTaken(why)) => {
            let line = format!("{of}: the quiet times with one added were not sent: {why}");
            report::log(CONFIG_THREAD, &line);
            quiet_problem(ui, target, of, FormProblem::NotTaken);
            ui.paint_log_notes();
        }
    }
}

/// What "add" found in the form open for the list `of`: nothing was sent.
fn quiet_problem(ui: &Ui, target: QuietTarget, of: &QuietOf, problem: FormProblem) {
    {
        let mut model = ui.model.borrow_mut();
        let form = &mut model.actions_mut().quiet_form;
        if form.owner.as_ref() == Some(of) {
            form.problem = Some(problem);
        }
    }
    quiet_paint(ui, target);
}

/// A quiet time's "delete": the list the editor `target` shows without the one at `index`, every
/// other as it is, sent once as a whole list. A list still too long for one value is said on the
/// quiet times' line, and not sent. One of an entry the list has not is this program's fault, in
/// the log.
pub fn quiet_delete(ui: &Ui, target: QuietTarget, index: i32) {
    let Some(shown) = quiet_pressed(ui, target) else {
        quiet_paint(ui, target);
        return;
    };
    let of = &shown.of;
    let (QuietRead::Read { list, .. }, true) = (&shown.quiet.read, shown.quiet.can_write) else {
        quiet_paint(ui, target);
        return;
    };
    let Some(list) = usize::try_from(index).ok().and_then(|index| list.without(index)) else {
        let line = format!("{of}: delete pressed on quiet time {index}, which its list has not");
        report::log(RULES_LOG, &line);
        quiet_paint(ui, target);
        ui.paint_log_notes();
        return;
    };
    match ConfigEdit::quiet_times(&list) {
        Ok(edit) => send_quiet(ui, of, edit),
        // The list read may be the file's, which the bound on one online value does not hold,
        // and each entry goes back as the parser writes it, which may be longer than as it was
        // read: one entry fewer may still be too long. That is said, as "add"'s form says it,
        // and nothing goes out: an account's on its rules' line, every account's on its own.
        Err(QuietNotSent::TooBig) => {
            {
                let mut model = ui.model.borrow_mut();
                let actions = model.actions_mut();
                let field = match of {
                    QuietOf::Instance(id) => {
                        actions.rules_speak_of(id);
                        Field::Rules(RuleItem::Quiet)
                    }
                    QuietOf::Host => Field::HostQuiet,
                };
                actions.said.insert(SaidAt::Settings(field), Said::QuietTooBig);
            }
            quiet_paint(ui, target);
        }
        // One entry fewer of a list the Runtime's parser took: that it does not take it is this
        // console's fault, in the log, and nothing goes out.
        Err(QuietNotSent::NotTaken(why)) => {
            let line = format!("{of}: the quiet times with one deleted were not sent: {why}");
            report::log(CONFIG_THREAD, &line);
            quiet_paint(ui, target);
            ui.paint_log_notes();
        }
    }
}

/// "Delete all": the first of two presses only asks.
pub fn quiet_clear(ui: &Ui, target: QuietTarget) {
    if let Some(shown) = quiet_pressed(ui, target).filter(|shown| shown.quiet.can_clear) {
        let mut model = ui.model.borrow_mut();
        let actions = model.actions_mut();
        match shown.of {
            QuietOf::Instance(id) => actions.rules_confirm = Some(id),
            QuietOf::Host => actions.host_confirm = true,
        }
    }
    quiet_paint(ui, target);
}

/// The confirming press: the list the editor `target` shows set online to none at all, an empty
/// list whatever the file names, sent once, if it can still be pressed; the question goes either
/// way.
pub fn quiet_clear_confirmed(ui: &Ui, target: QuietTarget) {
    let shown = quiet_shown(ui, target);
    unconfirm_quiet(ui, target);
    match shown.filter(|shown| shown.quiet.confirming) {
        Some(shown) => send_quiet(ui, &shown.of, ConfigEdit::quiet_times_none(&shown.of)),
        None => quiet_paint(ui, target),
    }
}

/// The confirmation's "cancel": the question goes, and nothing is sent.
pub fn quiet_clear_cancelled(ui: &Ui, target: QuietTarget) {
    unconfirm_quiet(ui, target);
    quiet_paint(ui, target);
}

/// The quiet times' "back to the file's setting": the online list is dropped, once, which leaves
/// an account none of its own when the file names none, and every account the default, none.
pub fn quiet_back_to_file(ui: &Ui, target: QuietTarget) {
    let shown = quiet_pressed(ui, target)
        .filter(|shown| shown.quiet.can_write && shown.quiet.back_to_file);
    match shown {
        Some(shown) => send_quiet(ui, &shown.of, ConfigEdit::quiet_times_back_to_file(&shown.of)),
        None => quiet_paint(ui, target),
    }
}

/// One change of the list `of`: an account's own as one of its rules (`send_rules`), every
/// account's on its own line (`Field::HostQuiet`), each as any change of settings.
fn send_quiet(ui: &Ui, of: &QuietOf, edit: ConfigEdit) {
    match of {
        QuietOf::Instance(id) => send_rules(ui, id, RuleItem::Quiet, edit),
        QuietOf::Host => send_config(ui, edit, Field::HostQuiet),
    }
}

/// One of the idle action's choices the account is offered, once, unless it is the one in effect.
/// Stopping the emulator in effect is replaced by any.
pub fn idle_picked(ui: &Ui, choice: IdleChoice) {
    let picked = rules_pressed(ui).filter(|rules| {
        let idle = &rules.idle;
        idle.can_write
            && idle.offer.offers(choice)
            && idle.now.as_ref().and_then(|now| now.value.choice()) != Some(choice)
    });
    match picked {
        Some(rules) => {
            let id = rules.instance_id.as_str();
            send_rules(ui, id, RuleItem::Idle, ConfigEdit::idle_action(id, choice));
        }
        None => paint::rescue(ui),
    }
}

/// The idle action's "back to the file's setting", once: the file's, or the section's when the
/// file names none of the account's own, whatever that is.
pub fn idle_back_to_file(ui: &Ui) {
    match rules_pressed(ui).filter(|rules| rules.idle.can_write && rules.idle.back_to_file) {
        Some(rules) => {
            let id = rules.instance_id.as_str();
            send_rules(ui, id, RuleItem::Idle, ConfigEdit::idle_action_back_to_file(id));
        }
        None => paint::rescue(ui),
    }
}

/// The field of how long the account has no task before it rests at home as the person typed it:
/// the account's draft, whatever it says. What the last "save" found in it goes from its line.
pub fn gap_edited(ui: &Ui, text: &str) {
    if let Some(rules) = rules_pressed(ui).filter(|rules| rules.gap.is_some()) {
        let mut model = ui.model.borrow_mut();
        let actions = model.actions_mut();
        let draft = Draft { text: text.to_owned(), applied: false };
        actions.gap_draft = Some(GapDraft { owner: rules.instance_id, draft });
        actions.gap_unsaid();
    }
    paint::rescue(ui);
}

/// Its "save": what the draft asks for, once, checked by the pinned crate first (`RestGap::typed`);
/// an empty draft goes back to the file's setting. One that will not do sends nothing, and its line
/// says why.
pub fn gap_save(ui: &Ui) {
    let pressed = rules_pressed(ui).and_then(|rules| {
        let rule = rules.gap.filter(|rule| rule.can_write && rule.can_save)?;
        let typed = rule.gap.typed(rule.draft.as_deref()?);
        Some((rules.instance_id, typed))
    });
    let Some((instance, typed)) = pressed else {
        paint::rescue(ui);
        return;
    };
    let id = instance.as_str();
    match typed {
        GapTyped::Empty => {
            send_rules(ui, id, RuleItem::RestGap, ConfigEdit::rest_gap_back_to_file(id));
        }
        GapTyped::Whole(ms) => {
            send_rules(ui, id, RuleItem::RestGap, ConfigEdit::rest_gap(id, ms));
        }
        GapTyped::Not(problem) => {
            {
                let mut model = ui.model.borrow_mut();
                let actions = model.actions_mut();
                actions.rules_speak_of(id);
                let at = SaidAt::Settings(Field::Rules(RuleItem::RestGap));
                actions.said.insert(at, Said::GapNotSent(problem));
            }
            paint::rescue(ui);
        }
    }
}

/// Its "back to the file's setting", once: the file's value, or the section's when the file names
/// none of the account's own.
pub fn gap_back_to_file(ui: &Ui) {
    let pressed = rules_pressed(ui).filter(|rules| {
        rules.gap.as_ref().is_some_and(|rule| rule.can_write && rule.back_to_file)
    });
    match pressed {
        Some(rules) => {
            let id = rules.instance_id.as_str();
            send_rules(ui, id, RuleItem::RestGap, ConfigEdit::rest_gap_back_to_file(id));
        }
        None => paint::rescue(ui),
    }
}

/// The emulator's start and watch turned on or off, once, unless it is so in effect; never off
/// while the idle action in effect stops the emulator (D-11).
pub fn start_picked(ui: &Ui, on: bool) {
    let picked = rules_pressed(ui).filter(|rules| {
        rules.start.as_ref().is_some_and(|start| {
            start.can_write
                && start.now.as_ref().map(|now| now.value) != Some(on)
                && (on || !start.held_on)
        })
    });
    match picked {
        Some(rules) => {
            let id = rules.instance_id.as_str();
            send_rules(ui, id, RuleItem::Start, ConfigEdit::start_emulator(id, on));
        }
        None => paint::rescue(ui),
    }
}

/// Its "back to the file's setting", once: the file's value, or off when the file names none;
/// not while the idle action in effect stops the emulator, which the file's value might not
/// leave on (D-11).
pub fn start_back_to_file(ui: &Ui) {
    let picked = rules_pressed(ui).filter(|rules| {
        rules
            .start
            .as_ref()
            .is_some_and(|start| start.can_write && start.back_to_file && !start.held_on)
    });
    match picked {
        Some(rules) => {
            let id = rules.instance_id.as_str();
            send_rules(ui, id, RuleItem::Start, ConfigEdit::start_emulator_back_to_file(id));
        }
        None => paint::rescue(ui),
    }
}

/// One change of a rule of the account `instance`, as any change of settings (`send_config`):
/// based on the version of the snapshot its press read the rows of, the same one, since no
/// snapshot lands between that press and this on the event loop. The rules' lines speak of this
/// account from now on: what they said of another goes.
fn send_rules(ui: &Ui, instance: &str, item: RuleItem, edit: ConfigEdit) {
    ui.model.borrow_mut().actions_mut().rules_speak_of(instance);
    send_config(ui, edit, Field::Rules(item));
}

/// A time of day as a person types it, hours and minutes, `23:00` or `7:05` (a full-width colon
/// as well), as its minute of the day; `None` for anything else.
fn minute_of(text: &str) -> Option<u16> {
    let text = text.trim();
    let (hours, minutes) = text.split_once(':').or_else(|| text.split_once('：'))?;
    let hours = clock_digits(hours.trim(), 1)?;
    let minutes = clock_digits(minutes.trim(), 2)?;
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

/// `part` as a number of one or two ASCII digits, at least `least` of them.
fn clock_digits(part: &str, least: usize) -> Option<u16> {
    let width = part.len() >= least && part.len() <= 2;
    if width && part.bytes().all(|byte| byte.is_ascii_digit()) {
        part.parse().ok()
    } else {
        None
    }
}

/// The table is read once at the Runtime's start, so a preset shown is in it: a preset
/// that is not says this program lost track, and nothing goes out.
fn send_preset(ui: &Ui, name: &str) {
    let edit =
        ui.model.borrow().config_read().and_then(|read| ConfigEdit::apply_preset(read, name));
    match edit {
        Some(edit) => send_config(ui, edit, Field::TopBar),
        None => {
            report::log(CONFIG_THREAD, &format!("preset {name} is not in the table read"));
            ui.model.borrow_mut().actions_mut().preset_gone();
            repaint(ui);
            ui.paint_log_notes();
        }
    }
}

/// What it sends goes in the log first, keys and all: the answer's line does not say.
fn send_config(ui: &Ui, edit: ConfigEdit, field: Field) {
    let based_on = ui.model.borrow().config_version();
    send(ui, Write::Configure { based_on, field }, move |root| {
        report::log_quiet(
            CONFIG_THREAD,
            &format!("sending, based on version {based_on:?}: {}", edit.line()),
        );
        Written::Config(configure(root, &edit, based_on))
    });
}

/// What a press or an answer may have changed: both rows of the top bar's writes, what came
/// of them, the settings page's field, which a change of settings out turns off, and the rescue
/// bar with its rules panel, which any change of settings out holds as well.
fn repaint(ui: &Ui) {
    paint::actions(ui);
    paint::preset(ui);
    paint::settings(ui);
    paint::rescue(ui);
}

/// One write, once, on a thread of its own. A thread the system refuses is that
/// press's answer at once, in red. A panic in the write is an answer as well: with no
/// answer at all the buttons would stay off for good.
fn send(ui: &Ui, write: Write, work: impl FnOnce(&Path) -> Written + Send + 'static) {
    let Ok(launcher) = &ui.launcher else {
        return;
    };
    let Some(ticket) = ui.model.borrow_mut().actions_mut().begin(write) else {
        return;
    };
    let root = launcher.state_root.clone();
    let spawned = spawn_worker(write.thread(), move || {
        let written = match catch_unwind(AssertUnwindSafe(|| work(&root))) {
            Ok(written) => written,
            Err(panic) => Written::Panicked(panic_message(&*panic)),
        };
        written.log(write, ticket);
        report::post(write.thread(), move || {
            if let Some(ui) = ui::current() {
                landed(&ui, write, ticket, written);
            }
        });
    });
    match spawned {
        Ok(()) => repaint(ui),
        Err(error) => {
            let written = Written::NoThread(error.to_string());
            written.log(write, ticket);
            landed(ui, write, ticket, written);
        }
    }
}

/// An answer, on the event loop. One whose ticket a restart let go changes nothing
/// shown: only the log had it.
fn landed(ui: &Ui, write: Write, ticket: Ticket, written: Written) {
    let version = written.applied_version();
    let said = written.said(write);
    let counted = {
        let mut model = ui.model.borrow_mut();
        let counted = model.actions_mut().settle(write, ticket, said);
        if let (true, Some(version)) = (counted, version) {
            model.config_applied(version);
        }
        counted
    };
    if counted {
        super::wrote(ui);
        repaint(ui);
    } else {
        report::log_quiet(
            write.thread(),
            &format!("ticket {}: its answer came after a restart, and counts for nothing", ticket.0),
        );
    }
    ui.paint_log_notes();
}
