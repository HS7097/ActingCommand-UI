<p align="right">🌐 <a href="./README.md">English</a> · <b>简体中文</b></p>

# ActingCommand 监控台

在 Windows 上看每台设备的画面、今天的任务和资源余量，也可以暂停调度、调整目标、查找失败原因。**监控台是操作窗口，任务由后台的 [Runtime](https://github.com/HS7097/ActingCommand-Runtime) 执行。** 关掉窗口，后台任务仍可能继续。

**第一次来？** 先看[项目主页与成员](https://github.com/HS7097/ActingCommand/blob/main/README.zh-CN.md)。目前没有公开的新版游戏任务包和完整安装集。`acsetup.exe` 是离线向导，不会下载这些文件。

## 已经装好 Runtime

从 [Releases](https://github.com/HS7097/ActingCommand-UI/releases) 取最新预发布的 `acui-windows-*.zip`，对照同版 `SHA256SUMS` 校验。假设解压到 `.\ui\`，现有安装在旁边的 `.\AC\`，从上一级目录运行：

```powershell
.\ui\acui.exe --root "$PWD\AC" --lang zh
```

`--root` 指向含 `actingd.config.json` 的安装目录，不是其中的 `state` 文件夹。

- **看进度：** 左侧选应用，右侧看「实时画面」「日常任务」和「目标」。
- **接手操作：** 选「暂停这个应用的调度」；要停全部，长按「全部暂停」。等界面确认生效再操作。
- **查原因：** 打开「排障与账本」，按应用和任务筛选。

<details>
<summary>版本搭配与已知限制</summary>

写于 2026-12-16，对应最新的 **UI v0.12.78**。

- **搭配。** v0.12.78 基于 Runtime v0.12.167（提交 396c62e6）构建，声明 `actingd-config` [5, 32]、`ledger` [3, 15]、`runtime-client` [12, 27] 和 `runtime-outcomes` [1, 1]。兼容性取决于接口，不要求两个版本号相同。
- 「添加应用」暂时不能提交。请用安装目录里的 `tools\actinglab.exe help instance add` 查看参数。设置表格目前只可切换后端，其他调度选项在各应用的自动规则里改。

</details>

[使用参考](https://github.com/HS7097/ActingCommand-UI/blob/main/REFERENCE.zh-CN.md) · [离线建模工具](https://github.com/HS7097/ActingCommand-UI/tree/main/model) · [反馈问题](https://github.com/HS7097/ActingCommand-UI/issues)

[GPL-3.0-only](LICENSE) · [Slint](https://slint.dev) 使用 GPLv3 许可。与 AGPL-3.0-only 的 Runtime 组件按 GPLv3 第 13 条组合。见[许可说明](https://github.com/HS7097/ActingCommand/blob/main/LICENSE_POLICY.md)。
