namespace DiskClean.Core;

/// <summary>
/// Deletes what the user selected. Every path is checked against the guard again right before it is
/// touched; in-use files are skipped, never forced. "Review" items are sent to the Recycle Bin when
/// <c>recycleReview</c> is on, and the Recycle Bin is emptied before anything is recycled so a single
/// cleanup never wipes what it just put there.
/// </summary>
public sealed class Cleaner
{
    readonly Guard _guard;
    readonly Func<(long Bytes, long Items)> _recycleProbe;
    readonly Func<bool> _emptyRecycleBin;
    readonly Func<string, TimeSpan?, CancellationToken, SafeFs.DeleteOutcome> _recycleFile;

    public Cleaner(Guard guard, Func<(long Bytes, long Items)>? recycleProbe = null, Func<bool>? emptyRecycleBin = null,
        Func<string, TimeSpan?, CancellationToken, SafeFs.DeleteOutcome>? recycleFile = null)
    {
        _guard = guard;
        _recycleProbe = recycleProbe ?? Native.QueryRecycleBin;
        _emptyRecycleBin = emptyRecycleBin ?? Native.EmptyRecycleBin;
        _recycleFile = recycleFile ?? SafeFs.Recycle;
    }

    /// <summary>True when every "your call" job on offer is a Downloads pick (installers, big downloads).</summary>
    public static bool ReviewIsDownloadsOnly(IEnumerable<CleanJob> reviewJobs) =>
        reviewJobs.All(j => j.Category.Id is "installers" or "downloads");

    public CleanResult Run(IReadOnlyList<CleanJob> jobs, IProgress<CleanProgress>? progress = null,
        bool recycleReview = false, CancellationToken ct = default)
    {
        long total = Math.Max(1, jobs.Sum(j => j.Items.Sum(i => i.Size)));
        long done = 0, freed = 0, skipped = 0, recycled = 0;
        int files = 0;

        // Emptying the bin goes first, so files recycled in this run are not wiped right after.
        var ordered = recycleReview
            ? jobs.OrderBy(j => j.Category.Action == CleanAction.EmptyRecycleBin ? 0 : 1).ToList()
            : jobs.ToList();

        foreach (var job in ordered)
        {
            ct.ThrowIfCancellationRequested();
            var step = "正在清理：" + job.Category.Title;
            progress?.Report(new CleanProgress((double)done / total, step));

            if (job.Category.Action == CleanAction.EmptyRecycleBin)
            {
                long size = job.Items.Sum(i => i.Size);
                var (before, _) = _recycleProbe();
                _emptyRecycleBin();
                var (after, _) = _recycleProbe();
                long got = Math.Max(0, before - after);
                freed += got;
                skipped += Math.Max(0, size - got);
                done += size;
                progress?.Report(new CleanProgress((double)done / total, step));
                continue;
            }
            if (job.Category.Action != CleanAction.Delete) continue; // OpenSettings is handled by the app

            bool recycle = recycleReview && job.Category.Safety == Safety.Review;
            foreach (var item in job.Items)
            {
                ct.ThrowIfCancellationRequested();
                long got = 0;
                foreach (var path in item.Paths)
                {
                    try
                    {
                        if (!_guard.CanDelete(path)) continue;

                        if (recycle && item.IsFile)
                        {
                            var r = _recycleFile(path, item.MinAge, ct);
                            recycled += r.Freed;
                            files += r.Deleted;
                            got += r.Freed;
                        }
                        else
                        {
                            var r = SafeFs.Delete(path, item.MinAge, removeRootIfEmpty: false, ct);
                            freed += r.Freed;
                            files += r.Deleted;
                            got += r.Freed;
                        }
                    }
                    catch (OperationCanceledException) { throw; }
                    catch { /* protected or vanished: skip */ }
                }
                skipped += Math.Max(0, item.Size - got);
                done += item.Size;
                progress?.Report(new CleanProgress((double)done / total, step));
            }
        }

        progress?.Report(new CleanProgress(1, "清理完成"));
        return new CleanResult(freed, skipped, files, recycled);
    }
}
