using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.Services;

namespace Mikomai.Desktop.Core.ViewModels;

public sealed partial class ConnectionsViewModel : ObservableObject
{
    private readonly IMikomaiClient _client;
    private readonly Action<string?> _setStatus;
    private readonly Action<string?> _setError;
    private string? _activeTestTaskId;

    public ObservableCollection<ConnectionItem> Connections { get; } = new();
    public ObservableCollection<string> DeviceTypes { get; } = new();

    [ObservableProperty] private ConnectionItem? _selectedConnection;
    [ObservableProperty] private bool _isTestingConnection;
    [ObservableProperty] private ConnectionTestResultItem? _lastTestResult;

    public ConnectionsViewModel(
        IMikomaiClient client,
        Action<string?> setStatus,
        Action<string?> setError)
    {
        _client = client;
        _setStatus = setStatus;
        _setError = setError;
    }

    public void Load()
    {
        CollectionHelpers.ReplaceAll(DeviceTypes, _client.LoadDeviceTypes());
        CollectionHelpers.ReplaceAll(Connections, _client.LoadConnections());
    }

    public ConnectionValidationResult ValidateConnection(ConnectionItem item, string baseDriver = "")
        => _client.ValidateConnection(item, baseDriver);

    public void SaveConnection(
        ConnectionItem item,
        string? password,
        string? enablePassword,
        string? snmpCommunity = null,
        string? snmpAuthPassphrase = null,
        string? snmpPrivPassphrase = null)
    {
        var existingIndex = Connections.ToList().FindIndex(c => c.Id == item.Id);
        bool? passwordPresent = !string.IsNullOrEmpty(password) ? true : null;
        bool? enablePresent = !string.IsNullOrEmpty(enablePassword) ? true : null;
        var updated = _client.ApplyCredentialFlags(item, passwordPresent, enablePresent);
        if (updated.Snmp != null)
        {
            updated = updated with
            {
                Snmp = updated.Snmp with
                {
                    HasCommunity = snmpCommunity != null ? !string.IsNullOrEmpty(snmpCommunity) : updated.Snmp.HasCommunity,
                    HasAuthPassphrase = snmpAuthPassphrase != null ? !string.IsNullOrEmpty(snmpAuthPassphrase) : updated.Snmp.HasAuthPassphrase,
                    HasPrivPassphrase = snmpPrivPassphrase != null ? !string.IsNullOrEmpty(snmpPrivPassphrase) : updated.Snmp.HasPrivPassphrase
                }
            };
        }

        if (existingIndex >= 0)
        {
            Connections[existingIndex] = updated;
        }
        else
        {
            Connections.Add(updated);
        }
        try
        {
            _client.SubmitSaveConnections(Connections.ToArray());
            if (password != null || enablePassword != null)
            {
                _client.SubmitUpdateCredentials(updated.Id, password, enablePassword);
            }
            if (snmpCommunity != null || snmpAuthPassphrase != null || snmpPrivPassphrase != null)
            {
                _client.SubmitUpdateSnmpCredentials(updated.Id, snmpCommunity, snmpAuthPassphrase, snmpPrivPassphrase);
            }
            _setStatus($"接続「{updated.Name}」を保存しました。");
        }
        catch (Exception ex)
        {
            _setError($"接続保存エラー: {ex.Message}");
        }
    }

    public void DeleteConnection(string connectionId)
    {
        var target = Connections.FirstOrDefault(c => c.Id == connectionId);
        if (target == null)
        {
            return;
        }
        Connections.Remove(target);
        try
        {
            _client.SubmitSaveConnections(Connections.ToArray());
            _setStatus($"接続「{target.Name}」を削除しました。");
        }
        catch (Exception ex)
        {
            _setError($"接続削除エラー: {ex.Message}");
        }
    }

    public void StartConnectionTest(
        ConnectionItem item,
        string? password = null,
        string? enablePassword = null,
        uint timeoutSeconds = 15)
    {
        if (!string.IsNullOrEmpty(_activeTestTaskId))
        {
            CancelConnectionTest();
        }
        LastTestResult = null;
        IsTestingConnection = true;
        try
        {
            _activeTestTaskId = _client.SubmitTestConnection(item, password, enablePassword, timeoutSeconds);
        }
        catch (Exception ex)
        {
            _activeTestTaskId = null;
            IsTestingConnection = false;
            LastTestResult = new ConnectionTestResultItem(false, false, ex.Message);
            _setError($"接続テスト開始エラー: {ex.Message}");
        }
    }

    public void CancelConnectionTest()
    {
        if (!string.IsNullOrEmpty(_activeTestTaskId))
        {
            try
            {
                _client.CancelTask(_activeTestTaskId);
            }
            catch
            {
                // Ignore cancellation errors during teardown/retry.
            }
        }
        _activeTestTaskId = null;
        IsTestingConnection = false;
        LastTestResult = new ConnectionTestResultItem(false, true, "接続テストを中止しました。");
    }

    public bool HandleTaskEvent(TaskEventModel ev)
    {
        if (_activeTestTaskId == null || ev.TaskId != _activeTestTaskId)
        {
            return false;
        }
        if (ev.Kind is "Completed")
        {
            var msg = !string.IsNullOrWhiteSpace(ev.ResponseText)
                ? ev.ResponseText
                : !string.IsNullOrWhiteSpace(ev.LifecycleText)
                    ? ev.LifecycleText
                    : "ログインに成功しました。";
            LastTestResult = new ConnectionTestResultItem(true, false, msg);
            _activeTestTaskId = null;
            IsTestingConnection = false;
            return true;
        }
        if (ev.Kind is "Failed")
        {
            var msg = !string.IsNullOrWhiteSpace(ev.ResponseText)
                ? ev.ResponseText
                : !string.IsNullOrWhiteSpace(ev.LifecycleText)
                    ? ev.LifecycleText
                    : "接続テストに失敗しました。";
            LastTestResult = new ConnectionTestResultItem(false, false, msg);
            _activeTestTaskId = null;
            IsTestingConnection = false;
            return true;
        }
        if (ev.Kind is "Cancelled")
        {
            LastTestResult = new ConnectionTestResultItem(false, true, "接続テストを中止しました。");
            _activeTestTaskId = null;
            IsTestingConnection = false;
            return true;
        }
        return false;
    }
}
