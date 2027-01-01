# DiskClean 磁盘清理

**C 盘又快满了？先看清是什么占了空间，再一键清掉安全的部分。**

DiskClean 是一个 Windows 桌面磁盘清理工具，C# 版本用 WPF / .NET 9 写成；`rust` 分支上另有一份功能等价的 Rust 重写（同一套界面、命令行和安全模型，见下文「Rust 版本（rust 分支）」）。它的做法参考了 [Roomy](https://github.com/krezio/roomy)：先用**只读扫描**找出常见的缓存、临时文件和更新残留，用大白话告诉你每一项**是什么、为什么在那、是否安全**，最后由你勾选并确认后才删除。界面上还有一个**空间地图**，可以一层层点进任何文件夹，看看到底是谁占着磁盘。

![主界面](docs/shots/01-home.png)

| 扫描结果 | 确认对话框 |
| --- | --- |
| ![扫描结果](docs/shots/02-results.png) | ![确认对话框](docs/shots/04-confirm.png) |
| **完成** | **空间地图** |
| ![完成](docs/shots/05-done.png) | ![空间地图](docs/shots/06-space-map.png) |

> 以上截图由 `DiskClean.exe --demo --shots <目录>` 用演示数据自动生成，没有读取或删除真实磁盘上的任何内容。Rust 版本（`diskc.exe --shots <目录>`）生成的是同一组画面，放在 `docs/shots-rust/`。

## 它会清理什么

| 分类 | 内容 | 默认 |
| --- | --- | --- |
| ♻️ 回收站 | 清空回收站里已经删掉、还占着磁盘的文件 | ✅ 安全 |
| 🕒 临时文件 | 用户临时目录、Windows 临时目录里超过一天的残留（正在使用的文件会跳过） | ✅ 安全 |
| 🐞 崩溃转储与错误报告 | 应用崩溃转储、Windows 错误报告、内核转储 | ✅ 安全 |
| 🌐 浏览器缓存 | Chrome、Edge、Brave、Vivaldi、Opera、Firefox 的网页、代码、GPU 和 Service Worker 缓存（不动书签、密码、历史记录和登录状态） | ✅ 安全 |
| 🧩 应用与游戏启动器缓存 | Discord、Spotify、VS Code、Slack、Teams、npm、pip、Yarn、NuGet，以及 Steam、Epic、战网、EA app、Ubisoft Connect、Riot Client、GOG Galaxy 启动器的缓存 | ✅ 安全 |
| 🎨 显卡着色器缓存 | NVIDIA、AMD、Intel、DirectX 和 Steam 各游戏库的着色器缓存（删掉后第一次进游戏会稍慢一点） | 安全，不勾选 |
| 🔄 Windows 更新残留 | 已安装更新的下载包和传递优化缓存（需要管理员权限，没有权限时无法访问的部分会自动跳过） | ✅ 安全 |
| 📦 旧安装包 | 下载文件夹里超过 14 天的 exe、msi、msix、appx、iso 等安装程序 | 由你决定，默认放进回收站 |
| 📥 久未改动的大文件 | 下载文件夹里 100 MB 以上、超过 60 天没动过的文件 | 由你决定，默认放进回收站 |
| 🪟 Windows.old | 系统升级留下的旧版 Windows（交给 Windows 自己的存储设置清理） | 由你决定 |

再加一个**空间地图**：选一个盘，按文件夹和文件大小排序，点文件夹可以继续往下钻。大小只统计真实文件，不跟随链接。

## 安全设计

- **扫描是只读的。** 只有点「清理所选」并在确认框里确认之后才会删除。
- **你的文件夹被硬性保护。** 文档、桌面、图片、视频、音乐、收藏夹、OneDrive、用户目录、下载文件夹（作为文件夹）、Windows、Program Files、ProgramData 永远不能被当作清理目标；下载文件夹里只可能删除你**明确勾选**的单个文件，且默认放进回收站。规则集中在 `Guard`（`src/DiskClean.Core/Guard.cs`），扫描和清理前都会检查。
- **不跟随链接。** 路径中只要有目录联接（junction）或符号链接，这条路径就会被拒绝；扫描时也从不进入链接或 `.net` 运行时解包目录。
- **正在使用的文件直接跳过，从不强制删除。**
- **「由你决定」的项默认不勾选**，勾选后还要再确认一次；默认先放进回收站，可以还原。
- **不联网、没有遥测、没有账号。** 如果程序崩溃，错误只会写到本机的 `%LOCALAPPDATA%\DiskClean\crash.log`，不会发送到任何地方。
- **演示模式不读真实磁盘。** `--demo` 的首页数字、扫描结果、空间地图全部是示例数据，清理也是模拟的。

## 使用

编译好的程序在 `src\DiskClean.App\bin\Release\net9.0-windows\DiskClean.exe`（也可用下面的命令发布成单个文件）。

```powershell
dotnet publish src/DiskClean.App/DiskClean.App.csproj -c Release -r win-x64 --self-contained false -p:PublishSingleFile=true -o dist
```

- 直接双击 `DiskClean.exe`：打开图形界面。
- 想看效果但不想动真实文件：`DiskClean.exe --demo`。
- 想清理 Windows 更新残留更彻底：右键「以管理员身份运行」。程序启动时不会主动申请管理员权限。

### 命令行模式

程序同样可以从脚本或计划任务里运行，适合先「只读扫描留档」，确认后再清理：

```text
DiskClean.exe --scan-report <文件>              只读扫描并写出文本报告（不删除任何东西）
DiskClean.exe --clean <分类> --yes              清理指定内容；不加 --yes 只列出将要清理的项并以退出码 2 结束
DiskClean.exe --space <目录>                    以文本列出该目录里最占空间的内容（只读）
DiskClean.exe --demo ...                        以上命令加 --demo 时使用演示数据，不读写真实磁盘
```

- `<分类>` 可以是 `all`、`safe`（只包含默认勾选的安全项），或逗号分隔的 id：`recycle,temp,crash,browser,apps,shaders,windows,installers,downloads`。
- `--clean` 默认把「由你决定」的文件放进回收站；加 `--permanent` 改为永久删除；加 `--report <文件>` 把结果写成文本。
- `--scan-report` 可以搭配 `--categories temp,browser` 只扫描部分分类。
- 退出码：`0` 成功；`1` 出错；`2` 参数不对或没有确认。

开发时常用的其他参数：`--shots <目录>` 用演示数据把每个界面导出成 PNG；`--shots <目录> --live` 对真实磁盘做一次只读扫描并导出首页和结果页（同样不会删除任何东西）。还有 `--help`、`--version`。

## 构建与测试

需要 .NET 9 SDK（Windows）。

```powershell
dotnet build DiskClean.sln -c Release
dotnet test tests/DiskClean.Tests/DiskClean.Tests.csproj
```

测试全部在临时沙盒目录里进行（`Sandbox` 自己造了一份假的用户目录、Windows 目录和 ProgramData），**不会碰真实用户文件**，覆盖了：保护规则、只读测量、按年龄删除、目录联接跳过、占用文件跳过、回收站优先清空、重复确认保护、「由你决定」项进回收站/永久删除、空间地图、路径定义、偏好设置和报告输出。

### Rust 版本（rust 分支）

`rust` 分支上有一份功能等价的 Rust 重写，和 C# 代码放在同一个目录里（C# 的 `src/`、`tests/`、`DiskClean.sln` 原样保留，方便对照）。Rust 侧是一个 Cargo 工作区：

- `crates/diskc-core`：核心库（只读扫描、路径守卫、清理、空间分析、报告、演示数据），接口与 C# 的 `DiskClean.Core` 一一对应；
- `crates/diskc-app`：生成 `diskc.exe`，既是图形界面（eframe/egui，`src/gui/`），也是命令行入口（`src/cli.rs`）。

需要 Rust 稳定版工具链（edition 2024，rustc 1.85 或更新）和 Windows：

```powershell
cargo test -p diskc-core                        # 核心库测试，全部在临时沙盒目录里进行，不碰真实文件
cargo build -p diskc-app --release              # 生成 targeteleasediskc.exe
targeteleasediskc.exe --demo                 # 用演示数据打开界面
targeteleasediskc.exe --demo --shots shots   # 把 7 张演示截图导出到 shots```

完整的发行说明（包含内容、用法、运行环境、与 C# 版的差异和已知限制）见 [docs/RELEASE-rust.md](docs/RELEASE-rust.md)。

`diskc.exe` 的参数和 `DiskClean.exe` 相同：`--demo`、`--scan-report <文件>`、`--clean <分类> --yes [--permanent] [--report <文件>] [--recycle-review]`、`--space <目录>`、`--help`、`--version`，以及开发用的 `--shots <目录> [--live]`；退出码同样是 `0` 成功、`1` 出错、`2` 参数不对或没有确认。

## 项目结构

```text
Cargo.toml                 Rust 工作区（仅 rust 分支）
crates/
  diskc-core/              核心库，对应 DiskClean.Core
  diskc-app/               diskc.exe：图形界面（src/gui/）与命令行（src/cli.rs）
docs/shots-rust/           Rust 版本截图（由 diskc.exe --shots 生成）
src/
  DiskClean.Core/          与界面无关的核心逻辑（可单独测试）
    Guard.cs               受保护路径规则
    SafeFs.cs              带护栏的测量与删除（不跟链接、跳过占用文件）
    Scanner.cs             只读扫描
    Locations.cs           已知缓存位置清单
    Cleaner.cs             按选择清理
    SpaceScanner.cs        空间地图
    Catalog.cs / Models.cs 分类文案与数据模型
    Native.cs              回收站等 Windows 互操作
    SteamLibraries.cs      读取 Steam 库（含着色器缓存）
    DemoData.cs            演示数据
    ScanReport.cs          文本报告
    Preferences.cs         设置
    CrashLog.cs            本机崩溃日志
  DiskClean.App/           WPF 界面 + 命令行入口
    MainWindow.xaml(.cs)   清理 / 空间地图 两个页面，以及弹层
    Vms.cs                 界面绑定的视图模型
    App.xaml(.cs)          样式、启动参数、命令行模式
tests/DiskClean.Tests/     xUnit 测试
docs/shots/                README 用截图（由 --demo --shots 生成）
dist/                      发布输出（dotnet publish，可删除重建）
```

## 许可

本项目使用 **MIT + NO CLAUDE License (MITNC-1.0)**，SPDX 标识符为 `LicenseRef-MITNC-1.0`，完整条款见 [LICENSE](LICENSE)。这是在 MIT 基础上附加「NO CLAUDE」排除条款的源码公开许可（source-available），不是 OSI 认可的开源许可。许可证原文来自 [the-shop/mitnc](https://github.com/the-shop/mitnc)，Copyright (c) 2026 The Shop；再次分发时请保留 `LICENSE` 和 [NOTICE](NOTICE) 中的版权与许可信息。

设计上参考了 [krezio/roomy](https://github.com/krezio/roomy)（MIT License，Copyright (c) 2026 krezio），但没有复制其源代码；界面、核心逻辑与文本均为独立实现。`rust` 分支上的 Rust 工作区（`Cargo.toml`、`crates/`）属于同一个项目，以同一许可发布，SPDX 标识符同样为 `LicenseRef-MITNC-1.0`。
