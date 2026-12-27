using System.IO.Enumeration;

namespace DiskClean.Core;

/// <summary>
/// Measuring and deleting with guard rails: nothing is ever reached through a junction or symlink,
/// files that are in use are skipped (never forced), and folders are emptied rather than removed
/// unless the caller explicitly asks to remove the folder itself once it is empty.
/// </summary>
public static class SafeFs
{
    public readonly record struct DeleteOutcome(long Freed, int Deleted, int Failed);

    static EnumerationOptions Deep() => new()
    {
        RecurseSubdirectories = true,
        IgnoreInaccessible = true,
        // Reparse points (junctions, symlinks, mount points) are neither counted nor entered.
        AttributesToSkip = FileAttributes.ReparsePoint,
        ReturnSpecialDirectories = false,
    };

    // ".net" folders hold files that single-file .NET apps unpack while they run. Deleting them under a
    // running app breaks it, so cleanup never goes inside.
    static bool IsRuntimeCache(ref FileSystemEntry e) =>
        e.IsDirectory && e.FileName.Equals(".net", StringComparison.OrdinalIgnoreCase);

    static DateTime Cutoff(TimeSpan? minAge) => minAge is { } a ? DateTime.UtcNow - a : DateTime.MaxValue;

    public static bool Exists(string path) => File.Exists(path) || Directory.Exists(path);

    /// <summary>
    /// Returns the full path when neither it nor any folder between it and the drive root is a
    /// junction or symlink. Returns null when a link is in the way, so callers can refuse to continue.
    /// </summary>
    public static string? TrustedPath(string? path)
    {
        if (string.IsNullOrWhiteSpace(path)) return null;
        string full;
        try { full = Path.GetFullPath(path); } catch { return null; }

        var root = Path.GetPathRoot(full);
        if (string.IsNullOrEmpty(root)) return null;

        var current = root;
        foreach (var part in full[root.Length..].Split(Path.DirectorySeparatorChar, StringSplitOptions.RemoveEmptyEntries))
        {
            current = Path.Combine(current, part);
            FileAttributes attr;
            try { attr = File.GetAttributes(current); }
            catch (FileNotFoundException) { break; }
            catch (DirectoryNotFoundException) { break; }
            catch { return null; } // cannot verify (e.g. access denied): treat as untrusted
            if ((attr & FileAttributes.ReparsePoint) != 0) return null;
        }
        return full;
    }

    public static (long Bytes, int Files) Measure(string path, TimeSpan? minAge, CancellationToken ct = default)
    {
        long bytes = 0;
        int files = 0;
        var cutoff = Cutoff(minAge);
        try
        {
            if (TrustedPath(path) is not { } root) return (0, 0);

            if (File.Exists(root))
            {
                var fi = new FileInfo(root);
                return fi.LastWriteTimeUtc <= cutoff ? (fi.Length, 1) : (0, 0);
            }
            if (!Directory.Exists(root)) return (0, 0);

            var entries = new FileSystemEnumerable<(long Length, DateTime Modified)>(root,
                (ref FileSystemEntry e) => (e.Length, e.LastWriteTimeUtc.UtcDateTime), Deep())
            {
                ShouldIncludePredicate = (ref FileSystemEntry e) => !e.IsDirectory,
                ShouldRecursePredicate = (ref FileSystemEntry e) => !IsRuntimeCache(ref e),
            };
            foreach (var (length, modified) in entries)
            {
                ct.ThrowIfCancellationRequested();
                if (modified <= cutoff) { bytes += length; files++; }
            }
        }
        catch (OperationCanceledException) { throw; }
        catch { /* keep whatever was counted so far */ }
        return (bytes, files);
    }

    /// <summary>
    /// Deletes a file, or the contents of a folder. Files newer than <paramref name="minAge"/> are left
    /// alone. The folder itself stays unless <paramref name="removeRootIfEmpty"/> is true and it ends up empty.
    /// </summary>
    public static DeleteOutcome Delete(string path, TimeSpan? minAge, bool removeRootIfEmpty = false, CancellationToken ct = default)
    {
        var cutoff = Cutoff(minAge);
        if (TrustedPath(path) is not { } root) return new(0, 0, 1);

        if (File.Exists(root))
        {
            var fi = new FileInfo(root);
            if (fi.LastWriteTimeUtc > cutoff) return default;
            return DeleteFile(root) ? new(fi.Length, 1, 0) : new(0, 0, 1);
        }
        if (!Directory.Exists(root)) return default;

        List<(string Path, long Length, DateTime Modified)> files;
        try
        {
            files = new FileSystemEnumerable<(string, long, DateTime)>(root,
                (ref FileSystemEntry e) => (e.ToFullPath(), e.Length, e.LastWriteTimeUtc.UtcDateTime), Deep())
            {
                ShouldIncludePredicate = (ref FileSystemEntry e) => !e.IsDirectory,
                ShouldRecursePredicate = (ref FileSystemEntry e) => !IsRuntimeCache(ref e),
            }.ToList();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { return new(0, 0, 1); }

        long freed = 0;
        int deleted = 0, failed = 0;
        foreach (var (file, length, modified) in files)
        {
            ct.ThrowIfCancellationRequested();
            if (modified > cutoff) continue;
            if (DeleteFile(file)) { freed += length; deleted++; } else failed++;
        }

        RemoveEmptySubfolders(root);

        if (removeRootIfEmpty)
        {
            try { if (Directory.Exists(root) && !Directory.EnumerateFileSystemEntries(root).Any()) Directory.Delete(root, false); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { /* leave it */ }
        }
        return new(freed, deleted, failed);
    }

    /// <summary>Sends a single file to the Recycle Bin (no dialogs, no sound). Folders are refused.</summary>
    public static DeleteOutcome Recycle(string path, TimeSpan? minAge, CancellationToken ct = default)
    {
        if (TrustedPath(path) is not { } root) return new(0, 0, 1);
        if (!File.Exists(root) || Directory.Exists(root)) return new(0, 0, 1);
        var fi = new FileInfo(root);
        if (fi.LastWriteTimeUtc > Cutoff(minAge)) return default;
        long length = fi.Length;
        return Native.MoveToRecycleBin(root) ? new(length, 1, 0) : new(0, 0, 1);
    }

    /// <summary>Remove now-empty folders below <paramref name="root"/>, deepest first. The root itself stays.</summary>
    static void RemoveEmptySubfolders(string root)
    {
        try
        {
            var dirs = new FileSystemEnumerable<string>(root, (ref FileSystemEntry e) => e.ToFullPath(), Deep())
            {
                ShouldIncludePredicate = (ref FileSystemEntry e) => e.IsDirectory,
                ShouldRecursePredicate = (ref FileSystemEntry e) => !IsRuntimeCache(ref e),
            }.OrderByDescending(d => d.Length).ToList();

            foreach (var dir in dirs)
            {
                try { if (!Directory.EnumerateFileSystemEntries(dir).Any()) Directory.Delete(dir, false); }
                catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { /* not empty or in use */ }
            }
        }
        catch { /* best effort */ }
    }

    static bool DeleteFile(string file)
    {
        try
        {
            File.SetAttributes(file, FileAttributes.Normal);
            File.Delete(file);
            return true;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { return false; }
    }
}
