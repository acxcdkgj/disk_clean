using DiskClean.Core;

namespace DiskClean.Tests;

public class FormatTests
{
    [Theory]
    [InlineData(0, "0 B")]
    [InlineData(512, "512 B")]
    [InlineData(1024, "1 KB")]
    [InlineData(1536, "1.5 KB")]
    [InlineData(1048576, "1 MB")]
    [InlineData(3221225472, "3 GB")]
    [InlineData(-5, "0 B")]
    public void BytesUsesBinaryUnits(long input, string expected) => Assert.Equal(expected, Format.Bytes(input));

    [Fact]
    public void WhenShowsTodayYesterdayOrDate()
    {
        Assert.StartsWith("今天 ", Format.When(DateTime.Today.AddHours(9).AddMinutes(5)));
        Assert.StartsWith("昨天 ", Format.When(DateTime.Today.AddDays(-1).AddHours(20)));
        Assert.Equal("2024-03-07", Format.When(new DateTime(2024, 3, 7, 15, 0, 0)));
    }
}

public class MiscTests : IDisposable
{
    readonly Sandbox _s = new();

    public void Dispose() => _s.Dispose();

    [Fact]
    public void PreferencesRoundTripAndTolerateCorruptFiles()
    {
        var file = Path.Combine(_s.Root, "settings.json");
        Assert.True(Preferences.Load(file).RecycleReview); // default on

        new Preferences { RecycleReview = false, LastScanUtc = new DateTime(2026, 12, 1, 0, 0, 0, DateTimeKind.Utc) }.Save(file);
        var loaded = Preferences.Load(file);
        Assert.False(loaded.RecycleReview);
        Assert.Equal(new DateTime(2026, 12, 1, 0, 0, 0, DateTimeKind.Utc), loaded.LastScanUtc);

        File.WriteAllText(file, "{ not json");
        Assert.True(Preferences.Load(file).RecycleReview);
        Assert.True(Preferences.Load(Path.Combine(_s.Root, "missing.json")).RecycleReview);
    }

    [Fact]
    public void ScanReportListsEveryCategoryAndSaysNothingWasDeleted()
    {
        var report = ScanReport.Build(DemoData.Create());
        foreach (var c in DemoData.Create().Categories) Assert.Contains(c.Title, report);
        Assert.Contains("只读", report);
        Assert.Contains("没有删除任何东西", report);
        Assert.Contains("演示数据", report);
    }

    [Fact]
    public void ScanReportWritesUtf8FileAndCreatesFolders()
    {
        var file = Path.Combine(_s.Root, "reports", "scan.txt");
        ScanReport.Write(DemoData.Create(), file);
        Assert.True(File.Exists(file));
        var text = File.ReadAllText(file);
        Assert.Contains("扫描时间", text);
        Assert.Equal((byte)'\xEF', File.ReadAllBytes(file)[0]); // UTF-8 BOM
    }

    [Fact]
    public void CurrentSystemPathsProtectRealPersonalFolders()
    {
        // Only checks decisions; nothing is read or deleted.
        var paths = SystemPaths.Current();
        var guard = Guard.Create(paths);
        Assert.True(Path.IsPathFullyQualified(paths.Downloads));
        Assert.False(guard.CanDelete(paths.Downloads));
        Assert.False(guard.CanDelete(paths.Windows));
        Assert.False(guard.CanDelete(paths.ProgramFiles));
        Assert.False(guard.CanDelete(paths.UserProfile));
        Assert.False(guard.CanDelete(paths.LocalAppData));
        foreach (var personal in paths.PersonalFolders)
            Assert.False(guard.CanDelete(personal), personal + " should be protected");
        Assert.True(guard.CanDelete(Path.Combine(paths.LocalAppData, "DiskClean", "DemoCache")));
        Assert.False(guard.CanDelete(Path.Combine(paths.Windows, "System32")));
    }
}
