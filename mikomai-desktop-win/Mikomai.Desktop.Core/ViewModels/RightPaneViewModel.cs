using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Policies;

namespace Mikomai.Desktop.Core.ViewModels;

public sealed partial class RightPaneViewModel : ObservableObject
{
    public ObservableCollection<DiffLineItem> DiffLines { get; } = new();
    public ObservableCollection<string> ExecutionLines { get; } = new();
    public ObservableCollection<string> LogLines { get; } = new();
    public ObservableCollection<DebugLogEntry> DebugEntries { get; } = new();

    [ObservableProperty] private RightPaneTab _selectedRightTab = RightPaneTab.Diff;
    [ObservableProperty] private bool _isRightPaneVisible = true;
    [ObservableProperty] private double _rightPaneWidth = PaneLayoutPolicy.DefaultRightPaneWidth;

    public void SelectRightTab(RightPaneTab tab)
    {
        SelectedRightTab = tab;
        IsRightPaneVisible = true;
    }

    public void ToggleRightPane() => IsRightPaneVisible = !IsRightPaneVisible;

    public void ApplyRightPaneResize(double requestedWidth)
    {
        var (width, collapsed) = PaneLayoutPolicy.ResizeRightPane(requestedWidth);
        RightPaneWidth = width;
        IsRightPaneVisible = !collapsed;
    }

    public void AppendLog(string message)
        => LogLines.Add($"[{DateTimeOffset.Now:HH:mm:ss}] {message}");

    public void ApplyDebug(DebugLogEntry entry) => DebugEntries.Add(entry);

    public void ApplyExecution(OperationExecutionItem execution)
    {
        ExecutionLines.Add($"--- 計画 {execution.PlanId} ({execution.Outcome}) ---");
        if (!string.IsNullOrEmpty(execution.Output))
        {
            ExecutionLines.Add(execution.Output);
        }
        if (execution.DiffLines.Count > 0)
        {
            CollectionHelpers.ReplaceAll(DiffLines, UnifiedDiffFormatter.Parse(execution.DiffLines));
            SelectedRightTab = RightPaneTab.Diff;
            IsRightPaneVisible = true;
        }
    }
}
