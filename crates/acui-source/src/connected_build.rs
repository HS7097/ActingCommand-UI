// SPDX-License-Identifier: GPL-3.0-only
//! Capabilities for an operation that must be tied to the running build. An installation
//! guard can also admit a retained build, and a legacy state root can name a different
//! installation. Neither makes the configured program's manifest evidence of this owner.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use actingcommand_contract::RuntimeInfo;
use actingcommand_host_metrics::{
    loopback_listener, process_image, LoopbackListener, ProcessImage,
};
use actingcommand_runtime_client::RuntimeClient;
use acui_host::digest::{is_sha256, sha256_file, Hasher};

use crate::{declared_max, RuntimeFacts, RUNTIME_PROGRAMS};

const DAEMON: &str = "actingcommand-actingd.exe";
const MANIFEST: &str = "BUILD-MANIFEST.json";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Owner {
    facts: RuntimeFacts,
    port: u16,
    started: u64,
    image: ProcessImage,
}

impl Owner {
    fn reached(info: &RuntimeInfo) -> Result<Self, String> {
        if info.host() != "127.0.0.1" || info.pid() == 0 || info.port() == 0 {
            return Err("no local Runtime endpoint to verify".into());
        }
        let listener = loopback_listener(info.port())
            .map_err(|code| format!("could not identify Runtime listener: {code}"))?;
        if listener != LoopbackListener::Process(info.pid()) {
            return Err("the Runtime is not the sole owner of its endpoint".into());
        }
        let image = process_image(info.pid()).ok_or("could not verify the Runtime image")?;
        Ok(Self {
            facts: RuntimeFacts::of(info),
            port: info.port(),
            started: info.started_at_unix_ms(),
            image,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    size: u64,
    created: SystemTime,
    modified: SystemTime,
}

fn stamp(path: &Path) -> Result<Stamp, String> {
    let meta = path.metadata().map_err(|error| error.to_string())?;
    Ok(Stamp {
        size: meta.len(),
        created: meta.created().map_err(|error| error.to_string())?,
        modified: meta.modified().map_err(|error| error.to_string())?,
    })
}

impl Stamp {
    fn existed_at(&self, started: u64) -> bool {
        // ProcessImage uses Windows FILETIME (100 ns since 1601), not the
        // Runtime's own startup clock. A replacement is not the running image.
        const UNIX_START: u64 = 116_444_736_000_000_000;
        let Some(ticks) = started.checked_sub(UNIX_START) else {
            return false;
        };
        [self.created, self.modified].into_iter().all(|time| {
            time.duration_since(SystemTime::UNIX_EPOCH)
                .is_ok_and(|d| d.as_nanos() / 100 <= u128::from(ticks))
        })
    }
}

/// The folder whose manifest may vouch for the connected Runtime's revisions (the `Status` asks
/// of `runtime-client` 49 and 53): `<checked root>\runtime`, while every connection is checked
/// against that root (`guarded`, `crate::guard_connections`). The checked root is the root in root
/// mode, and from acui.toml the root of a standard pair (`place::checked_root`). None otherwise:
/// nothing is asked beyond the plain status. [`ConnectedBuild::verify_in`] then binds the
/// connected process to that folder's manifest.
pub(crate) fn vouching_folder(checked_root: Option<&Path>, guarded: bool) -> Option<PathBuf> {
    checked_root.filter(|_| guarded).map(crate::place::programs_of)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConnectedBuild {
    owner: Owner,
    program: PathBuf,
    stamp: Stamp,
    manifest_hash: String,
    pub config: u64,
    pub client: u64,
    client_min: Option<u64>,
}

fn canonical(path: &Path) -> Result<PathBuf, String> {
    path.canonicalize()
        .map_err(|error| format!("Runtime program location: {error}"))
}

fn verify_pair(folder: &Path, program: &Path, manifest: &Path) -> Result<(), String> {
    if program != folder.join(DAEMON) || manifest != folder.join(MANIFEST) {
        return Err("the running program and the selected manifest are not a pair".into());
    }
    Ok(())
}

fn capabilities(bytes: &[u8], hash: &str, size: u64) -> Result<(u64, u64, Option<u64>), String> {
    let manifest: serde_json::Value =
        serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .map_err(|error| error.to_string())?;
    if manifest["repository"] != "HS7097/ActingCommand-Runtime"
        || manifest["runtime_payload_layout"] != "distribution-v1"
    {
        return Err("not a Runtime distribution manifest".into());
    }
    let files = manifest["files"]
        .as_array()
        .ok_or("missing Runtime files")?;
    let mut matches = files.iter().filter(|f| {
        f["path"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case(DAEMON))
    });
    let file = matches
        .next()
        .ok_or("Runtime executable missing from manifest")?;
    if matches.next().is_some()
        || !is_sha256(hash)
        || !file["sha256"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case(hash))
        || file["size_bytes"].as_u64() != Some(size)
    {
        return Err("Runtime executable does not match its manifest".into());
    }
    Ok((
        declared_max(bytes, "actingd-config")?,
        declared_max(bytes, "runtime-client")?,
        manifest["interfaces"]["speaks"]["runtime-client"].as_array()
            .filter(|range| range.len() == 2)
            .and_then(|range| range[0].as_u64()),
    ))
}

impl ConnectedBuild {
    pub fn includes_client(&self, revision: u64) -> bool {
        self.client_min.is_some_and(|min| min <= revision && revision <= self.client)
    }

    pub fn epoch(&self) -> &str {
        &self.owner.facts.owner_epoch
    }

    /// Off the event loop. The slow lane reuses only an already verified digest for
    /// this exact process, file and manifest. An explicit change checks the bytes afresh.
    /// Against the folder of the programs this run names (`RUNTIME_PROGRAMS`).
    pub fn verify(client: &RuntimeClient, prior: Option<&Self>) -> Result<Self, String> {
        let named = RUNTIME_PROGRAMS
            .get()
            .ok_or("no Runtime program directory")?;
        Self::verify_in(client, prior, named)
    }

    /// `verify` against `programs`, the folder whose `BUILD-MANIFEST.json` must describe the
    /// connected process: its program is `<programs>\actingcommand-actingd.exe`, its listener,
    /// pid, creation time and image stay the same through the read, and neither file is newer
    /// than the process. Nothing of root mode is asked here: the caller names the folder.
    pub fn verify_in(client: &RuntimeClient, prior: Option<&Self>, programs: &Path) -> Result<Self, String> {
        let info = client.runtime_info();
        let owner = Owner::reached(info)?;
        let folder = canonical(programs)?;
        let program = canonical(Path::new(&owner.image.path))?;
        let manifest = folder.join(MANIFEST);
        verify_pair(&folder, &program, &canonical(&manifest)?)?;
        let initial = stamp(&program)?;
        if !initial.existed_at(owner.image.created_at_windows_100ns)
            || !stamp(&manifest)?.existed_at(owner.image.created_at_windows_100ns)
        {
            return Err("Runtime program or manifest newer than the running process".into());
        }
        let bytes = std::fs::read(&manifest).map_err(|error| error.to_string())?;
        let mut digest = Hasher::new();
        digest
            .write_all(&bytes)
            .map_err(|error| error.to_string())?;
        let manifest_hash = digest.finish().0;
        if let Some(known) = prior.filter(|p| {
            p.owner == owner
                && p.program == program
                && p.stamp == initial
                && p.manifest_hash == manifest_hash
        }) {
            return Ok(known.clone());
        }
        let (hash, size) = sha256_file(&program, &mut |_| {}).map_err(|error| error.to_string())?;
        let (config, client, client_min) = capabilities(&bytes, &hash, size)?;
        if size != initial.size
            || stamp(&program)? != initial
            || Owner::reached(info)? != owner
            || canonical(&manifest)? != manifest
            || std::fs::read(&manifest).map_err(|error| error.to_string())? != bytes
        {
            return Err("the Runtime or its manifest changed during verification".into());
        }
        Ok(Self {
            owner,
            program,
            stamp: initial,
            manifest_hash,
            config,
            client,
            client_min,
        })
    }

    #[cfg(test)]
    pub(crate) fn sample(epoch: &str, config: u64) -> Self {
        Self {
            owner: Owner {
                facts: RuntimeFacts {
                    pid: 1,
                    owner_epoch: epoch.to_owned(),
                },
                port: 1,
                started: 1,
                image: ProcessImage {
                    path: DAEMON.into(),
                    created_at_windows_100ns: 1,
                },
            },
            program: DAEMON.into(),
            stamp: Stamp {
                size: 1,
                created: SystemTime::UNIX_EPOCH,
                modified: SystemTime::UNIX_EPOCH,
            },
            manifest_hash: "test".into(),
            config,
            client: 46,
            client_min: Some(18),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_legacy_override_or_a_retained_build_cannot_borrow_another_manifest() {
        let root = Path::new("selected");
        let folder = root.join("runtime");
        let manifest = folder.join(MANIFEST);
        let program = folder.join(DAEMON);
        assert_eq!(verify_pair(&folder, &program, &manifest), Ok(()));
        for other in [
            PathBuf::from("other").join("runtime"),
            root.join("install/builds/old/runtime"),
        ] {
            assert!(verify_pair(&folder, &other.join(DAEMON), &manifest).is_err());
            assert!(verify_pair(&folder, &program, &other.join(MANIFEST)).is_err());
        }
    }

    /// The owner's everyday console opens from acui.toml with a standard pair, not with `--root`:
    /// its Runtime is vouched for by the same root's manifest as in root mode, and by nothing
    /// else. A pair that is no standard root's vouches for nothing, so nothing beyond the plain
    /// status is asked.
    #[test]
    fn root_mode_and_a_standard_pair_vouch_by_the_roots_own_manifest_and_no_other_pair_does() {
        use crate::place::{checked_root, PathsFrom};
        let root = if cfg!(windows) { PathBuf::from(r"X:\Installs\Ours") } else { PathBuf::from("/installs/Ours") };
        let config = root.join("actingd.config.json");
        let exe = root.join("runtime").join(DAEMON);
        let same = |one: &Path, other: &Path| one == other;
        let rooted = checked_root(PathsFrom::Root(root.as_path()), &same);
        let paired = checked_root(PathsFrom::Legacy { config: Some(config.as_path()), exe: Some(exe.as_path()) }, &same);
        for checked in [rooted, paired] {
            let folder = vouching_folder(checked.as_deref(), true).expect("the root's programs vouch");
            assert_eq!(folder, root.join("runtime"));
            let manifest = folder.join(MANIFEST);
            assert_eq!(verify_pair(&folder, &folder.join(DAEMON), &manifest), Ok(()));
            // What the check refused before it still refuses: a kept build, another root's program.
            let kept = root.join("install").join("builds").join("old").join("runtime").join(DAEMON);
            let other = root.join("other").join("runtime").join(DAEMON);
            for program in [kept, other] {
                assert!(verify_pair(&folder, &program, &manifest).is_err(), "{}", program.display());
            }
            assert_eq!(vouching_folder(checked.as_deref(), false), None, "without the connection check");
        }
        let elsewhere = root.join("tools").join(DAEMON);
        let other_config = root.join("other.config.json");
        for (named, program) in [
            (Some(config.as_path()), Some(elsewhere.as_path())),
            (Some(other_config.as_path()), Some(exe.as_path())),
            (None, Some(exe.as_path())),
        ] {
            let checked = checked_root(PathsFrom::Legacy { config: named, exe: program }, &same);
            assert_eq!(checked, None, "{named:?} {program:?}");
            assert_eq!(vouching_folder(checked.as_deref(), true), None);
        }
    }

    #[test]
    fn a_file_replaced_since_process_creation_does_not_prove_its_capabilities() {
        let start = 116_444_736_010_000_000;
        let before = SystemTime::UNIX_EPOCH;
        let after = before + std::time::Duration::from_secs(2);
        let stamp = Stamp {
            created: before,
            modified: before,
            size: 8,
        };
        assert!(stamp.existed_at(start));
        assert!(!Stamp {
            modified: after,
            ..stamp.clone()
        }
        .existed_at(start));
        assert!(!Stamp {
            created: after,
            ..stamp
        }
        .existed_at(start));
    }

    #[test]
    fn interface_numbers_without_the_one_matching_runtime_image_are_not_evidence() {
        let hash = "a".repeat(64);
        let file = serde_json::json!({"path": DAEMON, "sha256": hash, "size_bytes": 42});
        let mut manifest = serde_json::json!({
            "repository": "HS7097/ActingCommand-Runtime", "runtime_payload_layout": "distribution-v1",
            "files": [file], "interfaces": {"speaks": {"actingd-config": [5,70], "runtime-client": [18,41]}}
        });
        let bytes = manifest.to_string();
        assert_eq!(capabilities(bytes.as_bytes(), &hash, 42), Ok((70, 41, Some(18))));
        assert!(capabilities(bytes.as_bytes(), &"b".repeat(64), 42).is_err());
        assert!(capabilities(bytes.as_bytes(), &hash, 43).is_err());
        let mut build = ConnectedBuild::sample("owner", 79);
        for (range, allowed) in [
            (serde_json::json!([18, 48]), false),
            (serde_json::json!([18, 49]), true),
            (serde_json::json!([50, 51]), false),
            (serde_json::json!([null, 49]), false),
            (serde_json::json!([18, 49, 50]), false),
        ] {
            manifest["interfaces"]["speaks"]["runtime-client"] = range;
            let (_, max, min) = capabilities(manifest.to_string().as_bytes(), &hash, 42).unwrap();
            build.client = max;
            build.client_min = min;
            assert_eq!(build.includes_client(49), allowed);
        }
        manifest["files"].as_array_mut().unwrap().push(file);
        assert!(capabilities(manifest.to_string().as_bytes(), &hash, 42).is_err());
    }
}
