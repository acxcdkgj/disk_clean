using DiskClean.Core;

namespace DiskClean.Tests;

public class GuardTests : IDisposable
{
    readonly Sandbox _s = new();

    public void Dispose() => _s.Dispose();

    [Theory]
    [InlineData("Documents")]
    [InlineData("Desktop")]
    public void PersonalFoldersAreNeverAllowed(string folder)
    {
        var file = _s.File(Path.Combine(_s.Profile, folder, "sub", "a.txt"));
        Assert.False(_s.Guard.CanDelete(file));
        Assert.False(_s.Guard.CanDelete(Path.Combine(_s.Profile, folder, "sub")));
    }

    [Fact]
    public void DownloadsFolderAndItsSubfoldersAreBlockedButSingleFilesAreAllowed()
    {
        var file = _s.File(Path.Combine(_s.Downloads, "setup.exe"));
        var sub = _s.Dir(Path.Combine(_s.Downloads, "Installers"));
        var nested = _s.File(Path.Combine(sub, "old.exe"));

        Assert.True(_s.Guard.CanDelete(file));
        Assert.False(_s.Guard.CanDelete(_s.Downloads));
        Assert.False(_s.Guard.CanDelete(sub));
        Assert.False(_s.Guard.CanDelete(nested));
    }

    [Fact]
    public void ProfileAnchorFoldersAndDriveRootsAreBlocked()
    {
        Assert.False(_s.Guard.CanDelete(_s.Profile));
        Assert.False(_s.Guard.CanDelete(_s.Local));
        Assert.False(_s.Guard.CanDelete(_s.Roaming));
        Assert.False(_s.Guard.CanDelete(_s.Profile + @"\AppData"));
        Assert.False(_s.Guard.CanDelete(_s.Root));
        Assert.False(_s.Guard.CanDelete(Path.GetPathRoot(_s.Root)!));
        Assert.False(_s.Guard.CanDelete(@"C:\"));
        Assert.False(_s.Guard.CanDelete(@"\\server\share\cache"));
        Assert.False(_s.Guard.CanDelete("relative\\path"));
        Assert.False(_s.Guard.CanDelete(""));
        Assert.False(_s.Guard.CanDelete(null));
    }

    [Fact]
    public void SystemFoldersAreClosedExceptKnownCacheLocations()
    {
        Assert.False(_s.Guard.CanDelete(Path.Combine(_s.Windows, "System32", "kernel32.dll")));
        Assert.False(_s.Guard.CanDelete(@"C:\Windows.old"));   // top-level folder next to C:\Windows
        Assert.False(_s.Guard.CanDelete(Path.Combine(_s.Windows, "System32")));
        Assert.False(_s.Guard.CanDelete(Path.Combine(_s.ProgramFiles, "SomeApp", "app.exe")));
        Assert.False(_s.Guard.CanDelete(Path.Combine(_s.ProgramData, "Microsoft", "Windows", "Start Menu")));

        Assert.True(_s.Guard.CanDelete(Path.Combine(_s.Windows, "Temp")));
        Assert.True(_s.Guard.CanDelete(Path.Combine(_s.Windows, "Temp", "a.tmp")));
        Assert.True(_s.Guard.CanDelete(Path.Combine(_s.Windows, "SoftwareDistribution", "Download", "x.cab")));
        Assert.True(_s.Guard.CanDelete(Path.Combine(_s.ProgramData, "Microsoft", "Windows", "DeliveryOptimization", "Cache")));
        Assert.True(_s.Guard.CanDelete(Path.Combine(_s.ProgramData, "Microsoft", "Windows", "WER")));
        // Parent of an allowed cache location is not itself allowed.
        Assert.False(_s.Guard.CanDelete(Path.Combine(_s.Windows, "SoftwareDistribution")));
    }

    [Fact]
    public void AllowCacheFolderOpensOnlyThatFolder()
    {
        var steamLib = Path.Combine(_s.ProgramFiles, "SteamLibrary");
        var shaders = _s.Dir(Path.Combine(steamLib, "steamapps", "shadercache"));
        Assert.False(_s.Guard.CanDelete(shaders));

        _s.Guard.AllowCacheFolder(shaders);
        Assert.True(_s.Guard.CanDelete(shaders));
        Assert.True(_s.Guard.CanDelete(Path.Combine(shaders, "480")));
        Assert.False(_s.Guard.CanDelete(Path.Combine(steamLib, "steamapps", "common", "Game")));
    }

    [Fact]
    public void OrdinaryCacheFoldersInAppDataAreAllowed()
    {
        Assert.True(_s.Guard.CanDelete(Path.Combine(_s.Local, "Google", "Chrome", "User Data", "Default", "Cache")));
        Assert.True(_s.Guard.CanDelete(Path.Combine(_s.Roaming, "Code", "Cache")));
        Assert.True(_s.Guard.CanDelete(Path.Combine(_s.Roaming, "Code", "CachedData")));
    }
}
