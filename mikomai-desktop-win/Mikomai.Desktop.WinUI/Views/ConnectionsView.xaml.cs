using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.ViewModels;

namespace Mikomai.Desktop.WinUI.Views;

public sealed partial class ConnectionsView : UserControl
{
    private MainViewModel? _viewModel;
    private string _editingId = Guid.NewGuid().ToString();

    public ConnectionsView()
    {
        InitializeComponent();
        TransportBox.SelectedIndex = 0;
        SnmpVersionBox.SelectedIndex = 0;
        SnmpSecurityLevelBox.SelectedIndex = 0;
        SnmpAuthProtocolBox.SelectedIndex = 0;
        SnmpPrivProtocolBox.SelectedIndex = 0;
    }

    public void Bind(MainViewModel viewModel)
    {
        _viewModel = viewModel;
        ConnectionList.ItemsSource = viewModel.Connections;
        DeviceTypeBox.ItemsSource = viewModel.DeviceTypes;
    }

    private void OnNewClick(object sender, RoutedEventArgs e)
    {
        _editingId = Guid.NewGuid().ToString();
        NameBox.Text = string.Empty;
        HostBox.Text = string.Empty;
        PortBox.Text = "22";
        TransportBox.SelectedItem = "SSH";
        UsernameBox.Text = string.Empty;
        PasswordBox.Password = string.Empty;
        EnablePasswordBox.Password = string.Empty;
        SnmpEnabledCheckBox.IsChecked = false;
        SnmpVersionBox.SelectedItem = "v2c";
        SnmpPortBox.Text = "161";
        SnmpCommunityBox.Password = string.Empty;
        SnmpUsernameBox.Text = string.Empty;
        SnmpSecurityLevelBox.SelectedItem = "authPriv";
        SnmpAuthProtocolBox.SelectedItem = "SHA256";
        SnmpAuthPasswordBox.Password = string.Empty;
        SnmpPrivProtocolBox.SelectedItem = "AES128";
        SnmpPrivPasswordBox.Password = string.Empty;
        SnmpContextBox.Text = string.Empty;
    }

    private void OnConnectionRowInvoked(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: ConnectionItem item })
        {
            _editingId = item.Id;
            NameBox.Text = item.Name;
            HostBox.Text = item.Host;
            PortBox.Text = item.Port;
            TransportBox.SelectedItem = item.ConnectionType;
            DeviceTypeBox.SelectedItem = item.DeviceType;
            UsernameBox.Text = item.Username;
            PasswordBox.Password = string.Empty;
            EnablePasswordBox.Password = string.Empty;
            var snmp = item.Snmp ?? new SnmpConfigItem();
            SnmpEnabledCheckBox.IsChecked = snmp.Enabled;
            SnmpVersionBox.SelectedItem = snmp.Version;
            SnmpPortBox.Text = snmp.Port;
            SnmpCommunityBox.Password = string.Empty;
            SnmpUsernameBox.Text = snmp.Username;
            SnmpSecurityLevelBox.SelectedItem = snmp.SecurityLevel;
            SnmpAuthProtocolBox.SelectedItem = snmp.AuthProtocol;
            SnmpAuthPasswordBox.Password = string.Empty;
            SnmpPrivProtocolBox.SelectedItem = snmp.PrivProtocol;
            SnmpPrivPasswordBox.Password = string.Empty;
            SnmpContextBox.Text = snmp.ContextName;
            _viewModel!.SelectedConnection = item;
        }
    }

    private void OnSaveClick(object sender, RoutedEventArgs e)
    {
        if (_viewModel == null || string.IsNullOrWhiteSpace(NameBox.Text))
        {
            return;
        }
        var existing = _viewModel.Connections.FirstOrDefault(c => c.Id == _editingId);
        var snmpEnabled = SnmpEnabledCheckBox.IsChecked == true;
        var snmp = snmpEnabled || existing?.Snmp != null
            ? new SnmpConfigItem(
                Enabled: snmpEnabled,
                Version: SnmpVersionBox.SelectedItem as string ?? "v2c",
                Port: string.IsNullOrWhiteSpace(SnmpPortBox.Text) ? "161" : SnmpPortBox.Text.Trim(),
                SecurityLevel: SnmpSecurityLevelBox.SelectedItem as string ?? "authPriv",
                Username: SnmpUsernameBox.Text.Trim(),
                AuthProtocol: SnmpAuthProtocolBox.SelectedItem as string ?? "SHA256",
                PrivProtocol: SnmpPrivProtocolBox.SelectedItem as string ?? "AES128",
                ContextName: SnmpContextBox.Text.Trim(),
                HasCommunity: existing?.Snmp?.HasCommunity ?? false,
                HasAuthPassphrase: existing?.Snmp?.HasAuthPassphrase ?? false,
                HasPrivPassphrase: existing?.Snmp?.HasPrivPassphrase ?? false)
            : null;
        var item = new ConnectionItem(
            _editingId,
            existing?.SourceId,
            NameBox.Text.Trim(),
            HostBox.Text.Trim(),
            PortBox.Text.Trim(),
            TransportBox.SelectedItem as string ?? "SSH",
            UsernameBox.Text.Trim(),
            DeviceTypeBox.SelectedItem as string ?? "cisco_ios",
            existing?.HasPassword ?? false,
            existing?.HasEnablePassword ?? false,
            snmp,
            SnmpPrompted: true);
        var pw = string.IsNullOrEmpty(PasswordBox.Password) ? null : PasswordBox.Password;
        var enable = string.IsNullOrEmpty(EnablePasswordBox.Password) ? null : EnablePasswordBox.Password;
        var snmpComm = string.IsNullOrEmpty(SnmpCommunityBox.Password) ? null : SnmpCommunityBox.Password;
        var snmpAuth = string.IsNullOrEmpty(SnmpAuthPasswordBox.Password) ? null : SnmpAuthPasswordBox.Password;
        var snmpPriv = string.IsNullOrEmpty(SnmpPrivPasswordBox.Password) ? null : SnmpPrivPasswordBox.Password;
        _viewModel.SaveConnection(item, pw, enable, snmpComm, snmpAuth, snmpPriv);
        PasswordBox.Password = string.Empty;
        EnablePasswordBox.Password = string.Empty;
        SnmpCommunityBox.Password = string.Empty;
        SnmpAuthPasswordBox.Password = string.Empty;
        SnmpPrivPasswordBox.Password = string.Empty;
    }

    private void OnDeleteClick(object sender, RoutedEventArgs e)
    {
        _viewModel?.DeleteConnection(_editingId);
    }
}
