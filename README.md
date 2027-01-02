<p align="right"><strong>English</strong> · <a href="./README.zh-CN.md">简体中文</a></p>

<div align="center">

<img src="crates/acui-app/assets/acui-256.png" width="64" alt="ActingCommand UI">

<h1>ActingCommand UI</h1>

<p><strong>Windows console and offline setup wizard</strong> · Windows 10 / 11 x64 · Rust / Slint</p>

<p>
  <a href="https://github.com/HS7097/ActingCommand">Project overview</a> ·
  <a href="https://github.com/HS7097/ActingCommand-UI/releases/tag/v0.12.98">Download UI v0.12.98 (pre-release)</a> ·
  <a href="REFERENCE.md">Reference</a> ·
  <a href="https://github.com/HS7097/ActingCommand-UI/issues">Report an issue</a>
</p>

</div>

`acui.exe` is a desktop client for the [Runtime](https://github.com/HS7097/ActingCommand-Runtime). The Runtime schedules tasks and operates devices. Starting a single-root installation, registering applications and exporting reports use the installation's `tools\actinglab.exe`. Closing the UI leaves `actingd` running.

## Distribution and entry points

[v0.12.98](https://github.com/HS7097/ActingCommand-UI/releases/tag/v0.12.98) ships `acui-windows-<sha>.zip` and `SHA256SUMS`, where `<sha>` is the full UI commit SHA. The ZIP contains `acui.exe`, `acsetup.exe`, `BUILD-MANIFEST.json`, the license and English README. The Runtime, install set and modelling tool are separate. After verification and extraction to `.\console`, run these examples independently:

```powershell
.\console\acui.exe --root "$PWD\AC" --lang en
.\console\acui.exe --root "$PWD\AC" --source online --tab errors
.\console\acui.exe --state-root "$PWD\state-copy" --source offline --tab events
.\console\acsetup.exe check-set --set "$PWD\install-set"
```

- **Single root:** `--root` names an absolute path containing `actingd.config.json`, `runtime\BUILD-MANIFEST.json` and `runtime\actingcommand-actingd.exe`. An installed `ui\acui.exe` detects its root. The configuration supplies `state_root`.
- **GlobalLedger:** `--source` selects the ledger reader only. `auto` offers manual offline access if the connection fails; `online` uses Runtime IPC; `offline` opens a state snapshot directly. Inspect copies from outside an installation. `--tab` accepts `events / observation / changes / errors / health / lab`.
- **New installation:** `acsetup.exe` opens the offline wizard without arguments. `check-set` verifies only. A [v0.12 install set](https://github.com/HS7097/ActingCommand-UI/blob/v0.12.98/tools/make_install_set.py) needs `install-set.json`, Runtime / Tools / UI ZIPs, standard packages, vision files and licenses. The wizard downloads nothing. [Umbrella v0.11.4](https://github.com/HS7097/ActingCommand/releases/tag/v0.11.4) is a legacy suite. Pausing on first launch requires the wizard to start the Runtime. Selecting either the developer or agent harness option installs both MCP programs (`actinglab-mcp.exe` and `actingcommand-mcp-entry-g2.exe`). The wizard does not register MCP clients.

## v0.12.98 controls and diagnostics

| Scope | Capabilities and limits |
|---|---|
| Scheduling | Pause or resume globally, per shared device or per application. Inspect candidate reasons, toggle package scheduling for future runs and release failure holds for the next due evaluation. |
| Goals and policies | Pool and material readings, amounts used by the scheduler, target quantities and package variables. Quiet hours, emulator autostart, return to the home screen when idle, standby packages, performance presets and the emulator host's desktop at the next launch. |
| Applications and devices | New MuMu applications start paused. Resume interrupted additions or undo the last one if removal needs no restart. Reconnect, self-check and switch touch or capture backends (including `acipb` on Android). Register phone applications via Lab `instance add` in an existing installation. The wizard sets USB Android applications to `available: false` (no scheduling) and does not support iOS setup. |
| External runners | Check declared files and the last run. Preview and confirm registration changes. Each program directory serves one application; changes requiring a restart only show the command. Developer settings expose adb gate status, mode and allowlist. |
| Frames and diagnostics | Live View maps shared memory read-only (up to 60 fps with a stream, otherwise at the task's capture rate) and falls back to stored frames when unavailable. Filter the ledger by application, task or ID. Inspect verified screenshots with recognition and input overlays. Lab exports local reports for errors in a time window or a single run, with optional screenshots. |

[Source on main](crates/): `acui-app` windows, `acui-model` view models, `acui-rows` contract types and display rows, `acui-source` data access, `acui-host` shared host and Lab adapters, `acui-wizard` setup, `acui-glass` native window frames. Technical logs: `%LOCALAPPDATA%\ActingCommand\logs`.

## Interface compatibility

[Build dependencies](Cargo.toml) pin [Runtime 5ebf5782](https://github.com/HS7097/ActingCommand-Runtime/commit/5ebf5782a3ec5cf89ed1055147036898f5333d31). See the [source interface ranges](component-interfaces.json) for this build. The release comparison below describes UI .98, which is this build. The [four single-root checks](crates/acui-wizard/src/manifest.rs) concern revision ranges. Individual operations also depend on the installed Runtime and Lab.

When the connected Runtime's own build manifest declares [client revision 53](https://github.com/HS7097/ActingCommand-Runtime/blob/7cc0893a59fe4741b38d8294e8c87e42e6240565/contracts/runtime-config.md#L2604-L2653), an application's standby section in Auto Rules, the shared device section and the phone devices page show the standby state read-only: whether the application rests and where, a standby package set aside and until when, the next work and the app its device rests on. This is what the Runtime holds in memory; the device is not checked. While the idle check is busy, the last reading stays with a note. Nothing here changes a setting.

On the phone devices page, **Read USB Devices** can compare active registrations and the binding file with one USB listing on [client revision 50 and a compatible Lab](https://github.com/HS7097/ActingCommand-Runtime/blob/3376f11006e43ea1fc7dcd927a51bee6b5afc022/contracts/device-binding.md#L507-L535). Refreshing application status does not scan USB. An unlisted phone may still be bound. This comparison does not change any binding.

When the connected Runtime declares [client revision 51](https://github.com/HS7097/ActingCommand-Runtime/blob/70ec0553938ebdabe465a20d6b5ba75721f52070/contracts/device-binding.md#L779-L821) and the installed Lab lists `instance binding`, **Change Phone…** beside an ungrouped phone application reads USB again with a review ticket. Pick a connected, unused phone of the same system, or Unbind, and hold **Confirm** within a minute of that read (`phones_review_seconds` in `acui.toml`, 20–600). Any change of status, a new read or leaving the page closes the review sooner; the Lab checks the ticket again when it writes. With [revision 52](https://github.com/HS7097/ActingCommand-Runtime/blob/70ec0553938ebdabe465a20d6b5ba75721f52070/contracts/device-binding.md#L823-L860) and `instance group-binding`, **Move Group…** moves every member of a named group, including a group of one, to another phone in one operation. One hold sends once. The page shows `applied` and `restart_required` from the Lab's answer and reports "in effect" only after a fresh comparison shows the new binding both active and in the file. An unresolved change shows its operation ID and the `op resume` command and is never sent again.

With [client revision 49](https://github.com/HS7097/ActingCommand-Runtime/blob/676d868aca228eb12b1a1f5f7efbafc3f4927b80/contracts/scheduling-pause.md#L1033-L1056) on the connected Runtime, the console can show the time left on a takeover and distinguish a battle finishing after hand-back. Reaching a deadline does not confirm that scheduling resumed. A pause reason alone does not identify a takeover.

**Device windows in this source build.** Click the picture in Live View to open a resizable window for that device. [Viewing](https://github.com/HS7097/ActingCommand-Runtime/blob/f099952d7d7c93f0cc8cb0e6c032edffaf75511c/contracts/live-view.md#L24-L60) requires Runtime client revision 47 or later and a running emulator or bound Android phone. It does not pause tasks. Selecting another app in the console leaves the window on its original device.

Device windows start in **View only**. With [client revision 48](https://github.com/HS7097/ActingCommand-Runtime/blob/f099952d7d7c93f0cc8cb0e6c032edffaf75511c/contracts/live-view.md#L63-L112), select **Take control** and wait for a grant. On a supported MuMu or Android setup, use the left mouse button to click, hold or drag once on the [fresh capture](https://github.com/HS7097/ActingCommand-Runtime/blob/f099952d7d7c93f0cc8cb0e6c032edffaf75511c/contracts/live-view.md#L131-L155). Touchscreen gestures are disabled. The window takes its own captures and has no refresh button: one after control is granted, one after each action's result, and one whenever the capture nears its expiry while the window is in front with the pointer over it. A press on an expired capture is not sent; a new capture is taken, so look and press again. A press in the moment a new capture appears is not sent either. These times are settings in `acui.toml` (see the reference). If the result is uncertain, check the device and ledger before acting again. **Release and close** returns only this window's control. With `device_window_video_press = "on"` in `acui.toml` (off by default) and a Runtime that declares [client revision 57](https://github.com/HS7097/ActingCommand-Runtime/blob/5ebf5782a3ec5cf89ed1055147036898f5333d31/contracts/live-view.md#L296-L445), **Take control** works on the live video itself: no captures, the video keeps playing, and each click, hold or drag is sent once the mouse button comes up, on the frame shown as it went down.

| Interface | [UI .98](https://github.com/HS7097/ActingCommand-UI/blob/v0.12.98/component-interfaces.json) | [Runtime .204](https://github.com/HS7097/ActingCommand-Runtime/blob/v0.12.204/distribution/windows/component-interfaces.json) | [Runtime .205](https://github.com/HS7097/ActingCommand-Runtime/blob/v0.12.205/distribution/windows/component-interfaces.json) | Check |
|---|---|---|---|---|
| `actingd-config` | 5–79 | 5–79 | 5–83 | Ranges overlap |
| `runtime-client` | 12–53 | 18–52 | 18–55 | Ranges overlap |
| `ledger` | 3–21 | 3–21 | 3–21 | UI reads the Runtime's highest revision |
| `runtime-outcomes` | 1 | 1 | 1 | UI reads the Runtime's highest revision |

Use each artifact's `BUILD-MANIFEST.json`. A bundle's maximum `package` revision must separately fall within the Runtime's range. Neither UI program reads an A/B selection. The UI declares `install-selection [0, 0]`; Runtime .202 rejects A/B roots.

Attach an external runner by folder after adding an application, or register a local copy per application through a host supplied in the install set. After selecting a game and server in the wizard, request the offline standby list from the set’s Lab (.200 or later). Standby packages are optional and off by default. Reconnecting never accepts an emulator rename.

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
