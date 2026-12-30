using Microsoft.Win32;
using System;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Automation;

namespace Rustype {
    class Ui : Window {
        [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr hwnd, int attr, ref int value, int size);
        [DllImport("dwmapi.dll")] static extern int DwmGetColorizationColor(out uint color, out bool opaque);
        protected static int SystemAccent() {
            uint color; bool opaque;
            return DwmGetColorizationColor(out color, out opaque) == 0 ? (int)(color & 0xffffff) : 0x0078d4;
        }
        protected static bool IsDark() {
            return object.Equals(Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme", 1),0);
        }
        protected static SolidColorBrush Ink(string hex) {
            return new SolidColorBrush((Color)ColorConverter.ConvertFromString("#" + hex));
        }
        protected static Brush Tint(int color) { return Ink((color & 0xffffff).ToString("X6")); }
        protected Brush Bg, Panel, Side, TextInk, Muted, Line, Primary, Pale, OnPrimary;
        protected bool Dark;
        protected static readonly FontWeight Bold = FontWeights.SemiBold;
        protected static readonly FontWeight Normal = FontWeights.Normal;
        protected static readonly FontFamily Icons = new FontFamily("Segoe MDL2 Assets");
        protected static readonly FontFamily Chinese = new FontFamily("Microsoft YaHei UI");
        protected Ui(string name, int width, int height) {
            Title = T(name);
            Width = width; Height = height;
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            FontFamily = new FontFamily("Segoe UI");
            FontSize = 14;
            UseLayoutRounding = true;
            TextOptions.SetTextFormattingMode(this, TextFormattingMode.Display);
            using (var stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("icon")) {
                var decoder = new IconBitmapDecoder(stream, BitmapCreateOptions.PreservePixelFormat, BitmapCacheOption.OnLoad);
                Icon = decoder.Frames[decoder.Frames.Count - 1];
            }
            SourceInitialized += (s,e) => TitleBar();
            Colors(IsDark());
        }
        void TitleBar() {
            var hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle;
            int dark = Dark ? 1 : 0;
            if (hwnd != IntPtr.Zero) DwmSetWindowAttribute(hwnd, 20, ref dark, 4);
        }
        protected void Colors(bool dark) {
            Dark = dark;
            Bg = Ink(dark ? "1B1D21" : "F6F7F9");
            Panel = Ink(dark ? "26292E" : "FFFFFF");
            Side = Ink(dark ? "202226" : "EFF2F6");
            TextInk = Ink(dark ? "F5F6F8" : "192230");
            Muted = Ink(dark ? "B0B8C2" : "5C6675");
            Line = Ink(dark ? "393C43" : "DEE3EA");
            Primary = Ink(dark ? "73C7FF" : "0764AF");
            Pale = Ink(dark ? "193D58" : "DDEDFC");
            OnPrimary = Ink(dark ? "102431" : "FFFFFF");
            Background = Bg; Foreground = TextInk;
            TitleBar();
        }
        protected Image Logo(int size) {
            return new Image { Source = Icon, Width = size, Height = size, Stretch = Stretch.Uniform };
        }
        protected TextBlock Text(string s, double size, Brush color, FontWeight weight) {
            return new TextBlock { Text = T(s), FontSize = size, Foreground = color, FontWeight = weight,
                VerticalAlignment = VerticalAlignment.Center, TextWrapping = TextWrapping.Wrap };
        }
        protected TextBlock Glyph(string icon, double size, Brush color) {
            var glyph = Text(icon, size, color, Normal); glyph.FontFamily = Icons; return glyph;
        }
        protected static StackPanel Stack(bool horizontal, params UIElement[] children) {
            var stack = new StackPanel { Orientation = horizontal ? Orientation.Horizontal : Orientation.Vertical };
            foreach (var child in children) stack.Children.Add(child);
            return stack;
        }
        protected static T Space<T>(T child, double l, double t, double r, double b) where T:FrameworkElement {
            child.Margin = new Thickness(l,t,r,b); return child;
        }
        protected static Border Box(UIElement content, Brush color, double radius, double x, double y, Brush border = null) {
            return new Border { Background = color, CornerRadius = new CornerRadius(radius),
                Padding = new Thickness(x,y,x,y), BorderBrush = border, BorderThickness = new Thickness(border == null ? 0 : 1), Child = content };
        }
        protected static DockPanel Pair(UIElement left, UIElement right) {
            var dock = new DockPanel();
            DockPanel.SetDock(right, Dock.Right);
            dock.Children.Add(right); dock.Children.Add(left);
            return dock;
        }
        static readonly ControlTemplate Round = (ControlTemplate)XamlReader.Parse(
          @"<ControlTemplate xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' TargetType='Button'>
            <Border x:Name='Plate' CornerRadius='6' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='{TemplateBinding BorderThickness}'>
              <Grid>
                <Border x:Name='Hover' CornerRadius='5'/>
                <ContentPresenter Margin='{TemplateBinding Padding}' HorizontalAlignment='{TemplateBinding HorizontalContentAlignment}' VerticalAlignment='Center'/>
              </Grid>
            </Border>
            <ControlTemplate.Triggers>
              <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='Hover' Property='Background' Value='#197999B2'/></Trigger>
              <Trigger Property='IsPressed' Value='True'><Setter TargetName='Plate' Property='Opacity' Value='0.70'/></Trigger>
              <Trigger Property='IsEnabled' Value='False'><Setter TargetName='Plate' Property='Opacity' Value='0.45'/></Trigger>
            </ControlTemplate.Triggers>
          </ControlTemplate>");
        protected Button ButtonOf(object content, string name, Action click, Brush bg, double x, double y, Brush stroke = null) {
            var b = new Button { Content = content, Background = bg, Foreground = TextInk, FontWeight = Bold,
                Template = Round, Cursor = System.Windows.Input.Cursors.Hand, Padding = new Thickness(x,y,x,y),
                BorderThickness = new Thickness(stroke == null ? 0 : 1), BorderBrush = stroke,
                HorizontalContentAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
            AutomationProperties.SetName(b, T(name));
            b.Click += (s,e) => click();
            return b;
        }
        protected static string T(string key) { return Lang.T(key); }
        protected FrameworkElement Languages(Action redraw) {
            var bar=Stack(true);
            for(int i=0;i<Lang.Names.Length;i++) {
                int index=i;
                bool active=Lang.Mode==i;
                var name=Lang.Names[i];
                var label=Text(name,13,active?Primary:TextInk,active?Bold:Normal);
                bar.Children.Add(ButtonOf(label,name,()=>{
                    try {Lang.Choose(index);redraw();}
                    catch(Exception e){MessageBox.Show(this,Lang.Error(e),Title);}
                },active?Panel:Brushes.Transparent,9,5,active?Line:Brushes.Transparent));
            }
            return Box(bar,Side,8,3,3);
        }
        protected Button Command(string title, Action click, bool primary) {
            return ButtonOf(Text(title,14,primary ? OnPrimary : TextInk,Bold), title, click, primary ? Primary : Panel,
                18,8,primary ? Primary : Line);
        }
        protected void Snapshot(string file, int width, int height) {
            var content = (FrameworkElement)Content;
            content.Measure(new Size(width,height));
            content.Arrange(new Rect(0,0,width,height));
            content.UpdateLayout();
            var bitmap = new RenderTargetBitmap(width,height,96,96,PixelFormats.Pbgra32);
            bitmap.Render(content);
            var png = new PngBitmapEncoder();
            png.Frames.Add(BitmapFrame.Create(bitmap));
            using (var output = File.Create(file)) png.Save(output);
        }
    }
}
