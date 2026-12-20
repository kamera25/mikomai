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
            existing?.HasEnablePassword ?? false);
        var pw = string.IsNullOrEmpty(PasswordBox.Password) ? null : PasswordBox.Password;
        var enable = string.IsNullOrEmpty(EnablePasswordBox.Password) ? null : EnablePasswordBox.Password;
        _viewModel.SaveConnection(item, pw, enable);
        PasswordBox.Password = string.Empty;
        EnablePasswordBox.Password = string.Empty;
    }

    private void OnDeleteClick(object sender, RoutedEventArgs e)
    {
        _viewModel?.DeleteConnection(_editingId);
    }
}
