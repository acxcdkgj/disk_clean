using System.Text;

namespace DiskClean.Core;

/// <summary>If DiskClean ever crashes, the error is written to %LOCALAPPDATA%\DiskClean\crash.log on this PC. It is never sent anywhere.</summary>
public static class CrashLog
{
    public static string DefaultPath =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "DiskClean", "crash.log");

    public static void Write(Exception ex, string? path = null)
    {
        try
        {
            var file = path ?? DefaultPath;
            Directory.CreateDirectory(Path.GetDirectoryName(file)!);
            var sb = new StringBuilder();
            sb.AppendLine("---- " + DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss") + " ----");
            sb.AppendLine(ex.ToString());
            File.AppendAllText(file, sb.ToString());
        }
        catch { /* logging must never crash the app either */ }
    }
}
