using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using DiskClean.Core;

namespace DiskClean.App;

public partial class App : Application
{
    [DllImport("kernel32.dll")] static extern bool AttachConsole(int processId);

    protected override async void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        DispatcherUnhandledException += (_, ex) =>
        {
            CrashLog.Write(ex.Exception);
            MessageBox.Show("DiskClean 遇到了一个错误，详细信息已写入：\n" + CrashLog.DefaultPath + "\n\n" + ex.Exception.Message, "DiskClean", MessageBoxButton.OK, MessageBoxImage.Error);
            ex.Handled = true;
            Shutdown(1);
        };
        AppDomain.CurrentDomain.UnhandledException += (_, ex) => { if (ex.ExceptionObject is Exception error) CrashLog.Write(error); };
        TaskScheduler.UnobservedTaskException += (_, ex) => { CrashLog.Write(ex.Exception); ex.SetObserved(); };
        var args = e.Args;

        if (args.Length > 0 && Cli.IsCommand(args))
        {
            AttachConsole(-1); // let Console.WriteLine reach the terminal that started us
            try { Console.OutputEncoding = new UTF8Encoding(encoderShouldEmitUTF8Identifier: false); } catch { /* keep the default */ }
            int code;
            try { code = await Cli.RunAsync(args); }
            catch (Exception ex) { Console.Error.WriteLine("出错：" + ex.Message); code = 1; }
            Shutdown(code);
            return;
        }

        int shotsIndex = Array.FindIndex(args, a => a.Equals("--shots", StringComparison.OrdinalIgnoreCase));

        // --shots runs on demo data unless --live is also given. Even with --live it only takes
        // read-only screenshots (home and scan results); it never opens the confirm dialog.
        bool live = args.Contains("--live", StringComparer.OrdinalIgnoreCase);
        bool demo = args.Contains("--demo", StringComparer.OrdinalIgnoreCase) || (shotsIndex >= 0 && !live);
        var window = new MainWindow(demo);
        MainWindow = window;
        window.Show();

        if (shotsIndex >= 0 && shotsIndex + 1 < args.Length)
        {
            if (live) _ = window.PlayLiveShotsAsync(args[shotsIndex + 1]);
            else _ = window.PlayDemoForShotsAsync(args[shotsIndex + 1]);
        }
    }
}

/// <summary>Command line modes, so the tool also works from scripts and scheduled tasks.</summary>
public static class Cli
{
    /// <summary>True for the text modes; anything else (plain start, --demo, --shots) opens the window.</summary>
    public static bool IsCommand(string[] args) => args.Any(a => a.ToLowerInvariant() is
        "--scan-report" or "--clean" or "--space" or "--help" or "-h" or "--version");

    const string Usage = """
        DiskClean 磁盘清理（只读扫描，确认后才删除）

        用法：
          DiskClean.exe                       打开图形界面
          DiskClean.exe --demo                用演示数据打开图形界面
          DiskClean.exe --scan-report <文件>  只读扫描并把结果写到文本文件（不会删除任何东西）
          DiskClean.exe --clean <分类> --yes  清理指定内容。分类可以是 all、safe，或逗号分隔的 id：
                                              recycle,temp,crash,browser,apps,shaders,windows,installers,downloads
          DiskClean.exe --space <目录>        以文本形式列出该目录下最占空间的内容（只读）

        选项：
          --demo              配合 --scan-report / --clean 使用演示数据，不读写真实磁盘
          --recycle-review    配合 --clean：把“由你决定”的文件放进回收站（默认）
          --permanent         配合 --clean：直接永久删除“由你决定”的文件
          --report <文件>     配合 --clean：把清理结果写到文本文件
          --json              配合 --scan-report / --clean：额外输出 JSON（写到 --report 指定的文件或标准输出）
          -h, --help          显示这段帮助
          --version           显示版本

        退出码：0 成功；1 出错；2 参数不对或没有加 --yes 确认。
        """;

    public static async Task<int> RunAsync(string[] args)
    {
        string? Value(string name)
        {
            int i = Array.FindIndex(args, a => a.Equals(name, StringComparison.OrdinalIgnoreCase));
            return i >= 0 && i + 1 < args.Length && !args[i + 1].StartsWith("--", StringComparison.Ordinal) ? args[i + 1] : null;
        }
        bool Flag(string name) => args.Any(a => a.Equals(name, StringComparison.OrdinalIgnoreCase));

        if (Flag("--help") || Flag("-h")) { Console.WriteLine(Usage); return 0; }
        if (Flag("--version")) { Console.WriteLine("DiskClean 1.0.0"); return 0; }

        bool demo = Flag("--demo");
        if (Value("--scan-report") is { } reportFile) return await ScanReportCommand(reportFile, demo, Value("--categories"));
        if (Value("--clean") is { } selected) return await CleanCommand(selected, demo, Flag("--yes"), Flag("--permanent"), Value("--report"));
        if (Value("--space") is { } dir) return SpaceCommand(dir);

        Console.WriteLine(Usage);
        return 2;
    }

    static Scanner CreateScanner(string[]? only = null)
    {
        var paths = SystemPaths.Current();
        return new Scanner(paths, Guard.Create(paths), new ScannerOptions { OnlyCategories = only });
    }

    static async Task<int> ScanReportCommand(string reportFile, bool demo, string? categories)
    {
        string[]? only = categories?.Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        var result = demo ? DemoData.Create() : await Task.Run(() => CreateScanner(only).Scan());
        ScanReport.Write(result, reportFile);
        Console.WriteLine($"扫描完成：发现 {Format.Bytes(result.TotalSize)} 可以清理（默认勾选 {Format.Bytes(result.DefaultSelectedSize)}）。报告已写入 {Path.GetFullPath(reportFile)}");
        return 0;
    }

    static async Task<int> CleanCommand(string selected, bool demo, bool confirmed, bool permanent, string? reportFile)
    {
        var ids = selected.Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
        bool all = ids.Any(i => i.Equals("all", StringComparison.OrdinalIgnoreCase));
        bool safe = ids.Any(i => i.Equals("safe", StringComparison.OrdinalIgnoreCase));

        var unknown = ids.Where(i => !i.Equals("all", StringComparison.OrdinalIgnoreCase) && !i.Equals("safe", StringComparison.OrdinalIgnoreCase)
            && Catalog.Find(i) is null).ToList();
        if (unknown.Count > 0) { Console.Error.WriteLine("未知的分类：" + string.Join(", ", unknown)); return 2; }

        string[]? only = all || safe || ids.Length == 0 ? null : ids;
        var result = demo ? DemoData.Create() : await Task.Run(() => CreateScanner(only).Scan());

        var chosen = result.Categories.Where(c => c.HasContent && (all || (safe && c.Safety == Safety.Safe) || ids.Contains(c.Id, StringComparer.OrdinalIgnoreCase))).ToList();
        var jobs = chosen.Where(c => c.Action == CleanAction.Delete && c.Items.Any(i => i.Allowed))
            .Select(c => new CleanJob(c, c.Items.Where(i => i.Allowed).ToList())).ToList();
        var openSettings = chosen.Where(c => c.Action == CleanAction.OpenSettings).ToList();

        if (chosen.Count == 0) { Console.WriteLine("没有找到可以清理的内容。"); return 0; }

        Console.WriteLine("将要清理：");
        foreach (var c in chosen)
        {
            string how = c.Action switch
            {
                CleanAction.EmptyRecycleBin => "清空回收站",
                CleanAction.OpenSettings => "打开 Windows 存储设置（需要你手动操作）",
                _ when c.Safety == Safety.Review && !permanent => "放入回收站",
                _ => "永久删除",
            };
            Console.WriteLine($"  - {c.Title}：{Format.Bytes(c.Size)}（{Format.Count(c.FileCount)} 个文件，{how}）");
        }

        if (!confirmed)
        {
            Console.WriteLine("没有加 --yes，所以什么都没有删除。确认无误后请在命令末尾加上 --yes。");
            return 2;
        }

        // OpenSettings categories are never run through the cleaner, so the bin is not emptied
        // when the user only asked for Windows.old.
        var recycleJobs = jobs.Where(j => recycleReview(j, permanent)).Select(j => new CleanJob(j.Category, j.Items)).ToList();
        CleanResult cleaned = new(0, 0, 0);
        if (demo)
        {
            cleaned = Simulate(jobs, recycleReview: !permanent);
            Console.WriteLine("（演示模式：没有删除任何文件）");
        }
        else if (jobs.Count > 0)
        {
            var cleaner = new Cleaner(Guard.Create(SystemPaths.Current()));
            cleaned = await Task.Run(() => cleaner.Run(jobs, recycleReview: !permanent));
        }

        foreach (var c in openSettings)
            Console.WriteLine($"  · {c.Title}（{Format.Bytes(c.Size)}）需要你自己清理：打开 设置 → 系统 → 存储 → 临时文件。");

        Console.WriteLine($"完成：释放 {Format.Bytes(cleaned.Freed)}，放入回收站 {Format.Bytes(cleaned.Recycled)}，删除 {Format.Count(cleaned.Files)} 个文件，跳过 {Format.Bytes(cleaned.Skipped)}。");

        if (reportFile is not null)
        {
            var sb = new StringBuilder();
            sb.AppendLine("DiskClean 清理结果" + (demo ? "（演示数据，未删除任何文件）" : ""));
            sb.AppendLine("时间：" + DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss"));
            foreach (var c in chosen) sb.AppendLine($"  - {c.Title}：{Format.Bytes(c.Size)}");
            sb.AppendLine($"释放：{Format.Bytes(cleaned.Freed)}；放入回收站：{Format.Bytes(cleaned.Recycled)}；删除文件：{Format.Count(cleaned.Files)}；跳过：{Format.Bytes(cleaned.Skipped)}");
            ScanReport.WriteText(reportFile, sb.ToString());
        }
        return 0;

        static bool recycleReview(CleanJob j, bool permanent) => !permanent && j.Category.Safety == Safety.Review;
    }

    /// <summary>Demo "cleaning": reports what would happen without touching the disk.</summary>
    static CleanResult Simulate(IReadOnlyList<CleanJob> jobs, bool recycleReview)
    {
        long freed = 0, recycled = 0;
        int files = 0;
        foreach (var job in jobs)
        {
            if (job.Category.Action != CleanAction.Delete) continue;
            foreach (var item in job.Items)
            {
                files += item.FileCount;
                if (recycleReview && job.Category.Safety == Safety.Review) recycled += item.Size;
                else freed += item.Size;
            }
        }
        return new CleanResult(freed, 0, files, recycled);
    }

    static int SpaceCommand(string dir)
    {
        try
        {
            var listing = SpaceScanner.Scan(dir);
            Console.WriteLine($"{listing.Path}  共 {Format.Bytes(listing.TotalSize)}" + (listing.FreeBytes is { } free ? $"，可用 {Format.Bytes(free)} / 共 {Format.Bytes(listing.CapacityBytes ?? 0)}" : ""));
            Console.WriteLine();
            Console.WriteLine("文件夹：");
            foreach (var f in listing.Folders.Take(15))
                Console.WriteLine($"  {Format.Bytes(f.Size),10}  {f.Name}" + (f.Note is null ? "" : $"  （{f.Note}）"));
            Console.WriteLine("最大的文件：");
            foreach (var f in listing.Files.Take(15))
                Console.WriteLine($"  {Format.Bytes(f.Size),10}  {f.Name}");
            return 0;
        }
        catch (Exception ex) { Console.Error.WriteLine("无法读取该目录：" + ex.Message); return 1; }
    }
}
