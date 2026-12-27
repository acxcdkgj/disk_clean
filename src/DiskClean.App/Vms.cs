using System.ComponentModel;
using System.Runtime.CompilerServices;
using System.Windows;
using DiskClean.Core;

namespace DiskClean.App;

public sealed class ItemVM
{
    public string Name { get; }
    public string Detail { get; }
    public string SizeText { get; }
    public string CountText { get; }
    public string Path { get; }

    public ItemVM(CleanupItem item)
    {
        Name = item.Name;
        Detail = item.Detail ?? "";
        SizeText = Format.Bytes(item.Size);
        CountText = Format.Count(item.FileCount) + " 个文件";
        Path = string.Join("\n", item.Paths);
    }
}

public sealed class CategoryVM : INotifyPropertyChanged
{
    readonly Action _changed;
    bool _selected;
    bool _expanded;

    public CleanupCategory Model { get; }
    public IReadOnlyList<ItemVM> Items { get; }

    public CategoryVM(CleanupCategory model, bool selected, Action changed)
    {
        Model = model;
        _selected = selected;
        _changed = changed;
        Items = model.Items.Select(i => new ItemVM(i)).ToList();
    }

    public event PropertyChangedEventHandler? PropertyChanged;
    void Raise([CallerMemberName] string? name = null) => PropertyChanged?.Invoke(this, new PropertyChangedEventArgs(name));

    public bool Selected
    {
        get => _selected;
        set { if (_selected == value) return; _selected = value; Raise(); _changed(); }
    }

    public bool Expanded
    {
        get => _expanded;
        set
        {
            if (_expanded == value) return;
            _expanded = value;
            Raise();
            Raise(nameof(ExpandedVisibility));
            Raise(nameof(ToggleText));
            Raise(nameof(ToggleGlyph));
        }
    }

    public string Title => Model.Title;
    public string Description => Model.Description;
    public string Glyph => Model.Glyph;
    public string SizeText => Format.Bytes(Model.Size);
    public string CountText => Model.Action == CleanAction.EmptyRecycleBin
        ? Format.Count(Model.FileCount) + " 个项目"
        : Format.Count(Model.FileCount) + " 个文件";

    public string BadgeText => Model.Action switch
    {
        CleanAction.OpenSettings => "交给 Windows",
        CleanAction.EmptyRecycleBin => Model.Safety == Safety.Safe ? "安全" : "由你决定",
        _ => Model.Safety == Safety.Safe ? "安全" : "由你决定",
    };

    public bool IsReview => Model.Safety == Safety.Review;
    public string BadgeBackground => IsReview ? "#FEF3C7" : "#DCFCE7";
    public string BadgeForeground => IsReview ? "#B45309" : "#15803D";

    public bool CanSelect => Model.HasContent;
    public string SelectTip => Model.HasContent ? "勾选表示要清理这一项" : "没有找到可以清理的内容";
    public Visibility HintVisibility => string.IsNullOrEmpty(Model.Hint) ? Visibility.Collapsed : Visibility.Visible;
    public string Hint => Model.Hint ?? "";
    public Visibility ToggleVisibility => Items.Count > 0 && Model.Action != CleanAction.EmptyRecycleBin ? Visibility.Visible : Visibility.Collapsed;
    public Visibility ExpandedVisibility => Expanded ? Visibility.Visible : Visibility.Collapsed;
    public string ToggleText => (Expanded ? "收起 " : "查看 ") + Items.Count + " 项" + (Expanded ? "" : "明细");
    public string ToggleGlyph => Expanded ? "\uE70E" : "\uE70D";
}

public sealed class SpaceNodeVM
{
    public SpaceNode Node { get; }
    public SpaceNodeVM(SpaceNode node) => Node = node;
    public string Name => Node.Name;
    public string SizeText => Format.Bytes(Node.Size);
    public string CountText => Node.IsDirectory ? Format.Count(Node.FileCount) + " 个文件" : "";
    public string Note => Node.Note ?? "";
    public Visibility NoteVisibility => string.IsNullOrEmpty(Node.Note) ? Visibility.Collapsed : Visibility.Visible;
    public string Glyph => Node.IsDirectory ? "\uE8B7" : "\uE7C3";
    public string Path => Node.Path;

    /// <summary>Share of the listing's total size, for the small bar next to each row (0..1).</summary>
    public double Share { get; set; }
    public double BarWidth => Math.Max(2, Share * 130);
}
