# DiskClean 1.0.0（Rust 版）发行说明

> 适用于 `rust` 分支上的 Rust 重写：核心库 `crates/diskc-core` 与程序 `crates/diskc-app`，版本号 `1.0.0`，代码对应提交 `d6e45e6`。
> 同一分支的 `src/`、`tests/` 保留了原来的 C# / WPF 版本，两者功能等价，可以互相对照。

## 一、发行内容

一个绿色单文件 `diskc.exe`（约 5.3 MB），不需要安装 .NET 运行时或任何依赖，同时提供图形界面和命令行：

| 组成部分 | 位置 | 说明 |
| --- | --- | --- |
| 核心库 `diskc-core` | `crates/diskc-core/` | 只读扫描、路径守卫、安全删除、空间分析、文本报告、演示数据、偏好设置、崩溃日志。接口与 C# 的 `DiskClean.Core` 一一对应。 |
| 程序 `diskc-app` | `crates/diskc-app/` | 生成 `diskc.exe`。`src/gui/` 是基于 eframe/egui 的图形界面，`src/cli.rs` 是命令行模式。 |
| 演示截图 | `docs/shots-rust/` | 7 张界面截图，全部由 `diskc.exe --shots <目录>` 用演示数据生成。 |
| 本说明 | `docs/RELEASE-rust.md` | 发行内容、运行环境、用法、与 C# 版的差异、已知限制和许可。 |

## 二、功能

### 扫描与清理

只读扫描下面 10 类内容，每一项都写明是什么、是否安全，再由你勾选、确认后才删除：

| 分类 | 默认选择 |
| --- | --- |
| 回收站 | 已勾选（安全） |
| 临时文件（用户临时目录、Windows 临时目录里超过一天的残留） | 已勾选（安全） |
| 崩溃转储与错误报告 | 已勾选（安全） |
| 浏览器缓存（Chrome、Edge、Brave、Vivaldi、Opera、Firefox 的网页缓存、代码缓存、GPU 缓存等，不含书签、密码、历史记录和登录状态） | 已勾选（安全） |
| 应用与游戏启动器缓存（Discord、Spotify、VS Code、Slack、Teams、npm、pip、Yarn、NuGet，以及 Steam、Epic、EA app、Ubisoft Connect、Riot Client、GOG Galaxy 等的缓存） | 已勾选（安全） |
| 显卡着色器缓存（NVIDIA、AMD、Intel、DirectX、Steam 游戏） | 不勾选（由你决定） |
| Windows 更新残留（已安装更新的下载包和传递优化缓存） | 已勾选（安全） |
| 可安装包（下载文件夹里超过 14 天的 exe、msi、msix、appx、iso 等） | 不勾选（由你决定） |
| 你未动过的大文件（用户文件夹里 100 MB 以上、超过 60 天没有修改的文件） | 不勾选（由你决定） |
| Windows.old（不在程序里删除，点「清理」时打开 Windows 自己的存储设置由你手动处理） | 不勾选（交给你） |

安全模型与 C# 版相同：

- 扫描和空间分析都是只读的，只有点了「清理所选」并在确认框里再次确认才会删除；
- 文档、桌面、图片、视频、音乐、下载、收藏夹、OneDrive、整个用户目录，以及 Windows、Program Files、ProgramData 被硬性保护，绝不会被当成清理目标；
- 不跟随目录链接（junction）、符号链接和快捷方式，扫描时直接跳过；
- 正在被程序占用的文件自动跳过，从不强制删除；
- 「由你决定」的项目默认不勾选，勾选后默认放进回收站（可以还原），加 `--permanent` 才永久删除；
- 没有联网、遥测和账号，程序只在你指定的位置写文件（见「本地数据」）。

### 图形界面

启动（不带参数或 `--demo`）即打开 1040×760 的窗口，最小 880×640，包含：

1. **首页**：磁盘可用空间和占用条，三个说明卡片，「开始扫描」按钮；
2. **扫描结果**：发现的可清理总量、每个分类的说明、大小、文件数和「查看 N 项明细」；
3. **展开明细**：分类下每个缓存位置的名称、大小和文件数；
4. **确认对话框**：列出将要永久删除的安全项、放进回收站（或永久删除）的「由你决定」项，以及「清空回收站」的先后顺序提醒；取消则什么也不做；
5. **完成页**：释放了多少空间、处理了多少文件，可「返回首页」或「再扫一次」；
6. **空间地图**：选择磁盘，按大小列出当前文件夹下的子文件夹和最大的文件，点文件夹可以一层层进入，可以返回上一级或刷新；
7. **忙碌与取消**：扫描显示滚动进度条，清理显示百分比进度，都可以取消。

窗口标题栏右侧是「清理」和「空间地图」两个切换按钮。

### 命令行

`diskc.exe` 与 C# 版的 `DiskClean.exe` 参数一致：

```text
diskc.exe --help                                显示帮助
diskc.exe                                       打开图形界面
diskc.exe --demo                                用演示数据打开图形界面
diskc.exe --scan-report <文件>                  只读扫描并写出文本报告（不删除任何东西）
diskc.exe --clean <分类> --yes                  清理指定内容；不加 --yes 只列出将要清理的项并以退出码 2 结束
diskc.exe --space <目录>                        以文本列出该目录里最占空间的内容（只读）
diskc.exe --version                             显示版本号
```

- `<分类>` 可以是 `all`、`safe`（只包含默认勾选的安全项），或逗号分隔的 id：`recycle,temp,crash,browser,apps,shaders,windows,installers,downloads`。
- `--demo` 可与 `--scan-report`、`--clean` 搭配，使用演示数据，不读写真实磁盘。
- `--scan-report` 可以加 `--categories temp,browser` 只扫描部分分类。
- `--clean` 默认把「由你决定」的文件放进回收站，加 `--permanent` 改为永久删除，加 `--recycle-review` 显式指定回收站；加 `--report <文件>` 把结果写成文本。
- 退出码：`0` 成功；`1` 出错；`2` 参数不对、分类名无效或没有加 `--yes` 确认。
- 输出为 UTF-8 中文；在资源管理器里双击不会弹出黑框，在终端或脚本里运行会把文字打印到终端或重定向的文件。

开发用参数（未列在 `--help` 中）：`--shots <目录>` 用演示数据把 7 个界面导出成 PNG；`--shots <目录> --live` 对真实磁盘做一次只读扫描并导出 `live-01-home.png`、`live-02-results.png`、`live-03-results-expanded.png`（不会确认清理，也不会删除任何东西）。

## 三、界面截图

全部由 `diskc.exe --demo --shots <目录>` 自动生成（演示数据，不读取真实磁盘）：

| 首页 | 扫描结果 | 展开明细 |
| --- | --- | --- |
| ![首页](shots-rust/01-home.png) | ![扫描结果](shots-rust/02-results.png) | ![展开明细](shots-rust/03-results-expanded.png) |
| **确认对话框** | **完成** | **空间地图** |
| ![确认对话框](shots-rust/04-confirm.png) | ![完成](shots-rust/05-done.png) | ![空间地图](shots-rust/06-space-map.png) |

![空间地图：进入文件夹](shots-rust/07-space-map-inside.png)

## 四、运行环境

- Windows 10 / 11（x64）。不需要 .NET 运行时，`diskc.exe` 复制到哪里都能直接运行。
- 图形界面通过 eframe/egui 的 OpenGL（glow）渲染，需要正常的显卡驱动。在没有 3D 加速的远程桌面或虚拟机里，窗口可能无法创建：此时程序会把原因写入 `%LOCALAPPDATA%\DiskClean\crash.log` 并以退出码 1 结束，命令行模式（`--scan-report`、`--clean`、`--space`）仍然可用，也可以改用 C# 版本。
- 界面文字使用系统自带的微软雅黑（`msyh.ttc` / `msyhbd.ttc`）和 Segoe MDL2 Assets（`segmdl2.ttf`）；字体缺失时回退到内置的拉丁字体，中文会显示为方框。
- 普通用户权限即可扫描和清理大部分分类；Windows 更新残留等受系统保护的部分在没有管理员权限时会跳过无法访问的内容，不会报错退出。

## 五、快速开始

```powershell
# 1. 看界面（演示数据，不会动真实文件）
diskc.exe --demo

# 2. 只读扫描，先看报告
diskc.exe --scan-report scan.txt

# 3. 先看会清理什么（不加 --yes 不会删除，退出码 2）
diskc.exe --clean safe

# 4. 确认清理安全项，并把结果写成报告
diskc.exe --clean safe --yes --report clean.txt

# 5. 只把「由你决定」的浏览器缓存和可安装包放进回收站
diskc.exe --clean browser,installers --yes --recycle-review --report clean.txt

# 6. 看看某个文件夹里谁最占地方
diskc.exe --space C:\Users\你\Downloads
```

图形界面的流程：打开后点「开始扫描」→ 在结果页核对分类（可以展开明细）→ 点「清理所选」→ 在确认框里看清哪些永久删除、哪些进回收站 → 确认后等待完成页。点「空间地图」可以查看任意文件夹的占用。

## 六、从源码构建

需要 Rust 稳定版工具链（edition 2024，rustc 1.85 或更新）和 Windows；本次发行使用 rustc 1.101.0 构建。直接依赖只有 `serde`、`serde_json`、`windows-sys` 0.61（核心库）和 `eframe` 0.33（glow）、`image` 0.25、`windows-sys` 0.61（程序），没有网络或遥测相关的库。

```powershell
cargo test -p diskc-core                       # 核心库测试：58 个，全部在临时沙盒目录里进行，不碰真实文件
cargo build -p diskc-app --release             # 约 1 分钟，生成 target\release\diskc.exe（约 5.3 MB）
target\release\diskc.exe --version             # DiskClean 1.0.0
target\release\diskc.exe --demo --shots shots  # 约 25 秒，导出 7 张演示截图
```

发布配置（`Cargo.toml` 的 `[profile.release]`）为 `opt-level = 3`、`lto = "thin"`、`strip = true`。

## 七、与 C# 版的对应关系

- **相同**：分类清单、默认勾选、安全规则、界面文案、确认对话框内容、空间地图逻辑、命令行参数与退出码、演示数据、文本报告格式、`--demo` 不碰真实磁盘的约定。
- **界面实现不同**：C# 版用 WPF，Rust 版用 eframe/egui。配色、字号、布局和图标逐屏对齐，但控件细节由 egui 绘制（例如复选框、下拉框、滚动条）。Rust 版窗口是 1040×760，`docs/shots-rust/` 的截图因此是 1040×760；C# 版的 `docs/shots/` 是 1024×721。
- **耗时**：完整扫描需要遍历浏览器缓存、启动器缓存和用户文件夹里的大文件，本机实测需要几分钟；空间地图按需统计当前文件夹；演示模式不需要等待扫描。
- **文字换行**：egui 按字符折行，不做中文避头尾处理，个别句子里逗号可能出现在行首。

## 八、本地数据

Rust 版只会在这些地方写文件：

| 位置 | 何时写入 |
| --- | --- |
| `%LOCALAPPDATA%\DiskClean\settings.json` | 记住「上次扫描时间」和「由你决定的项目是否放回收站」两个偏好 |
| `%LOCALAPPDATA%\DiskClean\crash.log` | 仅在程序崩溃或窗口无法创建时写入错误信息 |
| `--report <文件>`、`--scan-report <文件>` 指定的文件 | 仅在你指定时 |
| `--shots <目录>` 指定的目录 | 仅在你指定时 |

除此之外不创建任何文件，不读取与清理、空间统计无关的内容，不发起网络连接。

## 九、已知限制

- 仅支持 Windows。
- 只有单个可执行文件，不提供安装包、自动更新和代码签名；首次运行时 Windows SmartScreen 可能提示「未知发布者」，选择「更多信息 → 仍要运行」即可。
- 图形界面依赖 OpenGL，纯软件或受限环境请使用命令行模式或 C# 版本。
- 清理动作不可撤销（放进回收站的项目可以还原，永久删除和清空回收站不能）。
- 演示模式下的清理结果为模拟数据，不会删除任何文件，完成页和报告中都会注明。

## 十、许可

本项目使用 **MIT + NO CLAUDE License (MITNC-1.0)**，SPDX 标识符为 `LicenseRef-MITNC-1.0`，Copyright (c) 2026 cjt-kg，完整条款见仓库根目录的 [LICENSE](../LICENSE)。这是基于 MIT 附加「NO CLAUDE」排除条款的源码公开许可（source-available），不是 OSI 认可的开源许可。许可证原文来自 [the-shop/mitnc](https://github.com/the-shop/mitnc)，Copyright (c) 2026 The Shop。

Rust 工作区（`Cargo.toml`、`Cargo.lock`、`crates/`）与 C# 代码属于同一个项目，以同一许可发布，各 `Cargo.toml` 的 `license` 字段均为 `LicenseRef-MITNC-1.0`。再次分发 `diskc.exe` 或源码时，请保留 `LICENSE` 和 [NOTICE](../NOTICE) 中的版权与许可信息。

设计上参考了 [krezio/roomy](https://github.com/krezio/roomy)（MIT License，Copyright (c) 2026 krezio），但没有复制其源代码；界面、核心逻辑与文本均为独立实现。