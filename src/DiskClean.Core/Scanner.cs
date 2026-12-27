namespace DiskClean.Core;

public sealed class ScannerOptions
{
    public bool IsElevated { get; init; } = Native.IsElevated();
    /// <summary>Old installer files in Downloads must be at least this old to be offered.</summary>
    public TimeSpan InstallerMinAge { get; init; } = TimeSpan.FromDays(14);
    /// <summary>Big files in Downloads must be untouched for at least this long to be offered.</summary>
    public TimeSpan BigDownloadMinAge { get; init; } = TimeSpan.FromDays(60);
    public long BigDownloadMinBytes { get; init; } = 100L * 1024 * 1024;
    /// <summary>When set, only these category ids are scanned.</summary>
    public string[]? OnlyCategories { get; init; }
}

/// <summary>
/// Read-only scan. It never deletes, moves or locks anything: it measures what is inside known
/// cache locations, drops anything the guard refuses, and puts the results into fixed categories.
/// </summary>
public sealed class Scanner
{
    readonly SystemPaths _paths;
    readonly Guard _guard;
    readonly ScannerOptions _options;
    readonly IReadOnlyList<CacheTarget> _targets;
    readonly Func<IReadOnlyList<string>> _steamShaderFolders;
    readonly Func<(long Bytes, long Items)> _recycleProbe;
    readonly string? _windowsOldDir;

    public Scanner(SystemPaths paths, Guard guard, ScannerOptions? options = null,
        IReadOnlyList<CacheTarget>? targets = null,
        Func<IReadOnlyList<string>>? steamShaderFolders = null,
        Func<(long Bytes, long Items)>? recycleProbe = null,
        string? windowsOldDir = null)
    {
        _windowsOldDir = windowsOldDir;
        _paths = paths;
        _guard = guard;
        _options = options ?? new ScannerOptions();
        _targets = targets ?? Locations.Targets;
        _steamShaderFolders = steamShaderFolders ?? SteamLibraries.ShaderCacheFolders;
        _recycleProbe = recycleProbe ?? Native.QueryRecycleBin;

        // Steam libraries can live under Program Files, which the guard closes by default.
        // Their shadercache folder is registered as an allowed cache folder before scanning.
        try { foreach (var dir in _steamShaderFolders()) guard.AllowCacheFolder(dir); } catch { /* no Steam, no problem */ }
    }

    public ScanResult Scan(IProgress<string>? progress = null, CancellationToken ct = default)
    {
        var wanted = _options.OnlyCategories is { Length: > 0 } only
            ? new HashSet<string>(only, StringComparer.OrdinalIgnoreCase)
            : null;

        var categories = new List<CleanupCategory>();
        foreach (var id in Catalog.Ids)
        {
            ct.ThrowIfCancellationRequested();
            if (wanted is not null && !wanted.Contains(id)) continue;

            var category = Catalog.Create(id);
            progress?.Report("正在检查：" + category.Title);
            switch (id)
            {
                case "recycle": ScanRecycleBin(category); break;
                case "shaders": ScanCacheTargets(category, ct); ScanSteamShaders(category, ct); break;
                case "installers": ScanDownloads(category, installers: true, ct); break;
                case "downloads": ScanDownloads(category, installers: false, ct); break;
                case "windowsold": ScanWindowsOld(category); break;
                default: ScanCacheTargets(category, ct); break;
            }
            Finish(category);
            categories.Add(category);
        }
        return new ScanResult(categories, DateTime.UtcNow, _options.IsElevated, IsDemo: false);
    }

    void Finish(CleanupCategory category)
    {
        if (!category.HasContent)
            category.Hint = "没有找到可以清理的内容。";
        else if (category.NeedsAdmin && !_options.IsElevated)
            category.Hint = "当前没有管理员权限：再点“清理”时，无法访问的系统文件会被自动跳过。右键以管理员身份运行可以清理得更彻底。";
    }

    void ScanCacheTargets(CleanupCategory category, CancellationToken ct)
    {
        foreach (var target in _targets)
        {
            if (!string.Equals(target.CategoryId, category.Id, StringComparison.OrdinalIgnoreCase)) continue;
            ct.ThrowIfCancellationRequested();

            var baseDir = _paths.Base(target.Base);
            if (string.IsNullOrEmpty(baseDir)) continue;

            List<string> paths;
            try
            {
                paths = Expand(baseDir, target.Pattern)
                    .Where(p => _guard.CanDelete(p) && SafeFs.TrustedPath(p) is not null)
                    .ToList();
            }
            catch { continue; }
            if (paths.Count == 0) continue;

            long size = 0;
            int files = 0;
            foreach (var path in paths)
            {
                var (bytes, count) = SafeFs.Measure(path, target.MinAge, ct);
                size += bytes;
                files += count;
            }
            if (files == 0 || size == 0) continue; // nothing worth listing (e.g. a single empty file)

            category.Items.Add(new CleanupItem
            {
                Name = target.Name,
                Paths = paths,
                Size = size,
                FileCount = files,
                MinAge = target.MinAge,
                Detail = target.App,
            });
        }
    }

    void ScanSteamShaders(CleanupCategory category, CancellationToken ct)
    {
        IReadOnlyList<string> dirs;
        try { dirs = _steamShaderFolders(); } catch { return; }

        var allowed = dirs.Where(d => _guard.CanDelete(d) && SafeFs.TrustedPath(d) is not null).ToList();
        if (allowed.Count == 0) return;

        long size = 0;
        int files = 0;
        foreach (var dir in allowed)
        {
            var (bytes, count) = SafeFs.Measure(dir, null, ct);
            size += bytes;
            files += count;
        }
        if (files == 0) return;

        category.Items.Add(new CleanupItem
        {
            Name = "Steam 着色器缓存",
            Paths = allowed,
            Size = size,
            FileCount = files,
            Detail = "Steam",
        });
    }

    void ScanDownloads(CleanupCategory category, bool installers, CancellationToken ct)
    {
        var dir = _paths.Downloads;
        if (string.IsNullOrEmpty(dir) || !Directory.Exists(dir)) return;

        var now = DateTime.UtcNow;
        IEnumerable<string> files;
        try { files = Directory.EnumerateFiles(dir, "*", SearchOption.TopDirectoryOnly).ToList(); }
        catch { return; }

        foreach (var file in files)
        {
            ct.ThrowIfCancellationRequested();
            FileInfo info;
            try { info = new FileInfo(file); } catch { continue; }
            if (!info.Exists || !_guard.CanDelete(file)) continue;

            string kind;
            if (installers)
            {
                if (!InstallerExtensions.Contains(info.Extension)) continue;
                if (info.LastWriteTimeUtc > now - _options.InstallerMinAge) continue;
                kind = "安装包";
            }
            else
            {
                if (info.Length < _options.BigDownloadMinBytes) continue;
                if (info.LastWriteTimeUtc > now - _options.BigDownloadMinAge) continue;
                kind = "大文件";
            }

            category.Items.Add(new CleanupItem
            {
                Name = info.Name,
                Paths = [info.FullName],
                Size = info.Length,
                FileCount = 1,
                IsFile = true,
                MinAge = installers ? _options.InstallerMinAge : _options.BigDownloadMinAge,
                Detail = $"{kind} · 修改于 {Format.When(info.LastWriteTime)}",
            });
        }
        category.Items.Sort((a, b) => b.Size.CompareTo(a.Size));
    }

    void ScanWindowsOld(CleanupCategory category)
    {
        // Windows.old sits next to the Windows folder, on the same drive.
        string dir;
        if (_windowsOldDir is not null) dir = _windowsOldDir;
        else
        {
            var root = Path.GetPathRoot(_paths.Windows);
            if (string.IsNullOrEmpty(root)) return;
            dir = Path.Combine(root, "Windows.old");
        }
        if (!Directory.Exists(dir)) return;

        var (bytes, files) = SafeFs.Measure(dir, null);
        if (bytes <= 0) return;

        category.Items.Add(new CleanupItem
        {
            Name = "Windows.old",
            Paths = [dir],
            Size = bytes,
            FileCount = files,
            Detail = "交给 Windows 存储设置清理",
        });
    }

    void ScanRecycleBin(CleanupCategory category)
    {
        long bytes, items;
        try { (bytes, items) = _recycleProbe(); } catch { return; }
        if (bytes <= 0 && items <= 0) return;

        category.Items.Add(new CleanupItem
        {
            Name = "回收站",
            Paths = [],
            Size = bytes,
            FileCount = (int)Math.Min(items, int.MaxValue),
            Detail = Format.Count(items) + " 个项目",
        });
    }

    static readonly HashSet<string> InstallerExtensions = new(StringComparer.OrdinalIgnoreCase)
    {
        ".exe", ".msi", ".msix", ".msixbundle", ".appx", ".appxbundle", ".iso", ".img",
    };

    /// <summary>Expands a path pattern where "*" matches every subfolder at that position.</summary>
    public static List<string> Expand(string dir, string pattern)
    {
        var result = new List<string>();
        if (string.IsNullOrEmpty(pattern))
        {
            if (Directory.Exists(dir)) result.Add(dir);
            return result;
        }

        IEnumerable<string> current = [dir];
        foreach (var part in pattern.Split('\\', StringSplitOptions.RemoveEmptyEntries))
        {
            var next = new List<string>();
            foreach (var candidate in current)
            {
                if (part == "*")
                {
                    try { next.AddRange(Directory.EnumerateDirectories(candidate)); } catch { /* inaccessible */ }
                }
                else
                {
                    var child = Path.Combine(candidate, part);
                    if (Directory.Exists(child)) next.Add(child);
                }
            }
            current = next;
            if (next.Count == 0) break;
        }

        foreach (var p in current)
            if (!result.Contains(p, StringComparer.OrdinalIgnoreCase)) result.Add(p);
        return result;
    }
}
