using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace DiskClean.Core;

/// <summary>Finds Steam library folders so their shader caches can be offered for cleanup.</summary>
public static partial class SteamLibraries
{
    [GeneratedRegex("\"path\"\\s+\"([^\"]+)\"", RegexOptions.IgnoreCase)]
    private static partial Regex PathLine();

    /// <summary>Steam root from the registry, or null when Steam is not installed.</summary>
    public static string? FindSteamRoot()
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(@"Software\Valve\Steam");
            var path = key?.GetValue("SteamPath") as string;
            return !string.IsNullOrWhiteSpace(path) && Directory.Exists(path) ? Path.GetFullPath(path) : null;
        }
        catch { return null; }
    }

    /// <summary>Reads library folders from steamapps\libraryfolders.vdf (new and old format).</summary>
    public static IReadOnlyList<string> ReadLibraryFolders(string vdfPath)
    {
        var result = new List<string>();
        try
        {
            if (!File.Exists(vdfPath)) return result;
            foreach (Match m in PathLine().Matches(File.ReadAllText(vdfPath)))
            {
                var path = m.Groups[1].Value.Replace(@"\\", @"\");
                if (Path.IsPathFullyQualified(path) && Directory.Exists(path) && !result.Contains(path, StringComparer.OrdinalIgnoreCase))
                    result.Add(path);
            }
        }
        catch { /* unreadable: ignore */ }
        return result;
    }

    /// <summary>All "steamapps\shadercache" folders that exist, across every library.</summary>
    public static IReadOnlyList<string> ShaderCacheFolders()
    {
        var dirs = new List<string>();
        if (FindSteamRoot() is not { } root) return dirs;

        var libraries = new List<string> { root };
        foreach (var lib in ReadLibraryFolders(Path.Combine(root, "steamapps", "libraryfolders.vdf")))
            if (!libraries.Contains(lib, StringComparer.OrdinalIgnoreCase)) libraries.Add(lib);

        foreach (var lib in libraries)
        {
            var dir = Path.Combine(lib, "steamapps", "shadercache");
            if (Directory.Exists(dir) && !dirs.Contains(dir, StringComparer.OrdinalIgnoreCase)) dirs.Add(dir);
        }
        return dirs;
    }
}
