// SPDX-License-Identifier: GPL-3.0-only
//! The 0.12 setup wizard's back end (Workflow #429 UI-W2a): it installs one 0.12 Runtime, its
//! Tools and the console from an install set into one new folder, a single-location root
//! (Runtime `contracts/install-cli.md`, "single-location root"), and hands the root to the
//! Runtime's own installer (`adopt`). The window (UI-W2b) and the command line (`acsetup`)
//! share everything here.
//!
//! What the Runtime 0.12.58 has no command for, the wizard does itself, each step checked by a
//! Runtime program afterwards: the first configuration (`actingd check-config`), the cold
//! layout of the standard packages (`actinglab standard-pack check`), the offline emulator
//! discovery (`MuMuManager.exe info -v all`, read only), the vision files (each against its
//! pinned SHA-256) and the first start's pause (a pause the console can lift), set before the
//! instances are bound (the Runtime is then closed, its `config replace` puts them in place, and
//! its next start restores the pause before any instance is prepared). A phone is listed and
//! bound by the root's own Lab (`devices`), which the wizard lays before the install for that
//! alone (`engine::pre_lay_tools`). With neither the developer declaration nor the agent harness
//! ticked, the Tools' two MCP programs are left out and the root is adopted with `--mcp false`,
//! once the set's Lab, laid the same way, said it can (`lab_entry`). The external runners a plan
//! names (MAA, MaaFramework, placed by the person) are registered into the configuration by the
//! same Lab before its check (`runners`); nothing is downloaded. The window names none in its plan
//! yet: it only keeps the folder a person gives an application, until the Runtime's Lab can say
//! what that folder holds.
//!
//! It never writes the console's global settings file, never touches another installation,
//! and never deletes anything: a failed step stops the install and leaves what it wrote, and
//! says what to stop and remove before the folder is deleted ([`cleanup`]).

pub mod archive;
pub mod config;
pub mod console;
pub mod devices;
pub mod engine;
pub mod lab_entry;
pub mod layout;
pub mod log;
pub mod manifest;
pub mod plan;
pub mod root;
pub mod runners;
pub mod runtime;
pub mod set;

// What the console shares (Workflow #492 slice B), under the paths the wizard always named.
pub use acui_host::{alias, apps, child, digest, key_salt, mumu, occupancy, platform, text, winpath};

pub use engine::{
    cleanup, install, pre_lay_tools, watchdog_task_said, Done, Event, Failure, LaidFor, Left, PreLaid, PreLayFailure, Request,
    Step,
};
pub use text::{Lang, Said};
