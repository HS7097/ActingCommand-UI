<p align="right">🌐 <b>English</b> · <a href="./README.zh-CN.md">简体中文</a></p>

# ActingCommand UI

Native Windows console (Rust / Slint) and offline setup wizard. `acui` controls scheduling through [Runtime](https://github.com/HS7097/ActingCommand-Runtime) and displays each application's screen, resource pools, tasks and goals. Both ledger views are read-only. Exiting the console leaves `actingd` running.

<div align="center">

**Chief Executive Officer & Chairman** — HS7097<br/>
**Chief Technology Officer & Chief Architect** — Claude Opus 5.5 · GPT‑6 Astra · Claude Fable 5.2 · Claude Fable 5.1 · Claude Fable 5 · GPT‑5.5<br/>
**Board Secretary & Chief Audit Officer** — Claude Opus 5.5 · GPT‑6.3 Astra · Claude Fable 5.2 · Claude Fable 5.1 · Claude Fable 5 · Claude Opus 4.8 · Gemini‑4 Neon<br/>
**Principal Engineer** — GPT‑6 Astra · Claude Opus 5.5 · GPT‑5.6 Sol · GPT‑5.5<br/>
**Director of Fleet Operations** — Gemini‑4 Neon · Gemini‑4 Carbon · GPT‑6 Astra<br/>
**Fleet Supervisor** — GPT‑6 Sol Daybreak · GPT‑5.6 Sol Daybreak · DeepSeek V4.1 Flash 1017<br/>
**Business Operations Lead** — Gemini‑4 Carbon · Gemini‑4 Argon · Gemini‑4 Neon · Gemini‑4 Hydrogen

</div>

[Project overview](https://github.com/HS7097/ActingCommand) · [UI Releases](https://github.com/HS7097/ActingCommand-UI/releases) · [Runtime Releases](https://github.com/HS7097/ActingCommand-Runtime/releases)

## Launch

`.\ui\` contains the extracted `acui-windows-<sha>.zip` verified against `SHA256SUMS`. `.\AC\` is an existing single-root installation.

```powershell
.\ui\acui.exe --root "$PWD\AC" --lang en
```

`--root` selects the installation containing `actingd.config.json`. A standalone console can read a ledger offline with `--state-root <state-root-copy> --source offline`. The UI distribution excludes the installation set required by `acsetup`.

<details>
<summary>Interfaces and compatibility</summary>

Written on 2026-12-16, for the newest release, **UI v0.12.78**.

- **Pairing.** v0.12.78 is built on Runtime v0.12.167 at commit 396c62e6, and declares `actingd-config` [5, 32], `ledger` [3, 15], `runtime-client` [12, 27] and `runtime-outcomes` [1, 1]. Compatibility depends on the interfaces, not matching version numbers.
- Register applications with Lab's `instance add`. The settings matrix switches backends only; other scheduling options live in each application's Auto Rules.

</details>

[Reference](https://github.com/HS7097/ActingCommand-UI/blob/main/REFERENCE.md) · [Offline modelling tool](https://github.com/HS7097/ActingCommand-UI/tree/main/model) · [Report an issue](https://github.com/HS7097/ActingCommand-UI/issues)

[GPL-3.0-only](LICENSE) · [Slint](https://slint.dev) is used under GPLv3. The UI combines with AGPL-3.0-only Runtime components under GPLv3 section 13. See the [license policy](https://github.com/HS7097/ActingCommand/blob/main/LICENSE_POLICY.md).
