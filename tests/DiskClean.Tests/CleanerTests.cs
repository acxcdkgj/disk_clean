using DiskClean.Core;

namespace DiskClean.Tests;

public class CleanerTests : IDisposable
{
    readonly Sandbox _s = new();

    public void Dispose() => _s.Dispose();

    CleanJob Job(string id, params CleanupItem[] items)
    {
        var c = Catalog.Create(id);
        c.Items.AddRange(items);
        return new CleanJob(c, items);
    }

    [Fact]
    public void CleanerDeletesSelectedCacheAndReportsFreedBytes()
    {
        var cache = _s.Dir(Path.Combine(_s.Local, "Demo", "Cache"));
        var a = _s.File(Path.Combine(cache, "a.bin"), 1000, TimeSpan.FromDays(2));
        var b = _s.File(Path.Combine(cache, "b.bin"), 300, TimeSpan.FromDays(2));
        var untouched = _s.File(Path.Combine(_s.Local, "Demo", "Other", "keep.bin"), 500, TimeSpan.FromDays(2));

        var cleaner = new Cleaner(_s.Guard);
        var item = new CleanupItem { Name = "cache", Paths = [cache], Size = 1300, FileCount = 2 };
        var result = cleaner.Run([Job("temp", item)]);

        Assert.Equal(1300, result.Freed);
        Assert.Equal(2, result.Files);
        Assert.Equal(0, result.Skipped);
        Assert.Equal(0, result.Recycled);
        Assert.False(File.Exists(a));
        Assert.False(File.Exists(b));
        Assert.True(File.Exists(untouched));
        Assert.True(Directory.Exists(cache));
    }

    [Fact]
    public void CleanerRechecksTheGuardBeforeDeleting()
    {
        var secret = _s.File(Path.Combine(_s.Documents, "taxes.pdf"), 1000, TimeSpan.FromDays(100));
        var item = new CleanupItem { Name = "伪装", Paths = [_s.Documents], Size = 1000, FileCount = 1 };

        var result = new Cleaner(_s.Guard).Run([Job("temp", item)]);

        Assert.Equal(0, result.Freed);
        Assert.Equal(1000, result.Skipped);
        Assert.True(File.Exists(secret));
    }

    [Fact]
    public void ReviewJobsGoToRecycleBinWhenEnabledAndAreDeletedOtherwise()
    {
        var recycleDir = _s.Dir(Path.Combine(_s.Local, "Demo", "RecycleStub"));
        var file = _s.File(Path.Combine(recycleDir, "old-setup.exe"), 2048, TimeSpan.FromDays(30));
        var item = new CleanupItem
        {
            Name = "old-setup.exe", Paths = [file], Size = 2048, FileCount = 1, IsFile = true, MinAge = TimeSpan.FromDays(14),
        };
        bool emptied = false;
        var recycledPaths = new List<string>();
        var cleaner = new Cleaner(_s.Guard, () => (0, 0), () => { emptied = true; return true; },
            recycleFile: (path, _, _) => { recycledPaths.Add(path); return new SafeFs.DeleteOutcome(2048, 1, 0); });

        var result = cleaner.Run([Job("installers", item)], recycleReview: true);
        Assert.Equal(0, result.Freed);              // recycling is not a permanent free
        Assert.Equal(2048, result.Recycled);
        Assert.Equal(0, result.Skipped);
        Assert.Equal(1, result.Files);
        Assert.Equal([file], recycledPaths);        // went through the Recycle Bin, not File.Delete
        Assert.False(emptied, "the Recycle Bin is only emptied when the recycle-bin job is part of the run");
    }

    [Fact]
    public void ReviewFoldersAreNeverRecycledAndFallBackToDelete()
    {
        var cache = _s.Dir(Path.Combine(_s.Local, "Demo", "Cache"));
        var file = _s.File(Path.Combine(cache, "a.bin"), 512, TimeSpan.FromDays(30));
        var item = new CleanupItem { Name = "cache", Paths = [cache], Size = 512, FileCount = 1, IsFile = false };
        bool recycleCalled = false;
        var cleaner = new Cleaner(_s.Guard, recycleFile: (_, _, _) => { recycleCalled = true; return new(0, 0, 1); });

        var result = cleaner.Run([Job("installers", item)], recycleReview: true);
        Assert.False(recycleCalled);
        Assert.Equal(512, result.Freed);
        Assert.False(File.Exists(file));
    }

    [Fact]
    public void ReviewJobsAreDeletedPermanentlyWhenRecycleReviewIsOff()
    {
        var file = _s.File(Path.Combine(_s.Downloads, "old-setup.exe"), 2048, TimeSpan.FromDays(30));
        var item = new CleanupItem
        {
            Name = "old-setup.exe", Paths = [file], Size = 2048, FileCount = 1, IsFile = true, MinAge = TimeSpan.FromDays(14),
        };
        var result = new Cleaner(_s.Guard).Run([Job("installers", item)], recycleReview: false);
        Assert.Equal(2048, result.Freed);
        Assert.Equal(1, result.Files);
        Assert.False(File.Exists(file));
    }

    [Fact]
    public void RecycleBinJobRunsFirstAndCountsOnlyWhatDisappeared()
    {
        var order = new List<string>();
        long binSize = 5000;
        var cleaner = new Cleaner(_s.Guard,
            recycleProbe: () => (binSize, 3),
            emptyRecycleBin: () => { order.Add("empty"); binSize = 0; return true; });

        var cache = _s.Dir(Path.Combine(_s.Local, "Demo", "Cache"));
        _s.File(Path.Combine(cache, "a.bin"), 100);
        var binJob = Job("recycle", new CleanupItem { Name = "回收站", Paths = [], Size = 5000, FileCount = 3 });
        var cacheJob = Job("temp", new CleanupItem { Name = "cache", Paths = [cache], Size = 100, FileCount = 1 });

        var result = cleaner.Run([cacheJob, binJob], recycleReview: true);
        Assert.Equal(5100, result.Freed);
        Assert.Equal(1, result.Files);
        Assert.Equal(0, result.Skipped);
    }

    [Fact]
    public void OpenSettingsJobsAreSkippedByTheCleaner()
    {
        var old = _s.File(Path.Combine(_s.Root, "Windows.old", "x.dll"), 1000);
        var job = Job("windowsold", new CleanupItem { Name = "Windows.old", Paths = [Path.Combine(_s.Root, "Windows.old")], Size = 1000, FileCount = 1 });
        var result = new Cleaner(_s.Guard).Run([job]);
        Assert.Equal(0, result.Freed);
        Assert.True(File.Exists(old));
    }

    [Fact]
    public void InUseFilesAreCountedAsSkippedNotFreed()
    {
        var cache = _s.Dir(Path.Combine(_s.Local, "Demo", "Cache"));
        var locked = _s.File(Path.Combine(cache, "locked.bin"), 700, TimeSpan.FromDays(3));
        _s.File(Path.Combine(cache, "free.bin"), 300, TimeSpan.FromDays(3));
        var job = Job("temp", new CleanupItem { Name = "cache", Paths = [cache], Size = 1000, FileCount = 2 });

        using (new FileStream(locked, FileMode.Open, FileAccess.Read, FileShare.Read))
        {
            var result = new Cleaner(_s.Guard).Run([job]);
            Assert.Equal(300, result.Freed);
            Assert.Equal(700, result.Skipped);
            Assert.Equal(1, result.Files);
        }
    }

    [Fact]
    public void CancellationStopsTheCleanup()
    {
        var cache = _s.Dir(Path.Combine(_s.Local, "Demo", "Cache"));
        _s.File(Path.Combine(cache, "a.bin"), 100, TimeSpan.FromDays(3));
        var job = Job("temp", new CleanupItem { Name = "cache", Paths = [cache], Size = 100, FileCount = 1 });
        using var cts = new CancellationTokenSource();
        cts.Cancel();
        Assert.Throws<OperationCanceledException>(() => new Cleaner(_s.Guard).Run([job], ct: cts.Token));
        Assert.True(File.Exists(Path.Combine(cache, "a.bin")));
    }

    [Fact]
    public void ReviewIsDownloadsOnlyDistinguishesLeftoversFromDownloads()
    {
        var installers = Job("installers");
        var downloads = Job("downloads");
        var temp = Job("temp");
        Assert.True(Cleaner.ReviewIsDownloadsOnly([installers, downloads]));
        Assert.False(Cleaner.ReviewIsDownloadsOnly([installers, temp]));
    }
}
