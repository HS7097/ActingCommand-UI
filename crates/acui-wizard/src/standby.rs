// SPDX-License-Identifier: GPL-3.0-only
//! Workflow #526 standby: the package an application rests by in place of its game's return-home
//! package. The owner's direction: it is set per application, from each of the three entries (the
//! wizard, the console, the Lab); none chosen, none is enabled. The wizard offers it on the
//! applications page and writes it into the configuration (`config`, `idle.standby_package` with
//! `idle.action` `return_home`; Runtime b550c845 `contracts/runtime-config.md:2457-2514`, "The
//! standby package").
//!
//! Which packages there are to choose from is the one thing this module says
//! ([`registered_standby_packages`]), and today it says none.

use crate::set::VerifiedBundle;

/// The standby packages the game root of `bundle` registers for its server `server`, by package id,
/// in its order: what the applications page offers an application of that game and server. An
/// empty list: the page says the game's package registers none yet, and nothing is written.
///
/// TODO(standby: offline listing) — none today. A game root registers a standby package as an
/// entry of `bundle.json` `maintenance` for the server whose `uses` holds `standby`, and the
/// Runtime's rule then says whether it may be one (`runtime-config.md:2475-2490`); the Lab lists
/// them only for an instance of a root that runs (`standby`, since 0.12.193). An offline listing
/// of a bundle's registered standby packages is being added to the Lab by the coordinator: read
/// that listing here, by the set's own Lab, once it is there, and never `bundle.json` by a rule of
/// the wizard's own.
pub fn registered_standby_packages(_bundle: &VerifiedBundle, _server: &str) -> Vec<String> {
    Vec::new()
}
