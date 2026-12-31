using System;
using System.IO;
using System.Reflection;
using Rustype;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Controls;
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
    [STAThread]
    static int Main(string[] args){
        var take=typeof(Ui).GetMethod("Snapshot",Private);
        var release=Release.Verify("https://example.org/",File.ReadAllBytes("dist/Rustype.update"));
        foreach(int lang in new[]{1,2,3}){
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
            Set(about,"page",3);
            Call(about,"Draw");
            take.Invoke(about,new object[]{Path.Combine(args[0],"about-"+lang+".png"),780,656});
            about.Close();
            var reset=new Settings(new Preferences(true){Theme=lang==3?2:1},null);
            Call(reset,"Prompt","Restore defaults","Reset appearance and typing preferences? Your learned words and update settings will stay in place.",new Action(()=>{}));
            take.Invoke(reset,new object[]{Path.Combine(args[0],"restore-"+lang+".png"),780,656});
            reset.Close();
        }
        return 0;
    }
}
