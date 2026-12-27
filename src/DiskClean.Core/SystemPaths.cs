using Microsoft.Win32;

namespace DiskClean.Core;

/// <summary>
/// Every well-known folder the scanner and the guard need, in one place.
/// Tests build their own instance pointing at a sandbox folder instead of the real profile.
/// </summary>
public sealed record SystemPaths(
    string UserProfile,
    string LocalAppData,
    string RoamingAppData,
    string ProgramData,
    string Windows,
    string ProgramFiles,
    string ProgramFilesX86,
    string Temp,
    string Downloads,
    IReadOnlyList<string> PersonalFolders)
{
    /// <summary>Resolve a location base name ("Local", "Roaming", "ProgramData", "Windows", "UserProfile", "Temp").</summary>
    public string? Base(string name) => name switch
    {
        "Local" => LocalAppData,
        "Roaming" => RoamingAppData,
        "ProgramData" => ProgramData,
        "Windows" => Windows,
        "UserProfile" => UserProfile,
        "Temp" => Temp,
        _ => null,
    };

    public static SystemPaths Current()
    {
        var profile = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        var roaming = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);
        var programData = Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData);
        var windows = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
        var pf = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
        var pfx86 = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86);
        var temp = Path.GetTempPath().TrimEnd(Path.DirectorySeparatorChar);

        string[] personal =
        [
            Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments),
            Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),
            Environment.GetFolderPath(Environment.SpecialFolder.MyPictures),
            Environment.GetFolderPath(Environment.SpecialFolder.MyVideos),
            Environment.GetFolderPath(Environment.SpecialFolder.MyMusic),
            Environment.GetFolderPath(Environment.SpecialFolder.Favorites),
            Environment.GetFolderPath(Environment.SpecialFolder.UserProfile) is var p ? Path.Combine(p, "OneDrive") : "",
            Environment.GetEnvironmentVariable("OneDrive") ?? "",
            Environment.GetEnvironmentVariable("OneDriveConsumer") ?? "",
            Environment.GetEnvironmentVariable("OneDriveCommercial") ?? "",
        ];

        return new SystemPaths(profile, local, roaming, programData, windows, pf, pfx86, temp, FindDownloads(profile),
            [.. personal.Where(s => !string.IsNullOrWhiteSpace(s))]);
    }

    static string FindDownloads(string profile)
    {
        // The Downloads folder can be moved (e.g. to D:\Downloads), so read it from the shell folders first.
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders");
            if (key?.GetValue("{374DE290-123F-4565-9164-39C4925E467B}") is string raw && !string.IsNullOrWhiteSpace(raw))
            {
                var expanded = Environment.ExpandEnvironmentVariables(raw);
                if (Path.IsPathFullyQualified(expanded)) return expanded;
            }
        }
        catch { /* fall back to the default location */ }
        return Path.Combine(profile, "Downloads");
    }
}
