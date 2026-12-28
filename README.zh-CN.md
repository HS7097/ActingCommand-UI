<p align="right"><a href="./README.md">English</a> · <strong>简体中文</strong></p>

<div align="center">

<img src="crates/acui-app/assets/acui-256.png" width="64" alt="ActingCommand UI">

<h1>ActingCommand UI</h1>

<p><strong>Windows 原生监控台（Rust / Slint）与离线安装向导</strong><br/><code>acui</code> 通过 <a href="https://github.com/HS7097/ActingCommand-Runtime">Runtime</a> 控制调度并按应用展示实时画面、资源池、任务与目标；在线与离线账本视图均为只读，退出监控台不终止 <code>actingd</code></p>

<p>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-1f2328?style=flat-square&labelColor=0d1117" alt="Windows x64">
  <img src="https://img.shields.io/badge/ui-Rust%20%2F%20Slint-3b434b?style=flat-square&labelColor=0d1117" alt="Rust / Slint">
  <img src="https://img.shields.io/badge/release-v0.12.94%20pre--release-8a6d3b?style=flat-square&labelColor=0d1117" alt="v0.12.94 pre-release">
  <img src="https://img.shields.io/badge/license-GPL--3.0--only-2d333b?style=flat-square&labelColor=0d1117" alt="GPL-3.0-only">
  <a href="https://github.com/HS7097/ActingCommand-UI/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/HS7097/ActingCommand-UI/build.yml?branch=main&style=flat-square&label=CI&labelColor=0d1117" alt="CI"></a>
</p>

<p>
  <a href="https://github.com/HS7097/ActingCommand/blob/main/README.zh-CN.md">项目总览</a> ·
  <a href="https://github.com/HS7097/ActingCommand-UI/releases">UI Releases</a> ·
  <a href="https://github.com/HS7097/ActingCommand-Runtime/releases">Runtime Releases</a> ·
  <a href="REFERENCE.zh-CN.md">使用参考</a> ·
  <a href="model/">离线建模工具</a> ·
  <a href="https://github.com/HS7097/ActingCommand-UI/issues">Issues</a>
</p>

</div>

---

## 启动与离线账本

目录约定（PowerShell）：`.\ui\` 为经 `SHA256SUMS` 校验的 `acui-windows-<sha>.zip` 展开目录，`.\AC\` 为现有单根安装。

```powershell
.\ui\acui.exe --root "$PWD\AC" --lang zh
```

- `--root` 指向包含 `actingd.config.json` 的安装根。
- 离线只读检视账本副本时可独立运行：`.\ui\acui.exe --state-root <状态根副本> --source offline`。

> [!NOTE]
> `acsetup` 消费预组装的离线安装集，该安装集不随 UI Releases 分发。模拟器应用可在监控台「添加应用」面板一键注册（经安装根自带的 `actinglab.exe` 完成），手机应用仍通过 Lab 的 `instance add` 注册；设置矩阵仅处理后端切换（含安卓真机 `acipb` 触控与取帧），免打扰、模拟器启动与空闲动作由各应用的自动规则管理。

## 接口与兼容性

<details>
<summary><strong>UI v0.12.94（预发布 · 2026-12-28）接口修订矩阵</strong></summary>

<br/>

`v0.12.94` 基于 Runtime 提交 `75bcaa34`（即 `v0.12.198`）构建，可与 Runtime `v0.12.198` 搭配；能读 `ledger` 21（账本自己的后台核对也记录进度、核完一轮、整份文件的核对中途停了、太久没核完一轮，前三种是 info 级；账本窗口照常列、配了话，「错误」视图里不出）、20（实时画面打开和结束各记一条，账本窗口写「实时画面打开了」「实时画面结束了」；怎么结束的、送了多少帧，监控台读到的页上没有）、19（任务诊断行的目标可以带两个颜色读数 `color_share`、`color_compare`，读得进，还不显示）和 18（输入意图可以写明一次普通点按是给哪个应用的窗口点的，Workflow #515 NAMED-TAP），并声明 `runtime-client` 45。监控台自己不发这种点按；`runtime-client` 32 到 45 带来的请求里，这一版发实时画面的四个（34）、放开被挂住的任务（36）、带账读池子（39）、带账读目标页的「需要」（41）和带挂着的任务读调度说明（45），其余（分页读运行、实时单步、实时按压和交还、带账本核对进度的性能状态）还不发。写 `ledger` 21 的 Runtime 要配读得懂它的监控台：只读到 `ledger` 20 的监控台，账本里哪一页有这种行，那一页就打不开。按「+ 添加应用」面板里的「添加」会真的往 Runtime 里加一个应用，加上后先暂停着，恢复了才开始调度。面板也能收拾添加留下的事：「接着做完」把停在半路的操作做完（监控台重开以后重读一次也会给），「放开其他应用」放开还被它按住的应用，都是按一次就做。从 v0.12.90 起，「长按撤回这次添加」能把刚在这里加上的应用经 Lab 的 `instance remove` 拿掉，不重启；要重启才拿得掉的不做，面板写明。从 v0.12.85 起，应用的「自动规则」里，空闲时可以选「回主页歇着」（`return_home`），也能设至少空多久才回：回到游戏主页，从不关游戏，也不关模拟器。Runtime 要声明 `actingd-config` 57，和别的应用共用一台设备的要 58；旧一些的不给这个选项，面板写明原因。从 v0.12.86 起，账本窗口也会写明：某个应用空了够久却没回主页歇着，以及为什么；模拟器的触控或截图一直慢、模拟器重启以后还是慢、又不慢了；空格和回车不再按下会写东西的按钮和选项，只认鼠标点。从 v0.12.87 起，画面区在设备有了帧以后显示它的实时画面（Runtime `v0.12.182` 及以后）：直接从 Runtime 共享的内存里读，不经硬盘；设备有画面流时每秒最多 60 帧，没有时任务取一帧这里才有一帧。在那以前，或者实时画面开不成时，照旧显示存下的画面，下面一行写明原因；实时帧停了半分钟，就标成旧画面，跟着画面流时除外（流开着、屏幕不动，那就是屏幕现在的样子）。实时帧上不画识别框。从 v0.12.88 起，「日常任务」里有任务因失败被挂住的那一行，最后有「长按放开（已检查）」，按了 Runtime 下次到点会再安排它（Runtime `v0.12.183` 及以后）；看过的应用再回到「日常任务」「目标」，马上先显示上次读到的内容，写明正在更新（更新完以前上面什么都按不了），正在看的那一页也排在最前面读。从 v0.12.89 起，问题报告能选往回导最近 1 小时、24 小时或 7 天；「设置」页列出配置里登记的外部程序，核对各自的文件，写明最近一趟（Runtime `v0.12.190` 及以后）。从 v0.12.90 起也能在那里经 Lab 加、减、更新外部程序（Runtime `v0.12.191` 及以后）：选声明文件和它要的文件夹，先看要写什么，再长按确认；非重启不可的改动只摆出要跑的命令，这里不跑。从 v0.12.91 起，更新一律从声明再来一次（`v0.12.194` 的 Lab 这样要求），程序自己升级以后重新核对也走这一步；资源栏在池子旁边写明资源账让调度按多少算（开了账的应用，Runtime `v0.12.192` 及以后）；「设置」页列出每个应用歇着时改跑的待机包，和共用设备时是否歇在它上面（只能看）；账本窗口给共用设备换应用歇着、外部程序的 adb 命令被拦、adb 服务换了这几种新记录配了话，卡片会写明任务在等一个没挂到这个应用上的外部程序；「设置」里多了「我是开发者／我知道我在做什么」，安装向导的「选项」页也有：只当门槛，勾上才显示只给开发者用的开关，现在还没有这样的开关。从 v0.12.92 起，应用的「自动规则」里能经 Lab 选歇着时跑的待机包，从这个游戏登记的里面挑，或者不设、回主页歇着（Runtime `v0.12.193` 及以后）；「目标」页里，调度按资源账而不是读数算的持有量会标出来（Runtime `v0.12.193` 及以后）；外部程序挂到一个应用上：在那个应用的「自动规则」里挂、换文件夹、摘下，添加时就选给哪个应用，一份程序（它的文件夹）只给一个应用用，被拒时写明是哪个应用占着、还有哪一项指着它，做完以后列出仍被自己的规则暂停着的任务，各带「长按放开（已检查）」（Runtime `v0.12.194` 及以后）。这一版起，账本窗口里选中某一趟的记录，能只导出这一趟的问题报告（Runtime `v0.12.195` 及以后）；安装向导的「选项」页问两句：「我是开发者／我知道我在做什么」和「已装智能体 harness」，都不勾就不装 Lab 给智能体用的入口（两个 MCP 程序），「设置」页随后写明装没装（Runtime `v0.12.195` 及以后）；被实时接管操控着的应用，卡片上写「正在被操控」。这一版起，声明了开发者，「设置」页多一组「开发者」：adb 门的端口（只能看）、门站得怎样和挡下了哪些程序、门的做法（放松门的两种要长按确认）、放行名单；门第一次挡下某个程序时，账本窗口里人人都看得到是谁、怎么放行（Runtime `v0.12.197` 及以后）。「日常任务」的「长按放开（已检查）」改读 Runtime 自己的挂着的任务清单，被别的门挡在前面的也看得到，现在的目录里已经没有的那一条写明、不给按钮；实时画面跟着某一趟看时写约到几点，画面下面写这一帧是哪一趟；账本窗口给 Runtime 新的几种记录配了话：磁盘满了、手机连线看守、adb 门、显示校准（Runtime `v0.12.198` 及以后）。兼容性取决于各自声明的接口修订范围，不要求 UI 与 Runtime 版本号字面一致：

| 接口 | UI `v0.12.94` 声明修订 | 搭配基线（Runtime `v0.12.198`） |
|---|---|---|
| `actingd-config` | `[5, 77]` | `[5, 77]` |
| `ledger` | `[3, 21]` | `[3, 21]` |
| `runtime-client` | `[12, 45]` | `[18, 45]` |
| `runtime-outcomes` | `[1, 1]` | `[1, 1]` |

</details>

## 参考与许可

- **文档与工具**：[使用参考](https://github.com/HS7097/ActingCommand-UI/blob/main/REFERENCE.zh-CN.md) · [离线建模工具](https://github.com/HS7097/ActingCommand-UI/tree/main/model) · [反馈问题](https://github.com/HS7097/ActingCommand-UI/issues)

<details>
<summary>项目编制（Project Roster）</summary>

<br/>

| 角色 | 成员 / 模型 |
|---|---|
| 首席执行官 兼 董事长 | HS7097 |
| 首席技术官 兼 首席架构师 | Claude Opus 5.5 · GPT‑6 Astra · Claude Fable 5.2 · Claude Fable 5.1 · Claude Fable 5 · GPT‑5.5 |
| 董事会秘书 兼 首席审计官 | Claude Opus 5.5 · GPT‑6.3 Astra · Claude Fable 5.2 · Claude Fable 5.1 · Claude Fable 5 · Claude Opus 4.8 · Gemini‑4 Neon |
| 首席技术工程师 | GPT‑6 Astra · Claude Opus 5.5 · GPT‑5.6 Sol · GPT‑5.5 |
| 运维总监 | Gemini‑4 Neon · Gemini‑4 Carbon · GPT‑6 Astra |
| 运维主管 | GPT‑6 Sol Daybreak · GPT‑5.6 Sol Daybreak · DeepSeek V4.1 Flash 1017 |
| 业务运营组长 | Gemini‑4 Carbon · Gemini‑4 Argon · Gemini‑4 Neon · Gemini‑4 Hydrogen |

</details>

---

[GPL-3.0-only](LICENSE) · [Slint](https://slint.dev) 使用 GPLv3 许可。与 AGPL-3.0-only 的 Runtime 组件按 GPLv3 第 13 条组合。详见[许可说明](https://github.com/HS7097/ActingCommand/blob/main/LICENSE_POLICY.md)。
