// SPDX-License-Identifier: GPL-3.0-only
//! #524 509r2, the owner's word of 12-12: under the live view, the resource readings of the
//! application whose picture shows; or, on an instance's page (its row on the left rail picked),
//! one square tile for each application on it, each with its few first resources, which a click
//! opens whole. Only what the Runtime read; a reading the last read could not have says so with the
//! time of the one before, and is never shown as what holds now.
//!
//! #524 509v: ahead of the materials, the pools a person spends from, stamina and its like, of the
//! application's `PoolView` (`inventory::pool_rows`); none when its Runtime has no such read, which
//! the technical log hears once in an owner epoch. A pool shown only by its id is told to the log
//! too, by its id alone, once: never a reading. Workflow #522 BOOK-B5-1: of a Runtime of
//! `runtime-client` 39 or later, beside a pool's reading what the resource book makes the
//! scheduler read instead (`inventory::booked`); dropped with a read that failed.
//!
//! The panel's lane reads them (`read::Read::Panel`) while the live view shows, of the applications
//! [`super::model::Model::panel_wanted`] names; what it read of each is kept here by alias, and
//! dropped with an owner epoch that changed.

use std::collections::{BTreeMap, BTreeSet};

use acui_source::workbench::goals::GoalsAnswer;
use acui_source::workbench::inventory::{
    self, Observed, PanelRead, PoolView, PoolsAnswer, ResourceRow,
};
use acui_source::ClientFailure;

use crate::report;
use crate::strings::Language;

/// What the technical log's lines of the panel are under.
const LOG: &str = "acui-panel";

/// What the panel holds of each application it read, by alias.
#[derive(Debug, Default)]
pub struct Panel {
    held: BTreeMap<String, Held>,
    /// The owner epochs whose Runtime the log heard has no `PoolView`, and the pools it heard are
    /// shown by their id: each once.
    told_unsupported: BTreeSet<String>,
    told_unnamed: BTreeSet<String>,
}

/// What the panel's reads of one application came to.
#[derive(Debug, Default)]
struct Held {
    epoch: String,
    /// Its goal page, read seldom; none before the first read that answered.
    names: Option<GoalsAnswer>,
    /// The newest light read that answered.
    observed: Option<BTreeMap<String, Observed>>,
    /// #524 509v: its newest `PoolView` that answered; whether its Runtime has none; and why the
    /// newest one failed, while it did (the pools' rows then say they were not read).
    pools: Option<Box<PoolView>>,
    pools_unsupported: bool,
    pools_failed: Option<ClientFailure>,
    /// The newest read failed: why, in the client's words. Its rows say they were not read.
    failed: Option<ClientFailure>,
}

/// How one application's readings show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readings {
    /// Nothing landed yet.
    Reading,
    /// The Runtime has no `GoalView` to name its resources by, nor any pool to show.
    Unsupported,
    /// Its goal page lists no resource the Runtime reads, nor is there a pool to show.
    NoResource,
    /// The rows, its pools first, then the materials in its page's order; `failed`, why the newest
    /// read failed, when it did (each row then says it was not read).
    Rows { rows: Vec<ResourceRow>, failed: Option<ClientFailure> },
}

impl Panel {
    /// What one read of `alias` came to.
    pub fn landed(&mut self, alias: &str, read: Result<PanelRead, ClientFailure>) {
        let held = self.held.entry(alias.to_owned()).or_default();
        let read = match read {
            Ok(read) => read,
            Err(failure) => {
                held.failed = Some(failure);
                return;
            }
        };
        if held.epoch != read.epoch {
            *held = Held { epoch: read.epoch.clone(), ..Held::default() };
        }
        if let Some(names) = read.names {
            held.names = Some(names);
        }
        if let Some(observed) = read.observed {
            held.observed = Some(observed);
        }
        held.failed = None;
        match read.pools {
            Some(PoolsAnswer::Read(view)) => {
                // Which pools are shown by their id does not turn on the language.
                let (_, unnamed) = inventory::pool_rows(&view, Language::En.outcome_tongue());
                for pool in unnamed {
                    if self.told_unnamed.insert(pool.clone()) {
                        report::log_quiet(
                            LOG,
                            &format!("{alias}: the pool {pool} has no name, so it is shown by its id"),
                        );
                    }
                }
                held.pools = Some(view);
                held.pools_unsupported = false;
                held.pools_failed = None;
            }
            Some(PoolsAnswer::Unsupported { code }) => {
                held.pools = None;
                held.pools_unsupported = true;
                held.pools_failed = None;
                if self.told_unsupported.insert(read.epoch.clone()) {
                    report::log_quiet(
                        LOG,
                        &format!(
                            "the Runtime has no PoolView ({code}; runtime-client below 23): no \
                             pools show above the materials in this owner epoch"
                        ),
                    );
                }
            }
            Some(PoolsAnswer::Failed(failure)) => {
                report::log_quiet(
                    LOG,
                    &format!("{alias}: PoolView failed: {} ({})", failure.code, failure.operation),
                );
                held.pools_failed = Some(failure);
            }
            // Not asked: its Runtime said so before, in this owner epoch.
            None => {}
        }
    }

    /// How `alias`'s readings show, its resources named in `language`.
    pub fn readings(&self, alias: &str, language: Language) -> Readings {
        let Some(held) = self.held.get(alias) else {
            return Readings::Reading;
        };
        let tongue = language.outcome_tongue();
        // The pools, as the newest `PoolView` that answered gave them; not read now, after it
        // failed.
        let pools = match (&held.pools, held.pools_unsupported) {
            (Some(view), false) => {
                let (rows, _) = inventory::pool_rows(view, tongue);
                if held.pools_failed.is_some() {
                    inventory::unread_since(rows)
                } else {
                    rows
                }
            }
            _ => Vec::new(),
        };
        let materials = match &held.names {
            Some(GoalsAnswer::Read(loaded)) => {
                // The panel names no package: the groups' titles are not among its rows.
                let page = loaded.page(tongue, &|_| None, None);
                inventory::rows(&page.lines, held.observed.as_ref())
            }
            _ => Vec::new(),
        };
        if pools.is_empty() && materials.is_empty() && held.failed.is_none() {
            return match &held.names {
                None if held.pools.is_none() && !held.pools_unsupported => Readings::Reading,
                Some(GoalsAnswer::Unsupported { .. }) if held.pools.is_none() => {
                    Readings::Unsupported
                }
                _ => Readings::NoResource,
            };
        }
        let rows = inventory::with_pools(pools, materials);
        let rows = match held.failed {
            Some(_) => inventory::unread_since(rows),
            None => rows,
        };
        Readings::Rows { rows, failed: held.failed.clone() }
    }
}
