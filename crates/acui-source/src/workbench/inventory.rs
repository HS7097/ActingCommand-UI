// SPDX-License-Identifier: GPL-3.0-only
//! #524 509r2 (the owner's word of 12-12): an instance's resource readings under its live view,
//! and a device's, one tile for each of its applications. Only what the Runtime read, never a
//! number of the console's own.
//!
//! The names, the goals and which facts to read come from the account's `GoalPageView`
//! ([`super::goals::ResourceLine`]: its title, its goal, and `fact_key`, the instance fact the
//! pool's reading is published as), read seldom, as the coordinator ruled on 12-12: when the view
//! is shown, when another instance is picked, and at most once in ten minutes after. The amounts
//! between are the light read: the instance's facts of those keys' prefixes
//! (`RuntimeClient::instance_fact_snapshot_whole`), every 30 seconds while the live view shows, as
//! the coordinator ruled on 12-12: materials change over minutes ([`prefixes`], [`observed_of`]).
//!
//! A reading that cannot be had says so with the time of the last one ([`Amount::Unread`]); an
//! expired fact is said as expired, never as what holds now.
//!
//! #524 509v: ahead of those, the pools a person spends from, stamina and its like: the rows of
//! the application's `PoolView` (`runtime-client` 23) that regenerate, or whose capacity is read
//! from a fact ([`pool_rows`]), in the answer's order, as the Runtime read them at the request (a
//! regenerating pool's projected by its rule); the console reckons nothing on. Read with the light
//! read, on the same clock (the coordinator's ruling of 12-13: only the applications on screen;
//! 30 seconds by default, 10 at least since his floor of 01-02), and not again in an owner epoch
//! whose Runtime said it has no such read.
//!
//! Workflow #522 BOOK-B5-1: of a Runtime whose manifest declares `runtime-client` [`BOOK_REVISION`]
//! or later the `PoolView` also asks what the application's resource book makes the scheduler read
//! (`with_book`), and a pool's row says it beside the reading, which stays the reading
//! ([`booked`]; Runtime 17677bc6 `contracts/runtime-interface.md:1576-1621`).

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use acui_rows::code;
use acui_rows::outcome::Tongue;
use actingcommand_contract::{
    FactContent, FactRecord, FactValue, PoolBookState, PoolCapacitySource, PoolReadingPending,
    PoolViewRow,
};
/// Workflow #522 BOOK-B5-1: why the scheduler waits for a pool's reading because of the book, a
/// closed list the panel words each of.
pub use actingcommand_contract::PoolBookStop;
/// #524 509v: the application's pools as `PoolView` answers them, for the panel that holds them.
pub use actingcommand_contract::PoolView;
use actingcommand_runtime_client::RuntimeClient;

use super::goals::{
    in_language, GoalLine, GoalsAnswer, GoalsLoaded, Pending, Progress, Reading, ResourceLine,
};
use super::{pack, ReadLane};
use crate::{ClientFailure, NoConnection};

/// How many of an application's resources its tile shows before it is opened. The default of
/// `panel_tile_rows` of the settings file (`acui_model::tuning`), which the tile goes by.
pub const TILE_ROWS: usize = acui_model::tuning::DEFAULT.panel_tile_rows();

/// How long the names, goals and facts read from an account's `GoalView` stand before the panel
/// asks for them again: the coordinator's ruling of 12-12, at most once in ten minutes. The
/// settings file's `panel_names_every_seconds` may set it from 120 seconds up (the coordinator's
/// floor of 01-02, from the `GoalView` timed in production: 243-448 ms, up to 137 KB)
/// (`acui_model::tuning`, a floor).
pub const NAMES_EVERY: Duration = acui_model::tuning::DEFAULT.panel_names_every();

/// #524 509v: the least time between two `PoolView`s of this lane, whatever their applications:
/// each projects every application under the scheduler's locks, which the scheduler's tick and the
/// readings' publication wait on (the coordinator's ruling of 12-13). One application a tick, in
/// turn ([`pool_turn`]). The settings file's `panel_pool_tick_seconds` may set it from 10 seconds
/// up, the floor the coordinator set on 01-02 from the read timed in production (78-230 ms, up to
/// 30 KB; `acui_model::tuning`).
pub const POOL_TICK: Duration = acui_model::tuning::DEFAULT.panel_pool_tick();

/// Workflow #522 BOOK-B5-1: the first `runtime-client` revision whose `PoolView` takes
/// `with_book`. A Runtime that declares less cannot decode such a request and ends the connection,
/// which the client reports as `runtime_operation_unsupported` (Runtime 17677bc6
/// `contracts/runtime-interface.md:1630-1633`, `crates/actingcommand-contract/src/runtime.rs:229-232`,
/// `crates/runtime-client/src/client.rs:2171-2183`).
pub const BOOK_REVISION: u64 = 39;

/// #524 509v: which of `aliases`, in their order (the one in view first), the next `PoolView` is
/// of, given when each was last asked (`asked`) and when the last was, of any (`last`), as the
/// coordinator ruled on 12-13: the first never asked, at once, so an application shown anew shows
/// its pools (each at most once in the lane's life); else none within a [`POOL_TICK`] of the last,
/// whatever the page; else the one asked longest ago.
pub fn pool_turn(
    aliases: &[String],
    asked: &BTreeMap<String, Instant>,
    last: Option<Instant>,
    now: Instant,
) -> Option<usize> {
    if let Some(fresh) = aliases.iter().position(|alias| !asked.contains_key(alias)) {
        return Some(fresh);
    }
    if last.is_some_and(|last| now.saturating_duration_since(last) < acui_model::tuning::get().panel_pool_tick()) {
        return None;
    }
    aliases
        .iter()
        .enumerate()
        .min_by_key(|(_, alias)| asked.get(*alias).copied())
        .map(|(at, _)| at)
}

/// One account's resource readings, as one read of the panel's lane found them.
#[derive(Debug, Clone)]
pub struct PanelRead {
    pub alias: String,
    pub epoch: String,
    /// The account's goal page when this read asked for it anew: the panel's names and goals until
    /// the next. None when the one read before still stands.
    pub names: Option<GoalsAnswer>,
    /// The light read, by fact key: none when it was not made, the page naming no fact to read.
    pub observed: Option<BTreeMap<String, Observed>>,
    /// #524 509v: the application's pools; none when not asked, its Runtime having said in this
    /// owner epoch that it has no such read.
    pub pools: Option<PoolsAnswer>,
    /// When this read was made, in unix ms.
    pub at_ms: u64,
}

/// #524 509v: what a `PoolView` came to.
#[derive(Debug, Clone)]
pub enum PoolsAnswer {
    Read(Box<PoolView>),
    /// The Runtime has no such read (`runtime-client` below 23): the code that says so.
    Unsupported { code: &'static str },
    /// The read failed; the rest of the panel's read stands.
    Failed(ClientFailure),
}

/// What the panel's lane holds of an account's `GoalView` between two reads of it: which facts
/// it names, of which owner epoch, asked for under which `anew`, and when; and which of those
/// facts a light read found holding no number (a list's, which the page's own reading stands for),
/// not read again until the view is.
#[derive(Debug)]
pub(super) struct NamesHeld {
    epoch: String,
    anew: u64,
    at: Instant,
    keys: BTreeSet<String>,
    lists: BTreeSet<String>,
}

impl ReadLane {
    /// The resource readings of `alias` (#524 509r2): its `GoalView` first when the one held is of
    /// another owner epoch, of another `anew` (the event loop's count of the times the panel was
    /// shown anew or named other accounts), or [`NAMES_EVERY`] old; then, of the facts the view
    /// names, the records of each prefix ([`prefixes`]), each one `InstanceFactSnapshot`, read whole
    /// when a page is over one frame. Both wait on the Runtime's fact gate, so not on the lane of
    /// its lamp. A Runtime with no `GoalView` says so as the names, and nothing is read for it until
    /// the next of those.
    /// #524 509v: and its `PoolView` when `pools` (`Self::pools_now` names it this round).
    pub fn read_panel(
        &mut self,
        alias: &str,
        anew: u64,
        pools: bool,
    ) -> Result<PanelRead, ClientFailure> {
        self.asked_once_more(|lane| lane.ask_panel(alias, anew, pools))
    }

    /// #524 509v: which of `aliases`, the applications the panel reads this round with the one in
    /// view first, has its `PoolView` asked this round ([`pool_turn`]); none for each other.
    pub fn pools_now(&self, aliases: &[String]) -> Option<String> {
        pool_turn(aliases, &self.pools_asked, self.pools_last, Instant::now())
            .map(|at| aliases[at].clone())
    }

    fn ask_panel(&mut self, alias: &str, anew: u64, pools: bool) -> Result<PanelRead, NoConnection> {
        let client = self.connection()?;
        let epoch = code(&client.runtime_info().owner_epoch());
        let now = Instant::now();
        let stale = self.names.get(alias).is_none_or(|held| {
            held.epoch != epoch
                || held.anew != anew
                || now.duration_since(held.at) >= acui_model::tuning::get().panel_names_every()
        });
        let names = if stale {
            let (answer, keys) = match client.goal_view(alias) {
                Ok(view) => {
                    let loaded: GoalsLoaded = super::goals::loaded(view);
                    let keys = loaded.fact_keys();
                    (GoalsAnswer::Read(loaded), keys)
                }
                Err(error) => match pack::view_unsupported(&error) {
                    Some(code) => {
                        self.settled(error);
                        (GoalsAnswer::Unsupported { code }, BTreeSet::new())
                    }
                    None => return Err(NoConnection::Failed(self.settled(error))),
                },
            };
            let lists = BTreeSet::new();
            let held = NamesHeld { epoch: epoch.clone(), anew, at: now, keys, lists };
            self.names.insert(alias.to_owned(), held);
            Some(answer)
        } else {
            None
        };
        let keys: BTreeSet<String> = self
            .names
            .get(alias)
            .map(|held| held.keys.difference(&held.lists).cloned().collect())
            .unwrap_or_default();
        let observed = if keys.is_empty() {
            None
        } else {
            match self.ask_facts(&client, alias, &keys) {
                Ok(observed) => {
                    if let Some(held) = self.names.get_mut(alias) {
                        let lists = observed.iter().filter(|(_, seen)| seen.amount.is_none());
                        held.lists.extend(lists.map(|(key, _)| key.clone()));
                    }
                    Some(observed)
                }
                Err(failed) => {
                    // The names read with it never reach the event loop: read them again next.
                    if names.is_some() {
                        self.names.remove(alias);
                    }
                    return Err(failed);
                }
            }
        };
        // Last: a Runtime without the request ends the connection on it (`RuntimeClient::pool_view`).
        let pools = if pools { self.ask_pools(&client, alias, &epoch) } else { None };
        Ok(PanelRead { alias: alias.to_owned(), epoch, names, observed, pools, at_ms: now_ms() })
    }

    /// #524 509v: the `PoolView` of `alias`, but in an owner epoch whose Runtime said it has none;
    /// a failure is its answer, the rest of the read standing. Counted for the tick
    /// ([`pool_turn`]) whatever it came to. Workflow #522 BOOK-B5-1: with the book when the
    /// Runtime of `epoch` takes it ([`Self::asks_book`]).
    fn ask_pools(&mut self, client: &RuntimeClient, alias: &str, epoch: &str) -> Option<PoolsAnswer> {
        if self.pools_unsupported.as_deref() == Some(epoch) {
            return None;
        }
        let book = self.asks_book(epoch);
        let now = Instant::now();
        self.pools_asked.insert(alias.to_owned(), now);
        self.pools_last = Some(now);
        let read = if book { client.pool_view_with_book(alias) } else { client.pool_view(alias) };
        Some(match read {
            Ok(view) => PoolsAnswer::Read(Box::new(view)),
            Err(error) => match pack::view_unsupported(&error) {
                // A Runtime whose manifest declares the revision, and that still ends the
                // connection on the member: this read failed, and the book is not asked again in
                // its owner epoch; the next read asks the view of before.
                Some(_) if book => {
                    self.pools_book = Some((epoch.to_owned(), false));
                    PoolsAnswer::Failed(ClientFailure::from(self.settled(error)))
                }
                Some(code) => {
                    self.settled(error);
                    self.pools_unsupported = Some(epoch.to_owned());
                    PoolsAnswer::Unsupported { code }
                }
                None => PoolsAnswer::Failed(ClientFailure::from(self.settled(error))),
            },
        })
    }

    /// Workflow #522 BOOK-B5-1: whether the `PoolView`s of the Runtime of `epoch` ask for the book:
    /// judged at its first, by the manifest beside its programs (`runtime_client_revision`, its
    /// `runtime-client` [`BOOK_REVISION`] or later; a manifest that does not read is no), and kept
    /// for the epoch, so a Runtime started again, perhaps another build, is judged anew.
    fn asks_book(&mut self, epoch: &str) -> bool {
        if let Some((judged, asks)) = &self.pools_book {
            if judged == epoch {
                return *asks;
            }
        }
        let asks =
            crate::runtime_client_revision().is_ok_and(|revision| revision >= BOOK_REVISION);
        self.pools_book = Some((epoch.to_owned(), asks));
        asks
    }

    /// The readings of `keys` on `client`: the records of each of their prefixes.
    fn ask_facts(
        &mut self,
        client: &RuntimeClient,
        alias: &str,
        keys: &BTreeSet<String>,
    ) -> Result<BTreeMap<String, Observed>, NoConnection> {
        let mut records = Vec::new();
        for prefix in prefixes(keys.iter().map(String::as_str)) {
            match client.instance_fact_snapshot_whole(alias, Some(prefix.as_str())) {
                Ok(whole) => records.extend(whole.read.snapshot.records),
                Err(error) => return Err(NoConnection::Failed(self.settled(error))),
            }
        }
        Ok(observed_of(&records, keys, now_ms()))
    }
}

/// This computer's clock in unix ms: the Runtime is on the same one, by loopback.
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

/// One fact's reading, as the light read found it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Observed {
    /// None: the fact holds no whole number.
    pub amount: Option<i64>,
    pub at_ms: u64,
    /// Its expiry has passed.
    pub expired: bool,
}

/// The prefixes the light read asks for, one read each: each key's text up to and with its last
/// dot (`inventory.arknights.` for `inventory.arknights.lmd`), or the whole key when it has none;
/// so a read takes the keys of one family, and no list of another family under the same root
/// (`inventory.list.…`).
pub fn prefixes<'a>(keys: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    keys.into_iter()
        .map(|key| match key.rfind('.') {
            Some(at) => key[..=at].to_owned(),
            None => key.to_owned(),
        })
        .collect()
}

/// The readings of `keys` among `records`, as of `now_ms`: a record of another key is left out,
/// and so is a key no record names; of two records of one key (of two scopes), the newer.
pub fn observed_of(
    records: &[FactRecord],
    keys: &BTreeSet<String>,
    now_ms: u64,
) -> BTreeMap<String, Observed> {
    let mut observed: BTreeMap<String, Observed> = BTreeMap::new();
    for record in records.iter().filter(|record| keys.contains(&record.key)) {
        let amount = match &record.content {
            FactContent::Inline { value: FactValue::Integer(amount) } => Some(*amount),
            FactContent::Inline { .. } | FactContent::Artifact { .. } => None,
        };
        let expired = record.expires_at_unix_ms.is_some_and(|until| until <= now_ms);
        let this = Observed { amount, at_ms: record.observed_at_unix_ms, expired };
        let newer = observed.get(&record.key).is_none_or(|held| held.at_ms < this.at_ms);
        if newer {
            observed.insert(record.key.clone(), this);
        }
    }
    observed
}

/// What a row says of an amount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amount {
    /// As read, at `at_ms`.
    Read { amount: i64, at_ms: u64 },
    /// The fact's expiry has passed: the amount it held, and when it was read.
    Expired { amount: i64, at_ms: u64 },
    /// No usable reading, by the Goals page: why, as the page says it (none when it says none).
    /// No failure of a read here: what the Runtime holds says so (#524 509r2, the coordinator's
    /// ruling of 12-12: said in grey, apart from a read that failed).
    Pending(Option<Pending>),
    /// The newest read failed: the last reading's time, when there was one.
    Unread { last_ms: Option<u64> },
}

/// One resource's row: its title (its entry's name when it has none), its amount, and its goal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceRow {
    pub title: String,
    pub amount: Amount,
    /// The goal's `at_least`, when it has one that reads.
    pub goal: Option<u64>,
    /// #524 509v: the pool's id, as the game root's files write it, when the row names one.
    pub pool: Option<String>,
    /// #524 509v: a pool of the `PoolView` ([`pool_rows`]): its capacity, when it reads.
    pub capacity: Option<u64>,
    /// #524 509v: whether it is a pool of the `PoolView`, which goes ahead of the materials.
    pub standing: bool,
    /// #524 509v: its amount is the Runtime's projection of a regenerating pool's reading, by its
    /// rule, to the request, from the reading of its time: said so beside it.
    pub projected: bool,
    /// Workflow #522 BOOK-B5-1: what the scheduler reads of a pool's key in place of the reading,
    /// because of the application's resource book ([`booked`]); none where it reads the reading.
    pub book: Option<Booked>,
}

/// Workflow #522 BOOK-B5-1: what the application's resource book makes the scheduler read of a
/// pool's key, beside the reading it is not (Runtime 17677bc6 `contracts/runtime-interface.md`,
/// "The resource book", 1576-1621).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Booked {
    /// `in_force`: the scheduler reads the booked amount (`amount`, a pool that regenerates
    /// projected to the read, an estimate on the low side), not the reading; `unconfirmed_gain`:
    /// a gain booked and not yet shown by any page is in it, which the spending gates do not count
    /// on.
    InForce { amount: i64, unconfirmed_gain: bool },
    /// `stopped`: the scheduler takes the key as unknown and waits for its reading, for the reason
    /// the book says (`stopped_by`).
    Stopped(PoolBookStop),
}

/// Workflow #522 BOOK-B5-1: what `row`'s book makes the scheduler read, as the view gave it: none
/// without a book, the scheduler reading the key as the row's `current` says. A view not asked
/// for the book has none on any row, and one whose `book_in_use` is false has one only on a key
/// booked before the switch was turned off and not read since, `stopped` (`switched_off`, or its
/// row's own end; `runtime-interface.md:1606-1609`), which is said as any other. The client takes
/// only an answer whose books hold together (`PoolView::is_well_formed`, `client.rs:2200-2206`),
/// so a book in force has its amount and a stopped one its reason; one that had not is none here.
pub fn booked(row: &PoolViewRow) -> Option<Booked> {
    let book = row.book?;
    match (book.state, book.current, book.stopped_by) {
        (PoolBookState::InForce, Some(amount), None) => {
            Some(Booked::InForce { amount, unconfirmed_gain: book.unconfirmed_gain })
        }
        (PoolBookState::Stopped, None, Some(by)) => Some(Booked::Stopped(by)),
        (PoolBookState::InForce | PoolBookState::Stopped, _, _) => None,
    }
}

/// #524 509v: the rows of the pools a person spends from, of `view`, in its order: each that
/// regenerates, or whose capacity is read from a fact (the coordinator's rule of 12-13; no game's
/// keys are written here). A row's title is its name in `tongue` (else in another language, as the
/// Goals page picks it), else the valuation's name, else its id; with the ids of those shown by
/// their id, for the log. Its amount is the reading at the request, as the Runtime gave it, at the
/// time it was observed; else why there is none. Workflow #522 BOOK-B5-1: beside it, what the
/// book makes the scheduler read instead, when the view says so ([`booked`]).
pub fn pool_rows(view: &PoolView, tongue: Tongue) -> (Vec<ResourceRow>, Vec<String>) {
    let mut unnamed = Vec::new();
    let rows = view
        .pools
        .iter()
        .filter(|row| shown_pool(row))
        .map(|row| {
            let named = row
                .names
                .as_ref()
                .and_then(|names| in_language(&names.0, tongue))
                .or(row.valuation_name.as_deref())
                .filter(|name| !name.is_empty());
            if named.is_none() {
                unnamed.push(row.pool.clone());
            }
            ResourceRow {
                title: named.unwrap_or(row.pool.as_str()).to_owned(),
                amount: pool_amount(row, view.read_at_unix_ms),
                goal: None,
                pool: Some(row.pool.clone()),
                capacity: row.capacity.value,
                standing: true,
                projected: row.regenerating.is_some() && row.current.is_some(),
                book: booked(row),
            }
        })
        .collect();
    (rows, unnamed)
}

/// Whether the panel shows `row` ahead of the materials: it regenerates, or its capacity is a
/// fact's.
fn shown_pool(row: &PoolViewRow) -> bool {
    row.regenerating.is_some() || row.capacity.source == PoolCapacitySource::Fact
}

fn pool_amount(row: &PoolViewRow, read_at_ms: u64) -> Amount {
    match (row.current, row.pending) {
        (Some(amount), _) => {
            Amount::Read { amount, at_ms: row.observed_at_unix_ms.unwrap_or(read_at_ms) }
        }
        (None, pending) => Amount::Pending(pending.and_then(|why| match why {
            PoolReadingPending::Missing => Some(Pending::Missing),
            PoolReadingPending::Expired => Some(Pending::Expired),
            PoolReadingPending::LowConfidence => Some(Pending::LowConfidence),
            PoolReadingPending::InvalidValue => Some(Pending::InvalidValue),
            // Observed only through a task's outcome: no reading to wait for.
            PoolReadingPending::NotObservable => None,
        })),
    }
}

/// #524 509v: `pools` ahead of `materials`, a material of a pool among them left out (by its pool's
/// id), so no pool shows twice.
pub fn with_pools(pools: Vec<ResourceRow>, materials: Vec<ResourceRow>) -> Vec<ResourceRow> {
    let ids: BTreeSet<String> = pools.iter().filter_map(|row| row.pool.clone()).collect();
    let rest = materials
        .into_iter()
        .filter(|row| row.pool.as_ref().is_none_or(|pool| !ids.contains(pool)));
    pools.into_iter().chain(rest).collect()
}

/// The rows of an account's resource entries, in its page's order: each amount from `light`, the
/// newest light read, when it holds the entry's fact; else the page's own reading, which is the
/// older of the two; else none, with the last time either read it. An entry whose pool is not
/// targetable has no fact to read and is left out.
pub fn rows(lines: &[GoalLine], light: Option<&BTreeMap<String, Observed>>) -> Vec<ResourceRow> {
    lines
        .iter()
        .filter_map(|line| match line {
            GoalLine::Resource(line) => Some(line),
            _ => None,
        })
        .filter_map(|line| {
            let key = line.fact_key.as_deref()?;
            let observed = light.and_then(|light| light.get(key));
            Some(ResourceRow {
                title: line.title.clone().unwrap_or_else(|| line.name.clone()),
                amount: amount_of(line, observed),
                goal: line.goal.as_ref().and_then(|goal| goal.amount),
                pool: line.pool_id.clone(),
                capacity: None,
                standing: false,
                projected: false,
                book: None,
            })
        })
        .collect()
}

fn amount_of(line: &ResourceLine, observed: Option<&Observed>) -> Amount {
    let page = match line.reading {
        Some(Reading::Read { current, at_ms }) => Some((current, at_ms)),
        _ => None,
    };
    // Why the page has no reading: on its line, or on its goal's, which then holds the reason the
    // line leaves out (`super::goals::reading_beside`).
    let pending = match (line.reading, line.goal.as_ref().map(|goal| goal.progress)) {
        (Some(Reading::Pending(why)), _) => why,
        (_, Some(Progress::Awaiting(why))) => Some(why),
        _ => None,
    };
    match (observed, page) {
        (Some(Observed { amount: Some(amount), at_ms, expired: false }), _) => {
            Amount::Read { amount: *amount, at_ms: *at_ms }
        }
        (Some(Observed { amount: Some(amount), at_ms, expired: true }), _) => {
            Amount::Expired { amount: *amount, at_ms: *at_ms }
        }
        // The page read it, and the light read has nothing newer of it; or what the light read
        // found holds no number: a pool read from rows of a list is published under its list's
        // key (Runtime `crates/policy/src/resource_targets.rs` 970-974 at 7c24ffe8), whose amount
        // only the Runtime's own reading of the page gives, at its own time.
        (None | Some(Observed { amount: None, .. }), Some((amount, at_ms))) => {
            Amount::Read { amount, at_ms }
        }
        (None | Some(Observed { amount: None, .. }), None) => Amount::Pending(pending),
    }
}

/// `rows` as the newest read, which failed, leaves them: none of them was read now, each with the
/// time of the reading it showed, so an amount from before never stands for what holds now; nor
/// does what the book made the scheduler read then (Workflow #522 BOOK-B5-1), which is dropped.
pub fn unread_since(rows: Vec<ResourceRow>) -> Vec<ResourceRow> {
    rows.into_iter()
        .map(|row| {
            let last_ms = match row.amount {
                Amount::Read { at_ms, .. } | Amount::Expired { at_ms, .. } => Some(at_ms),
                Amount::Pending(_) => None,
                Amount::Unread { last_ms } => last_ms,
            };
            ResourceRow { amount: Amount::Unread { last_ms }, book: None, ..row }
        })
        .collect()
}

/// A tile's rows, at most [`TILE_ROWS`]: those that read, in the page's order, then, while there is
/// room, the others in the same order, so a tile says what it could not read rather than hide it.
/// #524 509v: the pools of the `PoolView` first, whatever they say, as the coordinator ruled.
pub fn tile_rows(rows: &[ResourceRow]) -> Vec<ResourceRow> {
    let read = |row: &&ResourceRow| matches!(row.amount, Amount::Read { .. });
    let materials = || rows.iter().filter(|row| !row.standing);
    rows.iter()
        .filter(|row| row.standing)
        .chain(materials().filter(read))
        .chain(materials().filter(|row| !read(row)))
        .take(acui_model::tuning::get().panel_tile_rows())
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbench::goals::{PoolState, Progress, Reading, StoredGoal};

    fn integer(value: i64) -> serde_json::Value {
        serde_json::json!({"type": "integer", "value": value})
    }

    fn record(
        key: &str,
        value: serde_json::Value,
        observed: u64,
        expires: Option<u64>,
    ) -> FactRecord {
        serde_json::from_value(serde_json::json!({
            "scope": {"kind": "instance", "instance_id": "alpha"},
            "key": key,
            "content": {"kind": "inline", "value": value},
            "observed_at_unix_ms": observed,
            "expires_at_unix_ms": expires,
            "confidence_milli": 1000,
            "source_detector": "detector",
            "source_snapshot_id": "snapshot",
            "schema_version": "1",
            "resource_bundle_hash": "hash",
            "invalidate_on": [],
        }))
        .expect("a fact record's form")
    }

    fn read(current: i64, at_ms: u64) -> Option<Reading> {
        Some(Reading::Read { current, at_ms })
    }

    fn line(
        name: &str,
        key: Option<&str>,
        reading: Option<Reading>,
        goal: Option<u64>,
    ) -> GoalLine {
        GoalLine::Resource(ResourceLine {
            name: name.to_owned(),
            title: Some(format!("{name} title")),
            pool: PoolState::Open,
            reading,
            fact_key: key.map(str::to_owned),
            pool_id: Some(format!("pool.{name}")),
            goal: goal.map(|amount| StoredGoal {
                amount: Some(amount),
                progress: Progress::NoCondition,
                until_ms: None,
                lapsed: false,
            }),
            set: None,
            elsewhere: None,
            same_name: None,
        })
    }

    #[test]
    fn the_light_read_asks_each_prefix_once() {
        let asked = prefixes([
            "inventory.arknights.lmd",
            "inventory.arknights.book1",
            "resource.arknights.daily_sanity",
            "resource.sanity",
            "inventory.list.depot",
            "bare",
        ]);
        let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
        assert_eq!(
            asked,
            ["bare", "inventory.arknights.", "inventory.list.", "resource.", "resource.arknights."]
        );
    }

    #[test]
    fn a_reading_is_the_record_of_its_key_and_an_expired_one_says_so() {
        let text = serde_json::json!({"type": "string", "value": "x"});
        let records = [
            record("inventory.a", integer(120), 1_000, Some(9_000)),
            record("inventory.b", integer(7), 2_000, Some(4_000)),
            record("inventory.c", text, 3_000, None),
            record("inventory.other", integer(1), 3_000, None),
            // An older record of the same key does not stand for the newer one.
            record("inventory.a", integer(90), 500, None),
        ];
        let keys: BTreeSet<String> =
            ["inventory.a", "inventory.b", "inventory.c"].map(str::to_owned).into_iter().collect();
        let observed = observed_of(&records, &keys, 5_000);
        let seen = |amount, at_ms, expired| Observed { amount, at_ms, expired };
        assert_eq!(observed.len(), 3);
        assert_eq!(observed["inventory.a"], seen(Some(120), 1_000, false));
        assert_eq!(observed["inventory.b"], seen(Some(7), 2_000, true));
        assert_eq!(observed["inventory.c"], seen(None, 3_000, false));
    }

    #[test]
    fn a_row_takes_the_newest_reading_and_never_an_old_one_as_new() {
        let lines = [
            GoalLine::Heading(Some("group".to_owned())),
            line("a", Some("inventory.a"), read(100, 1_000), Some(500)),
            line("b", Some("inventory.b"), read(9, 1_000), None),
            line("c", Some("inventory.c"), None, None),
            line("d", None, None, None),
            // Pools read from rows of one list: the list's fact holds no number, so the page's own
            // reading stands, at its own time; without one, nothing is read.
            line("e", Some("inventory.list.k"), read(3, 1_500), None),
            line("f", Some("inventory.list.k"), None, None),
        ];
        let seen = |amount, at_ms, expired| Observed { amount, at_ms, expired };
        let light = BTreeMap::from([
            ("inventory.a".to_owned(), seen(Some(120), 2_000, false)),
            ("inventory.b".to_owned(), seen(Some(8), 2_000, true)),
            ("inventory.list.k".to_owned(), seen(None, 2_500, false)),
        ]);
        let rows = rows(&lines, Some(&light));
        let said: Vec<(&str, Amount, Option<u64>)> =
            rows.iter().map(|row| (row.title.as_str(), row.amount, row.goal)).collect();
        assert_eq!(
            said,
            vec![
                ("a title", Amount::Read { amount: 120, at_ms: 2_000 }, Some(500)),
                ("b title", Amount::Expired { amount: 8, at_ms: 2_000 }, None),
                ("c title", Amount::Pending(None), None),
                ("e title", Amount::Read { amount: 3, at_ms: 1_500 }, None),
                ("f title", Amount::Pending(None), None),
            ]
        );
        // With no light read yet, the page's own reading stands.
        let page_only = super::rows(&lines, None);
        assert_eq!(page_only[0].amount, Amount::Read { amount: 100, at_ms: 1_000 });
    }

    #[test]
    fn a_row_never_read_says_why_as_the_page_does() {
        // On its line; or on its goal's, which then holds the reason the line leaves out.
        let pending = |why| Some(Reading::Pending(why));
        let missing = line("a", Some("inventory.a"), pending(Some(Pending::Missing)), None);
        let mut awaiting = line("b", Some("inventory.b"), None, Some(50));
        if let GoalLine::Resource(resource) = &mut awaiting {
            if let Some(goal) = resource.goal.as_mut() {
                goal.progress = Progress::Awaiting(Pending::Expired);
            }
        }
        let unstated = line("c", Some("inventory.c"), pending(None), None);
        let amounts: Vec<Amount> =
            rows(&[missing, awaiting, unstated], None).into_iter().map(|row| row.amount).collect();
        assert_eq!(
            amounts,
            [
                Amount::Pending(Some(Pending::Missing)),
                Amount::Pending(Some(Pending::Expired)),
                Amount::Pending(None),
            ]
        );
    }

    /// A material's row titled `title`.
    fn material(title: &str, amount: Amount) -> ResourceRow {
        ResourceRow {
            title: title.to_owned(),
            amount,
            goal: None,
            pool: Some(format!("pool.{title}")),
            capacity: None,
            standing: false,
            projected: false,
            book: None,
        }
    }

    /// A row of a `PoolView`, of `pool`: read `current` (else missing), its capacity a fact's or a
    /// constant, regenerating or not, with `names` and `valuation_name`.
    fn pool_row(
        pool: &str,
        current: Option<i64>,
        capacity_from_fact: bool,
        regenerating: bool,
        names: Option<serde_json::Value>,
        valuation_name: Option<&str>,
    ) -> serde_json::Value {
        let mut row = serde_json::json!({
            "pool": pool,
            "source": "fact",
            "fact_key": format!("inventory.{pool}"),
            "capacity": if capacity_from_fact {
                serde_json::json!({"source": "fact", "fact_key": format!("resource.{pool}.cap"), "value": 180})
            } else {
                serde_json::json!({"source": "constant", "value": 999_999})
            },
        });
        match current {
            Some(current) => {
                row["current"] = serde_json::json!(current);
                row["observed_at_unix_ms"] = serde_json::json!(1_000);
            }
            None => row["pending"] = serde_json::json!("missing"),
        }
        if regenerating {
            row["regenerating"] = serde_json::json!({"amount": 1, "per_ms": 360_000});
        }
        if let Some(names) = names {
            row["names"] = names;
        }
        if let Some(name) = valuation_name {
            row["valuation_name"] = serde_json::json!(name);
        }
        row
    }

    fn view(rows: Vec<serde_json::Value>) -> PoolView {
        let total = rows.len();
        serde_json::from_value(serde_json::json!({
            "instance_alias": "alpha",
            "read_at_unix_ms": 5_000,
            "as_of_ledger_position": 7,
            "catalog_hash": "hash",
            "pools": rows,
            "pools_total": total,
        }))
        .expect("a pool view's form")
    }

    /// Workflow #522 BOOK-B5-1: `view` of `rows` as an answer to a view that asked for the book,
    /// the switch on (`in_use`) or off. The client takes only one that holds together, as these do.
    fn view_with_book(rows: Vec<serde_json::Value>, in_use: bool) -> PoolView {
        let mut view = view(rows);
        view.book_in_use = Some(in_use);
        assert!(view.is_well_formed(), "{view:?}");
        view
    }

    /// A book in force at `amount`, with a gain not yet shown or without; one run booked on a
    /// reading of `900`, last set at `950`.
    fn in_force(amount: i64, unconfirmed_gain: bool) -> serde_json::Value {
        let mut book = serde_json::json!({
            "state": "in_force",
            "current": amount,
            "base_observed_at_unix_ms": 900,
            "as_of_unix_ms": 950,
            "runs": 1,
        });
        if unconfirmed_gain {
            book["unconfirmed_gain"] = serde_json::json!(true);
        }
        book
    }

    /// A book stopped by the word `by`; but for `book_unreadable`, on a reading of `900`.
    fn stopped(by: &str) -> serde_json::Value {
        let mut book = serde_json::json!({"state": "stopped", "as_of_unix_ms": 950, "stopped_by": by});
        if by != "book_unreadable" {
            book["base_observed_at_unix_ms"] = serde_json::json!(900);
            book["runs"] = serde_json::json!(2);
        }
        book
    }

    /// A regenerating pool `pool` read at `current`, with `book`.
    fn booked_row(pool: &str, current: i64, book: Option<serde_json::Value>) -> serde_json::Value {
        let mut row = pool_row(pool, Some(current), true, true, None, Some(pool));
        if let Some(book) = book {
            row["book"] = book;
        }
        row
    }

    #[test]
    fn the_book_is_said_beside_the_reading_which_stays_the_reading() {
        let view = view_with_book(
            vec![
                booked_row("a", 120, Some(in_force(90, false))),
                booked_row("b", 40, Some(in_force(55, true))),
                booked_row("c", 7, Some(stopped("outside_input"))),
                // In use and no book: the scheduler reads the key as `current` says.
                booked_row("d", 3, None),
            ],
            true,
        );
        let (rows, _) = pool_rows(&view, Tongue::En);
        let said: Vec<(&str, Amount, Option<Booked>)> =
            rows.iter().map(|row| (row.title.as_str(), row.amount, row.book)).collect();
        let read = |amount| Amount::Read { amount, at_ms: 1_000 };
        assert_eq!(
            said,
            vec![
                ("a", read(120), Some(Booked::InForce { amount: 90, unconfirmed_gain: false })),
                ("b", read(40), Some(Booked::InForce { amount: 55, unconfirmed_gain: true })),
                ("c", read(7), Some(Booked::Stopped(PoolBookStop::OutsideInput))),
                ("d", read(3), None),
            ]
        );
    }

    #[test]
    fn a_view_without_the_book_says_none_and_one_left_by_the_switch_is_said() {
        // Not asked (a Runtime of `runtime-client` 38 or lower): no row has a book.
        let (rows, _) = pool_rows(&view(vec![booked_row("a", 10, None)]), Tongue::En);
        assert_eq!(rows[0].book, None);
        // The switch just turned off: a key booked before waits for its reading until it is read.
        let view = view_with_book(
            vec![booked_row("a", 10, Some(stopped("switched_off"))), booked_row("b", 4, None)],
            false,
        );
        let books: Vec<Option<Booked>> =
            pool_rows(&view, Tongue::En).0.into_iter().map(|row| row.book).collect();
        assert_eq!(books, [Some(Booked::Stopped(PoolBookStop::SwitchedOff)), None]);
    }

    #[test]
    fn every_stop_of_the_closed_list_is_read_by_its_word() {
        let words = [
            ("run_unbooked", PoolBookStop::RunUnbooked),
            ("underflow", PoolBookStop::Underflow),
            ("max_runs", PoolBookStop::MaxRuns),
            ("takeover", PoolBookStop::Takeover),
            ("outside_input", PoolBookStop::OutsideInput),
            ("restart", PoolBookStop::Restart),
            ("turns_uncounted", PoolBookStop::TurnsUncounted),
            ("book_unwritten", PoolBookStop::BookUnwritten),
            ("book_unreadable", PoolBookStop::BookUnreadable),
            ("past_capacity", PoolBookStop::PastCapacity),
        ];
        for (word, stop) in words {
            let view = view_with_book(vec![booked_row("a", 10, Some(stopped(word)))], true);
            assert_eq!(booked(&view.pools[0]), Some(Booked::Stopped(stop)), "{word}");
        }
        // `switched_off` only with the switch off (above); a book that does not hold together,
        // which the client never hands on, is none.
        let mut view = view(vec![booked_row("a", 10, Some(in_force(5, false)))]);
        if let Some(book) = view.pools[0].book.as_mut() {
            book.current = None;
        }
        assert_eq!(booked(&view.pools[0]), None);
        assert_eq!(BOOK_REVISION, 39);
    }

    #[test]
    fn a_failed_read_drops_what_the_book_said() {
        let view = view_with_book(vec![booked_row("a", 10, Some(in_force(8, true)))], true);
        let (rows, _) = pool_rows(&view, Tongue::En);
        assert!(rows[0].book.is_some());
        let unread = unread_since(rows);
        assert_eq!(unread[0].amount, Amount::Unread { last_ms: Some(1_000) });
        assert_eq!(unread[0].book, None);
    }

    #[test]
    fn only_the_pools_that_regenerate_or_whose_capacity_is_a_facts_show_in_order() {
        let view = view(vec![
            pool_row("a", Some(10), false, true, None, Some("A")),
            pool_row("b", Some(20), false, false, None, Some("B")),
            pool_row("c", Some(30), true, false, None, Some("C")),
            pool_row("d", None, true, true, None, Some("D")),
        ]);
        let (rows, unnamed) = pool_rows(&view, Tongue::En);
        let said: Vec<(&str, Amount, Option<u64>, bool)> = rows
            .iter()
            .map(|row| (row.title.as_str(), row.amount, row.capacity, row.standing))
            .collect();
        assert_eq!(
            said,
            vec![
                // A constant capacity says nothing of it: its value is the catalog's.
                ("A", Amount::Read { amount: 10, at_ms: 1_000 }, Some(999_999), true),
                ("C", Amount::Read { amount: 30, at_ms: 1_000 }, Some(180), true),
                ("D", Amount::Pending(Some(Pending::Missing)), Some(180), true),
            ]
        );
        assert!(unnamed.is_empty());
    }

    #[test]
    fn a_pool_is_named_in_the_language_shown_else_by_its_valuation_else_by_its_id() {
        let names = serde_json::json!({"zh-Hans": "理智", "en": "Sanity"});
        let view = view(vec![
            pool_row("a", Some(1), false, true, Some(names.clone()), Some("valuation")),
            pool_row("b", Some(1), false, true, None, Some("valuation")),
            pool_row("c", Some(1), false, true, None, None),
            pool_row("d", Some(1), false, true, Some(serde_json::json!({"ja": "スタミナ"})), None),
        ]);
        let titles = |tongue| -> Vec<String> {
            pool_rows(&view, tongue).0.into_iter().map(|row| row.title).collect()
        };
        assert_eq!(titles(Tongue::ZhHans), ["理智", "valuation", "c", "スタミナ"]);
        assert_eq!(titles(Tongue::En), ["Sanity", "valuation", "c", "スタミナ"]);
        // Only the one shown by its id is told to the log, by its id.
        assert_eq!(pool_rows(&view, Tongue::En).1, ["c"]);
    }

    #[test]
    fn the_pools_go_ahead_and_a_material_of_one_of_them_is_left_out() {
        // The pool and the material name one id, as the game root's files write it.
        let view = view(vec![pool_row("pool.b", Some(5), true, true, None, Some("B"))]);
        let (pools, _) = pool_rows(&view, Tongue::En);
        let materials = vec![
            material("a", Amount::Read { amount: 1, at_ms: 1 }),
            material("b", Amount::Read { amount: 2, at_ms: 1 }),
            material("c", Amount::Read { amount: 3, at_ms: 1 }),
        ];
        let titles: Vec<String> =
            with_pools(pools, materials).into_iter().map(|row| row.title).collect();
        assert_eq!(titles, ["B", "a", "c"]);
    }

    #[test]
    fn one_application_s_pools_a_tick_in_turn_a_new_one_at_once() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let aliases: Vec<String> = ["a", "b", "c"].map(str::to_owned).into();
        // None asked yet: the first, the one in view.
        assert_eq!(pool_turn(&aliases, &BTreeMap::new(), None, at(0)), Some(0));
        // One never asked goes at once, within the tick too.
        let asked = BTreeMap::from([("a".to_owned(), at(0))]);
        assert_eq!(pool_turn(&aliases, &asked, Some(at(0)), at(1)), Some(1));
        // Each asked: nothing within the tick, then the one asked longest ago.
        let asked = BTreeMap::from([
            ("a".to_owned(), at(60)),
            ("b".to_owned(), at(30)),
            ("c".to_owned(), at(90)),
        ]);
        assert_eq!(pool_turn(&aliases, &asked, Some(at(90)), at(100)), None);
        assert_eq!(pool_turn(&aliases, &asked, Some(at(90)), at(120)), Some(1));
        assert_eq!(pool_turn(&[], &asked, None, at(120)), None);
    }

    #[test]
    fn a_reading_over_its_capacity_is_shown_as_read() {
        // The game holds more than its cap: neither cut to it nor taken for an error.
        let view = view(vec![pool_row("a", Some(300), true, true, None, Some("A"))]);
        let (rows, _) = pool_rows(&view, Tongue::En);
        assert_eq!(rows[0].amount, Amount::Read { amount: 300, at_ms: 1_000 });
        assert_eq!(rows[0].capacity, Some(180));
        // A regenerating pool's amount is the Runtime's projection, and says so.
        assert!(rows[0].projected);
    }

    #[test]
    fn a_tile_shows_its_pools_first_whatever_they_say() {
        let read = |amount| Amount::Read { amount, at_ms: 1 };
        let pool = |title: &str, amount| ResourceRow { standing: true, ..material(title, amount) };
        let rows = [
            pool("p", Amount::Pending(None)),
            material("a", Amount::Pending(None)),
            material("b", read(1)),
            material("c", read(2)),
        ];
        let titles: Vec<String> = tile_rows(&rows).into_iter().map(|row| row.title).collect();
        assert_eq!(titles, ["p", "b", "c"]);
    }

    #[test]
    fn a_failed_read_shows_no_amount_only_when_it_was_last_read() {
        let row = |amount| ResourceRow { goal: Some(5), ..material("a", amount) };
        let rows = vec![
            row(Amount::Read { amount: 7, at_ms: 1_000 }),
            row(Amount::Expired { amount: 3, at_ms: 900 }),
            row(Amount::Unread { last_ms: Some(800) }),
            row(Amount::Unread { last_ms: None }),
            // Never read: the failure is said on it now, with no time of a reading before.
            row(Amount::Pending(Some(Pending::Missing))),
        ];
        let amounts: Vec<Amount> = unread_since(rows).into_iter().map(|row| row.amount).collect();
        assert_eq!(
            amounts,
            [Some(1_000), Some(900), Some(800), None, None].map(|last_ms| Amount::Unread { last_ms })
        );
    }

    #[test]
    fn a_tile_shows_the_first_three_that_read() {
        let row = material;
        let read = |amount| Amount::Read { amount, at_ms: 1 };
        let unread = Amount::Unread { last_ms: None };
        let titles = |rows: &[ResourceRow]| -> Vec<String> {
            tile_rows(rows).into_iter().map(|row| row.title).collect()
        };
        let many =
            [row("a", unread), row("b", read(1)), row("c", read(2)), row("d", read(3)), row("e", read(4))];
        assert_eq!(titles(&many), ["b", "c", "d"]);
        // Fewer than three read: those, then the others in the page's order.
        let few = [row("a", unread), row("b", read(1)), row("c", unread), row("d", unread)];
        assert_eq!(titles(&few), ["b", "a", "c"]);
        // As many as there are, when that is all.
        assert_eq!(titles(&[row("a", read(1)), row("b", unread)]), ["a", "b"]);
        assert!(titles(&[]).is_empty());
    }
}
