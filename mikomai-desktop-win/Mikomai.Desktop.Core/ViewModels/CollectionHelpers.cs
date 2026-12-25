using System.Collections.ObjectModel;

namespace Mikomai.Desktop.Core.ViewModels;

internal static class CollectionHelpers
{
    public static void ReplaceAll<T>(ObservableCollection<T> target, IEnumerable<T> source)
    {
        target.Clear();
        foreach (var item in source)
        {
            target.Add(item);
        }
    }
}
