<p align="right"><strong>English</strong> · <a href="./README.zh-CN.md">简体中文</a></p>

<div align="center">

<img src="crates/acui-app/assets/acui-256.png" width="64" alt="ActingCommand UI">

<h1>ActingCommand UI</h1>

<p><strong>Windows console and offline setup wizard</strong> · Windows 10 / 11 x64 · Rust / Slint</p>

<p>
  <a href="https://github.com/HS7097/ActingCommand">Project overview</a> ·
  <a href="https://github.com/HS7097/ActingCommand-UI/releases/tag/v0.12.94">Download UI v0.12.94 (pre-release)</a> ·
  <a href="REFERENCE.md">Reference</a> ·
  <a href="https://github.com/HS7097/ActingCommand-UI/issues">Report an issue</a>
</p>

</div>

`acui.exe` is a desktop client for the [Runtime](https://github.com/HS7097/ActingCommand-Runtime). The Runtime schedules tasks and operates devices. Application registration and report export use the installation's `tools\actinglab.exe`. Closing the UI leaves `actingd` running.

## Distribution and entry points

[v0.12.94](https://github.com/HS7097/ActingCommand-UI/releases/tag/v0.12.94) ships `acui-windows-<sha>.zip` and `SHA256SUMS`, where `<sha>` is the full UI commit SHA. The ZIP contains `acui.exe`, `acsetup.exe`, `BUILD-MANIFEST.json`, the license and English README. The Runtime, install set and modelling tool are separate. After verification and extraction to `.\console`, run these examples independently:

```powershell
.\console\acui.exe --root "$PWD\AC" --lang en
.\console\acui.exe --root "$PWD\AC" --source online --tab errors
.\console\acui.exe --state-root "$PWD\state-copy" --source offline --tab events
.\console\acsetup.exe check-set --set "$PWD\install-set"
```

- **Single root:** `--root` names an absolute path containing `actingd.config.json`, `runtime\BUILD-MANIFEST.json` and `runtime\actingcommand-actingd.exe`. An installed `ui\acui.exe` detects its root. The configuration supplies `state_root`.
- **GlobalLedger:** `--source` selects the ledger reader only. `auto` offers manual offline access if the connection fails; `online` uses Runtime IPC; `offline` opens a state snapshot directly. Inspect copies from outside an installation. `--tab` accepts `events / observation / changes / errors / health / lab`.
- **New installation:** `acsetup.exe` opens the offline wizard without arguments. `check-set` verifies only. A [v0.12 install set](https://github.com/HS7097/ActingCommand-UI/blob/v0.12.94/tools/make_install_set.py) needs `install-set.json`, Runtime / Tools / UI ZIPs, standard packages, vision files and licenses. The wizard downloads nothing. [Umbrella v0.11.4](https://github.com/HS7097/ActingCommand/releases/tag/v0.11.4) is a legacy suite. Pausing on first launch requires the wizard to start the Runtime. Selecting either the developer or agent harness option installs both MCP programs (`actinglab-mcp.exe` and `actingcommand-mcp-entry-g2.exe`). The wizard does not register MCP clients.

## v0.12.94 controls and diagnostics

| Scope | Capabilities and limits |
|---|---|
| Scheduling | Pause or resume globally, per shared device or per application. Inspect candidate reasons, toggle package scheduling for future runs and release failure holds for the next due evaluation. |
| Goals and policies | Pool and material readings, amounts used by the scheduler, target quantities and package variables. Quiet hours, emulator autostart, return to the home screen when idle, standby packages, performance presets and the emulator host's desktop at the next launch. |
| Applications and devices | New MuMu applications start paused. Resume interrupted additions or undo the last one if removal needs no restart. Reconnect, self-check and switch touch or capture backends (including `acipb` on Android). Register phone applications via Lab `instance add` in an existing installation. The wizard sets USB Android applications to `available: false` (no scheduling) and does not support iOS setup. |
| External runners | Check declared files and the last run. Preview and confirm registration changes. Each program directory serves one application; changes requiring a restart only show the command. Developer settings expose adb gate status, mode and allowlist. |
| Frames and diagnostics | Live View maps shared memory read-only (up to 60 fps with a stream, otherwise at the task's capture rate) and falls back to stored frames when unavailable. Filter the ledger by application, task or ID. Inspect verified screenshots with recognition and input overlays. Lab exports local reports for errors in a time window or a single run, with optional screenshots. |

[Source on main](crates/): `acui-app` windows, `acui-model` view models, `acui-rows` contract types and display rows, `acui-source` data access, `acui-host` shared host and Lab adapters, `acui-wizard` setup, `acui-glass` native window frames. Technical logs: `%LOCALAPPDATA%\ActingCommand\logs`.

## Interface compatibility

[Build dependencies](https://github.com/HS7097/ActingCommand-UI/blob/v0.12.94/Cargo.toml) pin [Runtime v0.12.198](https://github.com/HS7097/ActingCommand-Runtime/releases/tag/v0.12.198). [Runtime v0.12.202](https://github.com/HS7097/ActingCommand-Runtime/releases/tag/v0.12.202) also satisfies the [wizard's four single-root interface checks](https://github.com/HS7097/ActingCommand-UI/blob/v0.12.94/crates/acui-wizard/src/manifest.rs). This does not imply UI support for every newer Runtime feature.

| Interface | [UI .94](https://github.com/HS7097/ActingCommand-UI/blob/v0.12.94/component-interfaces.json) | [Runtime .198](https://github.com/HS7097/ActingCommand-Runtime/blob/v0.12.198/distribution/windows/component-interfaces.json) | [Runtime .202](https://github.com/HS7097/ActingCommand-Runtime/blob/v0.12.202/distribution/windows/component-interfaces.json) | Check |
|---|---|---|---|---|
| `actingd-config` | 5–77 | 5–77 | 5–78 | Ranges overlap |
| `runtime-client` | 12–45 | 18–45 | 18–46 | Ranges overlap |
| `ledger` | 3–21 | 3–21 | 3–21 | UI reads the Runtime's highest revision |
| `runtime-outcomes` | 1 | 1 | 1 | UI reads the Runtime's highest revision |

Use each artifact's `BUILD-MANIFEST.json`. A bundle's maximum `package` revision must separately fall within the Runtime's range. Single roots skip `install-selection`; Runtime .202 rejects A/B roots.

**[Unreleased main at a976b059](https://github.com/HS7097/ActingCommand-UI/compare/v0.12.94...a976b05958536902bb723eff3475c57cacb2d33a)** drops A/B selection reads. With a compatible Lab, attach a runner by folder after adding an application. The wizard can register local MAA copies per application through a host supplied in the set. Its [standby list](crates/acui-wizard/src/standby.rs) is still empty; the online console can select eligible registered packages.

## Offline modelling

[acmodel](model/README.md) runs independently from source. At the repository root, run `py -3.13 -I -B model\acmodel.py setup` (initial setup needs PyPI). Validate models with `check`; use a state snapshot for `run`, `economy`, `explain`, `export` and `bindings check`. See [commands](model/contracts/cli.md) and [formats](model/contracts/formats.md).

## License

[GPL-3.0-only](LICENSE) · [Slint](https://slint.dev) is used under GPLv3. The UI combines with AGPL-3.0-only Runtime components under GPLv3 section 13. See the [license policy](https://github.com/HS7097/ActingCommand/blob/main/LICENSE_POLICY.md).

## Project roster

Models are listed newest first within each role, by release date.

| Role | Member / Models |
|---|---|
| Chief Executive Officer & Chairman | HS7097 |
| Chief Technology Officer & Chief Architect | GPT‑6.3 Astra · Claude Fable 5.2 · Claude Opus 5.5 · GPT‑6 Astra · Claude Fable 5.1 · Claude Fable 5 · GPT‑5.5 |
| Board Secretary & Chief Audit Officer | GPT‑6.3 Astra · Gemini‑4 Neon · Claude Fable 5.2 · Claude Opus 5.5 · Claude Fable 5.1 · Claude Fable 5 · Claude Opus 4.8 |
| Principal Engineer | Claude Opus 5.6 · GPT‑6.3 Astra · Claude Opus 5.5 · GPT‑6 Astra · GPT‑5.6 Sol · GPT‑5.5 |
| Director of Fleet Operations | Gemini‑4 Neon · Gemini‑4 Carbon · GPT‑6 Astra |
| Fleet Supervisor | DeepSeek V4.1 Flash 1017 · GPT‑6 Sol Daybreak · GPT‑5.6 Sol Daybreak |
| Business Operations Lead | Gemini‑4 Neon · Gemini‑4 Hydrogen · Gemini‑4 Carbon · Gemini‑4 Argon |
