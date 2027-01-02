// SPDX-License-Identifier: GPL-3.0-only
//! The goal page's `records` entries (Workflow #455 RR4b): whom to raise, and to which grade. What
//! the Runtime says of them is the answer of the read `GoalPageView` (`runtime-client` 15), which
//! `GoalView` never carries, being frozen at revision 14 (`contracts/runtime-interface.md`
//! 811-831 at aa6765dd): its part `records`, read with every `GoalView` the Goals tab reads, on
//! that read's clock and on its lane ([`read_records`]); and its parts `options` and `positions`,
//! read only as a person opens the picker or chooses a character in it ([`read_options`],
//! [`read_positions`]), on a person's connection with the full receipt, as a write's, so that the
//! pointer of a refusal
//! `goal_page_view_refused` is kept (`runtime-interface.md` 895-899). Nothing out of here names a
//! wire type: an answer is kept whole ([`RecordsLoaded`], [`OptionsLoaded`], [`PositionsLoaded`])
//! until it is shown, since its words depend on the language shown.
//!
//! The console computes nothing of its own. Which records apply, the key's held state, each lane
//! the walk takes in the table's order, the current position or why it is not known, where a
//! prerequisite raises a lane, and every name are the Runtime's (`runtime-interface.md` 833-862);
//! a record's row shows no amount of what it lacks, which the Runtime does not answer either (855).
//! A position is said by the pack's own words, else by its numbers ([`position_text`]).
//!
//! Reading a part is one page and then each `next` until none (`runtime-interface.md` 867-870), and
//! nothing more: every page holds the Runtime's evaluation locks (899-903). What a refusal of a
//! later page leads to is [`after_refusal`]'s: the records or the declaration moved, the part is
//! read again from its first page, at most once in one read, and after a second move what was
//! shown before is kept until the next read (871-878); the declaration moved also lets go of what
//! is kept under the old tables' sha256 (893-895); a page not in memory keeps it and shows nothing
//! of the part (879-884). A first page whose declaration is `not_checked_yet`, `root_failing` or
//! `no_schedule` holds nothing of its part ([`holds_part`], 821-824). A Runtime of `runtime-client`
//! 14 or lower drops the connection on the request, which the client says as
//! `runtime_operation_unsupported` (890-892): the lane then asks no more in that owner epoch, and
//! the page is shown as before, without records.
//!
//! The blocks of the records entries go on the page right after the `GoalView` entry their
//! `after_entry` names, which may be another records entry's block ([`placed`]). A write is one
//! `EditGoal` `set` of the entry's name with its whole array: the records as the answer gave them,
//! in their order, each `to` exactly as answered, the chosen key's record replaced in place or
//! added at the end, or left out ([`records_after`], [`records_json`]); an empty array removes the
//! last (`contracts/standard-pack-goals.md` 139-165 at aa6765dd). Its `to` is made of the picker's
//! choices ([`to_of`]), each lane starting at its record's target, else at the ladder's last
//! position ([`default_target`]). The names under which the stored records hold no declared entry,
//! every declared entry while the stored record does not read, and a declared entry no `set` of
//! its whole array can pass any more, are cleared by name (`runtime-interface.md` 754-786;
//! [`clear_offered`]), after one question of what that removes.
//!
//! A picker reads under the tables' sha256 of what it read last; an answer under other tables
//! moves it to those, a bounded number of times ([`pick_tables`]), so that no read is made again
//! for nothing.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use acui_rows::outcome::Tongue;
use actingcommand_contract::{
    GoalDeclarationRead, GoalHeldState, GoalKeyHeld, GoalLadderRef, GoalLadderSource,
    GoalLanePosition, GoalLaneUnknown, GoalNeedKind, GoalNeedPending, GoalPageCondition,
    GoalPageCursor, GoalPageKept, GoalPagePart, GoalPageRecordsState, GoalPageRequirement,
    GoalPageRow, GoalPageSub, GoalPageTables, GoalPageText, GoalPageView, GoalTablesRead,
    MAX_GOAL_PAGE_VIEW_LIMIT,
};
use actingcommand_runtime_client::{RuntimeClient, RuntimeClientError};
use serde_json::{Map, Value};

use super::goals::{
    in_language, set_by, GoalAct, GoalChange, GoalLine, GoalWrite, GoalsPage, Loses, Pending,
    Press, SetBy, WriteProblem,
};
use super::{configure_config, pack};
use crate::{runtime_connection, ClientFailure, RUNTIME_RESULT_UNEXPECTED};

/// The refusals of a page with a cursor (`contracts/outcome-codes/runtime-host.json` 22209-22296 at
/// aa6765dd): the stored records moved; the tables or the records entries moved; the page is not in
/// memory; and the part names what the root does not have (of `options` and `positions` only).
const RECORDS_MOVED: &str = "goal_page_view_records_moved";
const DECLARATION_MOVED: &str = "goal_page_view_declaration_moved";
const DECLARATION_ABSENT: &str = "goal_page_view_declaration_absent";
const PART_REFUSED: &str = "goal_page_view_refused";
/// What `goal_page_view_refused` says beyond its code.
const GOAL_PROBLEM: &str = "goal_problem";
const JSON_POINTER: &str = "json_pointer";
/// The client's own spelling of the read's operation (runtime-client `codes.rs` 275 at aa6765dd),
/// under which a page that goes nowhere is said.
const OPERATION: &str = "runtime_goal_page_view";

/// The most records an application holds over all its records entries (`runtime-interface.md`
/// 770 at aa6765dd: more is `record_out_of_limits`, 0 to 128).
pub const APPLICATION_RECORDS: u64 = 128;
/// How many characters the picker lists at most ([`key_matches`]): the default of `goals_keys_shown`
/// of the settings file (`acui_model::tuning`), which the picker goes by.
pub const KEYS_SHOWN: usize = acui_model::tuning::DEFAULT.goals_keys_shown();
/// What the key of a records entry's line and of a record's line begin with ([`records_key`],
/// [`record_key`]).
pub const RECORDS_KEY: &str = "records:";
pub const RECORD_KEY: &str = "record:";

/// The key of the line of the records entry `entry`.
pub fn records_key(entry: &str) -> String {
    format!("{RECORDS_KEY}{entry}")
}

/// The key of the line of the record of `key` in the records entry `entry`. An entry's name has no
/// `:` (`goal_name`), so the first one after the prefix ends it.
pub fn record_key(entry: &str, key: &str) -> String {
    format!("{RECORD_KEY}{entry}:{key}")
}

/// Whether a page whose declaration is `state` holds anything of its part: not one whose page is
/// not in memory (`not_checked_yet`, `root_failing`, `no_schedule`), whatever its `tables` says,
/// which no part is ended on and nothing is kept of (`runtime-interface.md` 821-824 at aa6765dd).
pub fn holds_part(state: GoalDeclarationRead) -> bool {
    !matches!(
        state,
        GoalDeclarationRead::NotCheckedYet
            | GoalDeclarationRead::RootFailing
            | GoalDeclarationRead::NoSchedule
    )
}

/// What a refusal of a page leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterRefusal {
    /// The part is read again from its first page; `drop`: and what is kept under the tables'
    /// sha256 its cursor named is let go.
    Restart { drop: bool },
    /// It moved again after one start again in this read: what was shown before stays, and the
    /// part is read at the next read; `drop` as above.
    GiveUp { drop: bool },
    /// The page is not in memory: what is kept stays, nothing of the part is shown, and the part
    /// is read again from its first page at the next read, which says when it is back.
    KeepCached,
    /// Any other refusal, or none: a failure, said with its codes.
    Fail,
}

/// How many times the tables a picker reads may move under it after it opens before it gives up
/// ([`pick_tables`]).
pub const PICK_MOVES: u8 = 2;

/// What a picker does with a part it read whole that answered under other tables than it reads
/// under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickTables {
    /// The tables it reads under: kept as theirs.
    Same,
    /// Other tables: those it read under moved. What is kept under their sha256 is let go of, the
    /// picker reads under the answer's from now on (its table's options first, read anew), its
    /// choices start anew, and the move is counted.
    Moved,
    /// Other tables once more after [`PICK_MOVES`] moves: it reads no more until it is opened
    /// anew, which it says, so that tables that keep moving under it cost no read after read.
    GiveUp,
}

/// What a picker that reads under the tables' sha256 `reading`, its tables having moved `moves`
/// times since it opened, does with a part it read under `answered`, the one place that decides
/// it. A page of no cursor is answered under the tables of the moment, whatever they were
/// (`runtime-interface.md` 867-878 at aa6765dd: only a cursor is refused for a moved
/// declaration), so a part of one page read after the tables changed answers under the new ones:
/// were it kept under them while the picker still looked under the old, it would be read again
/// and again.
pub fn pick_tables(reading: Option<&str>, answered: Option<&str>, moves: u8) -> PickTables {
    if reading == answered {
        PickTables::Same
    } else if moves >= PICK_MOVES {
        PickTables::GiveUp
    } else {
        PickTables::Moved
    }
}

/// What a refusal of `code` of a page with a cursor leads to, `restarted` whether this read began
/// the part again already, the one place that decides it (`runtime-interface.md` 871-884, 893-895
/// at aa6765dd).
pub fn after_refusal(code: &str, restarted: bool) -> AfterRefusal {
    let drop = match code {
        RECORDS_MOVED => false,
        DECLARATION_MOVED => true,
        DECLARATION_ABSENT => return AfterRefusal::KeepCached,
        _ => return AfterRefusal::Fail,
    };
    if restarted {
        AfterRefusal::GiveUp { drop }
    } else {
        AfterRefusal::Restart { drop }
    }
}

/// What reading one part came to, and the tables' sha256 under which what is kept is let go, when
/// the declaration moved during it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartAnswer<T> {
    pub dropped: Option<String>,
    pub came: Came<T>,
}

/// What reading one part came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Came<T> {
    Read(T),
    /// The page is not in memory, on its first page or a later one: nothing of the part.
    NotInMemory,
    /// The part moved again after one start again: what was shown before stays.
    Moved,
    /// `goal_page_view_refused`: the part names what the root does not have now, by the edit's
    /// word, at its pointer when the receipt keeps it.
    Refused { problem: WriteProblem, pointer: Option<String> },
    /// This Runtime has no such read, by the code that says so; also what a lane answers without
    /// asking once its Runtime of the owner epoch said so.
    Unsupported(&'static str),
    Failed(ClientFailure),
}

/// A failure of a part's read that is no answer of it.
pub(super) enum PartFailure {
    /// The client's: a refusal no step here is for, or no answer at all.
    Client(RuntimeClientError),
    /// A page that has rows left and answers none, or begins before the one before it: a fault
    /// of the Runtime, which nothing reads on past.
    Stuck,
}

/// How many pages of `GoalPageView` this process asked for, on any thread: what the log's account
/// of a slow goal read counts each part's pages by (`super::ReadLane::goal_steps_line`). Another
/// thread's pages asked meanwhile count too, so it is an account, not a measure.
static PAGES_ASKED: AtomicU64 = AtomicU64::new(0);

/// [`PAGES_ASKED`] now.
pub(super) fn pages_asked() -> u64 {
    PAGES_ASKED.load(Ordering::Relaxed)
}

/// A part read page after page.
enum Paged {
    /// Its first page, without its rows; every row, in order; the last page's version; and, for
    /// each row, the evaluation the page it came on was answered from (the page member
    /// `evaluated_at_unix_ms`, of `needs`, `items` and `lines` alone).
    Rows {
        first: Box<GoalPageView>,
        rows: Vec<GoalPageRow>,
        version: u64,
        evaluated: Vec<Option<u64>>,
    },
    NotInMemory,
    Moved,
}

/// The part `part` of `alias`, page after page on `client`, as [`after_refusal`] says, with the
/// sha256 to let go of when the declaration moved.
fn paged(
    client: &RuntimeClient,
    alias: &str,
    part: &GoalPagePart,
) -> Result<(Paged, Option<String>), PartFailure> {
    paged_asking(client, alias, part, false)
}

/// [`paged`], each page asked for the book too when `book` (Workflow #522 BOOK-B5-3,
/// `GoalPageView.with_book`), which only the part `needs` is asked with.
fn paged_asking(
    client: &RuntimeClient,
    alias: &str,
    part: &GoalPagePart,
    book: bool,
) -> Result<(Paged, Option<String>), PartFailure> {
    let mut dropped: Option<String> = None;
    let mut restarted = false;
    'part: loop {
        let mut first: Option<GoalPageView> = None;
        let mut rows: Vec<GoalPageRow> = Vec::new();
        let mut evaluated: Vec<Option<u64>> = Vec::new();
        let mut cursor: Option<GoalPageCursor> = None;
        // The last page's version.
        let version = loop {
            let sent = cursor.take();
            PAGES_ASKED.fetch_add(1, Ordering::Relaxed);
            let limit = Some(MAX_GOAL_PAGE_VIEW_LIMIT);
            let answer = if book {
                client.goal_page_view_with_book(alias, part.clone(), sent.clone(), limit)
            } else {
                client.goal_page_view(alias, part.clone(), sent.clone(), limit)
            };
            let mut page = match answer {
                Ok(page) => page,
                Err(error) => {
                    let code = refusal_code(&error).unwrap_or_default();
                    let moved_sha = sent.and_then(|sent| sent.tables_sha256);
                    match after_refusal(&code, restarted) {
                        AfterRefusal::Restart { drop } => {
                            if drop {
                                dropped = moved_sha;
                            }
                            restarted = true;
                            continue 'part;
                        }
                        AfterRefusal::GiveUp { drop } => {
                            if drop {
                                dropped = moved_sha;
                            }
                            return Ok((Paged::Moved, dropped));
                        }
                        AfterRefusal::KeepCached => return Ok((Paged::NotInMemory, dropped)),
                        AfterRefusal::Fail => return Err(PartFailure::Client(error)),
                    }
                }
            };
            if sent.is_none() && !holds_part(page.declaration.state) {
                return Ok((Paged::NotInMemory, dropped));
            }
            let version = page.version;
            let next = page.next.take();
            let got = page.rows.len();
            evaluated.extend(std::iter::repeat(page.evaluated_at_unix_ms).take(got));
            rows.append(&mut page.rows);
            let total = match &first {
                Some(first) => first.rows_total,
                None => page.rows_total,
            };
            if first.is_none() {
                first = Some(page);
            }
            let Some(next) = next else {
                break version;
            };
            let onward = sent.as_ref().map_or(true, |sent| next.after > sent.after);
            let within = u64::try_from(rows.len()).unwrap_or(u64::MAX) < u64::from(total);
            if got == 0 || !onward || !within {
                return Err(PartFailure::Stuck);
            }
            cursor = Some(next);
        };
        let Some(first) = first else {
            return Err(PartFailure::Stuck);
        };
        let first = Box::new(first);
        return Ok((Paged::Rows { first, rows, version, evaluated }, dropped));
    }
}

/// The Runtime's code of a refusal it answered and went on after; none of anything else.
fn refusal_code(error: &RuntimeClientError) -> Option<String> {
    if !pack::answered(error) {
        return None;
    }
    error.receipt_outcome().map(|outcome| outcome.code().as_str().to_owned())
}

/// What a failed read that is no answer of its part comes to, the one place that tells it: a
/// Runtime without the read; the part refused, with its word and pointer; any other failure, with
/// its codes. A lane lets go of its connection first, as after any read.
pub(super) fn came_of<T>(error: RuntimeClientError) -> Came<T> {
    if let Some(code) = pack::view_unsupported(&error) {
        return Came::Unsupported(code);
    }
    let refused = pack::answered(&error)
        && error.receipt_outcome().is_some_and(|outcome| outcome.code().as_str() == PART_REFUSED);
    if refused {
        let outcome = error.receipt_outcome();
        let text = |key: &str| {
            let value = outcome.and_then(|outcome| outcome.value(key));
            value.and_then(Value::as_str).map(str::to_owned)
        };
        let problem = WriteProblem::of(&text(GOAL_PROBLEM).unwrap_or_default());
        return Came::Refused { problem, pointer: text(JSON_POINTER) };
    }
    Came::Failed(ClientFailure::from(error))
}

/// The failure of a page that goes nowhere ([`PartFailure::Stuck`]).
pub(super) fn stuck() -> ClientFailure {
    ClientFailure {
        code: RUNTIME_RESULT_UNEXPECTED,
        operation: OPERATION,
        runtime_code: None,
        host: None,
    }
}

/// The sha256 of the tables a page names, while they are accepted: the only tables a records
/// entry applies, and what is kept is kept under.
fn accepted_sha(tables: &GoalPageTables) -> Option<String> {
    match tables.state {
        GoalTablesRead::Accepted => tables.sha256.clone(),
        GoalTablesRead::Absent
        | GoalTablesRead::Refused
        | GoalTablesRead::Unreadable
        | GoalTablesRead::NotRead => None,
    }
}

/// A part's read as its answer, its rows made into `T` by `make`.
fn answer_of<T>(
    read: Result<(Paged, Option<String>), PartFailure>,
    make: impl FnOnce(&GoalPageView, Vec<GoalPageRow>, u64) -> T,
) -> PartAnswer<T> {
    match read {
        Ok((paged, dropped)) => {
            let came = match paged {
                Paged::Rows { first, rows, version, .. } => {
                    Came::Read(make(&*first, rows, version))
                }
                Paged::NotInMemory => Came::NotInMemory,
                Paged::Moved => Came::Moved,
            };
            PartAnswer { dropped, came }
        }
        Err(PartFailure::Stuck) => PartAnswer { dropped: None, came: Came::Failed(stuck()) },
        Err(PartFailure::Client(error)) => PartAnswer { dropped: None, came: came_of(error) },
    }
}

/// The part `records` of `alias` on the lane's `client`, read whole ([`paged`]); a failure the
/// lane settles before it says it ([`came_of`]).
pub(super) fn read_records(
    client: &RuntimeClient,
    alias: &str,
) -> Result<PartAnswer<RecordsLoaded>, PartFailure> {
    let (paged, dropped) = paged(client, alias, &GoalPagePart::Records)?;
    let came = match paged {
        Paged::Rows { first, rows, version, .. } => Came::Read(RecordsLoaded {
            version,
            tables: accepted_sha(&first.tables),
            state: first.records_state,
            rows,
        }),
        Paged::NotInMemory => Came::NotInMemory,
        Paged::Moved => Came::Moved,
    };
    Ok(PartAnswer { dropped, came })
}

/// #524 509j (Workflow #455 RR4b-2, `runtime-client` 16): the part `needs` as the Goals tab draws
/// its bars: whether the Runtime has evaluated since it started, and each pool row of the last
/// evaluation's set, by its pool's id. The rows are the evaluation's, not this moment's, so they
/// are never set beside a `GoalView` number in one bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeedsLoaded {
    /// No evaluation has run since the Runtime started (`kept_state` `not_evaluated`).
    pub not_evaluated: bool,
    /// The set the rows come from (its `set` row), none without one.
    pub set: Option<NeedsSet>,
    pub pools: BTreeMap<String, PoolNeed>,
    /// #524 509k: the pools' ids in the order the part gives their rows.
    pub order: Vec<String>,
}

/// The set the pool rows come from: when its evaluation ran, and whether it is still the set of
/// the records and tables now (false between an edit or a new tables file and the next evaluation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeedsSet {
    pub evaluated_at_ms: u64,
    pub current: bool,
}

/// One pool of the set: how its need was reached, what the characters being raised need of it,
/// and the numbers of the goal the evaluation stacked that need on, none where no goal carries it;
/// #524 509k: and the first item of the accepted tables it holds, which names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolNeed {
    pub item: Option<String>,
    pub kind: NeedKind,
    pub need: u64,
    pub goal: Option<NeedNumbers>,
    /// Workflow #522 BOOK-B5-3: the evaluation took this pool's holding from the application's
    /// resource book, not from a reading: its goal's `held` (with what follows from it), or the
    /// holding behind its `need`, `made` or `kind` (Runtime 36e96c4a
    /// `contracts/runtime-interface.md:1042-1061`). False when the page was not asked for the book
    /// ([`NEEDS_BOOK_REVISION`]).
    pub booked: bool,
}

/// How a pool's need was reached (the contract's `GoalNeedKind`): the pool of an item without a
/// recipe; of a made item whose holding covers part of its need; of one whose holding is not known,
/// not split into its materials; or of one to be made from the items in hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeedKind {
    Lands,
    Covered,
    Unsplit,
    Making,
}

/// The numbers of a pool's `goal_records_need` as the page gives them: what the characters need
/// (`needed`), the stock the stored goal asks (`stock`), and, while the evaluation knew the
/// holding, the holding, the part of it that goes to the characters and the gap of both layers;
/// else why not (`pending`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NeedNumbers {
    pub needed: u64,
    pub stock: u64,
    pub held: Option<u64>,
    pub to_characters: Option<u64>,
    pub gap: Option<u64>,
    pub pending: Option<NeedPending>,
}

/// Why the evaluation did not know a goal's holding (the contract's `GoalNeedPending`): the
/// reading's own reason, or the goal's step or importance did not resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeedPending {
    Reading(Pending),
    Unresolved,
}

/// Workflow #522 BOOK-B5-3: the first `runtime-client` revision whose `GoalPageView` takes
/// `with_book`, to which the part `needs` answers which holdings of its numbers the evaluation
/// took from the application's resource book (`booked_pools` of its row `set`). A Runtime that
/// declares less cannot decode such a request and ends the connection, which the client reports as
/// `runtime_operation_unsupported` (Runtime 36e96c4a `contracts/runtime-interface.md:755`,
/// `1042-1061`; `crates/runtime-client/src/client.rs:2033-2048`).
pub const NEEDS_BOOK_REVISION: u64 = 41;

/// Workflow #522 BOOK-B5-3: whether the part `needs` is asked for the book, judged once per owner
/// epoch, as the `PoolView`'s is (`inventory::BOOK_REVISION`): by the `runtime-client` revision
/// the manifest beside the Runtime's programs declares, [`NEEDS_BOOK_REVISION`] or later (a
/// manifest that does not read is no), and no more in an epoch whose Runtime still said it has no
/// such read ([`Self::refused`]). A Runtime started again, perhaps another build, is judged anew.
#[derive(Debug, Default)]
pub(super) struct NeedsBook {
    judged: Option<(String, bool)>,
}

impl NeedsBook {
    /// Whether the Runtime of `epoch` is asked for the book: as judged for that epoch, else judged
    /// now by `revision` (the manifest's revision, read only then) and kept for it.
    pub fn asks(&mut self, epoch: &str, revision: impl FnOnce() -> Result<u64, String>) -> bool {
        if let Some((judged, asks)) = &self.judged {
            if judged == epoch {
                return *asks;
            }
        }
        let asks = revision().is_ok_and(|revision| revision >= NEEDS_BOOK_REVISION);
        self.judged = Some((epoch.to_owned(), asks));
        asks
    }

    /// The Runtime of `epoch`, its manifest declaring the revision, still said it has no such read
    /// on a page asked for the book: not asked for it again in that epoch.
    pub fn refused(&mut self, epoch: &str) {
        self.judged = Some((epoch.to_owned(), false));
    }
}

/// Workflow #522 BOOK-B5-3: whether a read of `needs` that came to `came` falls back to the page
/// without the book: it was asked for the book (`book`) and the Runtime said it has no such read
/// (`runtime_operation_unsupported` once it ended the connection on the member, or a refusal
/// `not_implemented`, as [`came_of`] tells it). Any other answer stands as it came.
pub(super) fn needs_book_refused<T>(book: bool, came: &Came<T>) -> bool {
    book && matches!(came, Came::Unsupported(_))
}

/// The part `needs` of `alias`, read whole ([`paged`]).
pub(super) fn read_needs(
    client: &RuntimeClient,
    alias: &str,
) -> Result<PartAnswer<NeedsLoaded>, PartFailure> {
    read_needs_asking(client, alias, false)
}

/// Workflow #522 BOOK-B5-3: [`read_needs`], each page asked for the book too, so that each pool
/// says whether its holding was a booked one ([`PoolNeed::booked`]). Only for a Runtime whose
/// manifest declares [`NEEDS_BOOK_REVISION`] or later ([`NeedsBook`]).
pub(super) fn read_needs_with_book(
    client: &RuntimeClient,
    alias: &str,
) -> Result<PartAnswer<NeedsLoaded>, PartFailure> {
    read_needs_asking(client, alias, true)
}

fn read_needs_asking(
    client: &RuntimeClient,
    alias: &str,
    book: bool,
) -> Result<PartAnswer<NeedsLoaded>, PartFailure> {
    let (paged, dropped) = paged_asking(client, alias, &GoalPagePart::Needs, book)?;
    let came = match paged {
        Paged::Rows { first, rows, evaluated, .. } => {
            Came::Read(needs_of(first.kept_state, &rows, &evaluated))
        }
        Paged::NotInMemory => Came::NotInMemory,
        Paged::Moved => Came::Moved,
    };
    Ok(PartAnswer { dropped, came })
}

/// The set and the pool rows of a `needs` read, by pool id, and whether it was evaluated at all;
/// `evaluated` the evaluation the page of each row, by its place, was answered from.
///
/// Workflow #522 BOOK-B5-3: a pool's holding was a booked one when the row `set` names it in
/// `booked_pools` and its row came on a page answered from that set's own evaluation: the list
/// says nothing of the rows of a later page answered from another (Runtime 36e96c4a
/// `contracts/runtime-interface.md:1055-1056`). A `set` of a page not asked for the book names
/// none.
fn needs_of(
    kept: Option<GoalPageKept>,
    rows: &[GoalPageRow],
    evaluated: &[Option<u64>],
) -> NeedsLoaded {
    let book = rows.iter().find_map(|row| match row {
        GoalPageRow::Set { evaluated_at_unix_ms, booked_pools: Some(named), .. } => {
            Some((*evaluated_at_unix_ms, named))
        }
        _ => None,
    });
    let mut set = None;
    let mut pools = BTreeMap::new();
    let mut order = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        match row {
            GoalPageRow::Set { evaluated_at_unix_ms, current, .. } => {
                set = Some(NeedsSet { evaluated_at_ms: *evaluated_at_unix_ms, current: *current });
            }
            GoalPageRow::Pool { pool_id, item, kind, need, goal, .. } => {
                let goal = goal.as_ref().map(|goal| NeedNumbers {
                    needed: goal.needed,
                    stock: goal.stock,
                    held: goal.held,
                    to_characters: goal.to_characters,
                    gap: goal.gap,
                    pending: goal.pending.map(need_pending),
                });
                let kind = need_kind(*kind);
                let page = evaluated.get(at).copied().flatten();
                let booked = book.is_some_and(|(of, named)| {
                    page == Some(of) && named.iter().any(|id| id == pool_id)
                });
                let pool = PoolNeed { item: item.clone(), kind, need: *need, goal, booked };
                if pools.insert(pool_id.clone(), pool).is_none() {
                    order.push(pool_id.clone());
                }
            }
            _ => {}
        }
    }
    let not_evaluated = kept == Some(GoalPageKept::NotEvaluated);
    NeedsLoaded { not_evaluated, set, pools, order }
}

/// #524 509k (Workflow #455 RR4b-2, `runtime-client` 16): the part `items`: each item of the
/// accepted tables a row of `needs` names, by its id, with its name in each language the tables
/// give and its pool: what the Goals tab names a pool of `needs` by that no entry of the page
/// shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemsLoaded {
    pub items: BTreeMap<String, ItemNamed>,
}

/// An item's name by language, none when the tables give it none, and its pool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemNamed {
    pub name: Option<Vec<(String, String)>>,
    pub pool: Option<String>,
}

impl ItemsLoaded {
    /// The name in `tongue` of the pool `pool_id`, whose row names `item`: the name of that
    /// item, else of an item whose pool it is; none when neither has one. A pool's id is never
    /// a name.
    pub fn name_of(&self, item: Option<&str>, pool_id: &str, tongue: Tongue) -> Option<String> {
        let named = |named: &ItemNamed| {
            let texts = named.name.as_ref()?;
            in_language(texts, tongue).map(str::to_owned)
        };
        let by_item = item.and_then(|item| self.items.get(item)).and_then(named);
        by_item.or_else(|| {
            let mut by_pool = self.items.values();
            by_pool.find_map(|item| (item.pool.as_deref() == Some(pool_id)).then(|| named(item))?)
        })
    }
}

/// The part `items` of `alias`, read whole ([`paged`]).
pub(super) fn read_items(
    client: &RuntimeClient,
    alias: &str,
) -> Result<PartAnswer<ItemsLoaded>, PartFailure> {
    let (paged, dropped) = paged(client, alias, &GoalPagePart::Items)?;
    let came = match paged {
        Paged::Rows { rows, .. } => Came::Read(items_of(&rows)),
        Paged::NotInMemory => Came::NotInMemory,
        Paged::Moved => Came::Moved,
    };
    Ok(PartAnswer { dropped, came })
}

fn items_of(rows: &[GoalPageRow]) -> ItemsLoaded {
    let items = rows
        .iter()
        .filter_map(|row| match row {
            GoalPageRow::Item { item, name, pool, .. } => {
                let name = name.as_ref().map(|name| name.0.clone());
                Some((item.clone(), ItemNamed { name, pool: pool.clone() }))
            }
            _ => None,
        })
        .collect();
    ItemsLoaded { items }
}

fn need_kind(kind: GoalNeedKind) -> NeedKind {
    match kind {
        GoalNeedKind::Lands => NeedKind::Lands,
        GoalNeedKind::Covered => NeedKind::Covered,
        GoalNeedKind::Unsplit => NeedKind::Unsplit,
        GoalNeedKind::Making => NeedKind::Making,
    }
}

fn need_pending(pending: GoalNeedPending) -> NeedPending {
    match pending {
        GoalNeedPending::Missing => NeedPending::Reading(Pending::Missing),
        GoalNeedPending::Expired => NeedPending::Reading(Pending::Expired),
        GoalNeedPending::LowConfidence => NeedPending::Reading(Pending::LowConfidence),
        GoalNeedPending::InvalidValue => NeedPending::Reading(Pending::InvalidValue),
        GoalNeedPending::Unresolved => NeedPending::Unresolved,
    }
}

/// #524 509j (Workflow #455 RR4b-L): the part `lines`, by pool: each stored target that is its
/// pool's line, with what the last evaluation that judged it at this amount pressed below it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinesLoaded {
    pub lines: BTreeMap<String, LineJudged>,
}

/// A line: its amount, and the tasks pressed below it with how many in all: an empty list when the
/// evaluation pressed none, none when no evaluation judged it at this amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineJudged {
    pub at_least: u64,
    pub pressed: Option<(Vec<String>, u32)>,
}

/// The part `lines` of `alias`, read whole ([`paged`]).
pub(super) fn read_lines(
    client: &RuntimeClient,
    alias: &str,
) -> Result<PartAnswer<LinesLoaded>, PartFailure> {
    let (paged, dropped) = paged(client, alias, &GoalPagePart::Lines)?;
    let came = match paged {
        Paged::Rows { rows, .. } => Came::Read(lines_of(&rows)),
        Paged::NotInMemory => Came::NotInMemory,
        Paged::Moved => Came::Moved,
    };
    Ok(PartAnswer { dropped, came })
}

fn lines_of(rows: &[GoalPageRow]) -> LinesLoaded {
    let lines = rows
        .iter()
        .filter_map(|row| match row {
            GoalPageRow::Line { pool, at_least, pressed, pressed_total, .. } => {
                let pressed = match (pressed, pressed_total) {
                    (Some(tasks), Some(total)) => Some((tasks.clone(), *total)),
                    (Some(tasks), None) => Some((tasks.clone(), tasks.len() as u32)),
                    (None, _) => None,
                };
                Some((pool.clone(), LineJudged { at_least: *at_least, pressed }))
            }
            _ => None,
        })
        .collect();
    LinesLoaded { lines }
}

/// A goal's bar in three parts, by amount: what is held (green), what the characters still need
/// past what of the holding goes to them (orange), and what the stock still lacks past that
/// (blue). Of a `needs` row: held, `needed − to_characters` and `gap − ` that, the only two
/// subtractions ([`NoNeedsBar`] when there is none). Of a `GoalView` goal without such a row: the
/// amount read and its gap, no orange.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoalBar {
    pub held: u64,
    pub characters: u64,
    pub stock: u64,
    /// What both layers still lack, which the words under the bar say.
    pub gap: u64,
}

/// Why a pool's `needs` row draws no bar: the evaluation did not know the holding, and why when it
/// said; or an orange or blue part would come out below 0, so the row's numbers are said as they
/// are, nothing cut to 0 or guessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoNeedsBar {
    NotHeld(Option<NeedPending>),
    Unsubtracted { held: u64, gap: u64 },
}

impl GoalBar {
    /// Of a pool's `needs` numbers.
    pub fn of_needs(numbers: &NeedNumbers) -> Result<Self, NoNeedsBar> {
        let known = (numbers.pending, numbers.held, numbers.to_characters, numbers.gap);
        let (None, Some(held), Some(to_characters), Some(gap)) = known else {
            return Err(NoNeedsBar::NotHeld(numbers.pending));
        };
        let unsubtracted = NoNeedsBar::Unsubtracted { held, gap };
        let characters = numbers.needed.checked_sub(to_characters).ok_or(unsubtracted)?;
        let stock = gap.checked_sub(characters).ok_or(unsubtracted)?;
        Ok(Self { held, characters, stock, gap })
    }

    /// Of a `GoalView` goal's amount read and gap.
    pub fn of_view(current: i64, gap: u64) -> Self {
        Self { held: current.max(0) as u64, characters: 0, stock: gap, gap }
    }

    /// Each part's share of the whole bar, green, orange and blue; all zero for an empty one.
    pub fn shares(&self) -> (f32, f32, f32) {
        let whole = self.held.saturating_add(self.characters).saturating_add(self.stock);
        if whole == 0 {
            return (0.0, 0.0, 0.0);
        }
        let share = |part: u64| (part as f64 / whole as f64) as f32;
        (share(self.held), share(self.characters), share(self.stock))
    }
}

/// How a pool's line stands (#524 509j), as the Runtime says it: at or above the line (its
/// `GoalView` gap is 0); below it, with how many tasks that would spend the pool the last
/// evaluation pressed, or none pressed; no evaluation judged the line at its amount; or the
/// reading is not known, so neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineBadge {
    OnLine,
    BelowPressed(u32),
    BelowNothingPressed,
    NotJudged,
    ReadingUnknown,
}

impl LineBadge {
    /// Of the line's `GoalView` gap (none while the reading is not known) and the line's row.
    pub fn of(gap: Option<u64>, line: &LineJudged) -> Self {
        match (gap, &line.pressed) {
            (None, _) => Self::ReadingUnknown,
            (Some(0), _) => Self::OnLine,
            (Some(_), None) => Self::NotJudged,
            (Some(_), Some((tasks, total))) if !tasks.is_empty() => Self::BelowPressed(*total),
            (Some(_), Some(_)) => Self::BelowNothingPressed,
        }
    }
}

/// The connection of the picker's reads: a person's, with the full receipt, at a write's io
/// timeout, since each page takes the Runtime's evaluation locks.
fn pick_connection(root: &Path) -> Result<RuntimeClient, ClientFailure> {
    let config = configure_config(root).with_io_timeout(acui_model::tuning::get().io_edit());
    runtime_connection(config).map_err(ClientFailure::from)
}

/// The part `options` of the records entry `entry` of `alias`, read whole on a connection of its
/// own, which is let go: its table's columns, classes and keys, each key with its held state and
/// its current position on each of its ladders (`runtime-interface.md` 856-860 at aa6765dd).
pub fn read_options(root: &Path, alias: &str, entry: &str) -> PartAnswer<OptionsLoaded> {
    let client = match pick_connection(root) {
        Ok(client) => client,
        Err(failure) => return PartAnswer { dropped: None, came: Came::Failed(failure) },
    };
    let part = GoalPagePart::Options { entry: entry.to_owned() };
    answer_of(paged(&client, alias, &part), |first, rows, _| OptionsLoaded {
        tables: accepted_sha(&first.tables),
        fresh_until: first.fresh_until_unix_ms,
        rows,
    })
}

/// The part `positions` of each of `ladders` of the records entry `entry` of `alias`, in turn on
/// one connection of their own, which is let go (`runtime-interface.md` 861-862 at aa6765dd).
pub fn read_positions(
    root: &Path,
    alias: &str,
    entry: &str,
    ladders: &[Ladder],
) -> Vec<(Ladder, PartAnswer<PositionsLoaded>)> {
    let client = match pick_connection(root) {
        Ok(client) => client,
        Err(failure) => {
            return ladders
                .iter()
                .map(|ladder| {
                    let came = Came::Failed(failure.clone());
                    (ladder.clone(), PartAnswer { dropped: None, came })
                })
                .collect();
        }
    };
    ladders
        .iter()
        .map(|ladder| {
            let part =
                GoalPagePart::Positions { entry: entry.to_owned(), ladder: ladder.of.wire() };
            let answer = answer_of(paged(&client, alias, &part), |first, rows, _| {
                PositionsLoaded { tables: accepted_sha(&first.tables), rows }
            });
            (ladder.clone(), answer)
        })
        .collect()
}

/// The part `records` as the Runtime answered it, kept whole until it is shown
/// ([`RecordsLoaded::shown`]): the page's version (the last page's, the next `expected_version`,
/// `runtime-interface.md` 825 and 787-795 at aa6765dd), the accepted tables' sha256, the stored
/// record's state, and every row in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordsLoaded {
    version: u64,
    tables: Option<String>,
    state: Option<GoalPageRecordsState>,
    rows: Vec<GoalPageRow>,
}

impl RecordsLoaded {
    /// The version of this read, which a write of what it shows names.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The sha256 of the accepted tables it was read over.
    pub fn tables_sha256(&self) -> Option<&str> {
        self.tables.as_deref()
    }

    /// The stored record is one its reader does not read.
    pub fn unreadable(&self) -> bool {
        self.state == Some(GoalPageRecordsState::Unreadable)
    }

    /// Its blocks in `tongue` ([`shown`]).
    pub fn shown(&self, tongue: Tongue) -> RecordsShown {
        shown(self, tongue)
    }

    /// A read of `rows` at `version`, over tables of one sha256, for the tests of the page that
    /// places them.
    #[cfg(test)]
    pub(crate) fn of_rows(
        version: u64,
        state: Option<GoalPageRecordsState>,
        rows: Vec<GoalPageRow>,
    ) -> Self {
        Self { version, tables: Some(format!("sha256:{}", "c".repeat(64))), state, rows }
    }
}

/// The records part's blocks, as the page shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordsShown {
    /// Each records entry of `goals.json`, in file order, with the entry it follows.
    pub declared: Vec<RecordsBlock>,
    /// Each name the stored records hold that no records entry declares, in stored order.
    pub undeclared: Vec<RecordsBlock>,
    /// The stored record is one its reader does not read.
    pub unreadable: bool,
    /// Records answered before any row of their entry, which no block shows.
    pub loose: usize,
}

impl RecordsShown {
    /// Whether it shows anything at all.
    pub fn any(&self) -> bool {
        !self.declared.is_empty() || !self.undeclared.is_empty()
    }
}

/// One records entry's line and its records' lines, and the name of the entry it follows
/// (`after_entry`: none, the first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordsBlock {
    pub line: RecordsLine,
    pub after: Option<String>,
    pub records: Vec<RecordLine>,
}

/// A records entry: its name, which a write names (shown only of an entry no records entry
/// declares, which has no other); its title and help; whether `goals.json` declares it, whether
/// its table applies, how many records it holds and of how many at most; its table's name, which
/// what is kept of its positions goes by (never shown); its stored records as answered, in their
/// order, which a write sends back; whether a character can be added; and whether the stored record
/// reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordsLine {
    pub name: String,
    pub title: Option<String>,
    pub help: Option<String>,
    pub declared: bool,
    pub applies: bool,
    pub total: u16,
    pub max: Option<u64>,
    pub table: Option<String>,
    pub stored: Vec<StoredRecord>,
    pub room: Room,
    pub unreadable: bool,
    /// How many of its records the needs do not apply.
    pub unapplied: usize,
    /// A clear of its name is offered here ([`clear_offered`]).
    pub clear: bool,
}

impl RecordsLine {
    /// Whether a clear of its name is offered ([`clear_offered`]).
    pub fn clearable(&self) -> bool {
        self.clear
    }

    /// It is declared and reads, and a clear is offered all the same: no `set` of its whole array
    /// can pass any more (a record not applied, or more records than `max_records`).
    pub fn stuck(&self) -> bool {
        self.declared && !self.unreadable && self.clear
    }

    /// Its stored record of `key`, when it has one.
    pub fn recorded(&self, key: &str) -> Option<&StoredRecord> {
        self.stored.iter().find(|record| record.key == key)
    }

    /// The name what is kept of its table's ladders goes by: its table's, else its own.
    pub fn table_name(&self) -> &str {
        self.table.as_deref().unwrap_or(self.name.as_str())
    }
}

/// One stored record as the answer gave it: its key and its target, the stored canonical object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRecord {
    pub key: String,
    pub to: Map<String, Value>,
}

/// Whether a character can be added to a records entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    Open,
    /// It holds `max_records` already.
    EntryFull,
    /// The application holds [`APPLICATION_RECORDS`] over all its entries.
    AllFull,
    /// It takes none here: not declared, its table not applied, or the stored record unreadable,
    /// each said otherwise.
    Closed,
}

/// Whether a clear of a records entry's name is offered here, the one place that decides it: of a
/// name no records entry declares, which no `set` reaches; of every entry while the stored record
/// does not read, which only a clear ends (`runtime-interface.md` 776-780 at aa6765dd); and of a
/// declared entry no `set` of its whole array can pass any more, so that changing or removing one
/// of its records here is refused too: one of its records the needs do not apply (`unapplied`: a
/// key its table no longer holds, a grade no longer on its ladder), or more records (`total`) than
/// its `max_records` (`max`, lowered by an update of the pack) (the Runtime judges every record of
/// the array sent, the count first: runtime-host `goals.rs` 392-437 at aa6765dd).
pub fn clear_offered(
    declared: bool,
    unreadable: bool,
    total: u64,
    max: Option<u64>,
    unapplied: usize,
) -> bool {
    !declared || unreadable || unapplied > 0 || max.is_some_and(|max| total > max)
}

/// Whether a character can be added to an entry that is `declared`, whose table `applies`, while
/// the stored record is `unreadable` or not, holding `total` of at most `max` records, the
/// application holding `all` over every entry.
pub fn room(
    declared: bool,
    applies: bool,
    unreadable: bool,
    total: u64,
    max: Option<u64>,
    all: u64,
) -> Room {
    if !declared || !applies || unreadable {
        return Room::Closed;
    }
    if max.map_or(true, |max| total >= max) {
        return Room::EntryFull;
    }
    if all >= APPLICATION_RECORDS {
        return Room::AllFull;
    }
    Room::Open
}

/// One stored record's line: its entry and key (which a write names), the key's name in the
/// language shown; whether the needs apply it, else why, by the edit's word; whether its character
/// is held; each lane the walk takes, in the table's order; who set it; whether its texts were left
/// out (ids only); and whether it can be changed and removed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordLine {
    pub entry: String,
    pub key: String,
    pub name: Option<String>,
    pub applied: bool,
    pub problem: Option<WriteProblem>,
    pub held: Option<KeyHeld>,
    pub lanes: Vec<LaneLine>,
    pub set: SetBy,
    pub ids_only: bool,
    pub changeable: bool,
}

/// A character's held state, as the table's `held_by` list says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyHeld {
    Held,
    /// The list read whole holds no row of it: the record counts for nothing until it is held.
    NotHeld,
    /// The list gives no reading, and why when it says.
    Unknown(Option<ListUnknown>),
}

/// Why a list gives no reading: the vocabulary `unknown_reason` (policy `record_needs.rs` 113-143
/// at aa6765dd), one word each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListUnknown {
    /// `fact_missing`: the instance holds no such list yet.
    Missing,
    /// `fact_expired`.
    Expired,
    /// `fact_low_confidence`.
    LowConfidence,
    /// `type_mismatch`: the list does not read as a list.
    TypeMismatch,
    /// A word of a newer Runtime, by itself.
    Other(String),
}

impl ListUnknown {
    fn of(word: &str) -> Self {
        match word {
            "fact_missing" => Self::Missing,
            "fact_expired" => Self::Expired,
            "fact_low_confidence" => Self::LowConfidence,
            "type_mismatch" => Self::TypeMismatch,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// One lane of a record: its column and sub, by their names in the language shown or their ids;
/// the record's own target (none: only a prerequisite raised it); where a prerequisite of another
/// column takes it beyond that; the key's position now, else why it is not known; and the
/// conditions met in the game a step it takes names, each by its name or id. Each position as
/// [`position_text`] says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneLine {
    pub column: String,
    pub sub: Option<String>,
    pub target: Option<String>,
    pub raised_to: Option<String>,
    pub current: Option<String>,
    pub unknown: Option<LaneUnknown>,
    pub conditions: Vec<String>,
}

/// Why a key's position on a ladder is not known, by the walk's note (`runtime-interface.md`
/// 849-852 at aa6765dd).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaneUnknown {
    /// `goal_records_progress_unknown`: the progress list gives no reading, and why when it says.
    Progress(Option<ListUnknown>),
    /// `goal_records_row_missing`: the list has no row of the character yet.
    RowMissing,
    /// `goal_records_reading_missing`: the list's row lacks the reading column the tables name,
    /// which only the resource side mends; that column when it is named.
    ReadingMissing(Option<String>),
    /// `goal_records_position_unknown`: the readings match no position of the ladder.
    PositionUnknown,
    /// A code of a newer Runtime, by itself.
    Other(String),
}

impl LaneUnknown {
    fn of(unknown: &GoalLaneUnknown) -> Self {
        match unknown.code.as_str() {
            "goal_records_progress_unknown" => {
                Self::Progress(unknown.unknown_word.as_deref().map(ListUnknown::of))
            }
            "goal_records_row_missing" => Self::RowMissing,
            "goal_records_reading_missing" => Self::ReadingMissing(unknown.reading.clone()),
            "goal_records_position_unknown" => Self::PositionUnknown,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// How a position is shown: the pack's words of it in `tongue` when it says it (the console's one
/// fallback of texts, [`in_language`]), else its numbers joined by "·"; the Runtime says a position
/// only through the pack's own lists and invents none (`runtime-interface.md` 864-867 at aa6765dd).
pub fn position_text(position: &[i64], said: Option<&GoalPageText>, tongue: Tongue) -> String {
    if let Some(words) = said.and_then(|said| in_language(&said.0, tongue)) {
        return words.to_owned();
    }
    position.iter().map(i64::to_string).collect::<Vec<String>>().join("·")
}

/// A text of the pack in `tongue`, none when it writes none.
fn named(text: Option<&GoalPageText>, tongue: Tongue) -> Option<String> {
    text.and_then(|text| in_language(&text.0, tongue)).map(str::to_owned)
}

/// A key's held state as the Runtime says it.
fn key_held(held: &GoalKeyHeld) -> KeyHeld {
    match held.state {
        GoalHeldState::Held => KeyHeld::Held,
        GoalHeldState::NotHeld => KeyHeld::NotHeld,
        GoalHeldState::Unknown => {
            KeyHeld::Unknown(held.unknown_word.as_deref().map(ListUnknown::of))
        }
    }
}

/// A text of `member` of `value` per locale, in `tongue`.
fn text_of(value: Option<&Value>, member: &str, tongue: Tongue) -> Option<String> {
    let texts: Vec<(String, String)> = value?
        .get(member)?
        .as_object()?
        .iter()
        .filter_map(|(locale, text)| Some((locale.clone(), text.as_str()?.to_owned())))
        .collect();
    in_language(&texts, tongue).map(str::to_owned)
}

/// The blocks of `loaded` in `tongue`: each entry row with the records that follow it (the
/// Runtime answers an entry's row before its records, `runtime-interface.md` 833-838 at aa6765dd),
/// whether a character can be added to it ([`room`]: its count and the application's over every
/// entry), and whether its records can be changed here (its entry declared and applied, the
/// stored record readable). With `texts_left_out`, a record shows ids only.
pub fn shown(loaded: &RecordsLoaded, tongue: Tongue) -> RecordsShown {
    let unreadable = loaded.unreadable();
    let mut blocks: Vec<RecordsBlock> = Vec::new();
    let mut loose = 0;
    for row in &loaded.rows {
        match row {
            GoalPageRow::Entry {
                name, declared, after_entry, entry, applies, records_total, ..
            } => {
                let entry = entry.as_ref();
                let max = entry.and_then(|entry| entry.get("max_records")).and_then(Value::as_u64);
                blocks.push(RecordsBlock {
                    line: RecordsLine {
                        name: name.clone(),
                        title: text_of(entry, "title", tongue),
                        help: text_of(entry, "help", tongue),
                        declared: *declared,
                        applies: *applies,
                        total: *records_total,
                        max,
                        table: entry
                            .and_then(|entry| entry.get("table"))
                            .and_then(Value::as_str)
                            .map(str::to_owned),
                        stored: Vec::new(),
                        room: Room::Closed,
                        unreadable,
                        unapplied: 0,
                        clear: false,
                    },
                    after: after_entry.clone(),
                    records: Vec::new(),
                });
            }
            GoalPageRow::Record {
                entry,
                key,
                key_name,
                to,
                set,
                applied,
                problem,
                held,
                lanes,
                texts_left_out,
            } => {
                let Some(block) = blocks.iter_mut().rev().find(|block| block.line.name == *entry)
                else {
                    loose += 1;
                    continue;
                };
                let ids_only = *texts_left_out;
                let tongued = |text: Option<&GoalPageText>| {
                    if ids_only {
                        None
                    } else {
                        named(text, tongue)
                    }
                };
                let said = |at: &GoalLanePosition| {
                    let words = if ids_only { None } else { at.said.as_ref() };
                    position_text(&at.position, words, tongue)
                };
                let lanes = lanes
                    .iter()
                    .map(|lane| LaneLine {
                        column: tongued(lane.column_name.as_ref())
                            .unwrap_or_else(|| lane.column.clone()),
                        sub: lane.sub.as_ref().map(|sub| {
                            tongued(lane.sub_name.as_ref()).unwrap_or_else(|| sub.clone())
                        }),
                        target: lane.target.as_ref().map(said),
                        raised_to: lane.raised_to.as_ref().map(said),
                        current: lane.current.as_ref().map(said),
                        unknown: lane.unknown.as_ref().map(LaneUnknown::of),
                        conditions: lane
                            .conditions
                            .iter()
                            .map(|condition| condition_text(condition, ids_only, tongue))
                            .collect(),
                    })
                    .collect();
                let line = &block.line;
                let changeable = line.declared && line.applies && !unreadable;
                block.records.push(RecordLine {
                    entry: entry.clone(),
                    key: key.clone(),
                    name: tongued(key_name.as_ref()),
                    applied: *applied,
                    problem: problem.as_deref().map(WriteProblem::of),
                    held: held.as_ref().map(key_held),
                    lanes,
                    set: set_by(set),
                    ids_only,
                    changeable,
                });
                block.line.stored.push(StoredRecord { key: key.clone(), to: to.clone() });
            }
            // The rows of the other parts: `options`, `positions`, and from runtime-client 16 on
            // `needs`, `items` and `lines`, which no page of `records` holds.
            GoalPageRow::Column { .. }
            | GoalPageRow::Class { .. }
            | GoalPageRow::Key { .. }
            | GoalPageRow::Position { .. }
            | GoalPageRow::Set { .. }
            | GoalPageRow::Pool { .. }
            | GoalPageRow::Note { .. }
            | GoalPageRow::Item { .. }
            | GoalPageRow::Line { .. } => {}
        }
    }
    let all: u64 = blocks.iter().map(|block| u64::from(block.line.total)).sum();
    for block in &mut blocks {
        let unapplied = block.records.iter().filter(|record| !record.applied).count();
        let line = &mut block.line;
        let total = u64::from(line.total);
        line.room = room(line.declared, line.applies, unreadable, total, line.max, all);
        line.unapplied = unapplied;
        line.clear = clear_offered(line.declared, unreadable, total, line.max, unapplied);
    }
    let (declared, undeclared): (Vec<RecordsBlock>, Vec<RecordsBlock>) =
        blocks.into_iter().partition(|block| block.line.declared);
    RecordsShown { declared, undeclared, unreadable, loose }
}

/// A condition met in the game, by its name in `tongue`, else its id.
fn condition_text(condition: &GoalPageCondition, ids_only: bool, tongue: Tongue) -> String {
    let name = if ids_only { None } else { named(condition.name.as_ref(), tongue) };
    name.unwrap_or_else(|| condition.condition.clone())
}

/// One place of the page's merged order: the `GoalView` entry at that place among those placed, or
/// the records entry's block at that place among the declared ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    Entry(usize),
    Block(usize),
}

/// The order of the page's placed entries, named `entries` in their order, and of the records
/// entries' blocks, each `(name, after_entry)` in file order: each block right after the entry or
/// the block its `after_entry` names (the entry before it in `goals.json`, any type,
/// `runtime-interface.md` 833-836 at aa6765dd), and after the blocks that already follow that one;
/// first of all without one; last of all when the name is none of those placed before it.
pub fn placed(entries: &[&str], blocks: &[(&str, Option<&str>)]) -> Vec<Slot> {
    let mut order: Vec<Slot> = (0..entries.len()).map(Slot::Entry).collect();
    for (at, (_, after)) in blocks.iter().enumerate() {
        let target = match after {
            None => Some(0),
            Some(name) => order
                .iter()
                .position(|slot| match slot {
                    Slot::Entry(entry) => entries[*entry] == *name,
                    Slot::Block(block) => blocks[*block].0 == *name,
                })
                .map(|place| place + 1),
        };
        let mut place = target.unwrap_or(order.len());
        while matches!(order.get(place), Some(Slot::Block(_))) {
            place += 1;
        }
        order.insert(place, Slot::Block(at));
    }
    order
}

/// One change of a records entry's array.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordChange {
    /// The record of `key`, with `to`: in place of the one of `key`, or at the end.
    Put { key: String, to: Map<String, Value> },
    /// The record of `key` left out.
    Remove(String),
}

/// The records of an entry, `stored` as the answer gave them in their order, after `change`: every
/// other record as it was, its `to` exactly as answered. None of a removal of a key it does not
/// hold.
pub fn records_after(stored: &[StoredRecord], change: &RecordChange) -> Option<Vec<StoredRecord>> {
    match change {
        RecordChange::Put { key, to } => {
            let mut records = stored.to_vec();
            match records.iter_mut().find(|record| record.key == *key) {
                Some(record) => record.to = to.clone(),
                None => records.push(StoredRecord { key: key.clone(), to: to.clone() }),
            }
            Some(records)
        }
        RecordChange::Remove(key) => {
            if !stored.iter().any(|record| record.key == *key) {
                return None;
            }
            Some(stored.iter().filter(|record| record.key != *key).cloned().collect())
        }
    }
}

/// A records entry's value: the JSON array of `records`, each `{key, to}`, in their order; `[]` of
/// none (`contracts/standard-pack-goals.md` 139-147 at aa6765dd).
pub fn records_json(records: &[StoredRecord]) -> String {
    let items = records
        .iter()
        .map(|record| {
            let mut item = Map::new();
            item.insert("key".to_owned(), Value::String(record.key.clone()));
            item.insert("to".to_owned(), Value::Object(record.to.clone()));
            Value::Object(item)
        })
        .collect();
    Value::Array(items).to_string()
}

/// One lane's target as the picker leaves it: its column, its sub, and the position chosen (none:
/// no target).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneTarget {
    pub column: String,
    pub sub: Option<String>,
    pub position: Option<Vec<i64>>,
}

/// A record's `to` of `targets`: each lane with a position, a column's as `{column: position}` and
/// a sub's as `{column: {sub: position}}`, each position the ladder's array; nothing of a lane
/// without one (`contracts/standard-pack-goals.md` 139-147 at aa6765dd). Empty: nothing to save.
pub fn to_of(targets: &[LaneTarget]) -> Map<String, Value> {
    let mut to = Map::new();
    for target in targets {
        let Some(position) = &target.position else {
            continue;
        };
        let position = Value::Array(position.iter().copied().map(Value::from).collect());
        match &target.sub {
            None => {
                to.insert(target.column.clone(), position);
            }
            Some(sub) => {
                let subs = to
                    .entry(target.column.clone())
                    .or_insert_with(|| Value::Object(Map::new()));
                if let Value::Object(subs) = subs {
                    subs.insert(sub.clone(), position);
                }
            }
        }
    }
    to
}

/// The position `to` names of the lane of `column` and `sub`: an array of whole numbers; none when
/// it names none, or one of another form.
pub fn lane_target(to: &Map<String, Value>, column: &str, sub: Option<&str>) -> Option<Vec<i64>> {
    let at = to.get(column)?;
    let at = match sub {
        Some(sub) => at.as_object()?.get(sub)?,
        None => at,
    };
    at.as_array()?.iter().map(Value::as_i64).collect()
}

/// The place among `positions` a lane of `column` and `sub` starts at in the picker: of a character
/// recorded already (`recorded`, its `to`), its record's target, or no target where the record
/// names none on this lane, or the last position where it names one its ladder no longer holds; of
/// a new one, the ladder's last position. None of a ladder without positions.
pub fn default_target(
    positions: &[Vec<i64>],
    recorded: Option<&Map<String, Value>>,
    column: &str,
    sub: Option<&str>,
) -> Option<usize> {
    let last = positions.len().checked_sub(1)?;
    let Some(to) = recorded else {
        return Some(last);
    };
    let stored = lane_target(to, column, sub)?;
    Some(positions.iter().position(|position| *position == stored).unwrap_or(last))
}

/// Whether the position at `index` of a ladder is at or before the key's position now (`current`,
/// by its index), and so greyed in the picker, though it may still be chosen: a target there asks
/// nothing (`records-page-needs`, section 2).
pub fn at_or_before(index: u16, current: Option<u16>) -> bool {
    current.is_some_and(|current| index <= current)
}

/// What a press `act` on the records line `line` of `page` writes, the one place that decides it:
/// none when it writes nothing. A character saved on an entry's line or on one of its records'
/// lines (`Put`, its record replaced in place or added where the entry has room, never a `to` that
/// names nothing or the one stored already); a record removed (`Remove`, on its line); a clear of
/// an entry's name where it is offered ([`RecordsLine::clearable`]). Only of an entry declared and
/// applied, while the stored record reads, but for the clear. A save, a change and a removal ask
/// nothing, every one of them being set back here; a clear asks first, saying how many records it
/// removes (the Runtime's count, `records_total`), whose characters and targets are entered anew
/// to be raised again, or that the stored record, which does not read, is lost
/// ([`Loses::Records`]).
pub(super) fn records_press(page: &GoalsPage, line: &GoalLine, act: &GoalAct) -> Option<Press> {
    let goes = |write: GoalWrite| Press { write, asks: None };
    match (line, act) {
        (GoalLine::Records(block), GoalAct::Put { key, to }) => put(block, key, to).map(goes),
        (GoalLine::Records(block), GoalAct::Clear) if block.clearable() => Some(Press {
            write: GoalWrite { name: block.name.clone(), change: GoalChange::Clear },
            asks: Some(Loses::Records { count: block.total, unreadable: block.unreadable }),
        }),
        (GoalLine::Record(record), GoalAct::Put { key, to }) if record.changeable => {
            put(block_of(page, &record.entry)?, key, to).map(goes)
        }
        (GoalLine::Record(record), GoalAct::Remove) if record.changeable => {
            let block = block_of(page, &record.entry)?;
            let records = records_after(&block.stored, &RecordChange::Remove(record.key.clone()))?;
            Some(goes(set(&block.name, &records)))
        }
        _ => None,
    }
}

/// The records entry `entry`'s line on `page`.
fn block_of<'a>(page: &'a GoalsPage, entry: &str) -> Option<&'a RecordsLine> {
    match page.line(&records_key(entry))? {
        GoalLine::Records(block) => Some(block),
        _ => None,
    }
}

/// The record of `key` with `to` saved on `block` ([`records_press`]).
fn put(block: &RecordsLine, key: &str, to: &Map<String, Value>) -> Option<GoalWrite> {
    if !block.declared || !block.applies || block.unreadable || to.is_empty() {
        return None;
    }
    match block.recorded(key) {
        Some(record) if record.to == *to => return None,
        Some(_) => {}
        None if block.room != Room::Open => return None,
        None => {}
    }
    let change = RecordChange::Put { key: key.to_owned(), to: to.clone() };
    Some(set(&block.name, &records_after(&block.stored, &change)?))
}

/// The `set` of `name` to `records`.
fn set(name: &str, records: &[StoredRecord]) -> GoalWrite {
    GoalWrite { name: name.to_owned(), change: GoalChange::Set(records_json(records)) }
}

/// The key of the record a refusal's JSON pointer `pointer` names in the array `value_json` that
/// was sent: a records value's part at fault is named `/i/...` (`contracts/standard-pack-goals.md`
/// 152-165 at aa6765dd); the `key` of the item at `i`, none of another pointer or item.
pub fn pointed_record(value_json: &str, pointer: &str) -> Option<String> {
    let place = pointer.strip_prefix('/')?.split('/').next()?;
    if place.is_empty() || !place.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let place: usize = place.parse().ok()?;
    let value: Value = serde_json::from_str(value_json).ok()?;
    Some(value.as_array()?.get(place)?.get("key")?.as_str()?.to_owned())
}

/// One ladder of a table, by the table's name: a class's of a column, read once for every key of
/// the class, or a key's own of a column (and sub) (`runtime-interface.md` 861-862 at aa6765dd).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ladder {
    pub table: String,
    pub of: LadderOf,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum LadderOf {
    Class { class: String, column: String },
    Key { key: String, column: String, sub: Option<String> },
}

impl LadderOf {
    /// As the wire spells it.
    fn wire(&self) -> GoalLadderRef {
        match self {
            Self::Class { class, column } => {
                GoalLadderRef::Class { class: class.clone(), column: column.clone() }
            }
            Self::Key { key, column, sub } => {
                GoalLadderRef::Key { key: key.clone(), column: column.clone(), sub: sub.clone() }
            }
        }
    }
}

/// The part `options` as the Runtime answered it, kept whole until it is shown
/// ([`OptionsLoaded::table`]): the accepted tables' sha256 it was read over, until when the lists
/// it read hold, and every row in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionsLoaded {
    tables: Option<String>,
    fresh_until: Option<u64>,
    rows: Vec<GoalPageRow>,
}

impl OptionsLoaded {
    /// The sha256 of the accepted tables it was read over.
    pub fn tables_sha256(&self) -> Option<&str> {
        self.tables.as_deref()
    }

    /// Whether the lists it read (each key's held state and position now) still hold at `now_ms`:
    /// until the earliest expiry among them, which the page names (`runtime-interface.md` 828-829
    /// at aa6765dd); always, when it names none.
    pub fn fresh_at(&self, now_ms: u64) -> bool {
        self.fresh_until.map_or(true, |until| now_ms < until)
    }

    /// The table of the entry it is of, named `table`, in `tongue` ([`table_options`]).
    pub fn table(&self, table: &str, tongue: Tongue) -> TableOptions {
        table_options(&self.rows, table, tongue)
    }
}

/// A table as the picker shows it: its columns, then its keys, each in file order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableOptions {
    pub columns: Vec<ColumnOption>,
    pub keys: Vec<KeyOption>,
}

impl TableOptions {
    /// The column of `column`, when the table has it.
    pub fn column(&self, column: &str) -> Option<&ColumnOption> {
        self.columns.iter().find(|option| option.column == column)
    }

    /// The key of `key`, when the table has it.
    pub fn key(&self, key: &str) -> Option<&KeyOption> {
        self.keys.iter().find(|option| option.key == key)
    }
}

/// A column: its id, its name in the language shown (its id when the pack names none), its subs
/// by id with their names likewise, and what it requires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnOption {
    pub column: String,
    pub name: String,
    pub subs: Vec<(String, String)>,
    pub requires: Vec<Requirement>,
}

/// One prerequisite of a column, as the file writes it, in words: another column (its name or id)
/// at a position, before any step or, with `from`, before a step that arrives at that position of
/// the requiring column's own ladder; or a condition met in the game (its name or id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Requirement {
    Column { column: String, at_least: String, from: Option<String> },
    Condition(String),
}

/// A key of the table: its id, its name in the language shown, its class's name (its id when the
/// pack names none), its held state, its ladders, and the words a search finds it by (its names in
/// every language and its id, in lower case).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyOption {
    pub key: String,
    pub name: Option<String>,
    pub class: String,
    pub held: KeyHeld,
    pub lanes: Vec<KeyLaneOption>,
    words: Vec<String>,
}

/// One ladder a key has: its column and sub by id and by name, its size, the key's position now
/// (for a key held) or why it is not known, and the ladder it walks there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyLaneOption {
    pub column: String,
    pub sub: Option<String>,
    pub column_name: String,
    pub sub_name: Option<String>,
    pub positions: u16,
    pub current: Option<CurrentPosition>,
    pub unknown: Option<LaneUnknown>,
    pub ladder: Ladder,
}

/// A key's position now on a ladder, as the options give it: its index among the ladder's
/// positions, and its numbers, which the options say no words of (`GoalKeyPosition`): the
/// ladder's positions say it, once read, else its numbers do ([`position_text`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentPosition {
    pub index: u16,
    pub position: Vec<i64>,
}

impl KeyLaneOption {
    /// The index of the key's position now, when it is known.
    pub fn current_index(&self) -> Option<u16> {
        self.current.as_ref().map(|current| current.index)
    }
}

/// How the position now `current` of a lane is shown in the picker: as its ladder's `positions`
/// say the position of its index, once they are read; else, before they are read or when their
/// read failed, by its own numbers ([`position_text`]), never by its index.
pub fn current_text(
    current: &CurrentPosition,
    positions: Option<&[PositionOption]>,
    tongue: Tongue,
) -> String {
    let read = positions.into_iter().flatten().find(|position| position.index == current.index);
    match read {
        Some(position) => position.text.clone(),
        None => position_text(&current.position, None, tongue),
    }
}

/// The table of `rows`, the part `options` of an entry whose table is `table`, in `tongue`: the
/// column rows, the class rows and the key rows in file order (`runtime-interface.md` 856-860 at
/// aa6765dd); a key's ladder is its class's of a column of `per: "class"` (`source: class`), else
/// its own, of its sub for a column of `per: "sub"`.
pub fn table_options(rows: &[GoalPageRow], table: &str, tongue: Tongue) -> TableOptions {
    type ColumnRow<'a> =
        (&'a String, Option<&'a GoalPageText>, &'a Vec<GoalPageSub>, &'a Vec<GoalPageRequirement>);
    let mut column_rows: Vec<ColumnRow<'_>> = Vec::new();
    let mut classes: BTreeMap<&str, Option<String>> = BTreeMap::new();
    for row in rows {
        match row {
            GoalPageRow::Column { column, name, subs, requires, .. } => {
                column_rows.push((column, name.as_ref(), subs, requires));
            }
            GoalPageRow::Class { class, name } => {
                classes.insert(class.as_str(), named(name.as_ref(), tongue));
            }
            _ => {}
        }
    }
    let column_name = |id: &str| -> String {
        column_rows
            .iter()
            .find(|(column, ..)| column.as_str() == id)
            .and_then(|(_, name, ..)| named(*name, tongue))
            .unwrap_or_else(|| id.to_owned())
    };
    let columns: Vec<ColumnOption> = column_rows
        .iter()
        .map(|(column, name, subs, requires)| ColumnOption {
            column: (*column).clone(),
            name: named(*name, tongue).unwrap_or_else(|| (*column).clone()),
            subs: subs
                .iter()
                .map(|sub| {
                    let name = named(sub.name.as_ref(), tongue);
                    (sub.sub.clone(), name.unwrap_or_else(|| sub.sub.clone()))
                })
                .collect(),
            requires: requires
                .iter()
                .map(|requirement| match requirement {
                    GoalPageRequirement::Column(required) => Requirement::Column {
                        column: column_name(&required.column),
                        at_least: position_text(
                            &required.at_least,
                            required.at_least_said.as_ref(),
                            tongue,
                        ),
                        from: required
                            .from
                            .as_ref()
                            .map(|from| position_text(from, required.from_said.as_ref(), tongue)),
                    },
                    GoalPageRequirement::Condition(condition) => {
                        Requirement::Condition(condition_text(condition, false, tongue))
                    }
                })
                .collect(),
        })
        .collect();
    let keys = rows
        .iter()
        .filter_map(|row| {
            let GoalPageRow::Key { key, name, class, held, lanes } = row else {
                return None;
            };
            let mut words: Vec<String> = name
                .as_ref()
                .map(|name| name.0.iter().map(|(_, text)| text.to_lowercase()).collect::<Vec<_>>())
                .unwrap_or_default();
            words.push(key.to_lowercase());
            let lanes = lanes
                .iter()
                .map(|lane| {
                    let of = match lane.source {
                        GoalLadderSource::Class => {
                            LadderOf::Class { class: class.clone(), column: lane.column.clone() }
                        }
                        GoalLadderSource::Own => LadderOf::Key {
                            key: key.clone(),
                            column: lane.column.clone(),
                            sub: lane.sub.clone(),
                        },
                    };
                    let column = columns.iter().find(|column| column.column == lane.column);
                    let column_name =
                        column.map_or_else(|| lane.column.clone(), |column| column.name.clone());
                    KeyLaneOption {
                        column: lane.column.clone(),
                        sub: lane.sub.clone(),
                        column_name,
                        sub_name: lane.sub.as_ref().map(|sub| {
                            column
                                .and_then(|column| column.subs.iter().find(|(id, _)| id == sub))
                                .map_or_else(|| sub.clone(), |(_, name)| name.clone())
                        }),
                        positions: lane.positions,
                        current: lane.current.as_ref().map(|current| CurrentPosition {
                            index: current.index,
                            position: current.position.clone(),
                        }),
                        unknown: lane.unknown.as_ref().map(LaneUnknown::of),
                        ladder: Ladder { table: table.to_owned(), of },
                    }
                })
                .collect();
            let class_name = classes.get(class.as_str()).cloned().flatten();
            Some(KeyOption {
                key: key.clone(),
                name: named(name.as_ref(), tongue),
                class: class_name.unwrap_or_else(|| class.clone()),
                held: key_held(held),
                lanes,
                words,
            })
        })
        .collect();
    TableOptions { columns, keys }
}

/// The keys of `keys` that `query` finds, around spaces and in any case, in a name of any language
/// or in the id, all of them for none; of the keys held only, but with `all`; in file order, the
/// first [`KEYS_SHOWN`] by their places among `keys`, and how many more it finds.
pub fn key_matches(keys: &[KeyOption], query: &str, all: bool) -> (Vec<usize>, usize) {
    let query = query.trim().to_lowercase();
    let mut found: Vec<usize> = Vec::new();
    let mut more = 0;
    for (at, key) in keys.iter().enumerate() {
        let shown = all || key.held == KeyHeld::Held;
        let finds = query.is_empty() || key.words.iter().any(|word| word.contains(query.as_str()));
        if !(shown && finds) {
            continue;
        }
        if found.len() == acui_model::tuning::get().goals_keys_shown() {
            more += 1;
        } else {
            found.push(at);
        }
    }
    (found, more)
}

/// The part `positions` of one ladder as the Runtime answered it: the accepted tables' sha256 it
/// was read over, and its rows in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionsLoaded {
    tables: Option<String>,
    rows: Vec<GoalPageRow>,
}

/// One position of a ladder: its index, its numbers and how it is shown ([`position_text`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionOption {
    pub index: u16,
    pub position: Vec<i64>,
    pub text: String,
}

impl PositionsLoaded {
    /// The sha256 of the accepted tables it was read over.
    pub fn tables_sha256(&self) -> Option<&str> {
        self.tables.as_deref()
    }

    /// Its positions in order, each shown in `tongue`.
    pub fn shown(&self, tongue: Tongue) -> Vec<PositionOption> {
        self.rows
            .iter()
            .filter_map(|row| match row {
                GoalPageRow::Position { index, position, said } => Some(PositionOption {
                    index: *index,
                    position: position.clone(),
                    text: position_text(position, said.as_ref(), tongue),
                }),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        after_refusal, at_or_before, clear_offered, current_text, default_target, holds_part,
        key_matches, lane_target, pick_tables, placed, pointed_record, position_text, record_key,
        records_after, records_json, records_key, room, shown, table_options, to_of,
        AfterRefusal, CurrentPosition, KeyHeld, LadderOf, LaneTarget, LaneUnknown, ListUnknown,
        PickTables, PositionOption, RecordChange, RecordsLoaded, Requirement, Room, Slot,
        StoredRecord, APPLICATION_RECORDS, KEYS_SHOWN, PICK_MOVES,
    };
    use crate::workbench::goals::WriteProblem;
    use acui_rows::outcome::Tongue;
    use actingcommand_contract::{
        GoalDeclarationRead, GoalPageRecordsState, GoalPageRow, GoalPageText,
    };
    use serde_json::{json, Map, Value};

    /// A row as the wire carries it, read through the contract's own type, so that every member
    /// named here is one the pinned contract has.
    fn row(value: Value) -> GoalPageRow {
        serde_json::from_value(value).expect("a row the pinned contract reads")
    }

    fn map(value: Value) -> Map<String, Value> {
        match value {
            Value::Object(map) => map,
            other => panic!("not an object: {other}"),
        }
    }

    fn stored(key: &str, to: Value) -> StoredRecord {
        StoredRecord { key: key.to_owned(), to: map(to) }
    }

    fn text(pairs: &[(&str, &str)]) -> GoalPageText {
        let texts = pairs.iter().map(|(locale, text)| ((*locale).to_owned(), (*text).to_owned()));
        GoalPageText(texts.collect())
    }

    fn set() -> Value {
        json!({"unix_ms": 1_794_500_000_000_u64, "channel": "ui"})
    }

    fn entry(name: &str, after: Option<&str>, applies: bool, total: u16, max: u64) -> Value {
        let mut row = json!({
            "row": "entry",
            "name": name,
            "declared": true,
            "entry": {
                "name": name,
                "type": "records",
                "title": {"en": "Raise", "zh-Hans": "培养"},
                "help": {"en": "Whom to raise"},
                "table": "heroes",
                "max_records": max,
            },
            "applies": applies,
            "records_total": total,
        });
        if let Some(after) = after {
            row["after_entry"] = json!(after);
        }
        if !applies {
            row["problem"] = json!("name_unknown");
        }
        row
    }

    fn loaded(state: Option<GoalPageRecordsState>, rows: Vec<Value>) -> RecordsLoaded {
        RecordsLoaded {
            version: 9,
            tables: Some(format!("sha256:{}", "c".repeat(64))),
            state,
            rows: rows.into_iter().map(row).collect(),
        }
    }

    #[test]
    fn a_page_not_in_memory_holds_nothing_of_its_part() {
        for state in [
            GoalDeclarationRead::NotCheckedYet,
            GoalDeclarationRead::RootFailing,
            GoalDeclarationRead::NoSchedule,
        ] {
            assert!(!holds_part(state), "{state:?}");
        }
        for state in [
            GoalDeclarationRead::Absent,
            GoalDeclarationRead::Accepted,
            GoalDeclarationRead::Refused,
            GoalDeclarationRead::Unreadable,
            GoalDeclarationRead::NotRead,
        ] {
            assert!(holds_part(state), "{state:?}");
        }
    }

    #[test]
    fn a_moved_part_starts_again_once_then_gives_up_and_only_a_moved_declaration_drops_caches() {
        assert_eq!(
            after_refusal("goal_page_view_records_moved", false),
            AfterRefusal::Restart { drop: false }
        );
        assert_eq!(
            after_refusal("goal_page_view_records_moved", true),
            AfterRefusal::GiveUp { drop: false }
        );
        assert_eq!(
            after_refusal("goal_page_view_declaration_moved", false),
            AfterRefusal::Restart { drop: true }
        );
        assert_eq!(
            after_refusal("goal_page_view_declaration_moved", true),
            AfterRefusal::GiveUp { drop: true }
        );
        for restarted in [false, true] {
            assert_eq!(
                after_refusal("goal_page_view_declaration_absent", restarted),
                AfterRefusal::KeepCached
            );
            for other in [
                "goal_page_view_refused",
                "invalid_goal_page_view",
                "runtime_unavailable",
                "",
            ] {
                assert_eq!(after_refusal(other, restarted), AfterRefusal::Fail, "{other}");
            }
        }
    }

    #[test]
    fn blocks_go_after_the_entry_they_name_in_file_order_first_without_one_last_when_not_found() {
        let entries = ["heading", "gold", "switch"];
        // After an entry; after another block; first; a name not on the page; after the block
        // placed last.
        let blocks = [
            ("raise", Some("gold")),
            ("raise_more", Some("raise")),
            ("first", None),
            ("lost", Some("gone")),
            ("after_lost", Some("lost")),
        ];
        assert_eq!(
            placed(&entries, &blocks),
            vec![
                Slot::Block(2),
                Slot::Entry(0),
                Slot::Entry(1),
                Slot::Block(0),
                Slot::Block(1),
                Slot::Entry(2),
                Slot::Block(3),
                Slot::Block(4),
            ]
        );
        // Two blocks naming one entry keep their file order.
        assert_eq!(
            placed(&["gold"], &[("a", Some("gold")), ("b", Some("gold"))]),
            vec![Slot::Entry(0), Slot::Block(0), Slot::Block(1)]
        );
        // A page with no entry placed: every block in file order.
        assert_eq!(
            placed(&[], &[("a", Some("heading")), ("b", Some("a"))]),
            vec![Slot::Block(0), Slot::Block(1)]
        );
        assert_eq!(placed(&["gold"], &[]), vec![Slot::Entry(0)]);
    }

    #[test]
    fn a_put_replaces_its_record_in_place_and_keeps_every_other_to_as_answered() {
        let records = [
            stored("hero_a", json!({"phase": [2]})),
            stored("hero_b", json!({"mastery": {"1": [2]}, "level": [1, 2]})),
            stored("hero_c", json!({"phase": [1]})),
        ];
        let change = RecordChange::Put { key: "hero_b".to_owned(), to: map(json!({"phase": [0]})) };
        let after = records_after(&records, &change).expect("a put");
        assert_eq!(
            after,
            vec![
                stored("hero_a", json!({"phase": [2]})),
                stored("hero_b", json!({"phase": [0]})),
                stored("hero_c", json!({"phase": [1]})),
            ]
        );
        let sent: Value = serde_json::from_str(&records_json(&after)).expect("JSON");
        assert_eq!(
            sent,
            json!([
                {"key": "hero_a", "to": {"phase": [2]}},
                {"key": "hero_b", "to": {"phase": [0]}},
                {"key": "hero_c", "to": {"phase": [1]}},
            ])
        );
    }

    #[test]
    fn a_put_of_a_key_not_recorded_goes_at_the_end() {
        let records = [stored("hero_a", json!({"phase": [2]}))];
        let to = map(json!({"level": [2, 2]}));
        let change = RecordChange::Put { key: "hero_z".to_owned(), to };
        let after = records_after(&records, &change).expect("a put");
        let sent: Value = serde_json::from_str(&records_json(&after)).expect("JSON");
        assert_eq!(
            sent,
            json!([
                {"key": "hero_a", "to": {"phase": [2]}},
                {"key": "hero_z", "to": {"level": [2, 2]}},
            ])
        );
    }

    #[test]
    fn removing_a_record_keeps_the_others_in_order_and_the_last_one_sends_an_empty_array() {
        let records = [
            stored("hero_a", json!({"phase": [2]})),
            stored("hero_b", json!({"phase": [1]})),
        ];
        let after = records_after(&records, &RecordChange::Remove("hero_a".to_owned()))
            .expect("a removal");
        assert_eq!(after, vec![stored("hero_b", json!({"phase": [1]}))]);
        let last = records_after(&after, &RecordChange::Remove("hero_b".to_owned()))
            .expect("a removal");
        assert_eq!(records_json(&last), "[]");
        // A key it does not hold removes nothing.
        assert_eq!(records_after(&after, &RecordChange::Remove("hero_x".to_owned())), None);
    }

    #[test]
    fn a_to_names_a_column_by_its_position_and_a_sub_column_by_its_subs() {
        let target = |column: &str, sub: Option<&str>, position: Option<Vec<i64>>| LaneTarget {
            column: column.to_owned(),
            sub: sub.map(str::to_owned),
            position,
        };
        let to = to_of(&[
            target("phase", None, Some(vec![2])),
            target("level", None, Some(vec![2, 2])),
            target("skill", None, None),
            target("mastery", Some("1"), Some(vec![2])),
            target("mastery", Some("2"), None),
            target("mastery", Some("3"), Some(vec![1])),
            target("bond", Some("1"), None),
        ]);
        assert_eq!(
            Value::Object(to),
            json!({"phase": [2], "level": [2, 2], "mastery": {"1": [2], "3": [1]}})
        );
        assert!(to_of(&[target("phase", None, None)]).is_empty());
    }

    #[test]
    fn a_lane_starts_at_its_last_position_or_at_what_its_record_holds() {
        let positions = vec![vec![0], vec![1], vec![2]];
        // A new character: the last position.
        assert_eq!(default_target(&positions, None, "phase", None), Some(2));
        // A character recorded: its target, no target where its record names none, the last
        // where its record names one the ladder no longer holds.
        let to = map(json!({"phase": [1], "mastery": {"1": [0]}, "level": [9]}));
        assert_eq!(default_target(&positions, Some(&to), "phase", None), Some(1));
        assert_eq!(default_target(&positions, Some(&to), "mastery", Some("1")), Some(0));
        assert_eq!(default_target(&positions, Some(&to), "mastery", Some("2")), None);
        assert_eq!(default_target(&positions, Some(&to), "skill", None), None);
        assert_eq!(default_target(&positions, Some(&to), "level", None), Some(2));
        // A ladder without positions has none.
        assert_eq!(default_target(&[], None, "phase", None), None);
        assert_eq!(lane_target(&to, "mastery", Some("1")), Some(vec![0]));
        assert_eq!(lane_target(&to, "mastery", None), None);
    }

    #[test]
    fn positions_at_or_before_the_current_one_are_greyed_and_none_without_a_current() {
        assert!(at_or_before(0, Some(1)));
        assert!(at_or_before(1, Some(1)));
        assert!(!at_or_before(2, Some(1)));
        assert!(!at_or_before(0, None));
    }

    #[test]
    fn a_position_is_said_by_the_pack_else_by_its_numbers() {
        let said = text(&[("en", "Phase 2"), ("zh-Hans", "第二阶段")]);
        assert_eq!(position_text(&[2], Some(&said), Tongue::En), "Phase 2");
        assert_eq!(position_text(&[2], Some(&said), Tongue::ZhHans), "第二阶段");
        // Only another language written: that one, the console's one fallback.
        let french = text(&[("fr", "Niveau 2")]);
        assert_eq!(position_text(&[0, 2], Some(&french), Tongue::En), "Niveau 2");
        assert_eq!(position_text(&[1, 2], None, Tongue::En), "1·2");
        assert_eq!(position_text(&[3], None, Tongue::ZhHans), "3");
    }

    #[test]
    fn an_entry_has_room_below_its_bound_and_the_applications_128() {
        assert_eq!(room(true, true, false, 2, Some(3), 10), Room::Open);
        assert_eq!(room(true, true, false, 3, Some(3), 10), Room::EntryFull);
        assert_eq!(room(true, true, false, 2, None, 10), Room::EntryFull);
        assert_eq!(room(true, true, false, 2, Some(3), APPLICATION_RECORDS), Room::AllFull);
        assert_eq!(room(true, true, false, 2, Some(3), APPLICATION_RECORDS - 1), Room::Open);
        assert_eq!(room(false, true, false, 0, Some(3), 0), Room::Closed);
        assert_eq!(room(true, false, false, 0, Some(3), 0), Room::Closed);
        assert_eq!(room(true, true, true, 0, Some(3), 0), Room::Closed);
    }

    #[test]
    fn a_refusals_pointer_names_the_record_sent_at_its_place() {
        let sent = r#"[{"key":"hero_a","to":{"phase":[2]}},{"key":"hero_b","to":{"level":[9]}}]"#;
        assert_eq!(pointed_record(sent, "/1/to/level"), Some("hero_b".to_owned()));
        assert_eq!(pointed_record(sent, "/0/key"), Some("hero_a".to_owned()));
        assert_eq!(pointed_record(sent, "/0"), Some("hero_a".to_owned()));
        assert_eq!(pointed_record(sent, "/2/key"), None);
        assert_eq!(pointed_record(sent, ""), None);
        assert_eq!(pointed_record(sent, "/x/key"), None);
        assert_eq!(pointed_record("{}", "/0"), None);
    }

    #[test]
    fn the_keys_of_the_line_and_of_its_records_are_told_apart() {
        assert_eq!(records_key("raise"), "records:raise");
        assert_eq!(record_key("raise", "hero:a"), "record:raise:hero:a");
        assert_ne!(records_key("raise"), record_key("raise", ""));
    }

    #[test]
    fn records_are_shown_under_their_entry_with_the_runtimes_lanes_in_its_order() {
        let read = loaded(
            Some(GoalPageRecordsState::Read),
            vec![
                entry("raise", Some("gold"), true, 2, 3),
                json!({
                    "row": "record",
                    "entry": "raise",
                    "key": "hero_a",
                    "key_name": {"en": "First hero", "zh-Hans": "一号"},
                    "to": {"phase": [2], "mastery": {"1": [2]}},
                    "set": set(),
                    "applied": true,
                    "held": {"state": "held", "fact_key": "list.heroes"},
                    "lanes": [
                        {
                            "column": "phase",
                            "column_name": {"en": "Phase"},
                            "source": "class",
                            "target": {"index": 2, "position": [2], "said": {"en": "Phase 2"}},
                            "current": {"index": 0, "position": [0]},
                        },
                        {
                            "column": "skill",
                            "source": "own",
                            "raised_to": {"index": 3, "position": [4]},
                            "unknown": {
                                "code": "goal_records_progress_unknown",
                                "fact_key": "list.skills",
                                "unknown_reason": "fact_expired",
                            },
                        },
                        {
                            "column": "mastery",
                            "sub": "1",
                            "column_name": {"en": "Mastery"},
                            "sub_name": {"en": "First mastery"},
                            "source": "own",
                            "target": {"index": 2, "position": [2]},
                            "unknown": {"code": "goal_records_row_missing", "fact_key": "list.m"},
                            "conditions": [
                                {"condition": "side_quest", "name": {"en": "The side quest"}},
                            ],
                        },
                    ],
                }),
                json!({
                    "row": "record",
                    "entry": "raise",
                    "key": "hero_b",
                    "to": {"phase": [9]},
                    "set": set(),
                    "applied": false,
                    "problem": "out_of_range",
                    "lanes": [],
                }),
                json!({
                    "row": "entry",
                    "name": "old_raise",
                    "declared": false,
                    "applies": false,
                    "problem": "name_unknown",
                    "records_total": 1,
                }),
                json!({
                    "row": "record",
                    "entry": "old_raise",
                    "key": "hero_c",
                    "key_name": {"en": "Third hero"},
                    "to": {"phase": [1]},
                    "set": set(),
                    "applied": false,
                    "problem": "name_unknown",
                    "held": {"state": "unknown", "unknown_reason": "fact_missing"},
                    "lanes": [],
                    "texts_left_out": true,
                }),
            ],
        );
        let shown = shown(&read, Tongue::En);
        assert!(!shown.unreadable);
        assert_eq!(shown.loose, 0);
        assert_eq!(shown.declared.len(), 1);
        let block = &shown.declared[0];
        assert_eq!(block.after.as_deref(), Some("gold"));
        assert_eq!(block.line.title.as_deref(), Some("Raise"));
        assert_eq!(block.line.help.as_deref(), Some("Whom to raise"));
        assert_eq!((block.line.total, block.line.max), (2, Some(3)));
        assert_eq!(block.line.table.as_deref(), Some("heroes"));
        // Three records over the application, two of at most three in the entry.
        assert_eq!(block.line.room, Room::Open);
        // Its second record not applied: no set of the array passes, so its clear is offered.
        assert_eq!(block.line.unapplied, 1);
        assert!(block.line.clearable() && block.line.stuck());
        assert_eq!(
            block.line.stored,
            vec![
                stored("hero_a", json!({"phase": [2], "mastery": {"1": [2]}})),
                stored("hero_b", json!({"phase": [9]})),
            ]
        );
        let first = &block.records[0];
        assert_eq!(first.name.as_deref(), Some("First hero"));
        assert!(first.applied && first.changeable);
        assert_eq!(first.held, Some(KeyHeld::Held));
        let columns: Vec<&str> = first.lanes.iter().map(|lane| lane.column.as_str()).collect();
        assert_eq!(columns, vec!["Phase", "skill", "Mastery"]);
        assert_eq!(first.lanes[0].target.as_deref(), Some("Phase 2"));
        assert_eq!(first.lanes[0].current.as_deref(), Some("0"));
        assert_eq!(first.lanes[1].target, None);
        assert_eq!(first.lanes[1].raised_to.as_deref(), Some("4"));
        assert_eq!(
            first.lanes[1].unknown,
            Some(LaneUnknown::Progress(Some(ListUnknown::Expired)))
        );
        assert_eq!(first.lanes[2].sub.as_deref(), Some("First mastery"));
        assert_eq!(first.lanes[2].unknown, Some(LaneUnknown::RowMissing));
        assert_eq!(first.lanes[2].conditions, vec!["The side quest".to_owned()]);
        let second = &block.records[1];
        assert_eq!(second.name, None);
        assert!(!second.applied);
        assert_eq!(second.problem, Some(WriteProblem::OutOfRange));
        // The undeclared group: its name only, its records ids only, nothing changed here.
        assert_eq!(shown.undeclared.len(), 1);
        let gone = &shown.undeclared[0];
        assert!(gone.line.clearable());
        assert_eq!(gone.line.room, Room::Closed);
        let third = &gone.records[0];
        assert!(third.ids_only && !third.changeable);
        assert_eq!(third.name, None);
        assert_eq!(third.held, Some(KeyHeld::Unknown(Some(ListUnknown::Missing))));
    }

    #[test]
    fn an_unreadable_record_closes_every_entry_and_offers_each_declared_ones_clear() {
        let read = loaded(
            Some(GoalPageRecordsState::Unreadable),
            vec![entry("raise", None, true, 0, 3), entry("other", Some("raise"), false, 0, 3)],
        );
        let shown = shown(&read, Tongue::En);
        assert!(shown.unreadable);
        for block in &shown.declared {
            assert_eq!(block.line.room, Room::Closed, "{}", block.line.name);
            assert!(block.line.clearable(), "{}", block.line.name);
        }
        // Readable, a declared entry has no clear of its own: removing its last record empties it.
        let read = Some(GoalPageRecordsState::Read);
        let readable = loaded(read, vec![entry("raise", None, true, 0, 3)]);
        let shown = super::shown(&readable, Tongue::En);
        assert!(!shown.declared[0].line.clearable());
        // Not applied: no room, said apart.
        let closed = loaded(read, vec![entry("raise", None, false, 0, 3)]);
        assert_eq!(super::shown(&closed, Tongue::En).declared[0].line.room, Room::Closed);
    }

    #[test]
    fn the_application_bound_counts_every_entrys_records() {
        let read = loaded(
            Some(GoalPageRecordsState::Read),
            vec![entry("raise", None, true, 100, 128), entry("more", Some("raise"), true, 28, 128)],
        );
        // The records rows themselves are not needed for the count: `records_total` is.
        let shown = shown(&read, Tongue::En);
        assert_eq!(shown.declared[0].line.room, Room::AllFull);
        assert_eq!(shown.declared[1].line.room, Room::AllFull);
    }

    fn options_rows() -> Vec<GoalPageRow> {
        [
            json!({
                "row": "column",
                "column": "phase",
                "name": {"en": "Phase", "zh-Hans": "阶段"},
                "per": "class",
                "requires": [],
            }),
            json!({
                "row": "column",
                "column": "mastery",
                "per": "sub",
                "subs": [{"sub": "1", "name": {"en": "First mastery"}}, {"sub": "2"}],
                "requires": [
                    {"column": "phase", "at_least": [2], "at_least_said": {"en": "Phase 2"}},
                    {"column": "skill", "at_least": [4], "from": [1]},
                    {"condition": "side_quest", "name": {"en": "The side quest"}},
                ],
            }),
            json!({"row": "class", "class": "rank_6", "name": {"en": "Class six"}}),
            json!({"row": "class", "class": "rank_5"}),
            json!({
                "row": "key",
                "key": "hero_a",
                "name": {"en": "First hero", "zh-Hans": "一号"},
                "class": "rank_6",
                "held": {"state": "held"},
                "lanes": [
                    {
                        "column": "phase",
                        "source": "class",
                        "positions": 3,
                        "current": {"index": 1, "position": [1]},
                    },
                    {"column": "mastery", "sub": "1", "source": "own", "positions": 3},
                    {"column": "mastery", "sub": "2", "source": "own", "positions": 2,
                     "unknown": {"code": "goal_records_position_unknown"}},
                ],
            }),
            json!({
                "row": "key",
                "key": "hero_b",
                "class": "rank_5",
                "held": {"state": "not_held", "fact_key": "list.heroes"},
                "lanes": [{"column": "phase", "source": "class", "positions": 2}],
            }),
            json!({
                "row": "key",
                "key": "hero_c",
                "name": {"en": "Third hero"},
                "class": "rank_6",
                "held": {"state": "unknown", "unknown_reason": "fact_low_confidence"},
                "lanes": [],
            }),
        ]
        .into_iter()
        .map(row)
        .collect()
    }

    #[test]
    fn a_tables_options_are_its_columns_and_keys_with_their_names_and_ladders() {
        let table = table_options(&options_rows(), "heroes", Tongue::En);
        assert_eq!(table.columns.len(), 2);
        let mastery = table.column("mastery").expect("a column");
        assert_eq!(mastery.name, "mastery");
        assert_eq!(
            mastery.subs,
            vec![("1".to_owned(), "First mastery".to_owned()), ("2".to_owned(), "2".to_owned())]
        );
        assert_eq!(
            mastery.requires,
            vec![
                Requirement::Column {
                    column: "Phase".to_owned(),
                    at_least: "Phase 2".to_owned(),
                    from: None,
                },
                Requirement::Column {
                    column: "skill".to_owned(),
                    at_least: "4".to_owned(),
                    from: Some("1".to_owned()),
                },
                Requirement::Condition("The side quest".to_owned()),
            ]
        );
        let hero = table.key("hero_a").expect("a key");
        assert_eq!(hero.name.as_deref(), Some("First hero"));
        assert_eq!(hero.class, "Class six");
        assert_eq!(hero.lanes[0].column_name, "Phase");
        // Its position now with its numbers, which no positions read say yet.
        assert_eq!(
            hero.lanes[0].current,
            Some(CurrentPosition { index: 1, position: vec![1] })
        );
        assert_eq!(hero.lanes[0].current_index(), Some(1));
        assert_eq!(hero.lanes[1].current, None);
        // A class's ladder for a column of its class, the key's own for the others.
        assert_eq!(
            hero.lanes[0].ladder.of,
            LadderOf::Class { class: "rank_6".to_owned(), column: "phase".to_owned() }
        );
        assert_eq!(
            hero.lanes[1].ladder.of,
            LadderOf::Key {
                key: "hero_a".to_owned(),
                column: "mastery".to_owned(),
                sub: Some("1".to_owned()),
            }
        );
        assert_eq!(hero.lanes[1].sub_name.as_deref(), Some("First mastery"));
        assert_eq!(hero.lanes[2].unknown, Some(LaneUnknown::PositionUnknown));
        assert_eq!(hero.lanes[0].ladder.table, "heroes");
        let other = table.key("hero_b").expect("a key");
        assert_eq!(other.class, "rank_5");
        assert_eq!(other.held, KeyHeld::NotHeld);
        // The same column of two keys of one class is one ladder.
        assert_eq!(other.lanes[0].ladder.of, LadderOf::Class {
            class: "rank_5".to_owned(),
            column: "phase".to_owned(),
        });
    }

    #[test]
    fn keys_are_found_by_any_name_or_id_and_held_ones_only_by_default() {
        let table = table_options(&options_rows(), "heroes", Tongue::En);
        assert_eq!(key_matches(&table.keys, "", false), (vec![0], 0));
        assert_eq!(key_matches(&table.keys, "", true), (vec![0, 1, 2], 0));
        // A name in another language than the one shown, and an id.
        assert_eq!(key_matches(&table.keys, " 一号 ", false), (vec![0], 0));
        assert_eq!(key_matches(&table.keys, "HERO_B", true), (vec![1], 0));
        assert_eq!(key_matches(&table.keys, "hero_b", false), (Vec::new(), 0));
        assert_eq!(key_matches(&table.keys, "third", true), (vec![2], 0));
        // At most so many, and how many more.
        let many: Vec<_> = (0..KEYS_SHOWN + 5).map(|_| table.keys[0].clone()).collect();
        let (found, more) = key_matches(&many, "", false);
        assert_eq!((found.len(), more), (KEYS_SHOWN, 5));
    }

    #[test]
    fn an_answer_under_other_tables_moves_the_picker_a_bounded_number_of_times() {
        let (old, new) = (Some("sha256:old"), Some("sha256:new"));
        assert_eq!(pick_tables(old, old, 0), PickTables::Same);
        // The same tables are kept as theirs however often the tables moved before.
        assert_eq!(pick_tables(new, new, PICK_MOVES), PickTables::Same);
        assert_eq!(pick_tables(old, new, 0), PickTables::Moved);
        assert_eq!(pick_tables(old, new, PICK_MOVES - 1), PickTables::Moved);
        assert_eq!(pick_tables(old, new, PICK_MOVES), PickTables::GiveUp);
        // Tables that no longer, or newly, answer an sha256 moved too.
        assert_eq!(pick_tables(old, None, 0), PickTables::Moved);
        assert_eq!(pick_tables(None, new, 0), PickTables::Moved);
        assert_eq!(pick_tables(None, None, 0), PickTables::Same);
    }

    #[test]
    fn a_declared_entry_offers_its_clear_once_no_set_of_its_array_can_pass() {
        // Undeclared, or the stored record unreadable: always.
        assert!(clear_offered(false, false, 1, None, 0));
        assert!(clear_offered(true, true, 0, Some(3), 0));
        // Declared and readable: only when a record does not apply or there are too many.
        assert!(!clear_offered(true, false, 3, Some(3), 0));
        assert!(!clear_offered(true, false, 0, Some(3), 0));
        assert!(clear_offered(true, false, 2, Some(3), 1));
        assert!(clear_offered(true, false, 4, Some(3), 0));
        // Of the page: two records whose keys the table no longer holds, and an entry whose
        // `max_records` dropped below what it holds.
        let record = |entry: &str, key: &str, applied: bool| {
            let mut row = json!({
                "row": "record",
                "entry": entry,
                "key": key,
                "to": {"phase": [1]},
                "set": set(),
                "applied": applied,
                "lanes": [],
            });
            if !applied {
                row["problem"] = json!("not_an_option");
            }
            row
        };
        let read = loaded(
            Some(GoalPageRecordsState::Read),
            vec![
                entry("raise", None, true, 2, 3),
                record("raise", "hero_a", false),
                record("raise", "hero_b", false),
                entry("more", Some("raise"), true, 3, 2),
                record("more", "hero_c", true),
                record("more", "hero_d", true),
                record("more", "hero_e", true),
                entry("fine", Some("more"), true, 1, 3),
                record("fine", "hero_f", true),
            ],
        );
        let shown = shown(&read, Tongue::En);
        let line = |at: usize| &shown.declared[at].line;
        assert_eq!((line(0).unapplied, line(0).stuck()), (2, true));
        assert_eq!((line(1).unapplied, line(1).stuck()), (0, true));
        assert_eq!(line(1).room, Room::EntryFull);
        assert!(!line(2).clearable() && !line(2).stuck());
    }

    #[test]
    fn a_position_now_is_said_by_its_ladder_once_read_else_by_its_numbers() {
        let now = CurrentPosition { index: 1, position: vec![1, 1] };
        // Not read yet, or not among those read: its numbers, never its index.
        assert_eq!(current_text(&now, None, Tongue::En), "1·1");
        let said = |index: u16, position: Vec<i64>, text: &str| PositionOption {
            index,
            position,
            text: text.to_owned(),
        };
        let other = [said(0, vec![0, 1], "Phase 0")];
        assert_eq!(current_text(&now, Some(&other[..]), Tongue::En), "1·1");
        let read = [said(0, vec![0, 1], "Phase 0"), said(1, vec![1, 1], "Phase 1")];
        assert_eq!(current_text(&now, Some(&read[..]), Tongue::En), "Phase 1");
    }

    fn numbers(
        needed: u64,
        stock: u64,
        held: u64,
        to_characters: u64,
        gap: u64,
    ) -> super::NeedNumbers {
        super::NeedNumbers {
            needed,
            stock,
            held: Some(held),
            to_characters: Some(to_characters),
            gap: Some(gap),
            pending: None,
        }
    }

    /// #524 509j, the coordinator's example: the characters need 30, the stock 200, 50 held. The
    /// characters take their 30 first, so the stock has 20 and lacks 180 of both layers: green
    /// 50, orange 0, blue 180; the goal view alone would say 150.
    #[test]
    fn a_needs_row_gives_three_parts_by_two_subtractions() {
        let bar = super::GoalBar::of_needs(&numbers(30, 200, 50, 30, 180)).expect("a bar");
        assert_eq!((bar.held, bar.characters, bar.stock, bar.gap), (50, 0, 180, 180));
        // Held 10 of a need of 30: 20 more for the characters, 200 for the stock.
        let short = super::GoalBar::of_needs(&numbers(30, 200, 10, 10, 220)).expect("a bar");
        assert_eq!((short.held, short.characters, short.stock), (10, 20, 200));
        let (green, orange, blue) = short.shares();
        assert!((green - 10.0 / 230.0).abs() < 1e-6);
        assert!((orange - 20.0 / 230.0).abs() < 1e-6);
        assert!((blue - 200.0 / 230.0).abs() < 1e-6);
    }

    #[test]
    fn a_needs_row_without_the_holding_or_that_does_not_subtract_gives_no_bar() {
        use super::{NeedPending, NoNeedsBar};
        use crate::workbench::goals::Pending;
        // Pending: the row has none of the three numbers, and says why.
        let why = Some(NeedPending::Reading(Pending::Expired));
        let pending = super::NeedNumbers {
            held: None,
            to_characters: None,
            gap: None,
            pending: why,
            ..numbers(30, 200, 0, 0, 0)
        };
        assert_eq!(super::GoalBar::of_needs(&pending), Err(NoNeedsBar::NotHeld(why)));
        // A gap smaller than what the characters still need: blue below 0, said as it is.
        let blue_below = numbers(30, 200, 10, 10, 5);
        let said = NoNeedsBar::Unsubtracted { held: 10, gap: 5 };
        assert_eq!(super::GoalBar::of_needs(&blue_below), Err(said));
        // More of the holding to the characters than they need: orange below 0.
        let orange_below = numbers(30, 200, 50, 40, 180);
        let said = NoNeedsBar::Unsubtracted { held: 50, gap: 180 };
        assert_eq!(super::GoalBar::of_needs(&orange_below), Err(said));
    }

    /// The `set` row and each pool row's kind and pending reason, as the page gives them.
    #[test]
    fn a_needs_read_keeps_its_set_and_each_pool_by_its_id() {
        use super::{needs_of, NeedKind, NeedPending, NeedsSet};
        use actingcommand_contract::{GoalNeedGoal, GoalNeedKind, GoalNeedPending};
        let set = GoalPageRow::Set {
            evaluated_at_unix_ms: 1_700_000_000_000,
            identity: "set".to_owned(),
            tables_sha256: None,
            records_set_at_unix_ms: 1_699_999_000_000,
            fresh_until_unix_ms: None,
            current: false,
            // Runtime 36e96c4a (`runtime-client` 41, contract `runtime/goals.rs:995-996`): only a
            // page asked `with_book` carries it; this one was not.
            booked_pools: None,
        };
        let pool = |pool_id: &str, kind: GoalNeedKind, goal: Option<GoalNeedGoal>| {
            GoalPageRow::Pool {
                pool_id: pool_id.to_owned(),
                item: None,
                kind,
                need: 30,
                made: None,
                goal,
                lifted: Vec::new(),
                lifted_total: 0,
            }
        };
        let waiting = GoalNeedGoal {
            needed: 30,
            made: None,
            stock: 200,
            held: None,
            to_characters: None,
            gap: None,
            pending: Some(GoalNeedPending::Unresolved),
        };
        let rows = [
            set,
            pool("gold", GoalNeedKind::Unsplit, None),
            pool("gems", GoalNeedKind::Lands, Some(waiting)),
        ];
        let read = needs_of(None, &rows, &[Some(1_700_000_000_000); 3]);
        let evaluated = Some(NeedsSet { evaluated_at_ms: 1_700_000_000_000, current: false });
        assert_eq!(read.set, evaluated);
        assert!(!read.not_evaluated);
        let gold = &read.pools["gold"];
        assert_eq!((gold.kind, gold.need, gold.goal), (NeedKind::Unsplit, 30, None));
        let gems = read.pools["gems"].goal.expect("a goal");
        assert_eq!(gems.pending, Some(NeedPending::Unresolved));
        // #524 509k: in the order the part gives them, not by id.
        assert_eq!(read.order, vec!["gold".to_owned(), "gems".to_owned()]);
        // A page not asked for the book names no booked holding.
        assert!(read.pools.values().all(|pool| !pool.booked));
    }

    /// Workflow #522 BOOK-B5-3: a page of `needs`, its rows as the wire carries them: the `set` row,
    /// with `booked_pools` when given (a page asked for the book), then three pool rows, two with
    /// a goal and its holding and one without.
    fn booked_rows(booked: Option<Value>) -> Vec<GoalPageRow> {
        let mut set = json!({
            "row": "set",
            "evaluated_at_unix_ms": 1_700_000_000_000_u64,
            "identity": "set",
            "records_set_at_unix_ms": 1_699_999_000_000_u64,
            "current": true,
        });
        if let Some(booked) = booked {
            set["booked_pools"] = booked;
        }
        let goal = json!({"needed": 30, "stock": 200, "held": 90, "to_characters": 30, "gap": 140});
        let pool = |pool_id: &str, goal: Option<&Value>| {
            let mut value = json!({
                "row": "pool",
                "pool_id": pool_id,
                "kind": "lands",
                "need": 30,
                "lifted": [],
                "lifted_total": 0,
            });
            if let Some(goal) = goal {
                value["goal"] = goal.clone();
            }
            row(value)
        };
        vec![
            row(set),
            pool("pool.coin", Some(&goal)),
            pool("pool.gem", Some(&goal)),
            // A pool only its recipe reads: named for the holding behind its need, no goal on it.
            pool("pool.dust", None),
        ]
    }

    /// Workflow #522 BOOK-B5-3: the pools the `set` row names in `booked_pools` are booked, a goal
    /// on them or not; any other pool is not, and a list that names none books none.
    #[test]
    fn a_needs_page_asked_for_the_book_says_which_holdings_were_booked() {
        use super::needs_of;
        let at = Some(1_700_000_000_000_u64);
        let rows = booked_rows(Some(json!(["pool.coin", "pool.dust"])));
        let read = needs_of(None, &rows, &[at; 4]);
        let booked = |id: &str| read.pools[id].booked;
        assert!(booked("pool.coin"));
        assert!(!booked("pool.gem"));
        assert!(booked("pool.dust"));
        assert_eq!(read.pools["pool.coin"].goal.and_then(|goal| goal.held), Some(90));
        // An empty list: the evaluation took no holding from the book.
        let none = needs_of(None, &booked_rows(Some(json!([]))), &[at; 4]);
        assert!(none.pools.values().all(|pool| !pool.booked));
        // No list (a page not asked for it): nothing booked, the numbers as they are.
        let unasked = needs_of(None, &booked_rows(None), &[at; 4]);
        assert!(unasked.pools.values().all(|pool| !pool.booked));
        assert_eq!(unasked.pools, needs_of(None, &booked_rows(Some(json!([]))), &[at; 4]).pools);
    }

    /// Workflow #522 BOOK-B5-3: the list is the `set` row's own evaluation's, so a pool row of a
    /// later page answered from another evaluation is not booked by it, named or not (Runtime
    /// 36e96c4a `contracts/runtime-interface.md:1055-1056`).
    #[test]
    fn a_booked_list_says_nothing_of_a_page_of_another_evaluation() {
        use super::needs_of;
        let (first, later) = (Some(1_700_000_000_000_u64), Some(1_700_000_060_000_u64));
        let rows = booked_rows(Some(json!(["pool.coin", "pool.gem", "pool.dust"])));
        let read = needs_of(None, &rows, &[first, first, later, None]);
        assert!(read.pools["pool.coin"].booked);
        assert!(!read.pools["pool.gem"].booked);
        assert!(!read.pools["pool.dust"].booked);
    }

    /// Workflow #522 BOOK-B5-3: the book is asked of a Runtime whose manifest declares
    /// `runtime-client` 41 or later, not of one of 40 or of a manifest that does not read; judged
    /// once per owner epoch, the manifest read only then, and anew in another epoch.
    #[test]
    fn the_needs_ask_for_the_book_from_revision_41_once_per_epoch() {
        use super::{NeedsBook, NEEDS_BOOK_REVISION};
        assert_eq!(NEEDS_BOOK_REVISION, 41);
        let mut gate = NeedsBook::default();
        assert!(!gate.asks("epoch-a", || Ok(40)));
        // Kept for the epoch: the manifest is not read again.
        assert!(!gate.asks("epoch-a", || panic!("judged already")));
        assert!(gate.asks("epoch-b", || Ok(41)));
        assert!(gate.asks("epoch-b", || panic!("judged already")));
        assert!(gate.asks("epoch-c", || Ok(42)));
        assert!(!gate.asks("epoch-d", || Err("manifest unreadable".to_owned())));
    }

    /// Workflow #522 BOOK-B5-3: a Runtime that declares 41 and still says it has no such read on a
    /// page asked for the book falls back to the page without it, and is not asked again in its
    /// owner epoch; one started again is judged anew. A Runtime without the part, asked without the
    /// book, and any other answer stand as they came.
    #[test]
    fn a_needs_page_refused_for_the_book_falls_back_for_the_epoch() {
        use super::{needs_book_refused, Came, NeedsBook};
        let unsupported: Came<()> = Came::Unsupported("runtime_operation_unsupported");
        assert!(needs_book_refused(true, &unsupported));
        assert!(needs_book_refused(true, &Came::<()>::Unsupported("not_implemented")));
        assert!(!needs_book_refused(false, &unsupported));
        assert!(!needs_book_refused(true, &Came::Read(())));
        assert!(!needs_book_refused(true, &Came::<()>::NotInMemory));
        let failed = Came::<()>::Failed(super::stuck());
        assert!(!needs_book_refused(true, &failed));
        let mut gate = NeedsBook::default();
        assert!(gate.asks("epoch-a", || Ok(41)));
        gate.refused("epoch-a");
        assert!(!gate.asks("epoch-a", || panic!("judged already")));
        assert!(gate.asks("epoch-b", || Ok(41)));
    }

    /// #524 509k: a pool of `needs` is named by the item its row names, else by an item whose pool
    /// it is, in the page's language; never by its id.
    #[test]
    fn a_pool_of_the_needs_is_named_by_its_item() {
        use super::{ItemNamed, ItemsLoaded};
        let named = |zh: &str, pool: Option<&str>| ItemNamed {
            name: Some(vec![
                ("zh-Hans".to_owned(), zh.to_owned()),
                ("en".to_owned(), format!("{zh} (en)")),
            ]),
            pool: pool.map(str::to_owned),
        };
        let items = ItemsLoaded {
            items: [
                ("item.a".to_owned(), named("甲", Some("pool.a"))),
                ("item.b".to_owned(), named("乙", Some("pool.b"))),
                ("item.c".to_owned(), ItemNamed { name: None, pool: Some("pool.c".to_owned()) }),
            ]
            .into_iter()
            .collect(),
        };
        assert_eq!(items.name_of(Some("item.a"), "pool.x", Tongue::ZhHans).as_deref(), Some("甲"));
        assert_eq!(items.name_of(None, "pool.b", Tongue::ZhHans).as_deref(), Some("乙"));
        assert_eq!(items.name_of(None, "pool.b", Tongue::En).as_deref(), Some("乙 (en)"));
        assert_eq!(items.name_of(Some("item.c"), "pool.c", Tongue::ZhHans), None);
        assert_eq!(items.name_of(None, "pool.none", Tongue::ZhHans), None);
    }

    #[test]
    fn a_goal_view_bar_has_no_orange_and_an_empty_one_no_shares() {
        let bar = super::GoalBar::of_view(1200, 3800);
        assert_eq!((bar.held, bar.characters, bar.stock, bar.gap), (1200, 0, 3800, 3800));
        assert_eq!(super::GoalBar::of_view(-5, 0).shares(), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_line_badge_says_only_what_the_runtime_says() {
        use super::{LineBadge, LineJudged};
        let line = |pressed: Option<(Vec<String>, u32)>| LineJudged { at_least: 100, pressed };
        let two = line(Some((vec!["a".to_owned(), "b".to_owned()], 2)));
        assert_eq!(LineBadge::of(Some(0), &two), LineBadge::OnLine);
        assert_eq!(LineBadge::of(Some(40), &two), LineBadge::BelowPressed(2));
        let none = line(Some((Vec::new(), 0)));
        assert_eq!(LineBadge::of(Some(40), &none), LineBadge::BelowNothingPressed);
        assert_eq!(LineBadge::of(Some(40), &line(None)), LineBadge::NotJudged);
        assert_eq!(LineBadge::of(None, &two), LineBadge::ReadingUnknown);
    }
}
