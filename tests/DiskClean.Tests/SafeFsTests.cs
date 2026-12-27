using DiskClean.Core;

namespace DiskClean.Tests;

public class SafeFsTests : IDisposable
{
    readonly Sandbox _s = new();

    public void Dispose() => _s.Dispose();

    [Fact]
    public void MeasureCountsOnlyFilesOlderThanMinAge()
    {
        var dir = _s.Dir(Path.Combine(_s.Local, "Demo", "Cache"));
        _s.File(Path.Combine(dir, "old1.bin"), 1000, TimeSpan.FromDays(3));
        _s.File(Path.Combine(dir, "sub", "old2.bin"), 500, TimeSpan.FromDays(2));
        _s.File(Path.Combine(dir, "fresh.bin"), 7000, TimeSpan.FromHours(1));

        Assert.Equal((1500L, 2), SafeFs.Measure(dir, TimeSpan.FromDays(1)));
        Assert.Equal((8500L, 3), SafeFs.Measure(dir, null));
    }

    [Fact]
    public void DeleteKeepsFolderAndFreshFilesAndRemovesEmptySubfolders()
    {
        var dir = _s.Dir(Path.Combine(_s.Local, "Demo", "Cache"));
        var oldFile = _s.File(Path.Combine(dir, "old.bin"), 1000, TimeSpan.FromDays(3));
        var freshFile = _s.File(Path.Combine(dir, "fresh.bin"), 700, TimeSpan.FromMinutes(1));
        var nestedOld = _s.File(Path.Combine(dir, "level1", "level2", "old.bin"), 400, TimeSpan.FromDays(2));

        var result = SafeFs.Delete(dir, TimeSpan.FromDays(1));

        Assert.Equal(1400, result.Freed);
        Assert.Equal(2, result.Deleted);
        Assert.Equal(0, result.Failed);
        Assert.False(File.Exists(oldFile));
        Assert.False(File.Exists(nestedOld));
        Assert.True(File.Exists(freshFile));
        Assert.True(Directory.Exists(dir));
        Assert.False(Directory.Exists(Path.Combine(dir, "level1")));
    }

    [Fact]
    public void DeleteSingleFileWorksButRespectsMinAge()
    {
        var old = _s.File(Path.Combine(_s.Downloads, "old-setup.exe"), 2048, TimeSpan.FromDays(30));
        var fresh = _s.File(Path.Combine(_s.Downloads, "new-setup.exe"), 2048, TimeSpan.FromDays(1));

        Assert.Equal(0, SafeFs.Delete(fresh, TimeSpan.FromDays(14)).Deleted);
        Assert.True(File.Exists(fresh));

        var r = SafeFs.Delete(old, TimeSpan.FromDays(14));
        Assert.Equal((2048L, 1), (r.Freed, r.Deleted));
        Assert.False(File.Exists(old));
        Assert.True(Directory.Exists(_s.Downloads));
    }

    [Fact]
    public void DeleteNeverGoesInsideDotNetRuntimeCacheFolders()
    {
        var dir = _s.Dir(Path.Combine(_s.Local, "Demo", "App"));
        var runtime = _s.File(Path.Combine(dir, ".net", "SomeLib", "lib.dll"), 5000, TimeSpan.FromDays(5));
        var old = _s.File(Path.Combine(dir, "cache.bin"), 300, TimeSpan.FromDays(5));

        var r = SafeFs.Delete(dir, TimeSpan.FromDays(1));
        Assert.Equal((300L, 1), (r.Freed, r.Deleted));
        Assert.True(File.Exists(runtime));
        Assert.False(File.Exists(old));
    }

    [Fact]
    public void DeleteRefusesPathsThatGoThroughAJunction()
    {
        var target = _s.Dir(Path.Combine(_s.Documents, "Important"));
        var precious = _s.File(Path.Combine(target, "thesis.docx"), 900, TimeSpan.FromDays(400));

        var cache = _s.Dir(Path.Combine(_s.Local, "Demo"));
        var link = Path.Combine(cache, "linked");
        using (var p = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("cmd.exe", $"/c mklink /J \"{link}\" \"{target}\"")
        { CreateNoWindow = true, UseShellExecute = false, RedirectStandardOutput = true, RedirectStandardError = true })!)
        {
            p.WaitForExit(10000);
        }
        Assert.True(Directory.Exists(link), "junction was not created");

        // The link itself is a reparse point, and anything below it cannot be trusted.
        Assert.Null(SafeFs.TrustedPath(link));
        Assert.Null(SafeFs.TrustedPath(Path.Combine(link, "thesis.docx")));
        Assert.Equal((0L, 0), SafeFs.Measure(link, null));

        // Deleting the cache folder skips the link entirely.
        var own = _s.File(Path.Combine(cache, "own.bin"), 120, TimeSpan.FromDays(10));
        var r = SafeFs.Delete(cache, null);
        Assert.Equal(1, r.Deleted);
        Assert.False(File.Exists(own));
        Assert.True(File.Exists(precious));
        Assert.True(Directory.Exists(link));
    }

    [Fact]
    public void InUseFilesAreSkippedNotForced()
    {
        var dir = _s.Dir(Path.Combine(_s.Local, "Demo", "Cache"));
        var locked = _s.File(Path.Combine(dir, "in-use.bin"), 800, TimeSpan.FromDays(5));
        var free = _s.File(Path.Combine(dir, "free.bin"), 300, TimeSpan.FromDays(5));

        using (new FileStream(locked, FileMode.Open, FileAccess.Read, FileShare.Read))
        {
            var r = SafeFs.Delete(dir, null);
            Assert.Equal(300, r.Freed);
            Assert.Equal(1, r.Deleted);
            Assert.Equal(1, r.Failed);
            Assert.True(File.Exists(locked));
        }
        Assert.False(File.Exists(free));
    }
}
