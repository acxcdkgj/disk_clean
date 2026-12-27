using System.Text;

namespace DiskClean.Core;

/// <summary>Plain-text report for --scan-report: what was found, how big it is, and whether it is safe.</summary>
public static class ScanReport
{
    public static string Build(ScanResult result)
    {
        var sb = new StringBuilder();
        sb.AppendLine("DiskClean 扫描报告（只读，没有删除任何东西）");
        sb.AppendLine("扫描时间：" + result.ScannedAtUtc.ToLocalTime().ToString("yyyy-MM-dd HH:mm:ss"));
        sb.AppendLine("管理员权限：" + (result.IsElevated ? "是" : "否"));
        if (result.IsDemo) sb.AppendLine("数据来源：演示数据（--demo，未读取真实磁盘）");
        sb.AppendLine();
        sb.AppendLine($"共发现 {Format.Bytes(result.TotalSize)} 可以清理，其中 {Format.Bytes(result.DefaultSelectedSize)} 是默认勾选的安全项。");
        sb.AppendLine();

        foreach (var c in result.Categories)
        {
            if (!c.HasContent)
            {
                sb.AppendLine($"[空] {c.Title}：没有找到可以清理的内容。");
                continue;
            }

            string mark = c.Safety == Safety.Safe ? "安全" : "由你决定";
            string selected = c.SelectedByDefault ? "默认勾选" : "默认不勾选";
            sb.AppendLine($"[{mark} · {selected}] {c.Title}  {Format.Bytes(c.Size)}  ({c.Items.Count} 项，{Format.Count(c.FileCount)} 个文件)");
            foreach (var item in c.Items.Take(8))
            {
                string app = string.IsNullOrEmpty(item.Detail) || item.Detail == item.Name ? "" : item.Detail + " · ";
                sb.AppendLine($"    - {app}{item.Name}  {Format.Bytes(item.Size)}  ({Format.Count(item.FileCount)} 个文件)  {item.Path}");
            }
            if (c.Items.Count > 8) sb.AppendLine($"    …… 还有 {c.Items.Count - 8} 项");
            if (!string.IsNullOrEmpty(c.Hint)) sb.AppendLine("    提示：" + c.Hint);
            sb.AppendLine();
        }
        sb.AppendLine("说明：以上只是扫描结果。只有点击“清理”或运行 --clean 并确认后，勾选的内容才会被删除。");
        return sb.ToString();
    }

    public static void Write(ScanResult result, string file) => WriteText(file, Build(result));

    /// <summary>Writes UTF-8 text (with BOM, so Notepad shows Chinese correctly) to a file, creating folders as needed.</summary>
    public static void WriteText(string file, string text)
    {
        var full = Path.GetFullPath(file);
        var dir = Path.GetDirectoryName(full);
        if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
        File.WriteAllText(full, text, new UTF8Encoding(encoderShouldEmitUTF8Identifier: true));
    }
}
