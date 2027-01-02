// SPDX-License-Identifier: GPL-3.0-only
//! Where this console belongs, as plain judgment over what was found: which tier its paths
//! come from (a single-location root, or the per-user acui.toml), which settings file it uses,
//! whether a folder is a single-location root, which root a run's Runtime is checked against
//! (`checked_root`), and whether a running Runtime is one of that
//! root's. Every file looked at, every path resolved and every process asked about is the
//! caller's (the console's `install` and `identity`), handed in as facts and as paths it only
//! passes back: nothing here touches the file system or another process, so each rule reads the
//! same on every platform and is tested as it is (the owner's ruling 181 (A)).
//!
//! The rules are the Runtime's own (contracts/install-cli.md, Layout): a single-location root
//! holds `runtime\BUILD-MANIFEST.json` and no `install\active.json`, its Runtime runs from
//! `runtime\` or from a kept build's `install\builds\<commit>\runtime\`. An `install\active.json`
//! marks an old A/B installation, whose slots `A` and `B` sit right under its root. A/B
//! installations are retired and the console reads no installation selection: whether that file
//! is there is all it asks, so that neither such a root nor one of its slots is ever taken for a
//! single-location root.

use std::path::{Path, PathBuf};

/// What the caller found in one folder that may be a single-location root. An
/// `install\active.json` that cannot be looked at counts as there, so that a folder is never
/// taken for a root on a guess; so does a configuration that cannot be looked at, so that what
/// is wrong with it is said.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RootLook {
    /// `runtime\BUILD-MANIFEST.json` is a file.
    pub manifest: bool,
    /// `actingd.config.json` is there.
    pub config: bool,
    /// `runtime\` is a folder.
    pub runtime: bool,
    /// `install\active.json` is there: the folder is an old A/B installation's root.
    pub selection: bool,
    /// The folder above holds `install\active.json`: the folder is a slot of an old A/B
    /// installation (`A` or `B`).
    pub selection_above: bool,
}

impl RootLook {
    /// Whether an A/B installation's `install\active.json` is in it or above it: then it is no
    /// single-location root, whatever else it holds.
    pub fn ab_marked(&self) -> bool {
        self.selection || self.selection_above
    }

    /// Whether the folder this program's `ui\` sits in is the installation folder it belongs
    /// to: a whole root, with the manifest, or half of one, with the configuration or
    /// `runtime\` and no manifest, which is then said rather than passed over. Never a folder an
    /// A/B installation's `install\active.json` is in or above.
    pub fn holds_console(&self) -> bool {
        !self.ab_marked() && (self.manifest || self.config || self.runtime)
    }

    /// Whether `--root` may name it: an `absolute` path, the manifest there, and no
    /// `install\active.json` in it or above it.
    pub fn named_root(&self, absolute: bool) -> bool {
        absolute && self.manifest && !self.ab_marked()
    }
}

/// `--root`, as the caller found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GivenRoot<P> {
    pub path: P,
    pub absolute: bool,
    pub look: RootLook,
    /// It names the same place as the folder this program's `ui\` sits in; false without one.
    pub same_as_own: bool,
}

/// Everything `place` judges by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceFacts<P> {
    /// The folder this program's `ui\` (so named in any case) sits in, and what is in it; `None`
    /// when the program sits in no folder named `ui`.
    pub own: Option<(P, RootLook)>,
    /// `--root`, when the command line was read and gave it.
    pub given: Option<GivenRoot<P>>,
}

/// How a single-location root was found: where this program is, or `--root`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootBy {
    Exe,
    Arg,
}

/// The tier this run's paths come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tier<P> {
    /// A single-location root's, whole or not: what it gives is the caller's to read.
    Root { root: P, by: RootBy },
    /// `--state-root`, else the per-user acui.toml, as ever.
    Legacy,
}

/// Why no tier gives this run paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused<P> {
    /// `--root` (`given`) names another folder than the one this console belongs to (`root`),
    /// the folder its `ui\` sits in.
    RootDiffers { given: P, root: P },
    /// `--root` names no single-location root.
    RootArgNotRoot(P),
}

/// What `place` decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed<P> {
    pub tier: Result<Tier<P>, Refused<P>>,
    /// The single-location root whose own acui.toml this run may use (`root_settings` says
    /// whether it does); `None`, the per-user acui.toml.
    pub settings_root: Option<P>,
}

/// The tier and the settings, in the order the console's head states: the folder this
/// program's `ui\` sits in when it holds a console, which `--root` may only repeat; else the
/// folder `--root` names, when it is a root; else acui.toml.
///
/// A console in an installation folder of its own keeps that folder's settings whatever else
/// fails, and never falls back to the per-user file; an old A/B installation's root or one of
/// its slots is no such folder (`RootLook::holds_console`).
pub fn place<P: Clone>(facts: PlaceFacts<P>) -> Placed<P> {
    let PlaceFacts { own, given } = facts;
    let own = own.filter(|(_, look)| look.holds_console()).map(|(path, _)| path);
    match (own, given) {
        (Some(own), Some(given)) if !given.same_as_own => Placed {
            settings_root: Some(own.clone()),
            tier: Err(Refused::RootDiffers { given: given.path, root: own }),
        },
        (Some(own), _) => Placed {
            settings_root: Some(own.clone()),
            tier: Ok(Tier::Root { root: own, by: RootBy::Exe }),
        },
        (None, Some(given)) if given.look.named_root(given.absolute) => Placed {
            settings_root: Some(given.path.clone()),
            tier: Ok(Tier::Root { root: given.path, by: RootBy::Arg }),
        },
        (None, Some(given)) => {
            Placed { tier: Err(Refused::RootArgNotRoot(given.path)), settings_root: None }
        }
        (None, None) => Placed { tier: Ok(Tier::Legacy), settings_root: None },
    }
}

/// Which settings file a run in a root uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootSettings {
    /// The root's own `<root>\acui.toml`.
    Own,
    /// The per-user acui.toml.
    Global,
}

/// The root's own file once it is there (`own_there`; a place that cannot be looked at counts
/// as there, so that what is wrong with it is said); before that the per-user file only when it
/// names this root's configuration (`global_names_root`: a root set up through the per-user file
/// before the console was put in it keeps its settings); else the root's own, its defaults until
/// a first save makes it.
pub fn root_settings(own_there: bool, global_names_root: bool) -> RootSettings {
    if !own_there && global_names_root {
        RootSettings::Global
    } else {
        RootSettings::Own
    }
}

/// The folder a single-location root's Runtime runs from, and the two above a kept build's.
const RUNTIME: &str = "runtime";
const INSTALL: &str = "install";
const BUILDS: &str = "builds";
/// The Runtime's program in a root's `runtime\`, and the root's configuration.
const DAEMON: &str = "actingcommand-actingd.exe";
const ROOT_CONFIG: &str = "actingd.config.json";

/// Where this run's paths came from, as the check of its Runtime weighs them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathsFrom<'a> {
    /// A single-location root's (root mode): the root.
    Root(&'a Path),
    /// `--state-root` or the per-user acui.toml, with the configuration and the program they name.
    Legacy { config: Option<&'a Path>, exe: Option<&'a Path> },
}

/// The installation folder whose Runtime alone this run connects to (the console's
/// `checked_root`): in root mode the root; from acui.toml the root a standard pair of paths names,
/// `<root>\runtime\actingcommand-actingd.exe` (the two names in any case) with
/// `<root>\actingd.config.json`, the root absolute; `same` says whether the configuration named is
/// that one (the caller's, as the system resolves both). Decided by the paths, not by whether the
/// Lab is installed or answers. Any other pair names none.
pub fn checked_root(from: PathsFrom<'_>, same: &dyn Fn(&Path, &Path) -> bool) -> Option<PathBuf> {
    match from {
        PathsFrom::Root(root) => Some(root.to_path_buf()),
        PathsFrom::Legacy { config: Some(config), exe: Some(exe) } => standard_pair(config, exe, same),
        PathsFrom::Legacy { .. } => None,
    }
}

/// The root of a standard pair (`checked_root`), or none.
fn standard_pair(config: &Path, exe: &Path, same: &dyn Fn(&Path, &Path) -> bool) -> Option<PathBuf> {
    let runtime = exe.parent()?;
    let root = runtime.parent()?;
    (root.is_absolute()
        && runtime.file_name()?.eq_ignore_ascii_case(RUNTIME)
        && exe.file_name()?.eq_ignore_ascii_case(DAEMON)
        && same(config, root.join(ROOT_CONFIG).as_path()))
    .then(|| root.to_path_buf())
}

/// The folder of a root's Runtime programs, where its `BUILD-MANIFEST.json` lies: `<root>\runtime`.
pub fn programs_of(root: &Path) -> PathBuf {
    root.join(RUNTIME)
}

/// Whether a Runtime whose program file is `program` is one of the installation folder
/// `root`'s: `<root>\runtime\<file>`, or a kept build's `<root>\install\builds\<commit>\runtime\<file>`.
/// Both paths as the system resolves them (canonical, links followed, without `\\?\`), compared
/// part by part, `\` and `/` alike, letters A–Z in either case as Windows takes them. A path with
/// no part, or with a `.` or `..` part, is no one's.
pub fn runs_from_root(program: &str, root: &str) -> bool {
    let (Some(program), Some(root)) = (parts(program), parts(root)) else {
        return false;
    };
    if program.len() <= root.len()
        || !program.iter().zip(&root).all(|(part, of_root)| part.eq_ignore_ascii_case(of_root))
    {
        return false;
    }
    match program[root.len()..] {
        [folder, _] => folder.eq_ignore_ascii_case(RUNTIME),
        [install, builds, _, folder, _] => {
            install.eq_ignore_ascii_case(INSTALL)
                && builds.eq_ignore_ascii_case(BUILDS)
                && folder.eq_ignore_ascii_case(RUNTIME)
        }
        _ => false,
    }
}

/// A path's parts, empty ones (a doubled or trailing separator, a UNC path's lead) dropped;
/// `None` for one with none, or with a `.` or `..` part.
fn parts(path: &str) -> Option<Vec<&str>> {
    let parts: Vec<&str> = path.split(['\\', '/']).filter(|part| !part.is_empty()).collect();
    let plain = !parts.is_empty() && parts.iter().all(|part| *part != "." && *part != "..");
    plain.then_some(parts)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{
        checked_root, place, programs_of, root_settings, runs_from_root, GivenRoot, PathsFrom,
        PlaceFacts, Placed, Refused, RootBy, RootLook, RootSettings, Tier,
    };

    const OWN: &str = r"C:\Installs\Ours";
    const OTHER: &str = r"C:\Installs\Other";

    const WHOLE: RootLook =
        RootLook { manifest: true, config: true, runtime: true, selection: false, selection_above: false };
    const HALF: RootLook =
        RootLook { manifest: false, config: true, runtime: false, selection: false, selection_above: false };
    const NOTHING: RootLook =
        RootLook { manifest: false, config: false, runtime: false, selection: false, selection_above: false };
    /// An old A/B installation's root: whole but for its `install\active.json`.
    const AB_ROOT: RootLook = RootLook { selection: true, ..WHOLE };
    /// A slot of an old A/B installation: `A\` with its `runtime\`, `install\active.json` above it.
    const SLOT: RootLook =
        RootLook { manifest: true, config: false, runtime: true, selection: false, selection_above: true };

    type Facts = PlaceFacts<&'static str>;
    type Decided = Placed<&'static str>;

    fn facts(own: Option<RootLook>, given: Option<GivenRoot<&'static str>>) -> Facts {
        PlaceFacts { own: own.map(|look| (OWN, look)), given }
    }

    fn given(path: &'static str, look: RootLook) -> GivenRoot<&'static str> {
        GivenRoot { path, absolute: true, look, same_as_own: path == OWN }
    }

    fn decided(tier: Result<Tier<&'static str>, Refused<&'static str>>, settings_root: Option<&'static str>) -> Decided {
        Placed { tier, settings_root }
    }

    #[test]
    fn a_console_in_a_whole_root_takes_it_and_its_own_settings() {
        let placed = place(facts(Some(WHOLE), None));
        assert_eq!(placed, decided(Ok(Tier::Root { root: OWN, by: RootBy::Exe }), Some(OWN)));
    }

    #[test]
    fn a_console_in_half_a_root_takes_it_too_and_never_the_per_user_file() {
        for half in [HALF, RootLook { runtime: true, ..NOTHING }] {
            let placed = place(facts(Some(half), None));
            assert_eq!(placed, decided(Ok(Tier::Root { root: OWN, by: RootBy::Exe }), Some(OWN)), "{half:?}");
        }
    }

    #[test]
    fn a_console_outside_any_root_goes_the_old_way() {
        for own in [None, Some(NOTHING)] {
            let placed = place(facts(own, None));
            assert_eq!(placed, decided(Ok(Tier::Legacy), None), "{own:?}");
        }
    }

    /// An `install\active.json` in the folder or above it is looked for, never read: an old A/B
    /// installation's root and its slots hold no console, and keep the per-user file.
    #[test]
    fn a_folder_with_an_ab_selection_file_in_or_above_it_holds_no_console() {
        for look in [AB_ROOT, SLOT, RootLook { selection: true, ..HALF }] {
            assert!(look.ab_marked(), "{look:?}");
            assert!(!look.holds_console(), "{look:?}");
            let placed = place(facts(Some(look), None));
            assert_eq!(placed, decided(Ok(Tier::Legacy), None), "{look:?}");
        }
        assert!(!WHOLE.ab_marked());
    }

    #[test]
    fn root_arg_names_a_root_for_a_console_outside_one() {
        let placed = place(facts(None, Some(given(OTHER, WHOLE))));
        assert_eq!(placed, decided(Ok(Tier::Root { root: OTHER, by: RootBy::Arg }), Some(OTHER)));
    }

    #[test]
    fn root_arg_in_a_root_may_only_repeat_it() {
        let same = place(facts(Some(WHOLE), Some(given(OWN, WHOLE))));
        assert_eq!(same, decided(Ok(Tier::Root { root: OWN, by: RootBy::Exe }), Some(OWN)));
        let other = place(facts(Some(WHOLE), Some(given(OTHER, WHOLE))));
        assert_eq!(other, decided(Err(Refused::RootDiffers { given: OTHER, root: OWN }), Some(OWN)));
    }

    #[test]
    fn root_arg_relative_or_without_the_manifest_is_no_root() {
        let relative = GivenRoot { absolute: false, ..given(OTHER, WHOLE) };
        for arg in [relative, given(OTHER, HALF), given(OTHER, NOTHING)] {
            let placed = place(facts(None, Some(arg.clone())));
            assert_eq!(placed, decided(Err(Refused::RootArgNotRoot(OTHER)), None), "{arg:?}");
        }
    }

    /// The second review point: `--root` takes no folder an `install\active.json` is in or above,
    /// from a console outside any root as from one in an old A/B installation's root or slot.
    #[test]
    fn root_arg_with_an_ab_selection_file_in_or_above_it_is_no_root() {
        for look in [AB_ROOT, SLOT] {
            assert!(!look.named_root(true), "{look:?}");
            for own in [None, Some(AB_ROOT), Some(SLOT)] {
                let placed = place(facts(own, Some(given(OTHER, look))));
                assert_eq!(placed, decided(Err(Refused::RootArgNotRoot(OTHER)), None), "{look:?} {own:?}");
            }
        }
    }

    /// A console in an old A/B installation's root or slot is outside any root: `--root` may name
    /// a single-location root for it, as for any console outside one.
    #[test]
    fn a_console_in_an_ab_folder_may_be_given_a_root() {
        for own in [AB_ROOT, SLOT] {
            let placed = place(facts(Some(own), Some(given(OTHER, WHOLE))));
            assert_eq!(placed, decided(Ok(Tier::Root { root: OTHER, by: RootBy::Arg }), Some(OTHER)), "{own:?}");
        }
    }

    #[test]
    fn a_root_uses_its_own_settings_once_there_else_the_per_user_file_naming_it() {
        assert_eq!(root_settings(true, true), RootSettings::Own);
        assert_eq!(root_settings(true, false), RootSettings::Own);
        assert_eq!(root_settings(false, true), RootSettings::Global);
        assert_eq!(root_settings(false, false), RootSettings::Own);
    }

    /// An absolute root of this platform's own form, so that its parts split as the system's do.
    fn absolute_root() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"X:\Installs\Ours")
        } else {
            PathBuf::from("/installs/Ours")
        }
    }

    /// Root mode checks its own root; acui.toml only the root of a standard pair (the owner's
    /// everyday console opens without `--root`); any other pair names none, and then nothing is
    /// asked beyond the plain status (`connected_build::vouching_folder`).
    #[test]
    fn the_checked_root_is_the_roots_own_or_a_standard_pairs_and_no_other() {
        let root = absolute_root();
        let config = root.join("actingd.config.json");
        let exe = root.join("runtime").join("actingcommand-actingd.exe");
        let same = |one: &Path, other: &Path| one == other;
        let pair = |named: Option<&Path>, program: Option<&Path>| {
            checked_root(PathsFrom::Legacy { config: named, exe: program }, &same)
        };
        assert_eq!(checked_root(PathsFrom::Root(root.as_path()), &same), Some(root.clone()));
        assert_eq!(pair(Some(config.as_path()), Some(exe.as_path())), Some(root.clone()));
        let shouted = root.join("Runtime").join("ACTINGCOMMAND-ACTINGD.EXE");
        assert_eq!(pair(Some(config.as_path()), Some(shouted.as_path())), Some(root.clone()));
        assert_eq!(programs_of(&root), root.join("runtime"));

        let elsewhere = root.join("tools").join("actingcommand-actingd.exe");
        let other_program = root.join("runtime").join("actingcommand-other.exe");
        let other_config = root.join("other.config.json");
        let relative_exe = Path::new("Ours").join("runtime").join("actingcommand-actingd.exe");
        let relative_config = Path::new("Ours").join("actingd.config.json");
        for (named, program) in [
            (Some(config.as_path()), Some(elsewhere.as_path())),
            (Some(config.as_path()), Some(other_program.as_path())),
            (Some(other_config.as_path()), Some(exe.as_path())),
            (Some(relative_config.as_path()), Some(relative_exe.as_path())),
            (None, Some(exe.as_path())),
            (Some(config.as_path()), None),
            (None, None),
        ] {
            assert_eq!(pair(named, program), None, "{named:?} {program:?}");
        }
        // The configuration is the caller's to compare, as the system resolves it.
        let never = |_: &Path, _: &Path| false;
        let checked = checked_root(PathsFrom::Legacy { config: Some(config.as_path()), exe: Some(exe.as_path()) }, &never);
        assert_eq!(checked, None);
    }

    #[test]
    fn a_runtime_runs_from_its_root_or_one_of_its_kept_builds() {
        for program in [
            r"C:\Installs\Ours\runtime\actingcommand-actingd.exe",
            r"c:\installs\ours\Runtime\actingcommand-actingd.exe",
            r"C:\Installs\Ours\runtime\actingcommand-actingd.exe.old-1794532592345",
            r"C:\Installs\Ours\install\builds\0123456789abcdef0123456789abcdef01234567\runtime\actingcommand-actingd.exe",
            "C:/Installs/Ours/runtime/actingcommand-actingd.exe",
        ] {
            assert!(runs_from_root(program, OWN), "{program}");
        }
        assert!(runs_from_root(r"\\host\share\Ours\runtime\actingd.exe", r"\\host\share\Ours"));
        assert!(runs_from_root(r"C:\runtime\actingd.exe", r"C:\"));
    }

    #[test]
    fn a_runtime_elsewhere_is_not_the_roots() {
        for program in [
            r"C:\Installs\Other\runtime\actingcommand-actingd.exe",
            r"C:\Installs\Ours2\runtime\actingcommand-actingd.exe",
            r"C:\Installs\runtime\actingcommand-actingd.exe",
            r"C:\Installs\Ours\actingcommand-actingd.exe",
            r"C:\Installs\Ours\tools\actingcommand-actingd.exe",
            r"C:\Installs\Ours\runtime\bin\actingcommand-actingd.exe",
            r"C:\Installs\Ours\ui\runtime\actingcommand-actingd.exe",
            r"C:\Installs\Ours\install\builds\runtime\actingcommand-actingd.exe",
            r"C:\Installs\Ours\install\kept\0123\runtime\actingcommand-actingd.exe",
            r"C:\Installs\Ours\runtime\..\..\Other\runtime\actingcommand-actingd.exe",
            r"C:\Installs\Ours\runtime",
            r"C:\Installs\Ours",
            "",
        ] {
            assert!(!runs_from_root(program, OWN), "{program}");
        }
        // A folder beside `runtime` whose name only begins like it is none of the root's.
        assert!(!runs_from_root(r"X:\Root\runtime-other\x.exe", r"X:\Root"));
        assert!(!runs_from_root(r"X:\Root\runtime2\x.exe", r"X:\Root"));
        assert!(!runs_from_root(r"C:\Installs\Ours\runtime\actingd.exe", ""));
        assert!(!runs_from_root(r"C:\Installs\Ours\runtime\actingd.exe", r"C:\Installs\.\Ours"));
    }
}
