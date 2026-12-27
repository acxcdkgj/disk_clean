namespace DiskClean.Core;

public enum GuardVerdict { Allow, Block }

public sealed record GuardDecision(GuardVerdict Verdict, string Reason)
{
    public bool Allowed => Verdict == GuardVerdict.Allow;
}

/// <summary>
/// The last line of defence before anything is deleted. The scanner only produces candidates from
/// known cache locations, and every path is checked here again before it is measured or removed:
/// personal folders can never be touched, Downloads only loses single files, and system folders
/// (Windows, Program Files, ProgramData) are closed except for a short allowlist of cache folders.
/// </summary>
public sealed class Guard
{
    // Anchors can never be deleted themselves, and neither can any folder above them.
    // Their contents are handled by the rules below: personal folders and the Downloads folder
    // are closed to subfolders, while AppData stays open so cache folders can be cleaned.
    readonly string[] _anchors;
    readonly string[] _personal;      // nothing inside these is ever deleted
    readonly string[] _systemRoots;   // inside these: only allowlisted cache folders
    readonly List<string> _systemAllowed;
    readonly string[] _downloads;

    Guard(string[] anchors, string[] personal, string[] systemRoots, IEnumerable<string> systemAllowed, string[] downloads)
    {
        _anchors = anchors; _personal = personal; _systemRoots = systemRoots;
        _systemAllowed = [.. systemAllowed]; _downloads = downloads;
    }

    public static Guard Create(SystemPaths p)
    {
        string[] personal = [.. p.PersonalFolders.Select(Norm).Where(s => s.Length > 0).Distinct(StringComparer.OrdinalIgnoreCase)];
        string[] downloads = [Norm(p.Downloads)];
        string[] systemRoots = [Norm(p.Windows), Norm(p.ProgramFiles), Norm(p.ProgramFilesX86), Norm(p.ProgramData)];
        string[] systemAllowed =
        [
            Norm(Path.Combine(p.Windows, "Temp")),
            Norm(Path.Combine(p.Windows, "SystemTemp")),
            Norm(Path.Combine(p.Windows, "SoftwareDistribution", "Download")),
            Norm(Path.Combine(p.Windows, "Minidump")),
            Norm(Path.Combine(p.Windows, "LiveKernelReports")),
            Norm(Path.Combine(p.ProgramData, "Microsoft", "Windows", "DeliveryOptimization", "Cache")),
            Norm(Path.Combine(p.ProgramData, "Microsoft", "Windows", "WER")),
        ];
        string[] anchors =
        [
            Norm(p.UserProfile), Norm(p.LocalAppData), Norm(p.RoamingAppData),
            .. personal, .. downloads, .. systemRoots,
        ];
        return new Guard(anchors, personal, systemRoots, [.. systemAllowed], downloads);
    }

    public bool CanDelete(string? path) => Check(path).Allowed;

    /// <summary>
    /// Registers one extra folder inside a system root as a cache folder the guard may allow
    /// (used for Steam library shadercache folders, which usually live under Program Files).
    /// </summary>
    public void AllowCacheFolder(string folder)
    {
        var norm = Norm(folder);
        if (norm.Length > 0 && !_systemAllowed.Contains(norm, StringComparer.OrdinalIgnoreCase)) _systemAllowed.Add(norm);
    }

    public GuardDecision Check(string? target)
    {
        if (string.IsNullOrWhiteSpace(target)) return Block("路径为空");
        if (!Path.IsPathFullyQualified(target)) return Block("不是绝对路径");

        string full;
        try { full = Norm(Path.GetFullPath(target)); }
        catch { return Block("路径无效"); }

        if (full.StartsWith(@"\\", StringComparison.Ordinal)) return Block("不处理网络路径");

        var root = Norm(Path.GetPathRoot(full) ?? "");
        if (root.Length == 0 || full.Length <= root.Length) return Block("驱动器根目录受保护");

        // A top-level folder such as C:\Users or D:\Games is never a cleanup target.
        var relative = full[root.Length..].TrimStart(Path.DirectorySeparatorChar);
        if (!relative.Contains(Path.DirectorySeparatorChar)) return Block("顶层目录受保护");

        // The target itself is a protected folder, or a folder that contains one.
        foreach (var anchor in _anchors)
            if (IsSameOrInside(anchor, full)) return Block("受保护的文件夹：" + anchor);

        foreach (var dir in _personal)
            if (IsSameOrInside(full, dir)) return Block("个人文件夹受保护：" + dir);

        foreach (var dir in _downloads)
            if (IsSameOrInside(full, dir))
            {
                // The Downloads folder itself and its subfolders are off limits. A single file that sits
                // directly in Downloads may go, but only when the user explicitly picked it (the scanner
                // never selects "your call" items by default).
                var parent = Norm(Path.GetDirectoryName(full) ?? "");
                if (parent.Equals(dir, StringComparison.OrdinalIgnoreCase) && File.Exists(full) && !Directory.Exists(full))
                    return Allow("下载文件夹中的单个文件");
                return Block("下载文件夹及其中的文件夹受保护");
            }

        foreach (var sys in _systemRoots)
            if (IsSameOrInside(full, sys))
                return _systemAllowed.Any(a => IsSameOrInside(full, a))
                    ? Allow("系统缓存目录")
                    : Block("系统目录受保护：" + sys);

        return Allow("用户缓存目录");
    }

    static GuardDecision Allow(string reason) => new(GuardVerdict.Allow, reason);
    static GuardDecision Block(string reason) => new(GuardVerdict.Block, reason);

    /// <summary>True when <paramref name="path"/> is <paramref name="parent"/> or lives somewhere below it.</summary>
    public static bool IsSameOrInside(string path, string parent)
    {
        var p = Norm(path); var q = Norm(parent);
        if (p.Length == 0 || q.Length == 0) return false;
        if (p.Equals(q, StringComparison.OrdinalIgnoreCase)) return true;
        return p.Length > q.Length
            && p.StartsWith(q, StringComparison.OrdinalIgnoreCase)
            && p[q.Length] == Path.DirectorySeparatorChar;
    }

    static string Norm(string? path)
    {
        if (string.IsNullOrWhiteSpace(path)) return "";
        try { path = Path.GetFullPath(path); } catch { return ""; }
        var root = Path.GetPathRoot(path);
        return path.Length > (root?.Length ?? 0) ? path.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar) : path;
    }
}
