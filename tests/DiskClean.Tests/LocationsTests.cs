using DiskClean.Core;

namespace DiskClean.Tests;

public class LocationsTests : IDisposable
{
    readonly Sandbox _s = new();

    public void Dispose() => _s.Dispose();

    [Fact]
    public void EveryTargetBelongsToAKnownCategory()
    {
        Assert.All(Locations.Targets, t => Assert.Contains(t.CategoryId, Catalog.Ids));
        Assert.All(Locations.Targets, t => Assert.NotNull(Catalog.Find(t.CategoryId)));
    }

    [Fact]
    public void EveryTargetIsRelativeSafeAndAllowedByTheGuardWhenItExists()
    {
        foreach (var t in Locations.Targets)
        {
            var baseDir = _s.Paths.Base(t.Base);
            Assert.True(baseDir is not null, $"unknown base '{t.Base}' in {t.App}/{t.Name}");
            Assert.False(Path.IsPathRooted(t.Pattern), t.Pattern);
            Assert.DoesNotContain("..", t.Pattern);

            // Build the first concrete candidate (replace "*" with "Default") and confirm the guard allows it.
            var concrete = t.Pattern.Replace("*", "Default");
            var dir = Path.Combine(baseDir!, concrete);
            if (dir.EndsWith(Path.DirectorySeparatorChar)) dir = dir.TrimEnd(Path.DirectorySeparatorChar);
            _s.Dir(dir);
            Assert.True(_s.Guard.CanDelete(dir), $"{t.CategoryId} {t.App} {t.Name}: {t.Base}\\{t.Pattern} was blocked ({_s.Guard.Check(dir).Reason})");
        }
    }

    [Fact]
    public void SteamLibrariesReadsBothVdfFormats()
    {
        var vdf = Path.Combine(_s.Root, "libraryfolders.vdf");
        var lib1 = _s.Dir(Path.Combine(_s.Root, "LibraryA"));
        var lib2 = _s.Dir(Path.Combine(_s.Root, "LibraryB"));
        var escaped1 = lib1.Replace(@"\", @"\\");
        File.WriteAllText(vdf, $$"""
            "libraryfolders"
            {
                "0"
                {
                    "path"      "{{escaped1}}"
                }
                "1"
                {
                    "path"      "{{lib2.Replace(@"\", @"\\")}}"
                }
                "2"
                {
                    "path"      "Z:\\does\\not\\exist"
                }
            }
            """);

        var libs = SteamLibraries.ReadLibraryFolders(vdf);
        Assert.Equal([lib1, lib2], libs);
        Assert.Empty(SteamLibraries.ReadLibraryFolders(Path.Combine(_s.Root, "missing.vdf")));
    }

    [Fact]
    public void CatalogHasCopyForEveryIdAndUnknownIdsAreRejected()
    {
        foreach (var id in Catalog.Ids)
        {
            var c = Catalog.Create(id);
            Assert.Equal(id, c.Id);
            Assert.False(string.IsNullOrWhiteSpace(c.Title));
            Assert.False(string.IsNullOrWhiteSpace(c.Description));
            Assert.False(string.IsNullOrWhiteSpace(c.Glyph));
        }
        Assert.Null(Catalog.Find("nope"));
        Assert.Throws<ArgumentOutOfRangeException>(() => Catalog.Create("nope"));
        Assert.Contains(Catalog.Ids, id => Catalog.Create(id).SelectedByDefault == false); // "your call" items exist
    }
}
