// SPDX-License-Identifier: GPL-3.0-only
//! Runtime 0.12.198, `runtime-client` 45 (Runtime 75bcaa34 `contracts/component-interfaces.md:248`;
//! contract `runtime.rs:253-259`): four reads of a client, all read-only and optional. Two are request
//! members a Runtime of 44 or lower cannot decode, and ends the connection on
//! (`ScheduleExplanation.with_paused_tasks`, `DisplayRuleView.frame_id`); two are values a Runtime
//! of 45 writes where an earlier one left none (`until_unix_ms` of a live view following a run, and
//! the run and frame a live view's slot names). The console asks for and reads each only of a
//! Runtime whose manifest declares `runtime-client` [`READS_45_REVISION`] or later, judged once per
//! owner epoch ([`Reads45`]), as the `PoolView`'s book is (`workbench::inventory::BOOK_REVISION`).

/// The first `runtime-client` revision of the four reads (Runtime 75bcaa34
/// `crates/runtime-client/src/client.rs:1667-1673, 2226-2233`: send them only to a Runtime whose
/// manifest declares 45 or later).
pub const READS_45_REVISION: u64 = 45;

/// Whether the Runtime of an owner epoch is asked the reads of `runtime-client` 45: judged at its
/// first ask, by the revision the manifest beside the Runtime's programs declares (a manifest that
/// does not read is no), and kept for the epoch; no more in an epoch whose Runtime, its manifest
/// declaring the revision, still said it has no such read ([`Self::refused`]). A Runtime started
/// again, perhaps another build, is judged anew.
#[derive(Debug, Default, Clone)]
pub struct Reads45 {
    judged: Option<(String, bool)>,
}

impl Reads45 {
    /// Whether the Runtime of `epoch` is asked: as judged for that epoch, else judged now by
    /// `revision` (the manifest's revision, read only then) and kept for it.
    pub fn asks(&mut self, epoch: &str, revision: impl FnOnce() -> Result<u64, String>) -> bool {
        if let Some((judged, asks)) = &self.judged {
            if judged == epoch {
                return *asks;
            }
        }
        let asks = revision().is_ok_and(|revision| revision >= READS_45_REVISION);
        self.judged = Some((epoch.to_owned(), asks));
        asks
    }

    /// The Runtime of `epoch`, its manifest declaring the revision, still said it has no such read:
    /// not asked again in that epoch.
    pub fn refused(&mut self, epoch: &str) {
        self.judged = Some((epoch.to_owned(), false));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::{Reads45, READS_45_REVISION};

    /// A manifest's revision as the judgement reads it, counting each read in `reads_of_it`.
    fn counted(
        reads_of_it: &Cell<u32>,
        revision: Result<u64, String>,
    ) -> impl FnOnce() -> Result<u64, String> + '_ {
        move || {
            reads_of_it.set(reads_of_it.get() + 1);
            revision
        }
    }

    /// Judged once per owner epoch by the manifest's revision, 45 or later; a manifest that does
    /// not read is no; another epoch is judged anew; a refusal holds for the rest of its epoch.
    #[test]
    fn the_reads_of_45_are_judged_once_per_epoch() {
        assert_eq!(READS_45_REVISION, 45);
        let mut judged = Reads45::default();
        let manifest_reads = Cell::new(0_u32);
        assert!(judged.asks("epoch-a", counted(&manifest_reads, Ok(45))));
        assert!(judged.asks("epoch-a", counted(&manifest_reads, Ok(44))), "kept for the epoch");
        assert_eq!(manifest_reads.get(), 1, "the manifest is read once in an epoch");
        assert!(!judged.asks("epoch-b", counted(&manifest_reads, Ok(44))));
        assert!(judged.asks("epoch-c", counted(&manifest_reads, Ok(46))));
        assert!(!judged.asks("epoch-d", counted(&manifest_reads, Err("no manifest".to_owned()))));
        assert_eq!(manifest_reads.get(), 4);
        assert!(judged.asks("epoch-e", counted(&manifest_reads, Ok(45))));
        judged.refused("epoch-e");
        assert!(!judged.asks("epoch-e", counted(&manifest_reads, Ok(45))));
        assert_eq!(manifest_reads.get(), 5, "a refusal is not judged again in its epoch");
        assert!(judged.asks("epoch-f", counted(&manifest_reads, Ok(45))));
    }

    /// The console's own declaration (`component-interfaces.json` at the repository root) speaks
    /// `runtime-client` up to the revision of these reads, and still from 12: of a Runtime below
    /// 45 every read of it falls back to the one before, and nothing else moved.
    #[test]
    fn the_declaration_speaks_runtime_client_up_to_45() {
        let declared: serde_json::Value =
            serde_json::from_str(include_str!("../../../component-interfaces.json"))
                .expect("the declaration parses");
        assert_eq!(
            declared["speaks"]["runtime-client"],
            serde_json::json!([12, READS_45_REVISION])
        );
    }
}
