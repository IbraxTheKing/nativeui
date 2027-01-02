using Android.App;
using Android.Content.PM;
using NativeUI;

/// <summary>L'écran de l'application. <c>ConfigurationChanges</c> : il survit à une rotation.</summary>
[Activity(
    MainLauncher = true,
    Exported = true,
    Theme = "@android:style/Theme.DeviceDefault.DayNight",
    LaunchMode = LaunchMode.SingleTop,
    EnableOnBackInvokedCallback = true,
    ConfigurationChanges = ConfigChanges.Orientation | ConfigChanges.ScreenSize | ConfigChanges.SmallestScreenSize
        | ConfigChanges.ScreenLayout | ConfigChanges.Density | ConfigChanges.FontScale | ConfigChanges.UiMode
        | ConfigChanges.Locale | ConfigChanges.LayoutDirection | ConfigChanges.Keyboard
        | ConfigChanges.KeyboardHidden | ConfigChanges.Navigation)]
public class MainActivity : NativeUiActivity
{
    protected override void Main() => ShoppingList.Start();
}
