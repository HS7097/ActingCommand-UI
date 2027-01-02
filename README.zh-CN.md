<p align="right"><a href="./README.md">English</a> · <strong>简体中文</strong></p>

<div align="center">

<img src="crates/acui-app/assets/acui-256.png" width="64" alt="ActingCommand UI">

<h1>ActingCommand UI</h1>

<p><strong>Windows 监控台与离线安装向导</strong> · Windows 10 / 11 x64 · Rust / Slint</p>

<p>
  <a href="https://github.com/HS7097/ActingCommand/blob/main/README.zh-CN.md">项目总览</a> ·
  <a href="https://github.com/HS7097/ActingCommand-UI/releases/tag/v0.12.98">下载 UI v0.12.98（预发布）</a> ·
  <a href="REFERENCE.zh-CN.md">使用参考</a> ·
  <a href="https://github.com/HS7097/ActingCommand-UI/issues">反馈问题</a>
</p>

</div>

`acui.exe` 是 [Runtime](https://github.com/HS7097/ActingCommand-Runtime/blob/main/README.zh-CN.md) 的桌面客户端。Runtime 负责调度与设备操作；单根安装的启动、应用注册和报告导出调用 `tools\actinglab.exe`。退出 UI 不终止 `actingd`。

## 交付与入口

[v0.12.98](https://github.com/HS7097/ActingCommand-UI/releases/tag/v0.12.98) 发布 `acui-windows-<sha>.zip` 和 `SHA256SUMS`，`<sha>` 为 UI 完整提交 SHA。ZIP 含 `acui.exe`、`acsetup.exe`、`BUILD-MANIFEST.json`、许可及英文 README，不含 Runtime、完整安装集或建模工具。校验并解压至 `.\console` 后，各命令独立使用：

```powershell
.\console\acui.exe --root "$PWD\AC" --lang zh
.\console\acui.exe --root "$PWD\AC" --source online --tab errors
.\console\acui.exe --state-root "$PWD\state-copy" --source offline --tab events
.\console\acsetup.exe check-set --set "$PWD\install-set"
```

- **单根安装**：`--root` 指向含 `actingd.config.json`、`runtime\BUILD-MANIFEST.json` 和 `runtime\actingcommand-actingd.exe` 的绝对路径。根内 `ui\acui.exe` 自动定位；状态根取配置的 `state_root`。
- **GlobalLedger**：`--source` 只选择账本读面：`auto` 联机失败时提示离线打开，`online` 经 Runtime IPC，`offline` 直接读状态根快照。副本用根外 UI 读取。`--tab` 支持 `events / observation / changes / errors / health / lab`。
- **新装**：`acsetup.exe` 无参打开向导，`check-set` 只校验。需 [v0.12 安装集](https://github.com/HS7097/ActingCommand-UI/blob/v0.12.98/tools/make_install_set.py)：`install-set.json`、Runtime / Tools / UI ZIP、标准包、视觉文件及许可。向导不下载；[伞仓 v0.11.4](https://github.com/HS7097/ActingCommand/releases/tag/v0.11.4) 是旧套件。首次暂停需向导启动 Runtime；勾选开发者或智能体 harness 才会安装两个 MCP 程序（`actinglab-mcp.exe` 和 `actingcommand-mcp-entry-g2.exe`）。向导不注册 MCP 客户端。

## v0.12.98 控制与观测

| 范围 | 能力与边界 |
|---|---|
| 调度 | 全局、共用设备或单应用暂停与恢复；查看调度理由，切换任务包的后续排程，解除失败挂起后到期再评估。 |
| 目标与策略 | 资源池、材料读数与调度采用的资源账值；目标量和包变量；免打扰、自动启动、空闲回主页、待机包、性能档位及宿主下次启动桌面。 |
| 应用与设备 | MuMu 新增应用默认暂停，可续办中断操作，仅支持无需重启的撤回。可重连、自检、切换触控与截图后端（安卓含 `acipb`）。已有安装中的手机应用由 Lab `instance add` 注册。向导支持 USB 安卓手机（`available: false`，不调度），不支持 iOS。 |
| 外部程序 | 按声明核验文件、查看最近运行，预览并确认登记变更。每份程序目录只挂一个应用；需重启时只显示命令。开发者设置提供 adb 门状态、模式和放行名单。 |
| 画面与诊断 | Live View 只读共享内存（流式上限 60 fps，非流式随任务取帧），不可用时回退到留存帧。账本按应用、任务或编号过滤，校验截图并叠加识别和输入位置。Lab 可按错误时间窗或单次运行导出本地报告，截图可选。 |

[主线源码](crates/)：`acui-app` 窗口、`acui-model` 视图模型、`acui-rows` 契约类型与显示行、`acui-source` 数据访问、`acui-host` 共用主机与 Lab 适配、`acui-wizard` 安装、`acui-glass` 原生窗框。技术日志：`%LOCALAPPDATA%\ActingCommand\logs`。

## 接口匹配

[构建依赖](Cargo.toml) 固定在 [Runtime 5ebf5782](https://github.com/HS7097/ActingCommand-Runtime/commit/5ebf5782a3ec5cf89ed1055147036898f5333d31)。本次构建的[接口范围](component-interfaces.json)即下表的已发布 UI .98。[单根安装的四项接口检查](crates/acui-wizard/src/manifest.rs)只核修订范围。具体操作还取决于安装中的 Runtime 和 Lab。

实连 Runtime 自己的构建清单声明[客户端接口 53](https://github.com/HS7097/ActingCommand-Runtime/blob/7cc0893a59fe4741b38d8294e8c87e42e6240565/contracts/runtime-config.md#L2604-L2653) 时，应用「自动规则」里的待机包一节、共享设备一节和「真机设备」页会只读显示待机状态：歇没歇着、歇在哪里、被搁置的待机包到什么时候、下一件活，以及设备空闲时停在哪个应用。这是 Runtime 内存里的记录，不去看设备。空闲检查正忙时保留上次读到的并注明。这里不改任何设置。

在「真机设备」页点击「读取 USB 设备」，可在[客户端接口 50 与配套 Lab](https://github.com/HS7097/ActingCommand-Runtime/blob/3376f11006e43ea1fc7dcd927a51bee6b5afc022/contracts/device-binding.md#L507-L535) 上对照这次读取的生效登记、绑定文件和 USB 列表。仅刷新应用状态不列举设备。USB 未列出不表示未绑定；核对不会更改绑定。

实连的 Runtime 声明[客户端接口 51](https://github.com/HS7097/ActingCommand-Runtime/blob/70ec0553938ebdabe465a20d6b5ba75721f52070/contracts/device-binding.md#L779-L821)、安装中的 Lab 列出 `instance binding` 时，未分组真机应用旁的「更换手机…」会带核对票再读一次 USB。请在这次读取后一分钟内（`acui.toml` 的 `phones_review_seconds`，20–600 秒）选一台同系统、已连接、未被占用的手机（或选「解除绑定」），再按住「按住确认」；状态一有变化、重新读取或离开此页都会提前作废，Lab 写入时还会再核对一次核对票。接口 52 且 Lab 列出 `instance group-binding` 时，「整组换手机…」把具名设备组（包括只有一个成员的组）的全部成员一次换到另一台手机。一次按住只发送一次。页面显示 Lab 回答中的 `applied` 和 `restart_required`；只有重新核对显示新绑定已生效且已写入文件，才说「已生效」。结果未确认时显示操作号和 `op resume` 命令，绝不重发。[整组换机的契约](https://github.com/HS7097/ActingCommand-Runtime/blob/70ec0553938ebdabe465a20d6b5ba75721f52070/contracts/device-binding.md#L823-L860)另见。

当实连的 Runtime 支持[客户端接口 49](https://github.com/HS7097/ActingCommand-Runtime/blob/676d868aca228eb12b1a1f5f7efbafc3f4927b80/contracts/scheduling-pause.md#L1033-L1056) 时，监控台按读取到的暂停期限显示代打剩余时长。交还后等待设备战斗收尾会单独标明。到期时还需确认调度状态；只有暂停理由时不推断有人操控。

**本版源码的设备窗口**：点击「实时画面」里的图像，打开可缩放的独立窗口。[观看](https://github.com/HS7097/ActingCommand-Runtime/blob/f099952d7d7c93f0cc8cb0e6c032edffaf75511c/contracts/live-view.md#L24-L60)需要 Runtime 客户端接口修订 47 或更高，以及运行中的模拟器或已绑定的安卓手机。仅观看不会暂停任务，切换主窗口的应用也不会改变这个窗口的目标。

默认「仅观看」。使用[客户端接口修订 48](https://github.com/HS7097/ActingCommand-Runtime/blob/f099952d7d7c93f0cc8cb0e6c032edffaf75511c/contracts/live-view.md#L63-L112) 时，点「接管操控」后等待授权。在支持的 MuMu 或安卓设备上，用鼠标左键在每张[新操作截图](https://github.com/HS7097/ActingCommand-Runtime/blob/f099952d7d7c93f0cc8cb0e6c032edffaf75511c/contracts/live-view.md#L131-L155)上点按、长按或拖动一次。监控台自己换图，窗口里没有刷新按钮：接管后、每次操作有结果后，以及窗口在前台、鼠标停在上面而画面快过期时，都会自动取一张；画面已过期才按下的不发，只换新图，请看清再点一次；新图刚换上的一瞬间按下的也不发。这几个时长可在 `acui.toml` 里调（见使用参考）。暂不接收触屏手势。结果未确认时，先核对设备和账本，勿重复操作。「交还并关闭」只归还本窗口的控制权。在 `acui.toml` 里写 `device_window_video_press = "on"`（默认关闭），而且 Runtime 声明[客户端接口修订 57](https://github.com/HS7097/ActingCommand-Runtime/blob/5ebf5782a3ec5cf89ed1055147036898f5333d31/contracts/live-view.md#L296-L445) 时，「接管操控」直接在实时视频上进行：不取截图，视频照常播放，每次点按、长按或拖动在松开鼠标时发出，落在按下那一刻屏幕上的那一帧上。

| 接口 | [UI .98](https://github.com/HS7097/ActingCommand-UI/blob/v0.12.98/component-interfaces.json) | [Runtime .204](https://github.com/HS7097/ActingCommand-Runtime/blob/v0.12.204/distribution/windows/component-interfaces.json) | [Runtime .205](https://github.com/HS7097/ActingCommand-Runtime/blob/v0.12.205/distribution/windows/component-interfaces.json) | 规则 |
|---|---|---|---|---|
| `actingd-config` | 5–79 | 5–79 | 5–83 | 双方有交集 |
| `runtime-client` | 12–53 | 18–52 | 18–55 | 双方有交集 |
| `ledger` | 3–21 | 3–21 | 3–21 | UI 能读 Runtime 的最高修订 |
| `runtime-outcomes` | 1 | 1 | 1 | UI 能读 Runtime 的最高修订 |

以各自产物的 `BUILD-MANIFEST.json` 为准。标准包 `package` 最高修订须在 Runtime 范围内。两个 UI 程序都不再读取 A/B 安装选择，声明 `install-selection [0, 0]`；Runtime .202 拒绝 A/B 根。

添加应用后可以按目录挂接外部程序，安装向导也可用安装集内的宿主按应用登记本机程序。选定游戏和区服后，按「读取待机包」由安装集的 Lab 离线列出可用项（需 .200 或更新版本）。不选则不启用。普通重连不会接受模拟器改名。

## 离线建模

源码中的 [acmodel](model/README.md) 独立运行。仓库根执行 `py -3.13 -I -B model\acmodel.py setup`（首次需 PyPI），再用 `check` 校验模型，结合状态快照做 `run`、`economy`、`explain`、`export` 和 `bindings check`。参阅[命令](model/contracts/cli.md)与[格式](model/contracts/formats.md)。

## 许可

[GPL-3.0-only](LICENSE) · [Slint](https://slint.dev) 使用 GPLv3 许可。与 AGPL-3.0-only 的 Runtime 组件按 GPLv3 第 13 条组合。详见[许可说明](https://github.com/HS7097/ActingCommand/blob/main/LICENSE_POLICY.md)。

## 项目编制

各岗位内按模型发布日期从新到旧排列。

| 角色 | 成员 / 模型 |
|---|---|
| 首席执行官 兼 董事长 | HS7097 |
| 首席技术官 兼 首席架构师 | GPT‑6.3 Astra · Claude Fable 5.2 · Claude Opus 5.5 · GPT‑6 Astra · Claude Fable 5.1 · Claude Fable 5 · GPT‑5.5 |
| 董事会秘书 兼 首席审计官 | GPT‑6.3 Astra · Gemini‑4 Neon · Claude Fable 5.2 · Claude Opus 5.5 · Claude Fable 5.1 · Claude Fable 5 · Claude Opus 4.8 |
| 首席技术工程师 | Claude Opus 5.6 · GPT‑6.3 Astra · Claude Opus 5.5 · GPT‑6 Astra · GPT‑5.6 Sol · GPT‑5.5 |
| 运维总监 | Gemini‑4 Neon · Gemini‑4 Carbon · GPT‑6 Astra |
| 运维主管 | DeepSeek V4.1 Flash 1017 · GPT‑6 Sol Daybreak · GPT‑5.6 Sol Daybreak |
| 业务运营组长 | Gemini‑4 Neon · Gemini‑4 Hydrogen · Gemini‑4 Carbon · Gemini‑4 Argon |
