using DiskClean.Core;

namespace DiskClean.Tests;

public class SpaceScannerTests : IDisposable
{
    readonly Sandbox _s = new();

    public void Dispose() => _s.Dispose();

    [Fact]
    public void ScanListsFoldersAndFilesBySize()
    {
        var root = _s.Dir(Path.Combine(_s.Root, "Data"));
        _s.File(Path.Combine(root, "big.bin"), 5000);
        _s.File(Path.Combine(root, "small.bin"), 100);
        _s.File(Path.Combine(root, "Videos", "clip.mp4"), 9000);
        _s.File(Path.Combine(root, "Docs", "a.txt"), 50);
        _s.File(Path.Combine(root, "Docs", "deep", "b.txt"), 150);
        _s.Dir(Path.Combine(root, "Empty"));

        var listing = SpaceScanner.Scan(root);

        Assert.Equal(root, listing.Path);
        Assert.Equal(200, listing.Folders.Single(f => f.Name == "Docs").Size);
        Assert.Equal(9000, listing.Folders[0].Size);
        Assert.Equal("Videos", listing.Folders[0].Name);
        Assert.Equal(2, listing.Folders.Single(f => f.Name == "Docs").FileCount);
        Assert.Equal("Empty", listing.Folders[^1].Name);
        Assert.Equal(14300, listing.TotalSize);
        Assert.Equal(5100, listing.DirectFilesSize);
        Assert.Equal(["big.bin", "small.bin"], listing.Files.Select(f => f.Name).ToArray());
        Assert.NotNull(listing.FreeBytes);
        Assert.NotNull(listing.CapacityBytes);
    }

    [Fact]
    public void ScanDoesNotFollowJunctionsOrCountThem()
    {
        var outside = _s.Dir(Path.Combine(_s.Documents, "Outside"));
        _s.File(Path.Combine(outside, "huge.bin"), 50000);
        var root = _s.Dir(Path.Combine(_s.Root, "Data"));
        _s.File(Path.Combine(root, "own.bin"), 100);
        var link = Path.Combine(root, "link");
        using (var p = System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo("cmd.exe", $"/c mklink /J \"{link}\" \"{outside}\"")
        { CreateNoWindow = true, UseShellExecute = false, RedirectStandardOutput = true, RedirectStandardError = true })!)
            p.WaitForExit(10000);
        Assert.True(Directory.Exists(link));

        var listing = SpaceScanner.Scan(root);
        Assert.Equal(100, listing.TotalSize);
        var node = Assert.Single(listing.Folders);
        Assert.Equal("链接，已跳过", node.Note);
        Assert.Equal(0, node.Size);
        var onlyFile = Assert.Single(listing.Files);
        Assert.Equal("own.bin", onlyFile.Name);
    }

    [Fact]
    public void MissingFolderThrows()
    {
        Assert.Throws<DirectoryNotFoundException>(() => SpaceScanner.Scan(Path.Combine(_s.Root, "nope")));
    }
}
