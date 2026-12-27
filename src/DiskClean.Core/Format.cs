using System.Globalization;

namespace DiskClean.Core;

public static class Format
{
    static readonly string[] Units = ["B", "KB", "MB", "GB", "TB"];

    /// <summary>1536 -> "1.5 KB". Uses 1024-based units, like Windows Explorer.</summary>
    public static string Bytes(long bytes)
    {
        if (bytes < 0) bytes = 0;
        double value = bytes;
        int unit = 0;
        while (value >= 1024 && unit < Units.Length - 1) { value /= 1024; unit++; }
        return unit == 0
            ? string.Create(CultureInfo.InvariantCulture, $"{bytes} B")
            : string.Create(CultureInfo.InvariantCulture, $"{value:0.#} {Units[unit]}");
    }

    public static string Count(long n) => n.ToString("N0", CultureInfo.InvariantCulture);

    /// <summary>UTC or local time -> "今天 14:05", "昨天 09:12" or "2026-11-03".</summary>
    public static string When(DateTime local)
    {
        var today = DateTime.Today;
        if (local.Date == today) return "今天 " + local.ToString("HH:mm", CultureInfo.InvariantCulture);
        if (local.Date == today.AddDays(-1)) return "昨天 " + local.ToString("HH:mm", CultureInfo.InvariantCulture);
        return local.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);
    }
}
