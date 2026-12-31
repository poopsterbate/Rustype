using Microsoft.Win32;
using System;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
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
            return Tint(Convert.ToInt32(hex,16));
        }
        protected static SolidColorBrush Tint(int color) {
            var brush=new SolidColorBrush(Color.FromRgb((byte)(color>>16),(byte)(color>>8),(byte)color));
            brush.Freeze(); return brush;
        }
        static int Blend(int a,int b,int percent) {
            int result=0;
            for(int i=0;i<=16;i+=8)
                result|=((((a>>i)&255)*(100-percent)+((b>>i)&255)*percent)/100)<<i;
            return result;
        }
        static double Linear(int value) {
            double c=(value&255)/255.0;
            return c<=0.04045?c/12.92:Math.Pow((c+0.055)/1.055,2.4);
        }
        static double Light(int value) {
            return .2126*Linear(value>>16)+.7152*Linear(value>>8)+.0722*Linear(value);
        }
        int accent;
        protected Brush Bg, Panel, Side, TextInk, Muted, Line, Primary, Pale, OnPrimary;
        protected Brush Good, Warning;
        protected bool Dark;
        protected static readonly FontWeight Bold = FontWeights.SemiBold;
        protected static readonly FontWeight Normal = FontWeights.Normal;
        protected static readonly FontFamily Icons = new FontFamily("Segoe MDL2 Assets");
        protected static readonly FontFamily Chinese = new FontFamily("Microsoft YaHei UI");
        static Ui() {
            // Small, mostly static control panels. Avoid a per-window graphics
            // driver allocation. The input DLL never loads this UI assembly.
            RenderOptions.ProcessRenderMode=System.Windows.Interop.RenderMode.SoftwareOnly;
        }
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
            if(!SystemParameters.HighContrast)Resources[typeof(ScrollBar)]=ScrollStyle;
            SourceInitialized += (s,e) => TitleBar();
            Loaded += (s,e) => Reveal(Content as UIElement);
            Colors(IsDark());
        }
        // Only move the incoming content. Don't hold a bitmap or an outgoing
        // page, animate layout, or leave an idle animation running.
        static readonly DoubleAnimation Entry = EntryMotion();
        static DoubleAnimation EntryMotion() {
            var slide=new DoubleAnimation(7,0,TimeSpan.FromMilliseconds(135)) {
                EasingFunction=new CubicEase { EasingMode=EasingMode.EaseOut }, FillBehavior=FillBehavior.Stop
            };
            slide.Freeze(); return slide;
        }
        protected void Reveal(UIElement item) {
            if(!IsVisible || item==null || !SystemParameters.ClientAreaAnimation || SystemParameters.HighContrast) return;
            var offset=new TranslateTransform();
            item.RenderTransform=offset;
            offset.BeginAnimation(TranslateTransform.YProperty,Entry);
        }
        void TitleBar() {
            var hwnd = new System.Windows.Interop.WindowInteropHelper(this).Handle;
            int dark = Dark ? 1 : 0;
            if(hwnd==IntPtr.Zero)return;
            // WPF otherwise clears a new native surface to white before its
            // first visual tree arrives, including during dark mode startup.
            var source=System.Windows.Interop.HwndSource.FromHwnd(hwnd);
            if(source!=null && source.CompositionTarget!=null)
                source.CompositionTarget.BackgroundColor=((SolidColorBrush)Bg).Color;
            DwmSetWindowAttribute(hwnd, 20, ref dark, 4);
        }
        protected void Colors(bool dark,int selected=-1) {
            int tone=selected<0?SystemAccent():selected;
            if(Bg!=null && Dark==dark && accent==tone)return;
            accent=tone;
            Dark = dark;
            Bg = Ink(dark ? "1B1D21" : "F6F7F9");
            Panel = Ink(dark ? "26292E" : "FFFFFF");
            Side = Ink(dark ? "202226" : "EFF2F6");
            TextInk = Ink(dark ? "F5F6F8" : "192230");
            Muted = Ink(dark ? "B0B8C2" : "5C6675");
            Line = Ink(dark ? "393C43" : "DEE3EA");
            // Preserve the chosen hue, keeping even white or black accents
            // readable as small labels on both the panel and its tinted fill.
            while(dark ? Light(tone)<.37 : Light(tone)>.115)
                tone=Blend(tone,dark?0xffffff:0,10);
            Primary=Tint(tone);
            Resources["Rustype.ScrollAccent"]=Primary;
            Pale=Tint(Blend(dark?0x1b1d21:0xffffff,tone,dark?15:10));
            OnPrimary=Ink(dark?"101921":"FFFFFF");
            Good=Ink(dark?"78DBB3":"096B50");
            Warning=Ink(dark?"FFB794":"A03918");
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
        protected Border Emblem(string icon,Brush ink) {
            var mark=Glyph(icon,19,ink);
            mark.HorizontalAlignment=HorizontalAlignment.Center;
            var tint=((SolidColorBrush)ink).Color; tint.A=Dark?(byte)37:(byte)22;
            var disc=Box(mark,new SolidColorBrush(tint),22,0,0);
            disc.Width=disc.Height=42;disc.VerticalAlignment=VerticalAlignment.Center;
            return disc;
        }
        protected void Prompt(string title,string description,Action accept=null) {
            var root=Content as Grid;
            if(root==null || root.Children.Count!=1)return;
            var prior=System.Windows.Input.Keyboard.FocusedElement;
            var original=root.Children[0];
            var layer=new Border { Background=new SolidColorBrush(Color.FromArgb(88,0,0,0)) };
            Action dismiss=()=>{
                root.Children.Remove(layer);original.IsEnabled=true;
                if(prior!=null)System.Windows.Input.Keyboard.Focus(prior);
            };
            var cancel=Command(accept==null?"Close":"Cancel",dismiss,accept==null);
            var actions=Stack(true,cancel);actions.HorizontalAlignment=HorizontalAlignment.Right;
            if(accept!=null)actions.Children.Add(Space(Command(title,()=>{dismiss();accept();},true),8,0,0,0));
            var header=Stack(true,Emblem(accept==null?"\uE7BA":"\uE777",accept==null?Warning:Primary),
                Space(Text(title,18,TextInk,Bold),13,0,0,0));
            var detail=new ScrollViewer {Content=Text(description,14,Muted,Normal),MaxHeight=124,
                VerticalScrollBarVisibility=ScrollBarVisibility.Auto};
            var card=Box(Stack(false,header,Space(detail,0,15,0,22),actions),Panel,13,22,20,Line);
            card.Width=414;card.VerticalAlignment=VerticalAlignment.Center;
            layer.Child=card;
            layer.PreviewKeyDown+=(s,e)=>{if(e.Key==System.Windows.Input.Key.Escape){e.Handled=true;dismiss();}};
            original.IsEnabled=false;root.Children.Add(layer);cancel.Focus();Reveal(card);
        }
        protected void ScreenContent(UIElement content) {
            var grid=new Grid { Background=Bg };
            grid.Children.Add(content);Content=grid;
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
        // Keep WPF's Track, Thumb and routed commands. Only the thumb's ink
        // is narrow. Its transparent bounds keep the full drag target.
        static readonly Style ScrollStyle=(Style)XamlReader.Parse(
          @"<Style xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'
                   xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' TargetType='ScrollBar'>
              <Style.Triggers>
                <Trigger Property='Orientation' Value='Vertical'>
                  <Setter Property='Width' Value='16'/>
                  <Setter Property='Template'>
                    <Setter.Value>
                      <ControlTemplate TargetType='ScrollBar'>
                        <ControlTemplate.Resources>
                          <ControlTemplate x:Key='PageArea' TargetType='RepeatButton'>
                            <Border Background='Transparent'/>
                          </ControlTemplate>
                        </ControlTemplate.Resources>
                        <Grid Background='Transparent' Margin='0,6'>
                          <Track x:Name='PART_Track' Orientation='Vertical' IsDirectionReversed='True'>
                            <Track.DecreaseRepeatButton>
                              <RepeatButton Focusable='False' Command='ScrollBar.PageUpCommand' Template='{StaticResource PageArea}'/>
                            </Track.DecreaseRepeatButton>
                            <Track.Thumb>
                              <Thumb Focusable='False'>
                                <Thumb.Template>
                                  <ControlTemplate TargetType='Thumb'>
                                    <Grid Background='Transparent'>
                                      <Border x:Name='Grip' Width='4' CornerRadius='4' Opacity='0.56'
                                              Background='{DynamicResource Rustype.ScrollAccent}'/>
                                    </Grid>
                                    <ControlTemplate.Triggers>
                                      <Trigger Property='IsMouseOver' Value='True'>
                                        <Setter TargetName='Grip' Property='Width' Value='6'/>
                                        <Setter TargetName='Grip' Property='Opacity' Value='0.86'/>
                                      </Trigger>
                                      <Trigger Property='IsDragging' Value='True'>
                                        <Setter TargetName='Grip' Property='Width' Value='6'/>
                                        <Setter TargetName='Grip' Property='Opacity' Value='1'/>
                                      </Trigger>
                                    </ControlTemplate.Triggers>
                                  </ControlTemplate>
                                </Thumb.Template>
                              </Thumb>
                            </Track.Thumb>
                            <Track.IncreaseRepeatButton>
                              <RepeatButton Focusable='False' Command='ScrollBar.PageDownCommand' Template='{StaticResource PageArea}'/>
                            </Track.IncreaseRepeatButton>
                          </Track>
                        </Grid>
                      </ControlTemplate>
                    </Setter.Value>
                  </Setter>
                </Trigger>
              </Style.Triggers>
            </Style>");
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
                    catch(Exception e){Prompt("Settings couldn’t be saved",Lang.Error(e));}
                },active?Panel:Brushes.Transparent,6,5,active?Line:Brushes.Transparent));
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
