using System.Text.Json;
using System.Text.Json.Serialization;

namespace DiskClean.Core;

/// <summary>Small user preferences stored in %LOCALAPPDATA%\DiskClean\settings.json.</summary>
public sealed class Preferences
{
    /// <summary>Send "your call" files to the Recycle Bin instead of deleting them for good.</summary>
    public bool RecycleReview { get; set; } = true;

    public DateTime? LastScanUtc { get; set; }

    [JsonIgnore] public static string DefaultPath =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "DiskClean", "settings.json");

    static readonly JsonSerializerOptions Options = new() { WriteIndented = true };

    public static Preferences Load(string? path = null)
    {
        try
        {
            var file = path ?? DefaultPath;
            if (File.Exists(file)) return JsonSerializer.Deserialize<Preferences>(File.ReadAllText(file), Options) ?? new();
        }
        catch { /* corrupt or unreadable: start fresh */ }
        return new();
    }

    public void Save(string? path = null)
    {
        try
        {
            var file = path ?? DefaultPath;
            Directory.CreateDirectory(Path.GetDirectoryName(file)!);
            File.WriteAllText(file, JsonSerializer.Serialize(this, Options));
        }
        catch { /* settings are a convenience, never block cleanup on them */ }
    }
}
