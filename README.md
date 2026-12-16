<p align="right">🌐 <b>English</b> · <a href="./README.zh-CN.md">简体中文</a></p>

# ActingCommand Console

See each device's screen, daily tasks and resource levels on Windows. Pause scheduling, change goals or find out why a task failed. **The console is the control panel. [Runtime](https://github.com/HS7097/ActingCommand-Runtime) runs the tasks.** Closing the window can leave them running.

**New here?** Start with the [project guide and team](https://github.com/HS7097/ActingCommand). The current game packs and complete installation set are not public yet. The offline wizard, `acsetup.exe`, does not download them.

## Open an existing Runtime installation

Get `acui-windows-*.zip` from the newest [pre-release](https://github.com/HS7097/ActingCommand-UI/releases) and verify it against that release's `SHA256SUMS`. With the console extracted to `.\ui\` and your installation next to it in `.\AC\`, run from their parent folder:

```powershell
.\ui\acui.exe --root "$PWD\AC" --lang en
```

Point `--root` at the installation folder containing `actingd.config.json`, not its `state` subfolder.

- **Check progress:** Select an application on the left. Open Live View, Daily Tasks or Goals on the right.
- **Take over:** Choose “Pause This Application's Scheduling”, or hold “Pause All” for every application. Wait for confirmation before taking control.
- **Investigate a failure:** Open “Troubleshooting and Ledger” and filter by application and task.

<details>
<summary>Version pairing and current limits</summary>

Written on 2026-12-16, for the newest release, **UI v0.12.78**.

- **Pairing.** v0.12.78 is built on Runtime v0.12.167 at commit 396c62e6, and declares `actingd-config` [5, 32], `ledger` [3, 15], `runtime-client` [12, 27] and `runtime-outcomes` [1, 1]. Compatibility depends on the interfaces, not matching version numbers.
- “Add Application” can't submit yet. Run `tools\actinglab.exe help instance add` from the installation folder for the available options. The settings table can switch backends; change other scheduling options in each application's Auto Rules.

</details>

[Reference](https://github.com/HS7097/ActingCommand-UI/blob/main/REFERENCE.md) · [Offline modelling tool](https://github.com/HS7097/ActingCommand-UI/tree/main/model) · [Report an issue](https://github.com/HS7097/ActingCommand-UI/issues)

[GPL-3.0-only](LICENSE) · [Slint](https://slint.dev) is used under GPLv3. The UI combines with AGPL-3.0-only Runtime components under GPLv3 section 13. See the [license policy](https://github.com/HS7097/ActingCommand/blob/main/LICENSE_POLICY.md).
