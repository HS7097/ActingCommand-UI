// SPDX-License-Identifier: GPL-3.0-only
//! #524 510c: whether an operation of the installer is under way at a Runtime's root, so that the
//! console runs no program under its `tools\` meanwhile (the coordinator's ruling of 12-15, on a
//! study of Runtime 396c62e6). A program running there while a deploy plans makes the deploy
//! refuse itself (`running_image_blocks`), and while an automatic rollback passes its gate ends the
//! rollback (`rollback_gate_failed`). Two markers say it, and reading them runs nothing:
//!
//! - `<root>\install\current.json` exists while an operation has not finished (Runtime
//!   `contracts/install-cli.md`, "Layout"). It is not written atomically: one that is empty, cut
//!   short or unreadable counts as an operation under way. An interrupted operation leaves it
//!   until `op resume` or `undo`.
//! - `<root>\install\writer.lock` is held exclusively while the installer works. It is tried
//!   shared, without waiting, and let go at once when taken, as the watchdog tries it (Runtime
//!   `apps/actingwatch/src/main.rs` 136-148 at 396c62e6); holding it would make the installer wait.

use std::fs::{File, TryLockError};
use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

/// What the two markers say of a root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallState {
    /// No operation: the console may run the root's programs.
    Idle,
    /// The installer holds its writer lock: it is at work.
    Working,
    /// An operation is not finished, its marker there and the lock free: it was interrupted, or
    /// its marker cannot be read; its kind when the marker names one.
    Unfinished { kind: Option<String> },
    /// The writer lock cannot be tried: why.
    Unreadable(String),
}

impl InstallState {
    /// The state in a line, for the technical log.
    pub fn describe(&self) -> String {
        match self {
            Self::Idle => "no install operation".to_owned(),
            Self::Working => "the installer holds install\\writer.lock".to_owned(),
            Self::Unfinished { kind: Some(kind) } => {
                format!("install\\current.json names an unfinished {kind} operation")
            }
            Self::Unfinished { kind: None } => {
                "install\\current.json is there, an operation not finished".to_owned()
            }
            Self::Unreadable(why) => format!("install\\writer.lock cannot be tried: {why}"),
        }
    }
}

/// What the markers under `root` say now: the operation's marker first, then the writer lock.
pub fn install_state(root: &Path) -> InstallState {
    let install = root.join("install");
    let operation = operation_kind(&install.join("current.json"));
    match try_writer_lock(&install.join("writer.lock")) {
        Lock::Held => InstallState::Working,
        Lock::Failed(why) => InstallState::Unreadable(why),
        Lock::Free => match operation {
            None => InstallState::Idle,
            Some(kind) => InstallState::Unfinished { kind },
        },
    }
}

/// [`install_state`] twice, `pause` apart: [`InstallState::Idle`] only when both are, else the
/// state that was not.
pub fn clear_to_run(root: &Path, pause: Duration) -> InstallState {
    let first = install_state(root);
    if first != InstallState::Idle {
        return first;
    }
    std::thread::sleep(pause);
    install_state(root)
}

/// [`install_state`] twice, `pause` apart, for a program that may run beside an unfinished operation
/// (the Lab's `op resume` of it): the first look when the writer lock is held or cannot be tried,
/// else the second, so [`InstallState::Idle`] and [`InstallState::Unfinished`] both say that the
/// lock was free at both.
pub fn lock_at_rest(root: &Path, pause: Duration) -> InstallState {
    let first = install_state(root);
    if matches!(first, InstallState::Working | InstallState::Unreadable(_)) {
        return first;
    }
    std::thread::sleep(pause);
    install_state(root)
}

/// The id of the unfinished operation `<root>\install\current.json` names
/// (`{operation_id, kind, started_at_unix_ms}`, Runtime 70ec0553 `contracts/install-cli.md:34`),
/// for a person to settle it by: `None` when there is no marker or it names no plain id.
pub fn unfinished_operation(root: &Path) -> Option<String> {
    operation_id_of(&std::fs::read(root.join("install").join("current.json")).ok()?)
}

fn operation_id_of(bytes: &[u8]) -> Option<String> {
    let marker: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    marker.get("operation_id")?.as_str().filter(|id| {
        !id.is_empty() && id.len() <= 128 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }).map(str::to_owned)
}

/// The writer lock as tried.
enum Lock {
    /// Not held, or there is no lock file.
    Free,
    Held,
    Failed(String),
}

/// Tries the writer lock at `path` shared without waiting, and lets it go at once.
fn try_writer_lock(path: &Path) -> Lock {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Lock::Free,
        Err(error) => return Lock::Failed(error.to_string()),
    };
    match file.try_lock_shared() {
        Ok(()) => match file.unlock() {
            Ok(()) => Lock::Free,
            Err(error) => Lock::Failed(format!("taken and not let go: {error}")),
        },
        Err(TryLockError::WouldBlock) => Lock::Held,
        Err(TryLockError::Error(error)) => Lock::Failed(error.to_string()),
    }
}

/// `None` when there is no operation's marker at `path`; else the operation's `kind`, when the
/// marker reads and names one.
fn operation_kind(path: &Path) -> Option<Option<String>> {
    match std::fs::read(path) {
        Ok(bytes) => Some(
            serde_json::from_slice::<serde_json::Value>(&bytes)
                .ok()
                .and_then(|marker| marker.get("kind")?.as_str().map(str::to_owned)),
        ),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(_) => Some(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A root of its own under the system's temporary folder, gone at the end of the test.
    struct Root(PathBuf);

    impl Root {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir()
                .join(format!("acui-install-guard-{}-{name}", std::process::id()));
            if root.exists() {
                std::fs::remove_dir_all(&root).expect("an earlier root removed");
            }
            std::fs::create_dir_all(root.join("install")).expect("a root made");
            Self(root)
        }

        fn write(&self, name: &str, bytes: &[u8]) {
            std::fs::write(self.0.join("install").join(name), bytes).expect("a marker written");
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).expect("the root removed");
        }
    }

    #[test]
    fn only_a_plain_operation_id_of_the_marker_is_named() {
        let marker = br#"{"operation_id": "cfg-1700000000000-a1", "kind": "config_replace", "started_at_unix_ms": 1}"#;
        assert_eq!(operation_id_of(marker).as_deref(), Some("cfg-1700000000000-a1"));
        for bytes in [&br#"{"kind": "config_replace"}"#[..], br#"{"operation_id": "a b"}"#, br#"{"operation_id": 7}"#, b"{", b""] {
            assert_eq!(operation_id_of(bytes), None);
        }
    }

    #[test]
    fn a_root_with_no_operation_is_idle() {
        let root = Root::new("idle");
        assert_eq!(install_state(&root.0), InstallState::Idle);
        root.write("writer.lock", b"");
        assert_eq!(clear_to_run(&root.0, Duration::from_millis(1)), InstallState::Idle);
    }

    #[test]
    fn an_operation_left_unfinished_says_so_whatever_its_marker_holds() {
        let root = Root::new("unfinished");
        root.write("current.json", br#"{"operation_id": "op-a", "kind": "deploy", "started_at_unix_ms": 1}"#);
        assert_eq!(install_state(&root.0), InstallState::Unfinished { kind: Some("deploy".to_owned()) });
        // The lock is free beside it: what finishes that operation may run.
        assert_eq!(
            lock_at_rest(&root.0, Duration::from_millis(1)),
            InstallState::Unfinished { kind: Some("deploy".to_owned()) }
        );
        // Not written atomically: empty or cut short is an operation under way all the same.
        root.write("current.json", b"");
        assert_eq!(install_state(&root.0), InstallState::Unfinished { kind: None });
        root.write("current.json", br#"{"operation_id": "op-a", "ki"#);
        assert_eq!(install_state(&root.0), InstallState::Unfinished { kind: None });
    }

    #[test]
    fn a_held_writer_lock_is_the_installer_at_work_and_a_tried_one_is_let_go() {
        let root = Root::new("working");
        root.write("writer.lock", b"");
        let lock = root.0.join("install").join("writer.lock");
        let installer = File::open(&lock).expect("the lock file");
        installer.lock().expect("the installer's hold");
        assert_eq!(install_state(&root.0), InstallState::Working);
        assert_eq!(lock_at_rest(&root.0, Duration::from_millis(1)), InstallState::Working);
        installer.unlock().expect("the installer lets go");
        assert_eq!(install_state(&root.0), InstallState::Idle);
        // The try let go of it: the installer takes it again at once.
        installer.try_lock().expect("the lock free after a try");
        installer.unlock().expect("let go again");
    }
}
