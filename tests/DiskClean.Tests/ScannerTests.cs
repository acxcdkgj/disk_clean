using DiskClean.Core;

namespace DiskClean.Tests;

public class ScannerTests : IDisposable
{
    readonly Sandbox _s = new();

    public void Dispose() => _s.Dispose();

    Scanner NewScanner(ScannerOptions? options = null, IReadOnlyList<CacheTarget>? targets = null, Func<IReadOnlyList<string>>? steam = null, Func<(long, long)>? recycle = null) =>
        new(_s.Paths, _s.Guard, options ?? new ScannerOptions { IsElevated = true }, targets, steam ?? (() => []), recycle ?? (() => (0, 0)),
            windowsOldDir: Path.Combine(_s.Root, "Windows.old"));

    [Fact]
    public void ScanFindsOldTempFilesAndIgnoresFreshOnes()
    {
        _s.File(Path.Combine(_s.Temp, "old.tmp"), 500, TimeSpan.FromDays(2));
        _s.File(Path.Combine(_s.Temp, "nested", "old2.tmp"), 300, TimeSpan.FromDays(2));
        _s.File(Path.Combine(_s.Temp, "fresh.tmp"), 900, TimeSpan.FromMinutes(5));
        _s.File(Path.Combine(_s.Windows, "Temp", "setup.log"), 200, TimeSpan.FromDays(4));

        var result = NewScanner(new ScannerOptions { IsElevated = true, OnlyCategories = ["temp"] }).Scan();
        var temp = Assert.Single(result.Categories);
        Assert.Equal("temp", temp.Id);
        Assert.Equal(1000, temp.Size);
        Assert.Equal(3, temp.FileCount);
        Assert.True(temp.SelectedByDefault);
        Assert.Equal(2, temp.Items.Count);
    }

    [Fact]
    public void ScanRejectsCandidatePathsTheGuardRefuses()
    {
        // A target that resolves outside the sandbox cache (personal folders) must never be offered.
        _s.File(Path.Combine(_s.Documents, "secret.txt"), 4000, TimeSpan.FromDays(30));
        var targets = new List<CacheTarget> { new("temp", "Test", "坏路径", "UserProfile", "Documents", TimeSpan.FromDays(1)) };

        var result = NewScanner(new ScannerOptions { IsElevated = true, OnlyCategories = ["temp"] }, targets).Scan();
        var temp = Assert.Single(result.Categories);
        Assert.Empty(temp.Items);
        Assert.Equal(0, temp.Size);
        Assert.False(temp.HasContent);
        Assert.NotNull(temp.Hint);
    }

    [Fact]
    public void ScanWorksForBrowserCachePatternsWithProfiles()
    {
        var chrome = Path.Combine(_s.Local, "Google", "Chrome", "User Data", "Default", "Cache");
        var profile2 = Path.Combine(_s.Local, "Google", "Chrome", "User Data", "Profile 1", "Code Cache");
        _s.File(Path.Combine(chrome, "f_0001"), 1000);
        _s.File(Path.Combine(profile2, "js", "x"), 400);
        // Not part of the known targets: bookmarks in the profile root.
        var bookmarks = _s.File(Path.Combine(_s.Local, "Google", "Chrome", "User Data", "Default", "Bookmarks"), 1000);

        var result = NewScanner(new ScannerOptions { IsElevated = true, OnlyCategories = ["browser"] }).Scan();
        var browser = Assert.Single(result.Categories);
        Assert.Equal(1400, browser.Size);
        Assert.DoesNotContain(browser.Items.SelectMany(i => i.Paths), p => p.Contains("Bookmarks", StringComparison.OrdinalIgnoreCase));
        Assert.True(File.Exists(bookmarks));
    }

    [Fact]
    public void ScanFindsInstallersAndBigOldDownloadsOnlyAsReviewItems()
    {
        _s.File(Path.Combine(_s.Downloads, "old-setup.exe"), 1000, TimeSpan.FromDays(30));
        _s.File(Path.Combine(_s.Downloads, "new-setup.exe"), 1000, TimeSpan.FromDays(2));
        _s.File(Path.Combine(_s.Downloads, "notes.txt"), 100, TimeSpan.FromDays(100));
        _s.File(Path.Combine(_s.Downloads, "big-old.iso"), 2000, TimeSpan.FromDays(90));
        _s.File(Path.Combine(_s.Downloads, "big-new.bin"), 2000, TimeSpan.FromDays(1));
        _s.File(Path.Combine(_s.Downloads, "nested", "deeper-setup.exe"), 1000, TimeSpan.FromDays(30));

        var result = NewScanner(new ScannerOptions
        {
            IsElevated = true, OnlyCategories = ["installers", "downloads"], BigDownloadMinBytes = 1500,
        }).Scan();

        var installers = result.Categories.Single(c => c.Id == "installers");
        Assert.Equal(Safety.Review, installers.Safety);
        Assert.False(installers.SelectedByDefault);
        Assert.Equal(["big-old.iso", "old-setup.exe"], installers.Items.Select(i => i.Name).ToArray());   // biggest first
        Assert.All(installers.Items, i => Assert.True(i.IsFile));

        var downloads = result.Categories.Single(c => c.Id == "downloads");
        Assert.Equal(Safety.Review, downloads.Safety);
        Assert.Equal(["big-old.iso"], downloads.Items.Select(i => i.Name).ToArray());
    }

    [Fact]
    public void ScanFindsWindowsOldAndMarksItAsOpenSettings()
    {
        _s.File(Path.Combine(_s.Root, "Windows.old", "Windows", "explorer.exe"), 3000);

        var result = NewScanner(new ScannerOptions { IsElevated = true, OnlyCategories = ["windowsold"] }).Scan();
        var old = Assert.Single(result.Categories);
        Assert.Equal(CleanAction.OpenSettings, old.Action);
        Assert.Equal(3000, old.Size);
    }

    [Fact]
    public void ScannerChecksRecycleBinOnlyWhenNotEmpty()
    {
        var result = NewScanner(new ScannerOptions { IsElevated = true, OnlyCategories = ["recycle"] }, recycle: () => (5000, 12)).Scan();
        var bin = Assert.Single(result.Categories);
        Assert.Equal(5000, bin.Size);
        Assert.Equal(12, bin.FileCount);
        Assert.Equal(CleanAction.EmptyRecycleBin, bin.Action);

        var empty = NewScanner(new ScannerOptions { IsElevated = true, OnlyCategories = ["recycle"] }, recycle: () => (0, 0)).Scan();
        Assert.False(Assert.Single(empty.Categories).HasContent);
    }

    [Fact]
    public void ScannerAddsSteamShaderCachesIncludingOnesUnderProgramFiles()
    {
        var lib = Path.Combine(_s.ProgramFiles, "SteamLibrary", "steamapps", "shadercache");
        _s.File(Path.Combine(lib, "480", "shaders.bin"), 4096);
        var auto = Path.Combine(_s.Local, "AMD", "DxCache");
        _s.File(Path.Combine(auto, "a.bin"), 100);

        var result = NewScanner(new ScannerOptions { IsElevated = true, OnlyCategories = ["shaders"] }, steam: () => [lib]).Scan();
        var shaders = Assert.Single(result.Categories);
        Assert.Equal(4196, shaders.Size);
        Assert.Contains(shaders.Items, i => i.Name == "Steam 着色器缓存" && i.Size == 4096 && i.Paths.Contains(lib));
        Assert.Contains(shaders.Items, i => i.Detail == "AMD");
        Assert.False(shaders.SelectedByDefault);
        Assert.True(_s.Guard.CanDelete(Path.Combine(lib, "480")));
    }

    [Fact]
    public void AdminHintShowsWhenNotElevatedAndContentExists()
    {
        _s.File(Path.Combine(_s.Windows, "SoftwareDistribution", "Download", "update.cab"), 800);
        var result = NewScanner(new ScannerOptions { IsElevated = false, OnlyCategories = ["windows"] }).Scan();
        var windows = Assert.Single(result.Categories);
        Assert.True(windows.HasContent);
        Assert.Contains("管理员", windows.Hint);
    }

    [Fact]
    public void ScanIsReadOnly()
    {
        var file = _s.File(Path.Combine(_s.Temp, "keep.tmp"), 500, TimeSpan.FromDays(3));
        var before = File.GetLastWriteTimeUtc(file);
        NewScanner(new ScannerOptions { IsElevated = true, OnlyCategories = ["temp"] }).Scan();
        Assert.True(File.Exists(file));
        Assert.Equal(before, File.GetLastWriteTimeUtc(file));
        Assert.Equal(500, new FileInfo(file).Length);
    }

    [Fact]
    public void ExpandMatchesEverySubfolderForStarSegments()
    {
        var root = _s.Dir(Path.Combine(_s.Local, "X"));
        _s.Dir(Path.Combine(root, "Default", "Cache"));
        _s.Dir(Path.Combine(root, "Profile 1", "Cache"));
        _s.Dir(Path.Combine(root, "Profile 1", "Other"));

        var found = Scanner.Expand(root, @"*\Cache");
        Assert.Equal(2, found.Count);
        Assert.Contains(Path.Combine(root, "Default", "Cache"), found);
        Assert.Contains(Path.Combine(root, "Profile 1", "Cache"), found);
        Assert.Empty(Scanner.Expand(root, @"*\Missing"));
    }

    [Fact]
    public void DemoDataCoversEveryCategoryWithoutTouchingDisk()
    {
        var demo = DemoData.Create();
        Assert.True(demo.IsDemo);
        Assert.Equal(Catalog.Ids, demo.Categories.Select(c => c.Id).ToArray());
        Assert.All(demo.Categories, c => Assert.True(c.HasContent));
        Assert.True(demo.DefaultSelectedSize > 0);
        Assert.True(demo.DefaultSelectedSize < demo.TotalSize);
    }
}
