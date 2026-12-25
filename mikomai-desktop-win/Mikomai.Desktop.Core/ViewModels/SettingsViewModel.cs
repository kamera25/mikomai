using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Policies;
using Mikomai.Desktop.Core.Services;

namespace Mikomai.Desktop.Core.ViewModels;

public sealed partial class SettingsViewModel : ObservableObject
{
    private readonly IMikomaiClient _client;
    private readonly Func<string, bool> _fileExists;
    private readonly Action<string?> _setStatus;
    private readonly Action<string?> _setError;
    private readonly Action<string> _log;

    public ObservableCollection<ModelPresetItem> ModelPresets { get; } = new();
    public ObservableCollection<string> LegacyLocations { get; } = new();

    [ObservableProperty] private SettingsModel _settings = SettingsModel.Default;
    [ObservableProperty] private ModelStatusModel _modelStatus = new(LlmBackendKind.LlamaCpp, ReadinessKind.Unknown, null, null);

    public SettingsViewModel(
        IMikomaiClient client,
        Func<string, bool>? fileExists,
        Action<string?> setStatus,
        Action<string?> setError,
        Action<string> log)
    {
        _client = client;
        _fileExists = fileExists ?? File.Exists;
        _setStatus = setStatus;
        _setError = setError;
        _log = log;
    }

    public void Load()
    {
        Settings = _client.LoadSettings();
        ModelStatus = _client.LoadModelStatus();
        CollectionHelpers.ReplaceAll(ModelPresets, _client.LoadModelPresets());
        CollectionHelpers.ReplaceAll(LegacyLocations, _client.LoadLegacyLocations());
        AutoConfigureModelIfPresent();
    }

    private void AutoConfigureModelIfPresent()
    {
        if (string.IsNullOrWhiteSpace(Settings.ModelPath))
        {
            return;
        }
        var expanded = DataPathsPolicy.ExpandTilde(Settings.ModelPath);
        if (!_fileExists(expanded))
        {
            return;
        }
        var needsConfigure = ModelStatus.Readiness == ReadinessKind.NotLoaded
            || (Settings.LlmBackend == LlmBackendKind.LlamaCpp
                && !string.Equals(ModelStatus.ModelPath, expanded, StringComparison.Ordinal));
        if (!needsConfigure)
        {
            return;
        }
        try
        {
            _client.SubmitConfigureModel(Settings);
            ModelStatus = _client.LoadModelStatus();
        }
        catch (Exception ex)
        {
            _log($"自動モデルロード失敗: {ex.Message}");
        }
    }

    public void SaveSettings(SettingsModel updated)
    {
        Settings = updated;
        try
        {
            _client.SubmitSaveSettings(updated);
            _client.SubmitConfigureModel(updated);
            ModelStatus = _client.LoadModelStatus();
            _setStatus("設定を保存しました。");
        }
        catch (Exception ex)
        {
            _setError($"設定保存エラー: {ex.Message}");
        }
    }

    public void RecordRecentHosts(string prompt)
    {
        var candidates = DeviceCompletionPolicy.ExtractRecentHostCandidates(prompt);
        if (candidates.Count == 0)
        {
            return;
        }
        var updated = DeviceCompletionPolicy.UpdateRecentHosts(candidates, Settings.RecentIps);
        if (updated.SequenceEqual(Settings.RecentIps, StringComparer.Ordinal))
        {
            return;
        }
        var next = Settings with { RecentIps = updated };
        Settings = next;
        try
        {
            _client.SubmitSaveSettings(next);
        }
        catch (Exception ex)
        {
            _log($"履歴ホスト保存失敗: {ex.Message}");
        }
    }
}
