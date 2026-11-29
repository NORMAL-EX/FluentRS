// refcap —— WinUI 3 参考截图。用法：refcap.exe <输出目录>；分别在 100/125/150/200% 显示缩放下各运行一次。
// 生成：{控件}_{状态}_{light|dark}_{缩放}.png（与 fluent-headless --controls 命名一致）+ accent.txt（本机 7 色强调色，可直接作 --accent= 参数）。
// 状态：Disabled 用 IsEnabled=false；PointerOver/Pressed 用 VisualStateManager.GoToState 强制；Focused 用 Focus(FocusState.Keyboard)。
// 已知限制：系统焦点框由框架在独立层绘制，RenderTargetBitmap 可能截不到；TextBox 插入点闪烁导致 focused 帧不确定。
// 注意：本文件在 Linux 沙箱中编写，未编译、未运行（未验证）。
using System; using System.IO; using System.Threading.Tasks; using System.Runtime.InteropServices.WindowsRuntime;
using Microsoft.UI.Xaml; using Microsoft.UI.Xaml.Controls; using Microsoft.UI.Xaml.Markup; using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging; using Windows.Storage.Streams; using Windows.UI.ViewManagement;

public static class Program {
    [STAThread] static void Main(string[] args) {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        Application.Start(p => { new App(args.Length > 0 ? args[0] : "refcap-out"); });
    }
}
public class App : Application {
    readonly string outDir; Window win; StackPanel stage;
    public App(string o) { outDir = o; }
    protected override void OnLaunched(LaunchActivatedEventArgs e) {
        Resources.MergedDictionaries.Add(new XamlControlsResources());
        stage = new StackPanel();
        win = new Window { Content = stage };
        stage.Loaded += async (s, a) => { try { await Run(); } finally { win.Close(); } };
        win.Activate();
    }
    static Border Host(string theme) => (Border)XamlReader.Load(
        "<Border xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' Padding='8' HorizontalAlignment='Left' " +
        $"RequestedTheme='{theme}' Background='{{ThemeResource ApplicationPageBackgroundThemeBrush}}'/>");
    async Task Shot(string name, string theme, FrameworkElement c, Action<FrameworkElement> setState) {
        var host = Host(theme); host.Child = c; stage.Children.Clear(); stage.Children.Add(host);
        await Task.Delay(150); setState(c); await Task.Delay(400);
        var rtb = new RenderTargetBitmap(); await rtb.RenderAsync(host);
        var px = (await rtb.GetPixelsAsync()).ToArray();
        int scale = (int)Math.Round(stage.XamlRoot.RasterizationScale * 100);
        var file = Path.Combine(outDir, $"{name}_{(theme == "Light" ? "light" : "dark")}_{scale}.png");
        using var ms = new InMemoryRandomAccessStream();
        var enc = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, ms);
        enc.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, (uint)rtb.PixelWidth, (uint)rtb.PixelHeight, 96 * scale / 100.0, 96 * scale / 100.0, px);
        await enc.FlushAsync();
        var bytes = new byte[ms.Size]; ms.Seek(0); await ms.ReadAsync(bytes.AsBuffer(), (uint)ms.Size, InputStreamOptions.None);
        File.WriteAllBytes(file, bytes);
    }
    static Action<FrameworkElement> State(string st, string prefix = "") => c => {
        var ctl = (Control)c;
        if (st == "disabled") ctl.IsEnabled = false;
        else if (st == "focused") ctl.Focus(FocusState.Keyboard);
        else if (st == "pointerover") VisualStateManager.GoToState(ctl, prefix + "PointerOver", false);
        else if (st == "pressed") VisualStateManager.GoToState(ctl, prefix + "Pressed", false);
    };
    async Task Run() {
        Directory.CreateDirectory(outDir);
        var ui = new UISettings();
        string Hex(UIColorType t) { var c = ui.GetColorValue(t); return $"#{c.R:X2}{c.G:X2}{c.B:X2}"; }
        File.WriteAllText(Path.Combine(outDir, "accent.txt"), "--accent=" + string.Join(",", Hex(UIColorType.Accent),
            Hex(UIColorType.AccentLight1), Hex(UIColorType.AccentLight2), Hex(UIColorType.AccentLight3),
            Hex(UIColorType.AccentDark1), Hex(UIColorType.AccentDark2), Hex(UIColorType.AccentDark3)));
        foreach (var theme in new[] { "Light", "Dark" }) {
            foreach (var st in new[] { "normal", "pointerover", "pressed", "disabled", "focused" })
                await Shot($"button_{st}", theme, new Button { Content = "Button" }, State(st));
            foreach (var st in new[] { "normal", "pointerover", "pressed", "disabled", "focused" })
                await Shot($"accentbutton_{st}", theme, new Button { Content = "Button", Style = (Style)Application.Current.Resources["AccentButtonStyle"] }, State(st));
            foreach (var (cn, chk, pre) in new (string, bool?, string)[] { ("unchecked", false, "Unchecked"), ("checked", true, "Checked"), ("indeterminate", null, "Indeterminate") })
                foreach (var st in new[] { "normal", "pointerover", "pressed", "disabled", "focused" })
                    await Shot($"checkbox_{cn}_{st}", theme, new CheckBox { Content = "CheckBox", IsThreeState = true, IsChecked = chk }, State(st, pre));
            foreach (var (tn, txt) in new[] { ("empty", ""), ("text", "Text") })
                foreach (var st in new[] { "normal", "pointerover", "focused", "disabled" })
                    await Shot($"textbox_{tn}_{st}", theme, new TextBox { Width = 200, PlaceholderText = "Placeholder", Text = txt }, State(st));
        }
    }
}
