using System;
using System.IO;
using System.Reflection;
using Rustype;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Threading;
using System.Windows.Automation;
using System.Windows.Media;

static class Preview {
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    static void Set(object instance,string field,object value) {
        var f=instance.GetType().GetField(field,Private);
        f.SetValue(instance,f.FieldType.IsEnum?Enum.Parse(f.FieldType,(string)value):value);
    }
    static void Call(object instance,string method,params object[] args) {
        instance.GetType().GetMethod(method,Private).Invoke(instance,args);
    }
    static Button Find(DependencyObject node,string label) {
        var button=node as Button;
        if(button!=null && AutomationProperties.GetName(button)==Lang.T(label))return button;
        foreach(var child in LogicalTreeHelper.GetChildren(node))if(child is DependencyObject){
            var found=Find((DependencyObject)child,label);
            if(found!=null)return found;
        }
        return null;
    }
    static void CheckHandoff(int lang,string path) {
        var window=(Installer)Activator.CreateInstance(typeof(Installer),true);
        window.ShowInTaskbar=false;window.ShowActivated=false;
        window.WindowStartupLocation=WindowStartupLocation.Manual;
        window.Left=-30000;window.Top=-30000;
        Call(window,"Colors",lang==3,-1);Call(window,"Welcome");
        window.Show();
        var original=new WindowInteropHelper(window).Handle;
        var color=HwndSource.FromHwnd(original).CompositionTarget.BackgroundColor;
        if(color!=((SolidColorBrush)window.Background).Color)throw new Exception("Startup clear color mismatch");
        double width=window.Width,height=window.Height;
        var prefs=new Preferences(true){FirstRun=true,Theme=lang==3?2:1};
        typeof(Settings).GetMethod("InitializeSettings",Private).Invoke(window,new object[]{prefs,null,null});
        window.UpdateLayout();
        if(original!=new WindowInteropHelper(window).Handle || color!=HwndSource.FromHwnd(original).CompositionTarget.BackgroundColor ||
            width!=window.Width || height!=window.Height || !window.IsVisible || Find(window,"Next")==null)
            throw new Exception("Quick setup changed native surface, bounds or theme");
        var ms=new Keyboards.Profile{Type=1,Language=0x0804,Flags=2,
            Class=new Guid("81D4E9C9-1D3B-41BC-9E6C-4B40BF79E35E"),Id=new Guid("FA550B04-5AD7-411F-A5AC-CA038EC515D7"),
            Category=new Guid("34745C63-B2F0-4784-8B67-5E12C8701A31")};
        if(!Keyboards.IsOtherPinyin(ms,"Microsoft Pinyin"))throw new Exception("Missing Microsoft Pinyin");
        var p=ms;p.Class=Guid.NewGuid();
        if(!Keyboards.IsOtherPinyin(p,"搜狗拼音") || Keyboards.IsOtherPinyin(p,"Wubi"))throw new Exception("Wrong filters");
        p.Language=0x409;if(Keyboards.IsOtherPinyin(p,"Pinyin"))throw new Exception("Off-language keyboard offered");
        p=ms;p.Class=new Guid("128F0DD7-BEC5-4AC0-8916-7E66D4ADA36C");
        if(Keyboards.IsOtherPinyin(p,"Rustype Pinyin"))throw new Exception("Rustype removal offered");
        // Fake profile has no valid CLSID, so even an erroneous test click
        // cannot change an installed keyboard.
        var sample=new Keyboards.Choice{Name=Lang.T("Microsoft Pinyin")};
        typeof(Settings).GetField("keyboards",Private).SetValue(window,new System.Collections.Generic.List<Keyboards.Choice>{sample});
        typeof(Settings).GetMethod("SetupPage",Private).Invoke(window,new object[]{3});
        typeof(Ui).GetMethod("Snapshot",Private).Invoke(window,new object[]{Path.Combine(path,"keyboards-"+lang+".png"),534,555});
        Find(window,"Remove").RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        if(sample.Removed || ((Grid)window.Content).Children.Count!=2)throw new Exception("No keyboard confirmation");
        Find(window,"Cancel").RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        if(sample.Removed || ((Grid)window.Content).Children.Count!=1)throw new Exception("Keyboard cancel failed");
        window.Close();
        Console.WriteLine("Same window, background and size, Pinyin filtering and cancel passed for language "+lang);
    }
    static void Settle(Window window) {
        window.UpdateLayout();
        window.Dispatcher.Invoke(DispatcherPriority.Background,new Action(()=>{}));
        window.UpdateLayout();
    }
    static void ScrollCheck(string path){
        if(SystemParameters.HighContrast)return;
        Lang.Mode=1;
        var prefs=new Preferences(true){Theme=2,Accent=0x008577};
        var ui=new Settings(prefs,null){ShowInTaskbar=false,ShowActivated=false,
            WindowStartupLocation=WindowStartupLocation.Manual,Left=-30000,Top=-30000};
        Set(ui,"page",1);Call(ui,"Draw");ui.Show();Settle(ui);
        Color old=Colors.Transparent;
        foreach(int theme in new[]{2,1}){
            if(theme==1){prefs.Theme=1;prefs.Accent=0xbf3678;Call(ui,"Draw");Settle(ui);}
            var viewer=(ScrollViewer)typeof(Settings).GetField("viewport",Private).GetValue(ui);
            var bar=(ScrollBar)viewer.Template.FindName("PART_VerticalScrollBar",viewer);
            var track=(Track)bar.Template.FindName("PART_Track",bar);
            var thumb=track.Thumb;
            var grip=(Border)thumb.Template.FindName("Grip",thumb);
            var ink=((SolidColorBrush)grip.Background).Color;
            if(ink==old || ink!=((SolidColorBrush)ui.Resources["Rustype.ScrollAccent"]).Color ||
               grip.Width!=4 || thumb.ActualWidth<15 || track.ViewportSize<=0 || track.Maximum<=0)
                throw new Exception("Scrollbar colors, range or drag area");
            old=ink;
            typeof(Ui).GetMethod("Snapshot",Private).Invoke(ui,new object[]{Path.Combine(path,"scroll-"+theme+".png"),780,656});
            viewer.RaiseEvent(new MouseWheelEventArgs(Mouse.PrimaryDevice,0,-120){RoutedEvent=Mouse.MouseWheelEvent});
            Settle(ui);if(viewer.VerticalOffset<=0)throw new Exception("Wheel did not scroll");
            viewer.ScrollToTop();Settle(ui);
            thumb.RaiseEvent(new DragStartedEventArgs(1,1));
            thumb.RaiseEvent(new DragDeltaEventArgs(0,55));
            thumb.RaiseEvent(new DragCompletedEventArgs(0,55,false));Settle(ui);
            if(viewer.VerticalOffset<=0)throw new Exception("Drag did not scroll");
            ScrollBar.PageDownCommand.Execute(null,track.IncreaseRepeatButton);Settle(ui);
            if(viewer.VerticalOffset<viewer.ScrollableHeight-1)throw new Exception("Page down failed");
            ScrollBar.PageUpCommand.Execute(null,track.DecreaseRepeatButton);Settle(ui);
            if(viewer.VerticalOffset>0)throw new Exception("Page up failed");
        }
        ui.Close();
        Console.WriteLine("Dark/light scrollbars, live accent, full-width drag, wheel and paging passed.");
    }
    [STAThread]
    static int Main(string[] args){
        ScrollCheck(args[0]);
        var take=typeof(Ui).GetMethod("Snapshot",Private);
        var release=Release.Verify("https://example.org/",File.ReadAllBytes("dist/Rustype.update"));
        foreach(int lang in new[]{1,2,3,4}){
            Lang.Mode=lang;
            CheckHandoff(lang,args[0]);
            var instance=(Window)Activator.CreateInstance(typeof(Installer),true);
            Call(instance,"Colors",lang==3,-1);
            Call(instance,"Welcome");
            take.Invoke(instance,new object[]{Path.Combine(args[0],"installer-"+lang+".png"),534,555});
            Set(instance,"running",true);
            Call(instance,"Screen","Installing…","Setting up the Windows input method and Rustype Settings.",
                "You can leave your apps open.",null,null,null);
            Call(instance,"ProgressChanged",61);
            take.Invoke(instance,new object[]{Path.Combine(args[0],"installing-"+lang+".png"),534,555});
            Set(instance,"running",false);
            Call(instance,"Screen","Setup couldn’t finish","Check that your account can install Windows input methods and try again.",
                "Windows registration failed.","Retry",new Action(()=>{}),"Windows registration failed.");
            take.Invoke(instance,new object[]{Path.Combine(args[0],"failure-"+lang+".png"),534,555});
            instance.Close();
            var prefs=new Preferences(true){Theme=lang==3?2:1,Accent=lang==2?0x008577:-1};
            var w=new Settings(prefs,release);
            Set(w,"error","Unable to check for updates. Check your connection and try again.");
            Set(w,"updated",Release.Current);
            foreach(string phase in new[]{"Available","Checking","Current","Downloading","Failed","Canceled","Complete"}){
                Set(w,"state",phase);
                Set(w,"busy",phase=="Downloading" || phase=="Checking");
                Set(w,"percent",63);
                Call(w,"ShowStatus",false);
                take.Invoke(w,new object[]{Path.Combine(args[0],phase+"-"+lang+".png"),780,656});
                if(phase=="Downloading"){
                    Call(w,"ProgressChanged",100);
                    take.Invoke(w,new object[]{Path.Combine(args[0],"verifying-"+lang+".png"),780,656});
                }
            }
            w.Close();
            var about=new Settings(prefs,null);
            Set(about,"page",1);
            Call(about,"Draw");
            take.Invoke(about,new object[]{Path.Combine(args[0],"typing-"+lang+".png"),780,656});
            Set(about,"page",3);
            Call(about,"Draw");
            take.Invoke(about,new object[]{Path.Combine(args[0],"about-"+lang+".png"),780,656});
            Set(about,"page",4);
            Call(about,"Draw");
            take.Invoke(about,new object[]{Path.Combine(args[0],"backup-"+lang+".png"),780,656});
            about.Close();
            var reset=new Settings(new Preferences(true){Theme=lang==3?2:1},null);
            Call(reset,"Prompt","Restore defaults","Reset appearance and typing preferences? Your learned words and update settings will stay in place.",new Action(()=>{}));
            take.Invoke(reset,new object[]{Path.Combine(args[0],"restore-"+lang+".png"),780,656});
            reset.Close();
        }
        return 0;
    }
}
