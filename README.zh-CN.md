<p align="right">🌐 <a href="./README.md">English</a> · <b>简体中文</b></p>

# ActingCommand 监控台

**⚠️ 预发布，调试阶段：接口、配置与文件格式还会变，只支持最新版。**

本仓是 ActingCommand 的**人类监控台** `acui` 和**安装向导** `acsetup`，都是原生程序。监控台在一个 Runtime 状态根上打开账本的正式读面，把账本自己给出的视图页渲染成三栏界面（应用卡、时间线、详情）；账本它只读不写。它不是 Runtime 的一部分，是 Runtime 的外部可拆客户端。与 Runtime 一样，这些程序不认识任何游戏：不含游戏逻辑，也不含游戏数据；游戏经 Runtime 加载的资源包接入。

## 现状

写于 2026-12-17，对应最新的 **UI v0.12.81**。

- **发布。** 最新的是 UI v0.12.81，在本仓 [Releases](https://github.com/HS7097/ActingCommand-UI/releases) 页：`acui-windows-<sha>.zip` 与 `SHA256SUMS`。zip 里有 `acui.exe`（监控台）、`acsetup.exe`（安装向导）、`LICENSE`、`README.md`，以及把它们绑到所在提交的 `BUILD-MANIFEST.json`。每一版都是预发布，所以 GitHub 上没有标「Latest」的版本，取标签最新的那个。
- **搭配。** v0.12.81 基于 Runtime 主线的提交 c2f26434（在 v0.12.173 之后）构建，声明 `actingd-config` [5, 32]、`ledger` [3, 17]、`runtime-client` [12, 30] 与 `runtime-outcomes` [1, 1]，可与 Runtime v0.12.73 到 v0.12.173 以及这个提交搭配，配不了 v0.12.72 及更早的。写账本修订 17 的 Runtime（从提交 c2f26434 起：在规则平移的画面上，跟着声明了锚点的识别目标的输入，会把这个锚点记在它的点所在的取样框上）要先换上这个监控台：UI v0.12.80 及更早的版本读不了含这种输入的账本页和记录。这个监控台按这个锚点摆这种输入的点和框，和 Runtime 实际发出的一样。带 ACIPB（安卓手机经它的 InputBridge 模块触控和截图）的 Runtime（从提交 ed6d713b 起，`ledger` 16、`runtime-client` 30）要先换上这个监控台：UI v0.12.79 及更早的版本读不了它的状态，也读不了用 ACIPB 的手机的记录。设置页上只给安卓手机的触控和截图提供 ACIPB，模拟器和 iPhone 都不提供；ACIPB 没按某次输入时，账本窗口会写明，并写出原因。监控台读任务名和看门狗的状态、安装向导关闭 Runtime，都经根里自己的 Lab（`tools\actinglab.exe`）：Runtime 旧的 `actingctl` 既不运行，也不要求安装集里有，所以没有它的 Runtime 也能搭配。资源读数上方的体力等资源池要 v0.12.158 或更新的（`runtime-client` 23），更早时不显示。性能面板里「模拟器在前台还是后台」这一行，以及前后台切换在等什么，要 v0.12.165 或更新的（`runtime-client` 25），更早时这一行不显示。Runtime 没在运行时，顶栏下面和设置页上照看门狗的报告写明是谁、在什么时候请求关闭的，要 v0.12.166 或更新的，更早时不写。从 v0.12.167 起（`runtime-client` 27），监控台只按键前缀读它要显示的那些运行态事实，所以整份超过一帧的事实库也能答；更早时整份读，这样的库会拒。Runtime 的根上有安装操作在进行时（那里有 `install\current.json`，或 `install\writer.lock` 被拿着），监控台不跑它 `tools\` 下的任何程序，等它做完。添加面板按一次就经根里的 Lab 加一个模拟器上的应用（`instance add`，以 `Lab-救急` 身份）：Runtime 停着时只写配置文件，新应用先暂停着；Runtime 在跑时，从 v0.12.132 起通常不重启就加上，不然就按住其他应用、重启 Runtime。读不到程序路径的 `actinglab.exe` 会隔一会儿再看，仍读不到才挡住添加。从 v0.12.167 起（`runtime-client` 26），账本窗口还写出每条 Runtime 生命周期记录的阶段，关闭请求连同它的决定。账本窗口的任务框（把一个应用的记录收窄到某个任务的各次运行）要 v0.12.130 或更新的；Runtime 更早时，框里会写明。帧上画的输入点带着取样框换算，和 Runtime 实际发出的一样：在线要 v0.12.137 或更新的，离线读账本时只要记录里存着取样框就带。Runtime 从 v0.12.86 起写账本修订 10，UI v0.12.33 及更早的版本离线读不了；从 v0.12.116 起写账本修订 12，iPhone 上跑的记录和给应用设了模板分数宽限的记录，UI v0.12.43 及更早的版本读不了；从 v0.12.141 起写账本修订 13，缩过的画面上靠第二次比才过线的模板记录（只在打开 `execution.smoothed_retry.enabled` 时才写，默认关），UI v0.12.49 及更早的版本离线读不了；从 v0.12.165 起写账本修订 14，外部程序执行的步骤、显示规则给出缩放比例的应用，这两种记录 UI v0.12.74 及更早的版本读不了（在线时步骤的标签也读不了）；从 v0.12.167 起写账本修订 15，在两个模板之间读的文字区域的记录，UI v0.12.76 及更早的版本读不了。能否搭配按双方声明的接口判断，不看版本号。0.11 系列不再维护。
- **监控台现在能做的。** 看账本：时间线和详情两栏，筛选分两行、每个框前写着筛什么，短时间里连着的相同条目折成一行、点开再看，应用卡收在左边、按按钮展开。主页左栏每张应用卡只说整个应用的状态，一台实例（一台模拟器或一部手机）上有几个应用（上面的游戏）时排在这台实例下面；右栏有「实时画面」「日常任务」「目标」三个页签。经 Runtime 的 `ui` 通道，它还能暂停与恢复调度（顶栏只有一行，「全部暂停」「全部开始执勤」要长按才生效；「暂停这个应用的调度」，以及这种实例的「暂停整台的调度」）、在「目标」页设定目标，并启动 Runtime 或请求它关闭。帧上会画出这一步的输入照 Runtime 实际发出的落在哪，按规则排布的特殊分辨率（平移的画面）也画。界面有中文和英文，字号三档，主题两种。
- **安装向导现在能做的。** `acsetup` 从一份安装集，把 Runtime、工具和监控台装进一个新文件夹，并把 MuMu 模拟器里、或用 USB 连着的安卓手机上登录好的游戏接上；它不联网，不下载任何东西。手机能连接、能看画面，在手机上跑任务要等后续版本。安装集要另外拼（`tools/make_install_set.py`），目前没有公开发布的安装集。
- **还没有的。** 监控台里没有应用配置窗口。「添加应用」会打开一块面板，读出能选哪些模拟器、游戏和服，并检查名字；前提都满足时，按一次面板上的「添加」，就经这个安装自己的 Lab 加上模拟器上的应用。手机上的应用仍用 Runtime Tools 里的 `actinglab instance add` 添加（Runtime 把应用叫 instance）。
- **实机现状。** 在项目自己的机器上，监控台配着 0.12 系列的 Runtime 使用；那里的 Runtime 调度六台 MuMu 实例，四个标准包每天按目录跑例行批次。标准包未公开。

## 文档

- [REFERENCE.zh-CN.md](./REFERENCE.zh-CN.md)：从本页移出的详细参考（各版本怎样搭配、数据来源、运行、设置文件、启动器、安装向导、四层四 crate、读面挡住的事），不随每次发布更新。
- 每一版改了什么：[Releases](https://github.com/HS7097/ActingCommand-UI/releases) 页上各版的说明。
- [model/README.md](./model/README.md)：本仓里的离线建模工具 `acmodel`。

## 许可

`GPL-3.0-only`。仓库附 LICENSE 全文；工作区 `license` 字段与每个 `.rs` / `.slint` 文件的 SPDX 头与之一致。界面由 [Slint](https://slint.dev) 渲染，按其 GPLv3 许可选项使用。依赖的 Runtime crate（contract / display-adapter / ledger / ledger-forensics / runtime-client / runtime-config）为 `AGPL-3.0-only`，两者按 GPLv3 第 13 条合并。

本仓没有其他自动化项目的源码。整个项目族的上游许可矩阵见伞仓的 [LICENSE_POLICY.md](https://github.com/HS7097/ActingCommand/blob/main/LICENSE_POLICY.md)。
