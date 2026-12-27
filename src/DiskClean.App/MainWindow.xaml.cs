using System.Collections.ObjectModel;
using System.Diagnostics;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using DiskClean.Core;

namespace DiskClean.App;

public partial class MainWindow : Window
{
    enum CleanView { Home, Results, Done }

    readonly bool _demo;
    readonly SystemPaths _paths;
    readonly Guard _guard;
    readonly Scanner _scanner;
    readonly Cleaner _cleaner;
    readonly Preferences _prefs;
    readonly ObservableCollection<CategoryVM> _categories = [];
    ScanResult? _result;
    CancellationTokenSource? _busyCts;
    TaskCompletionSource<bool>? _confirm;
    CleanView _cleanView = CleanView.Home;
    string _spacePath = "";
    string? _spaceUpTarget;
    bool _spaceLoaded;
    double _homeUsedFraction;
    bool _ready;

    public MainWindow(bool demo = false)
    {
        InitializeComponent();
        _demo = demo;
        _paths = SystemPaths.Current();
        _guard = Guard.Create(_paths);
        _prefs = Preferences.Load();
        _scanner = new Scanner(_paths, _guard);
        _cleaner = new Cleaner(_guard);

        DemoBadge.Visibility = demo ? Visibility.Visible : Visibility.Collapsed;
        CategoryList.ItemsSource = _categories;
        HomeScanNote.Text = demo
            ? "演示模式：使用示例数据"
            : _prefs.LastScanUtc is { } t ? "上次扫描：" + Format.When(t.ToLocalTime()) : "还没有扫描过";
        UpdateHomeDrive();
        UpdateSelectedTotal();
        _ready = true;
    }

    // ---------------------------------------------------------------- navigation

    void Nav_Checked(object sender, RoutedEventArgs e)
    {
        if (!_ready) return;
        if (NavSpace.IsChecked == true)
        {
            SetVisible(SpaceView);
            if (!_spaceLoaded) { _spaceLoaded = true; LoadDrives(); }
        }
        else
        {
            SetVisible(_cleanView switch { CleanView.Results => ResultsView, CleanView.Done => DoneView, _ => HomeView });
        }
    }

    void SetVisible(FrameworkElement view)
    {
        HomeView.Visibility = view == HomeView ? Visibility.Visible : Visibility.Collapsed;
        ResultsView.Visibility = view == ResultsView ? Visibility.Visible : Visibility.Collapsed;
        DoneView.Visibility = view == DoneView ? Visibility.Visible : Visibility.Collapsed;
        SpaceView.Visibility = view == SpaceView ? Visibility.Visible : Visibility.Collapsed;
        if (view != SpaceView && NavClean.IsChecked != true) NavClean.IsChecked = true;
    }

    // ---------------------------------------------------------------- home

    void UpdateHomeDrive()
    {
        try
        {
            long total, free;
            if (_demo)
            {
                // Demo mode shows sample numbers, so nothing about the real disk is read.
                total = DemoData.DemoCapacityBytes;
                free = DemoData.DemoFreeBytes;
                HomeDriveLabel.Text = "C: 盘 · 系统盘（演示数据）";
            }
            else
            {
                var root = Path.GetPathRoot(_paths.Windows) ?? "C:\\";
                var drive = new DriveInfo(root);
                if (!drive.IsReady) return;
                total = drive.TotalSize;
                free = drive.AvailableFreeSpace;
                HomeDriveLabel.Text = drive.Name.TrimEnd('\\') + " 盘 · 系统盘";
            }
            long used = total - free;
            HomeFreeText.Text = Format.Bytes(free);
            HomeDriveDetail.Text = $"已用 {Format.Bytes(used)} / 共 {Format.Bytes(total)}（{Math.Round(100.0 * used / total)}%）";
            _homeUsedFraction = total > 0 ? (double)used / total : 0;
            UpdateHomeBar();
        }
        catch { /* drive not ready: leave the placeholders */ }
    }

    void UpdateHomeBar()
    {
        if (HomeBar.ActualWidth > 0) HomeUsedBar.Width = Math.Max(8, HomeBar.ActualWidth * _homeUsedFraction);
    }

    void HomeBar_SizeChanged(object sender, SizeChangedEventArgs e) => UpdateHomeBar();

    // ---------------------------------------------------------------- scanning

    async void Scan_Click(object sender, RoutedEventArgs e)
    {
        if (_busyCts is not null) return;
        _cleanView = CleanView.Home;
        if (NavClean.IsChecked != true) NavClean.IsChecked = true;
        await RunScanAsync();
    }

    async Task RunScanAsync()
    {
        var cts = new CancellationTokenSource();
        _busyCts = cts;
        ShowBusy("正在扫描…", "准备中", indeterminate: true);
        var progress = new Progress<string>(s => BusyText.Text = s);
        try
        {
            ScanResult result;
            if (_demo)
            {
                result = await Task.Run(async () => { await Task.Delay(300); return DemoData.Create(); });
            }
            else
            {
                var token = cts.Token;
                result = await Task.Run(() => _scanner.Scan(progress, token), token);
            }

            _result = result;
            if (!_demo)
            {
                _prefs.LastScanUtc = DateTime.UtcNow;
                _prefs.Save();
                HomeScanNote.Text = "上次扫描：" + Format.When(DateTime.Now);
            }
            BuildCategories();
            _cleanView = CleanView.Results;
            SetVisible(ResultsView);
            UpdateSelectedTotal();
        }
        catch (OperationCanceledException)
        {
            _cleanView = CleanView.Home;
            SetVisible(HomeView);
        }
        finally
        {
            HideBusy();
            if (ReferenceEquals(_busyCts, cts)) _busyCts = null;
            cts.Dispose();
        }
    }

    void BuildCategories()
    {
        _categories.Clear();
        if (_result is null) return;
        foreach (var category in _result.Categories)
        {
            if (!category.HasContent) continue;
            _categories.Add(new CategoryVM(category, category.SelectedByDefault, UpdateSelectedTotal));
        }

        long total = _categories.Sum(v => v.Model.Size);
        ResultsEmpty.Visibility = _categories.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        ResultsHeadline.Text = _categories.Count == 0 ? "没有找到可以清理的内容" : $"发现 {Format.Bytes(total)} 可以清理";
        ResultsSubline.Text = _categories.Count == 0
            ? "这里很干净。你仍然可以用「空间地图」看看大文件都藏在哪些文件夹里。"
            : "绿色“安全”项默认已勾选；黄色“由你决定”项默认不勾选，勾选后会先把文件放进回收站。";
    }

    void UpdateSelectedTotal()
    {
        long bytes = 0, reviewBytes = 0, settingsBytes = 0;
        int count = 0;
        foreach (var vm in _categories)
        {
            if (!vm.Selected || !vm.Model.HasContent) continue;
            if (vm.Model.Action == CleanAction.OpenSettings) { settingsBytes += vm.Model.Size; continue; }
            bytes += vm.Model.Size;
            count++;
            if (vm.Model.Safety == Safety.Review) reviewBytes += vm.Model.Size;
        }

        SelectedTotalText.Text = "已选择 " + Format.Bytes(bytes);
        var parts = new List<string>();
        if (count == 0) parts.Add("勾选你想清理的内容");
        else
        {
            parts.Add(count + " 个分类");
            if (reviewBytes > 0) parts.Add(_prefs.RecycleReview ? $"其中 {Format.Bytes(reviewBytes)} 会放进回收站" : $"其中 {Format.Bytes(reviewBytes)} 会被永久删除");
        }
        if (settingsBytes > 0) parts.Add("Windows.old 会打开 Windows 存储设置");
        SelectedNoteText.Text = string.Join(" · ", parts);
        CleanButton.IsEnabled = count > 0 || settingsBytes > 0;
    }

    void ToggleItems_Click(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.DataContext is CategoryVM vm) vm.Expanded = !vm.Expanded;
    }

    // ---------------------------------------------------------------- cleaning

    async void Clean_Click(object sender, RoutedEventArgs e)
    {
        if (_busyCts is not null || _confirm is not null) return;

        var selected = _categories.Where(v => v.Selected && v.Model.HasContent).ToList();
        // The Recycle Bin job carries no paths, so its single item is always allowed; every other job
        // only passes on the items the guard accepted during the scan (checked again by the cleaner).
        var jobs = selected
            .Where(v => v.Model.Action is CleanAction.Delete or CleanAction.EmptyRecycleBin)
            .Select(v => new CleanJob(v.Model, v.Model.Action == CleanAction.EmptyRecycleBin
                ? v.Model.Items.ToList()
                : v.Model.Items.Where(i => i.Allowed).ToList()))
            .Where(j => j.Items.Count > 0)
            .ToList();
        var settingsJobs = selected.Where(v => v.Model.Action == CleanAction.OpenSettings).ToList();
        if (jobs.Count == 0 && settingsJobs.Count == 0) return;

        // Only Windows.old was selected: there is nothing for us to delete, just open Storage settings.
        if (jobs.Count == 0)
        {
            OpenStorageSettings();
            SelectedNoteText.Text = "已打开 Windows 存储设置：在“临时文件”里勾选“以前的 Windows 安装”即可清理 Windows.old。";
            return;
        }

        bool recycle = _prefs.RecycleReview;
        if (!await ConfirmAsync(jobs, settingsJobs.Count > 0, recycle)) return;

        var cts = new CancellationTokenSource();
        _busyCts = cts;
        ShowBusy("正在清理…", "准备中", indeterminate: true);
        var progress = new Progress<CleanProgress>(p =>
        {
            BusyBar.IsIndeterminate = false;
            BusyBar.Value = Math.Clamp(p.Fraction * 100, 0, 100);
            BusyText.Text = p.Step;
        });

        try
        {
            CleanResult result = _demo
                ? await SimulateCleanAsync(jobs, progress, cts.Token)
                : await Task.Run(() => _cleaner.Run(jobs, progress, recycle, cts.Token), cts.Token);

            ShowDone(result, settingsJobs, recycle);
            if (settingsJobs.Count > 0 && !_demo) OpenStorageSettings();
        }
        catch (OperationCanceledException)
        {
            _cleanView = CleanView.Results;
            SetVisible(ResultsView);
            SelectedNoteText.Text = "清理已取消：已经删掉的文件不会恢复，重新扫描可以看到最新结果。";
        }
        finally
        {
            HideBusy();
            if (ReferenceEquals(_busyCts, cts)) _busyCts = null;
            cts.Dispose();
        }
    }

    async Task<bool> ConfirmAsync(IReadOnlyList<CleanJob> jobs, bool alsoSettings, bool recycle)
    {
        long safeBytes = 0, reviewBytes = 0;
        int safeCount = 0, reviewCount = 0, selectedCount = 0;
        bool emptiesBin = false;
        foreach (var job in jobs)
        {
            long size = job.Items.Sum(i => i.Size);
            selectedCount += job.Items.Count;
            if (job.Category.Safety == Safety.Review && job.Category.Action == CleanAction.Delete) { reviewBytes += size; reviewCount += job.Items.Count; }
            else
            {
                safeBytes += size;
                safeCount += job.Items.Count;
                if (job.Category.Action == CleanAction.EmptyRecycleBin) emptiesBin = true;
            }
        }

        var lines = new List<string>();
        if (reviewCount == 0)
        {
            ConfirmTitle.Text = "确认清理";
            lines.Add($"将清理 {selectedCount} 项，共 {Format.Bytes(safeBytes)}。");
            lines.Add("正在被程序使用的文件会自动跳过，不会强制删除。");
            ConfirmOk.Content = "确认清理";
        }
        else
        {
            ConfirmTitle.Text = recycle ? "确认放进回收站" : "确认永久删除";
            if (safeCount > 0) lines.Add($"• 安全项 {safeCount} 项（{Format.Bytes(safeBytes)}）：永久删除缓存和临时文件。");
            lines.Add(recycle
                ? $"• 由你决定的 {reviewCount} 项（{Format.Bytes(reviewBytes)}）：放进回收站，需要时可以还原。"
                : $"• 由你决定的 {reviewCount} 项（{Format.Bytes(reviewBytes)}）：永久删除，无法还原。");
            ConfirmOk.Content = recycle ? "放进回收站并清理" : "永久删除";
        }
        if (alsoSettings) lines.Add("• Windows.old：会打开 Windows 存储设置，由你手动清理。");
        if (recycle && emptiesBin) lines.Add("注意：同时勾选了“清空回收站”。旧的回收站内容会先被清空，本次放进回收站的文件随后才放进去，会保留下来。");
        ConfirmBody.Text = string.Join("\n", lines);

        _confirm = new TaskCompletionSource<bool>();
        ConfirmOverlay.Visibility = Visibility.Visible;
        try { return await _confirm.Task; }
        finally { _confirm = null; ConfirmOverlay.Visibility = Visibility.Collapsed; }
    }

    void ConfirmOk_Click(object sender, RoutedEventArgs e) => _confirm?.TrySetResult(true);
    void ConfirmCancel_Click(object sender, RoutedEventArgs e) => _confirm?.TrySetResult(false);

    void ShowDone(CleanResult r, IReadOnlyList<CategoryVM> settingsJobs, bool recycle)
    {
        _cleanView = CleanView.Done;
        SetVisible(DoneView);

        DoneTitle.Text = _demo ? "演示完成（没有删除任何真实文件）" : "清理完成";
        DoneBig.Text = "释放了 " + Format.Bytes(r.Freed + r.Recycled);

        var lines = new List<string>();
        if (r.Freed > 0) lines.Add("永久删除：" + Format.Bytes(r.Freed));
        if (r.Recycled > 0) lines.Add("放入回收站：" + Format.Bytes(r.Recycled) + "（需要时可以还原）");
        lines.Add("共处理 " + Format.Count(r.Files) + " 个文件");
        if (r.Skipped > 0) lines.Add("跳过 " + Format.Bytes(r.Skipped) + "：正在使用或没有权限的文件不会被强制删除");
        DoneDetail.Text = string.Join("\n", lines);

        if (settingsJobs.Count > 0)
        {
            DoneExtra.Visibility = Visibility.Visible;
            DoneExtra.Text = _demo
                ? "Windows.old 需要你自己在 Windows 存储设置里清理（演示模式不会打开设置）。"
                : "已为你打开 Windows 存储设置：在“临时文件”里勾选“以前的 Windows 安装”，即可清理 Windows.old。";
        }
        else DoneExtra.Visibility = Visibility.Collapsed;

        UpdateHomeDrive();
    }

    void DoneHome_Click(object sender, RoutedEventArgs e)
    {
        _cleanView = CleanView.Home;
        SetVisible(HomeView);
    }

    void OpenStorageSettings()
    {
        try { Process.Start(new ProcessStartInfo("ms-settings:storagesense") { UseShellExecute = true }); }
        catch { /* no shell available: the Done text still explains what to do */ }
        if (_cleanView != CleanView.Done)
        {
            // keep the results view; the note under the total explains what happened
        }
    }

    /// <summary>Demo cleaning: walks through the same steps and reports numbers, but touches nothing.</summary>
    static async Task<CleanResult> SimulateCleanAsync(IReadOnlyList<CleanJob> jobs, IProgress<CleanProgress> progress, CancellationToken ct)
    {
        long total = Math.Max(1, jobs.Sum(j => j.Items.Sum(i => i.Size)));
        long done = 0, freed = 0, recycled = 0;
        int files = 0;
        foreach (var job in jobs)
        {
            foreach (var item in job.Items)
            {
                ct.ThrowIfCancellationRequested();
                await Task.Delay(90, ct);
                done += item.Size;
                files += item.FileCount;
                if (job.Category.Safety == Safety.Review && job.Category.Action == CleanAction.Delete) recycled += item.Size;
                else freed += item.Size;
                progress.Report(new CleanProgress((double)done / total, "正在清理：" + job.Category.Title));
            }
        }
        progress.Report(new CleanProgress(1, "清理完成"));
        return new CleanResult(freed, 0, files, recycled);
    }

    // ---------------------------------------------------------------- busy overlay

    void ShowBusy(string title, string text, bool indeterminate)
    {
        BusyTitle.Text = title;
        BusyText.Text = text;
        BusyBar.IsIndeterminate = indeterminate;
        BusyBar.Value = 0;
        BusyOverlay.Visibility = Visibility.Visible;
    }

    void HideBusy() => BusyOverlay.Visibility = Visibility.Collapsed;

    void BusyCancel_Click(object sender, RoutedEventArgs e) => _busyCts?.Cancel();

    // ---------------------------------------------------------------- space map

    void LoadDrives()
    {
        DriveBox.SelectionChanged -= DriveBox_SelectionChanged;
        DriveBox.Items.Clear();
        if (_demo)
        {
            DriveBox.Items.Add(new ComboBoxItem { Content = "C: 盘（演示数据）", Tag = @"C:\" });
        }
        else
        {
            foreach (var drive in SpaceScanner.Drives())
                DriveBox.Items.Add(new ComboBoxItem { Content = drive.Name.TrimEnd('\\') + " 盘", Tag = drive.RootDirectory.FullName });
        }

        if (DriveBox.Items.Count > 0)
        {
            var systemRoot = Path.GetPathRoot(_paths.Windows);
            int index = 0;
            for (int i = 0; i < DriveBox.Items.Count; i++)
                if (DriveBox.Items[i] is ComboBoxItem { Tag: string tag } && string.Equals(tag, systemRoot, StringComparison.OrdinalIgnoreCase)) index = i;
            DriveBox.SelectedIndex = index;
        }
        DriveBox.SelectionChanged += DriveBox_SelectionChanged;
        if (DriveBox.SelectedItem is ComboBoxItem { Tag: string root }) _ = LoadSpaceAsync(root);
    }

    async void DriveBox_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (DriveBox.SelectedItem is ComboBoxItem { Tag: string root }) await LoadSpaceAsync(root);
    }

    async Task LoadSpaceAsync(string path)
    {
        SpacePath.Text = path;
        SpaceSummary.Text = "正在统计…";
        SpaceSummarySub.Text = "";
        try
        {
            // Demo mode uses a made-up tree and never scans the real disk.
            var listing = _demo ? DemoData.Space(path) : await Task.Run(() => SpaceScanner.Scan(path));
            ShowSpaceListing(listing);
        }
        catch (Exception ex)
        {
            SpaceSummary.Text = "无法读取这个文件夹";
            SpaceSummarySub.Text = ex.Message;
            SpaceFolderList.ItemsSource = null;
            SpaceFileList.ItemsSource = null;
        }
    }

    void ShowSpaceListing(SpaceListing listing)
    {
        _spacePath = listing.Path;
        _spaceUpTarget = Path.GetDirectoryName(listing.Path.TrimEnd('\\'));
        if (_spaceUpTarget is not null && !Directory.Exists(_spaceUpTarget)) _spaceUpTarget = null;
        SpaceUp.IsEnabled = _spaceUpTarget is not null;
        SpacePath.Text = listing.Path;

        long total = Math.Max(1, listing.TotalSize);
        var folders = listing.Folders.Select(f => new SpaceNodeVM(f) { Share = (double)f.Size / total }).ToList();
        var files = listing.Files.Select(f => new SpaceNodeVM(f) { Share = (double)f.Size / total }).ToList();
        SpaceFolderList.ItemsSource = folders;
        SpaceFileList.ItemsSource = files;
        SpaceFoldersEmpty.Visibility = folders.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        SpaceFilesEmpty.Visibility = files.Count == 0 ? Visibility.Visible : Visibility.Collapsed;

        SpaceSummary.Text = $"{Format.Bytes(listing.TotalSize)} 在这里";
        string tip = _demo ? "演示数据，不会读取真实磁盘。" : "大小只统计真实文件，不跟随链接和快捷方式。";
        SpaceSummarySub.Text = listing.FreeBytes is { } free
            ? $"本盘可用 {Format.Bytes(free)}，共 {Format.Bytes(listing.CapacityBytes ?? 0)} · 点文件夹可以继续往下看。{tip}"
            : "点文件夹可以继续往下看。" + tip;
    }

    async void SpaceFolder_Click(object sender, RoutedEventArgs e)
    {
        if ((sender as FrameworkElement)?.DataContext is SpaceNodeVM vm && vm.Node.IsDirectory)
            await LoadSpaceAsync(vm.Node.Path);
    }

    async void SpaceUp_Click(object sender, RoutedEventArgs e)
    {
        if (_spaceUpTarget is { } up) await LoadSpaceAsync(up);
    }

    async void SpaceRefresh_Click(object sender, RoutedEventArgs e)
    {
        if (!string.IsNullOrEmpty(_spacePath)) await LoadSpaceAsync(_spacePath);
    }

    // ---------------------------------------------------------------- demo screenshots

    /// <summary>--shots &lt;dir&gt;: runs the demo and saves a PNG of every screen. Nothing real is read or touched.</summary>
    public async Task PlayDemoForShotsAsync(string dir)
    {
        Directory.CreateDirectory(dir);
        await Settle(700);
        await SaveShot(Path.Combine(dir, "01-home.png"));

        await RunScanAsync();
        await Settle(500);
        await SaveShot(Path.Combine(dir, "02-results.png"));

        foreach (var vm in _categories.Take(4).Where(v => v.Items.Count > 0)) vm.Expanded = true;
        await Settle(400);
        await SaveShot(Path.Combine(dir, "03-results-expanded.png"));

        foreach (var vm in _categories.Take(4)) vm.Expanded = false;

        // Select every category to preview the confirmation dialog, then cancel it.
        foreach (var vm in _categories) vm.Selected = true;
        await Settle(300);
        Clean_Click(this, new RoutedEventArgs());
        await WaitUntil(() => ConfirmOverlay.Visibility == Visibility.Visible, 3000);
        await Settle(300);
        await SaveShot(Path.Combine(dir, "04-confirm.png"));
        ConfirmCancel_Click(this, new RoutedEventArgs());
        await WaitUntil(() => ConfirmOverlay.Visibility != Visibility.Visible && _confirm is null, 3000);
        await Settle(300);

        // Restore the default selection and confirm the demo cleanup, as a user would.
        foreach (var vm in _categories) vm.Selected = vm.Model.SelectedByDefault;
        await Settle(200);
        Clean_Click(this, new RoutedEventArgs());
        await WaitUntil(() => ConfirmOverlay.Visibility == Visibility.Visible, 3000);
        await Settle(200);
        ConfirmOk_Click(this, new RoutedEventArgs());
        await WaitUntil(() => DoneView.Visibility == Visibility.Visible, 10000);
        await WaitUntil(() => BusyOverlay.Visibility != Visibility.Visible, 3000);
        await Settle(500);
        await SaveShot(Path.Combine(dir, "05-done.png"));

        NavSpace.IsChecked = true;
        await WaitUntil(() => SpaceFolderList.ItemsSource is not null, 12000);
        await Settle(700);
        await SaveShot(Path.Combine(dir, "06-space-map.png"));

        // Drill into the biggest folder for one more shot.
        if (SpaceFolderList.ItemsSource is IEnumerable<SpaceNodeVM> nodes)
        {
            var first = nodes.FirstOrDefault(n => n.Node.Size > 0);
            if (first is not null)
            {
                await LoadSpaceAsync(first.Node.Path);
                await Settle(900);
                await SaveShot(Path.Combine(dir, "07-space-map-inside.png"));
            }
        }

        // The screenshot run is automated: close when every screen has been captured.
        Close();
    }

    /// <summary>
    /// --shots &lt;dir&gt; --live: a real, read-only scan of this PC, saving only the home screen and the
    /// results (nothing is deleted and the confirm dialog is never confirmed). Closes when done.
    /// </summary>
    public async Task PlayLiveShotsAsync(string dir)
    {
        Directory.CreateDirectory(dir);
        await Settle(700);
        await SaveShot(Path.Combine(dir, "live-01-home.png"));

        await RunScanAsync();
        await WaitUntil(() => BusyOverlay.Visibility != Visibility.Visible, 300000);
        await Settle(600);
        await SaveShot(Path.Combine(dir, "live-02-results.png"));

        foreach (var vm in _categories.Take(3).Where(v => v.Items.Count > 0)) vm.Expanded = true;
        await Settle(400);
        await SaveShot(Path.Combine(dir, "live-03-results-expanded.png"));
        Close();
    }

    static async Task Settle(int ms)
    {
        await Task.Delay(ms);
        await Application.Current.Dispatcher.InvokeAsync(() => { }, DispatcherPriority.ApplicationIdle);
    }

    static async Task WaitUntil(Func<bool> condition, int timeoutMs)
    {
        var start = Environment.TickCount64;
        while (!condition() && Environment.TickCount64 - start < timeoutMs)
            await Task.Delay(100);
    }

    async Task SaveShot(string file)
    {
        UpdateLayout();
        await Dispatcher.InvokeAsync(() => { }, DispatcherPriority.ApplicationIdle);
        var root = (FrameworkElement)Content;
        int width = (int)Math.Ceiling(root.ActualWidth), height = (int)Math.Ceiling(root.ActualHeight);
        if (width <= 0 || height <= 0) return;
        var dpi = VisualTreeHelper.GetDpi(this);
        var bitmap = new RenderTargetBitmap((int)(width * dpi.DpiScaleX), (int)(height * dpi.DpiScaleY), 96 * dpi.DpiScaleX, 96 * dpi.DpiScaleY, PixelFormats.Pbgra32);
        bitmap.Render(root);
        var encoder = new PngBitmapEncoder();
        encoder.Frames.Add(BitmapFrame.Create(bitmap));
        await using var stream = File.Create(file);
        encoder.Save(stream);
    }
}
