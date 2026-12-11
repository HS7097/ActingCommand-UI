// SPDX-License-Identifier: GPL-3.0-only
//! #524 509r2, the owner's word of 12-12: under the live view, the resource readings of the
//! instance whose picture shows; or, on a device's page (its row on the left rail picked), one
//! square tile for each instance the device serves, each with its few first resources, which a
//! click opens whole. Only what the Runtime read; a reading the last read could not have says so
//! with the time of the one before, and is never shown as what holds now.
//!
//! The panel's lane reads them (`read::Read::Panel`) while the live view shows, of the accounts
//! [`super::model::Model::panel_wanted`] names; what it read of each is kept here by alias, and
//! dropped with an owner epoch that changed.

use std::collections::BTreeMap;

use acui_source::workbench::goals::{GoalsAnswer, GoalsLoaded};
use acui_source::workbench::inventory::{self, Observed, PanelRead, ResourceRow};
use acui_source::ClientFailure;

use crate::strings::Language;

/// What the panel holds of each account it read, by alias.
#[derive(Debug, Default)]
pub struct Panel {
    held: BTreeMap<String, Held>,
}

/// What the panel's reads of one account came to.
#[derive(Debug, Default)]
struct Held {
    epoch: String,
    /// Its goal page, read seldom; none before the first read that answered.
    names: Option<GoalsAnswer>,
    /// The newest light read that answered.
    observed: Option<BTreeMap<String, Observed>>,
    /// The newest read failed: why, in the client's words. Its rows say they were not read.
    failed: Option<ClientFailure>,
}

/// How one account's readings show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Readings {
    /// Nothing landed yet.
    Reading,
    /// The Runtime has no `GoalView` to name its resources by.
    Unsupported,
    /// Its goal page lists no resource the Runtime reads.
    NoResource,
    /// The rows, top to bottom in its page's order; `failed`, why the newest read failed, when
    /// it did (each row then says it was not read).
    Rows { rows: Vec<ResourceRow>, failed: Option<ClientFailure> },
}

impl Panel {
    /// What one read of `alias` came to.
    pub fn landed(&mut self, alias: &str, read: Result<PanelRead, ClientFailure>) {
        let held = self.held.entry(alias.to_owned()).or_default();
        match read {
            Ok(read) => {
                if held.epoch != read.epoch {
                    *held = Held { epoch: read.epoch, ..Held::default() };
                }
                if let Some(names) = read.names {
                    held.names = Some(names);
                }
                if let Some(observed) = read.observed {
                    held.observed = Some(observed);
                }
                held.failed = None;
            }
            Err(failure) => held.failed = Some(failure),
        }
    }

    /// How `alias`'s readings show, its resources named in `language`.
    pub fn readings(&self, alias: &str, language: Language) -> Readings {
        let Some(held) = self.held.get(alias) else {
            return Readings::Reading;
        };
        let loaded: &GoalsLoaded = match &held.names {
            None if held.failed.is_some() => {
                return Readings::Rows { rows: Vec::new(), failed: held.failed.clone() };
            }
            None => return Readings::Reading,
            Some(GoalsAnswer::Unsupported { .. }) => return Readings::Unsupported,
            Some(GoalsAnswer::Read(loaded)) => loaded,
        };
        // The panel names no package: the groups' titles are not among its rows.
        let page = loaded.page(language.outcome_tongue(), &|_| None, None);
        let rows = inventory::rows(&page.lines, held.observed.as_ref());
        if rows.is_empty() && held.failed.is_none() {
            return Readings::NoResource;
        }
        let rows = match held.failed {
            Some(_) => inventory::unread_since(rows),
            None => rows,
        };
        Readings::Rows { rows, failed: held.failed.clone() }
    }
}
