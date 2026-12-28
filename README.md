<p align="right"><strong>English</strong> · <a href="./README.zh-CN.md">简体中文</a></p>

<div align="center">

<img src="crates/acui-app/assets/acui-256.png" width="64" alt="ActingCommand UI">

<h1>ActingCommand UI</h1>

<p><strong>Native Windows console (Rust / Slint) and offline setup wizard</strong><br/><code>acui</code> controls scheduling through <a href="https://github.com/HS7097/ActingCommand-Runtime">Runtime</a> and displays each application's live frames, resource pools, tasks and goals; both ledger views are read-only, and exiting leaves <code>actingd</code> running</p>

<p>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-1f2328?style=flat-square&labelColor=0d1117" alt="Windows x64">
  <img src="https://img.shields.io/badge/ui-Rust%20%2F%20Slint-3b434b?style=flat-square&labelColor=0d1117" alt="Rust / Slint">
  <img src="https://img.shields.io/badge/release-v0.12.94%20pre--release-8a6d3b?style=flat-square&labelColor=0d1117" alt="v0.12.94 pre-release">
  <img src="https://img.shields.io/badge/license-GPL--3.0--only-2d333b?style=flat-square&labelColor=0d1117" alt="GPL-3.0-only">
  <a href="https://github.com/HS7097/ActingCommand-UI/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/HS7097/ActingCommand-UI/build.yml?branch=main&style=flat-square&label=CI&labelColor=0d1117" alt="CI"></a>
</p>

<p>
  <a href="https://github.com/HS7097/ActingCommand">Project overview</a> ·
  <a href="https://github.com/HS7097/ActingCommand-UI/releases">UI Releases</a> ·
  <a href="https://github.com/HS7097/ActingCommand-Runtime/releases">Runtime Releases</a> ·
  <a href="REFERENCE.md">Reference</a> ·
  <a href="model/">Offline modelling tool</a> ·
  <a href="https://github.com/HS7097/ActingCommand-UI/issues">Issues</a>
</p>

</div>

---

## Launch and offline ledger

Directory layout (PowerShell): `.\ui\` contains the extracted `acui-windows-<sha>.zip` verified against `SHA256SUMS`; `.\AC\` is an existing single-root installation.

```powershell
.\ui\acui.exe --root "$PWD\AC" --lang en
```

- `--root` selects the installation directory containing `actingd.config.json`.
- A standalone console can inspect a ledger copy offline: `.\ui\acui.exe --state-root <state-root-copy> --source offline`.

> [!NOTE]
> The UI distribution excludes the preassembled installation set required by `acsetup`. Emulator applications can be registered in one press from the console's **Add Application** panel (through the installation's own `actinglab.exe`), while handset applications register with Lab's `instance add`. The settings matrix switches backends in place (including Android handset `acipb` touch and capture), while quiet times, emulator start and idle actions live in each application's Auto Rules.

## Interfaces and compatibility

<details>
<summary><strong>UI v0.12.94 (pre-release · 2026-12-28) interface revision matrix</strong></summary>

<br/>

`v0.12.94` is built on Runtime commit `75bcaa34`, that of `v0.12.198`, and pairs with Runtime `v0.12.198`. It reads `ledger` 21, in which the ledger's own background check also records its progress, a round finished, a whole-file check stopped and a round overdue, the first three at info level (said in the ledger window, left out of its Errors view), 20, in which a live view's opening and its end are each recorded (the ledger window says "Live View Opened" and "Live View Ended"; how it ended and its frame counts are not on the pages the console reads), 19, in which a task diagnostic row's target may carry two colour readings, `color_share` and `color_compare` (read, not shown yet), and 18, in which an input intent may name the application whose window a plain tap was for (Workflow #515 NAMED-TAP); it speaks `runtime-client` 45, and the console itself sends no such tap. Of the requests that came with `runtime-client` 32 to 45 it sends the live view's four (34), the lift of a held task (36), the pools with the resource book (39), the goal page's needs with the book (41) and the schedule explanation with its held tasks (45), and none of the others (runs in pages, a realtime step, the realtime press and hand-over, the performance status with the ledger check). A Runtime that writes `ledger` 21 needs a console that reads it: one that reads only up to `ledger` 20 cannot open a ledger page holding such a row. Pressing **Add** in the **+ Add Application** panel really adds an application to the Runtime, which stays paused until it is resumed. The panel also deals with what an add leaves: **Finish the Operation** goes on with one stopped half-way (offered by a fresh read too, after the console started again), and **Release the Other Applications** releases those it still holds; each acts at one press. From v0.12.90 **Hold to Undo This Add** takes the application this console just added out again, through the Lab's `instance remove`, without a restart; a removal only a restart could make is not made, and the panel says so. From v0.12.85 an application's Auto Rules offer **Rest at Home** (`return_home`) as what to do when idle, and how long it must be free before it does: it goes to the game's home page and never closes the game or the emulator. The Runtime must declare `actingd-config` 57, or 58 for an application that shares its device; with an older one the choice is not offered, and the panel says why. From v0.12.86 the ledger window also says in words when an application that was free long enough to rest was not rested, and why, and when an emulator's touch or capture stays slow, is still slow after the emulator started again, or is back to normal; and Return or Space presses no button or choice that writes, a click does. From v0.12.87 the picture shows the device's live view once it gives a frame (Runtime `v0.12.182` or later): read straight from memory the Runtime shares, never through the disk, at up to 60 frames a second while the device streams, or as often as its work takes a frame. Until then, or when it cannot open, the stored picture shows as before, with a line saying why; a live frame that stopped coming is said to be an old picture after half a minute, unless the view follows a stream, whose still screen is the screen now. Nothing is drawn on a live frame. From v0.12.88 a Daily Tasks row with a task a failure holds offers **Hold to Release (Checked)**, which lets the Runtime schedule it again when it is next due (Runtime `v0.12.183` or later); and Daily Tasks and Goals, shown again for an application already seen, come back at once with what was last read, said to be refreshing (nothing on them can be pressed meanwhile), while the page looked at is read before anything else. From v0.12.89 the problem report reaches back the last hour, 24 hours or 7 days, as picked, and the Settings page lists the external runners the configuration registers, with each one's files checked and its last run (Runtime `v0.12.190` or later). From v0.12.90 they are added, updated and removed there too, through the Lab (Runtime `v0.12.191` or later): a declaration file and its folders picked, what would be written shown first, then held to confirm; a change only a restart could apply is shown as the command to run, never run here. From v0.12.91 an update is always made from the runner's declaration again, as the Lab of `v0.12.194` asks, which is also how a program is checked again after it upgraded; beside a pool the resource bar says what the resource book makes the scheduler read, where the book is on (Runtime `v0.12.192` or later); the Settings page names each application's standby package and whether a shared device rests on it (read only); the ledger window words the new records of resting a shared device, of an external program's adb commands refused and of the adb server changing, and a card says when a task waits for an external program not attached to its application; and Settings has **I'm a developer / I know what I'm doing**, also on the setup wizard's Options page: a gate for the switches only a developer should see, of which there is none yet. From v0.12.92 an application's Auto Rules name the standby package it rests by, chosen from those its game registers, or none so that it rests at home, through the Lab (Runtime `v0.12.193` or later); the Goals page marks a holding the scheduler takes from the resource book rather than a reading (Runtime `v0.12.193` or later); and an external runner is attached to one application, in that application's Auto Rules or when it is added: one copy (its folder) serves one application only, a refusal says which application holds the copy and what still points at it, and a finished change names the tasks still paused by their own rule, each with **Hold to Release (Checked)** (Runtime `v0.12.194` or later). From this version the ledger window exports the problem report of one run alone, from an event of that run (Runtime `v0.12.195` or later); the setup wizard asks on its Options page **I'm a developer / I know what I'm doing** and **An agent harness is installed**, and with neither ticked does not install the Lab's entries for agents (its two MCP programs), which the Settings page then says (Runtime `v0.12.195` or later); and an application a realtime takeover is operating says so on its card, **Being Operated**. From this version, with the developer declaration made, the Settings page has a **Developer** group: the adb gate's port (read only), how the gate stands and which programs it refused, how it acts, with the two settings that loosen it held to confirm, and the programs it lets through; when the gate first refuses a program, the ledger window says so to everyone, who it was and how to let it through (Runtime `v0.12.197` or later). Daily Tasks offer **Hold to Release (Checked)** from the Runtime's own list of held tasks, so a task held behind another gate shows too, and one no longer in the catalog in use is said so with no button; the live view says until about when it follows a run, and under the picture which run a frame is of; and the ledger window words the Runtime's new records of a full disk, of a phone's link watch, of the adb gate and of display calibration (Runtime `v0.12.198` or later). Compatibility depends on declared interface revision ranges rather than matching version numbers:

| Interface | UI `v0.12.94` revisions | Pairing baseline (Runtime `v0.12.198`) |
|---|---|---|
| `actingd-config` | `[5, 77]` | `[5, 77]` |
| `ledger` | `[3, 21]` | `[3, 21]` |
| `runtime-client` | `[12, 45]` | `[18, 45]` |
| `runtime-outcomes` | `[1, 1]` | `[1, 1]` |

</details>

## References and licensing

- **Documentation & tools**: [Reference](https://github.com/HS7097/ActingCommand-UI/blob/main/REFERENCE.md) · [Offline modelling tool](https://github.com/HS7097/ActingCommand-UI/tree/main/model) · [Report an issue](https://github.com/HS7097/ActingCommand-UI/issues)

<details>
<summary>Project roster</summary>

<br/>

| Role | Member / Models |
|---|---|
| Chief Executive Officer & Chairman | HS7097 |
| Chief Technology Officer & Chief Architect | Claude Opus 5.5 · GPT‑6 Astra · Claude Fable 5.2 · Claude Fable 5.1 · Claude Fable 5 · GPT‑5.5 |
| Board Secretary & Chief Audit Officer | Claude Opus 5.5 · GPT‑6.3 Astra · Claude Fable 5.2 · Claude Fable 5.1 · Claude Fable 5 · Claude Opus 4.8 · Gemini‑4 Neon |
| Principal Engineer | GPT‑6 Astra · Claude Opus 5.5 · GPT‑5.6 Sol · GPT‑5.5 |
| Director of Fleet Operations | Gemini‑4 Neon · Gemini‑4 Carbon · GPT‑6 Astra |
| Fleet Supervisor | GPT‑6 Sol Daybreak · GPT‑5.6 Sol Daybreak · DeepSeek V4.1 Flash 1017 |
| Business Operations Lead | Gemini‑4 Carbon · Gemini‑4 Argon · Gemini‑4 Neon · Gemini‑4 Hydrogen |

</details>

---

[GPL-3.0-only](LICENSE) · [Slint](https://slint.dev) is used under GPLv3. The UI combines with AGPL-3.0-only Runtime components under GPLv3 section 13. See the [license policy](https://github.com/HS7097/ActingCommand/blob/main/LICENSE_POLICY.md).
