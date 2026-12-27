namespace DiskClean.Core;

public sealed record SpaceNode(string Path, string Name, long Size, bool IsDirectory, int FileCount, string? Note = null);

/// <summary>One folder level for the space map: its subfolders and biggest files, each with its size.</summary>
public sealed record SpaceListing(string Path, long TotalSize, long DirectFilesSize, long? FreeBytes, long? CapacityBytes,
    IReadOnlyList<SpaceNode> Folders, IReadOnlyList<SpaceNode> Files);

/// <summary>
/// Read-only "what is taking up space here" view. Sizes are measured with the same rules as cleanup:
/// junctions and symlinks are never followed, so a link cannot double count or escape the folder.
/// </summary>
public static class SpaceScanner
{
    public static SpaceListing Scan(string path, int maxFiles = 30, CancellationToken ct = default)
    {
        string full;
        try { full = Path.GetFullPath(path); } catch { throw new DirectoryNotFoundException(path); }
        if (!Directory.Exists(full)) throw new DirectoryNotFoundException(full);

        var folders = new List<SpaceNode>();
        var files = new List<SpaceNode>();
        long directFiles = 0;

        IEnumerable<string> dirs, entries;
        try { dirs = Directory.EnumerateDirectories(full).ToList(); } catch { dirs = []; }
        try { entries = Directory.EnumerateFiles(full).ToList(); } catch { entries = []; }

        foreach (var dir in dirs)
        {
            ct.ThrowIfCancellationRequested();
            string? note = null;
            if (SafeFs.TrustedPath(dir) is null) note = "链接，已跳过";
            var (bytes, count) = note is null ? SafeFs.Measure(dir, null, ct) : (0, 0);
            if (note is null && count == 0) note = "空或无法访问";
            folders.Add(new SpaceNode(dir, Path.GetFileName(dir), bytes, true, count, note));
        }

        foreach (var file in entries)
        {
            ct.ThrowIfCancellationRequested();
            try
            {
                var info = new FileInfo(file);
                if ((info.Attributes & FileAttributes.ReparsePoint) != 0) continue;
                directFiles += info.Length;
                files.Add(new SpaceNode(file, info.Name, info.Length, false, 1));
            }
            catch { /* vanished while scanning */ }
        }

        folders.Sort((a, b) => b.Size.CompareTo(a.Size));
        files.Sort((a, b) => b.Size.CompareTo(a.Size));

        long? free = null, capacity = null;
        try
        {
            var root = Path.GetPathRoot(full);
            if (!string.IsNullOrEmpty(root))
            {
                var drive = new DriveInfo(root);
                if (drive.IsReady) { free = drive.AvailableFreeSpace; capacity = drive.TotalSize; }
            }
        }
        catch { /* not a ready drive */ }

        long total = folders.Sum(f => f.Size) + directFiles;
        return new SpaceListing(full, total, directFiles, free, capacity, folders, files.Take(maxFiles).ToList());
    }

    /// <summary>Ready fixed drives, for the drive picker.</summary>
    public static IReadOnlyList<DriveInfo> Drives()
    {
        try { return DriveInfo.GetDrives().Where(d => d.IsReady && d.DriveType == DriveType.Fixed).ToList(); }
        catch { return []; }
    }
}
