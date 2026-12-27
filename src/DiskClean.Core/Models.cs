namespace DiskClean.Core;

/// <summary>How careful the app is with a category. Review items start unticked and ask before deleting.</summary>
public enum Safety { Safe, Review }

public enum CleanAction
{
    /// <summary>Delete files. For folders this means deleting the contents and keeping the folder itself.</summary>
    Delete,
    /// <summary>Empty the Windows Recycle Bin.</summary>
    EmptyRecycleBin,
    /// <summary>Only Windows can remove it safely, so the app opens Windows Storage settings instead.</summary>
    OpenSettings,
}

public sealed class CleanupItem
{
    public required string Name { get; init; }
    public required IReadOnlyList<string> Paths { get; init; }
    public string Path => Paths.Count > 0 ? Paths[0] : "";
    public long Size { get; set; }
    public int FileCount { get; set; }
    public bool IsFile { get; init; }
    public string? Detail { get; init; }
    /// <summary>Only files older than this are measured and deleted. Null means no age limit.</summary>
    public TimeSpan? MinAge { get; init; }
    /// <summary>False when the guard refused this item, e.g. a junction sits in its path.</summary>
    public bool Allowed { get; set; } = true;
}

public sealed class CleanupCategory
{
    public required string Id { get; init; }
    public required string Title { get; init; }
    public required string Description { get; init; }
    /// <summary>Segoe Fluent Icons / Segoe MDL2 Assets code point.</summary>
    public required string Glyph { get; init; }
    public Safety Safety { get; init; } = Safety.Safe;
    public CleanAction Action { get; init; } = CleanAction.Delete;
    public bool SelectedByDefault { get; init; }
    public bool NeedsAdmin { get; init; }
    /// <summary>Set by the scanner when something needs explaining (no admin rights, nothing found...).</summary>
    public string? Hint { get; set; }
    public List<CleanupItem> Items { get; } = [];
    public long Size => Items.Sum(i => i.Size);
    public int FileCount => Items.Sum(i => i.FileCount);
    public bool HasContent => Items.Count > 0 && (Size > 0 || FileCount > 0);
}

public sealed record ScanResult(IReadOnlyList<CleanupCategory> Categories, DateTime ScannedAtUtc, bool IsElevated, bool IsDemo)
{
    public long TotalSize => Categories.Sum(c => c.Size);
    public long DefaultSelectedSize => Categories.Where(c => c.SelectedByDefault).Sum(c => c.Size);
}

public sealed record CleanJob(CleanupCategory Category, IReadOnlyList<CleanupItem> Items);

/// <param name="Freed">Bytes deleted from disk.</param>
/// <param name="Skipped">Bytes that were selected but could not be removed (in use, no permission, protected).</param>
/// <param name="Recycled">Bytes moved to the Recycle Bin. Not counted in <paramref name="Freed"/>.</param>
public sealed record CleanResult(long Freed, long Skipped, int Files, long Recycled = 0);

public sealed record CleanProgress(double Fraction, string Step);
