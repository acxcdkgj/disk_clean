using DiskClean.Core;

namespace DiskClean.Tests;

/// <summary>
/// A fake user profile in a temp folder. Tests never point at the real profile, so nothing a user
/// cares about is ever inside the paths the scanner or cleaner touches.
/// </summary>
public sealed class Sandbox : IDisposable
{
    public string Root { get; }
    public string Local { get; }
    public string Roaming { get; }
    public string ProgramData { get; }
    public string Windows { get; }
    public string ProgramFiles { get; }
    public string ProgramFilesX86 { get; }
    public string Temp { get; }
    public string Downloads { get; }
    public string Documents { get; }
    public string Desktop { get; }
    public string Profile { get; }
    public SystemPaths Paths { get; }
    public Guard Guard { get; }

    public Sandbox()
    {
        Root = Path.Combine(Path.GetTempPath(), "DiskCleanTests-" + Guid.NewGuid().ToString("N"));
        Profile = Path.Combine(Root, "Alice");
        Local = Path.Combine(Profile, "AppData", "Local");
        Roaming = Path.Combine(Profile, "AppData", "Roaming");
        Temp = Path.Combine(Local, "Temp");
        Downloads = Path.Combine(Profile, "Downloads");
        Documents = Path.Combine(Profile, "Documents");
        Desktop = Path.Combine(Profile, "Desktop");
        ProgramData = Path.Combine(Root, "ProgramData");
        Windows = Path.Combine(Root, "Windows");
        ProgramFiles = Path.Combine(Root, "Program Files");
        ProgramFilesX86 = Path.Combine(Root, "Program Files (x86)");
        foreach (var d in new[] { Local, Roaming, Temp, Downloads, Documents, Desktop, ProgramData, Windows, ProgramFiles, ProgramFilesX86 })
            Directory.CreateDirectory(d);

        Paths = new SystemPaths(Profile, Local, Roaming, ProgramData, Windows, ProgramFiles, ProgramFilesX86, Temp, Downloads, [Documents, Desktop]);
        Guard = Guard.Create(Paths);
    }

    /// <summary>Create a file; optionally backdate its last write time and pad it to a size in bytes.</summary>
    public string File(string fullPath, int bytes = 100, TimeSpan? age = null)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(fullPath)!);
        System.IO.File.WriteAllBytes(fullPath, new byte[bytes]);
        if (age is { } a) System.IO.File.SetLastWriteTimeUtc(fullPath, DateTime.UtcNow - a);
        return fullPath;
    }

    public string Dir(string fullPath)
    {
        Directory.CreateDirectory(fullPath);
        return fullPath;
    }

    public void Dispose()
    {
        try
        {
            // Remove links first so the recursive delete never walks into their targets.
            foreach (var dir in Directory.EnumerateDirectories(Root, "*", SearchOption.AllDirectories).OrderByDescending(d => d.Length))
            {
                try
                {
                    if ((System.IO.File.GetAttributes(dir) & FileAttributes.ReparsePoint) != 0) Directory.Delete(dir, false);
                }
                catch { /* best effort */ }
            }
            Directory.Delete(Root, true);
        }
        catch { /* temp cleanup is best effort */ }
    }
}
