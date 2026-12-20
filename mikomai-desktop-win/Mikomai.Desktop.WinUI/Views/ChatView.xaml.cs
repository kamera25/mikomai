using System.Collections.Specialized;
using System.ComponentModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Mikomai.Desktop.Core.Models;
using Mikomai.Desktop.Core.ViewModels;
using Mikomai.Desktop.WinUI.Services;
using Windows.System;
using WinRT.Interop;

namespace Mikomai.Desktop.WinUI.Views;

public sealed partial class ChatView : UserControl
{
    private MainViewModel? _viewModel;

    public ChatView()
    {
        InitializeComponent();
    }

    public void Bind(MainViewModel viewModel)
    {
        _viewModel = viewModel;
        MessagesList.ItemsSource = viewModel.Messages;
        ApprovalsList.ItemsSource = viewModel.PendingApprovals;
        ProgressList.ItemsSource = viewModel.ActiveProgress;
        AttachmentsList.ItemsSource = viewModel.PendingAttachments;
        SuggestionsList.ItemsSource = viewModel.DeviceSuggestions;

        viewModel.PropertyChanged += OnViewModelPropertyChanged;
        viewModel.DeviceSuggestions.CollectionChanged += OnSuggestionsChanged;
        viewModel.Messages.CollectionChanged += OnMessagesChanged;
        SyncComposerState();
    }

    private void OnViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (_viewModel == null)
        {
            return;
        }
        if (e.PropertyName == nameof(MainViewModel.ComposerText) && ComposerBox.Text != _viewModel.ComposerText)
        {
            ComposerBox.Text = _viewModel.ComposerText;
            ComposerBox.SelectionStart = Math.Clamp(_viewModel.ComposerCaretIndex, 0, ComposerBox.Text.Length);
        }
        else if (e.PropertyName == nameof(MainViewModel.IsSending))
        {
            SyncComposerState();
        }
    }

    private void SyncComposerState()
    {
        if (_viewModel == null)
        {
            return;
        }
        SendButton.Visibility = _viewModel.IsSending ? Visibility.Collapsed : Visibility.Visible;
        CancelButton.Visibility = _viewModel.IsSending ? Visibility.Visible : Visibility.Collapsed;
    }

    private void OnSuggestionsChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        SuggestionsList.Visibility = _viewModel is { DeviceSuggestions.Count: > 0 }
            ? Visibility.Visible
            : Visibility.Collapsed;
    }

    private void OnMessagesChanged(object? sender, NotifyCollectionChangedEventArgs e)
    {
        if (_viewModel?.ScrollFollow.IsFollowingBottom == true)
        {
            DispatcherQueue.TryEnqueue(() => ChatScroll.ChangeView(null, ChatScroll.ScrollableHeight, null, disableAnimation: true));
        }
    }

    private void OnScrollChanged(object sender, ScrollViewerViewChangedEventArgs e)
    {
        _viewModel?.ScrollFollow.OnScrollChanged(ChatScroll.VerticalOffset, ChatScroll.ScrollableHeight);
    }

    private void OnComposerTextChanged(object sender, TextChangedEventArgs e)
    {
        if (_viewModel == null)
        {
            return;
        }
        _viewModel.ComposerText = ComposerBox.Text;
        _viewModel.UpdateComposerSuggestions(ComposerBox.SelectionStart);
    }

    private void OnComposerKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (_viewModel == null)
        {
            return;
        }
        if (e.Key == VirtualKey.Tab && _viewModel.DeviceSuggestions.Count > 0)
        {
            _viewModel.AcceptSuggestion(_viewModel.DeviceSuggestions[0]);
            e.Handled = true;
            return;
        }
        if (e.Key == VirtualKey.Escape && _viewModel.DeviceSuggestions.Count > 0)
        {
            _viewModel.DeviceSuggestions.Clear();
            e.Handled = true;
            return;
        }
        var ctrl = Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Control);
        if (e.Key == VirtualKey.Enter && ctrl.HasFlag(Windows.UI.Core.CoreVirtualKeyStates.Down))
        {
            _viewModel.SendMessage();
            e.Handled = true;
        }
    }

    private void OnSuggestionClick(object sender, ItemClickEventArgs e)
    {
        if (e.ClickedItem is string suggestion)
        {
            _viewModel?.AcceptSuggestion(suggestion);
        }
    }

    private void OnSendClick(object sender, RoutedEventArgs e) => _viewModel?.SendMessage();
    private void OnCancelClick(object sender, RoutedEventArgs e) => _viewModel?.CancelActiveTask();

    private void OnApproveClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: ApprovalCardItem card })
        {
            _viewModel?.ApproveOperation(card);
        }
    }

    private void OnRejectClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: ApprovalCardItem card })
        {
            _viewModel?.RejectOperation(card);
        }
    }

    private void OnRemoveAttachmentClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string name })
        {
            _viewModel?.RemoveAttachment(name);
        }
    }

    private async void OnAttachClick(object sender, RoutedEventArgs e)
    {
        if (_viewModel == null || App.MainWindowInstance == null)
        {
            return;
        }
        var hwnd = WindowNative.GetWindowHandle(App.MainWindowInstance);
        var picker = new WinUIFileDialogService(hwnd);
        var path = await picker.PickOpenFileAsync(new[] { ".png", ".jpg", ".jpeg", ".webp", ".txt", ".cfg", ".log", ".conf" });
        if (string.IsNullOrWhiteSpace(path))
        {
            return;
        }
        var bytes = await File.ReadAllBytesAsync(path);
        var ext = Path.GetExtension(path).ToLowerInvariant();
        var mime = ext switch
        {
            ".png" => "image/png",
            ".jpg" or ".jpeg" => "image/jpeg",
            ".webp" => "image/webp",
            _ => "text/plain"
        };
        var text = mime == "text/plain" ? System.Text.Encoding.UTF8.GetString(bytes) : null;
        _viewModel.AddAttachment(new AttachmentItem(Path.GetFileName(path), mime, bytes, text));
    }
}
