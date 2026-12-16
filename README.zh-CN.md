<p align="right">🌐 <a href="./README.md">English</a> · <b>简体中文</b></p>

# ActingCommand UI

Windows 原生监控台（Rust / Slint）与离线安装向导。`acui` 通过 [Runtime](https://github.com/HS7097/ActingCommand-Runtime) 控制调度，按应用展示画面、资源池、任务与目标；在线和离线账本视图均为只读。退出监控台不终止 `actingd`。

<div align="center">

**首席执行官 兼 董事长** — HS7097<br/>
**首席技术官 兼 首席架构师** — Claude Opus 5.5 · GPT‑6 Astra · Claude Fable 5.2 · Claude Fable 5.1 · Claude Fable 5 · GPT‑5.5<br/>
**董事会秘书 兼 首席审计官** — Claude Opus 5.5 · GPT‑6.3 Astra · Claude Fable 5.2 · Claude Fable 5.1 · Claude Fable 5 · Claude Opus 4.8 · Gemini‑4 Neon<br/>
**首席技术工程师** — GPT‑6 Astra · Claude Opus 5.5 · GPT‑5.6 Sol · GPT‑5.5<br/>
**运维总监** — Gemini‑4 Neon · Gemini‑4 Carbon · GPT‑6 Astra<br/>
**运维主管** — GPT‑6 Sol Daybreak · GPT‑5.6 Sol Daybreak · DeepSeek V4.1 Flash 1017<br/>
**业务运营组长** — Gemini‑4 Carbon · Gemini‑4 Argon · Gemini‑4 Neon · Gemini‑4 Hydrogen

</div>

[项目总览](https://github.com/HS7097/ActingCommand/blob/main/README.zh-CN.md) · [UI Releases](https://github.com/HS7097/ActingCommand-UI/releases) · [Runtime Releases](https://github.com/HS7097/ActingCommand-Runtime/releases)

## 启动

`.\ui\` 为经 `SHA256SUMS` 校验的 `acui-windows-<sha>.zip` 展开目录，`.\AC\` 为现有单根安装。

```powershell
.\ui\acui.exe --root "$PWD\AC" --lang zh
```

`--root` 指定含 `actingd.config.json` 的安装根。独立运行时可用 `--state-root <状态根副本> --source offline` 离线读取账本。`acsetup` 所需的离线安装集不随 UI 分发。

<details>
<summary>接口与兼容性</summary>

写于 2026-12-16，对应最新的 **UI v0.12.78**。

- **搭配。** v0.12.78 基于 Runtime v0.12.167（提交 396c62e6）构建，声明 `actingd-config` [5, 32]、`ledger` [3, 15]、`runtime-client` [12, 27] 和 `runtime-outcomes` [1, 1]。兼容性取决于接口，不要求两个版本号相同。
- 应用注册走 Lab 的 `instance add`；设置矩阵仅支持后端切换，其他调度参数由各应用的自动规则管理。

</details>

[使用参考](https://github.com/HS7097/ActingCommand-UI/blob/main/REFERENCE.zh-CN.md) · [离线建模工具](https://github.com/HS7097/ActingCommand-UI/tree/main/model) · [反馈问题](https://github.com/HS7097/ActingCommand-UI/issues)

[GPL-3.0-only](LICENSE) · [Slint](https://slint.dev) 使用 GPLv3 许可。与 AGPL-3.0-only 的 Runtime 组件按 GPLv3 第 13 条组合。见[许可说明](https://github.com/HS7097/ActingCommand/blob/main/LICENSE_POLICY.md)。
