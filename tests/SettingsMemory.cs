using System;
using System.Diagnostics;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Rustype;

// Render the same four pages repeatedly without opening a foreground
// window, changing preferences, checking a network source or typing text.
static class SettingsMemory {
    static Button Find(DependencyObject root,string label) {
        var button=root as Button;
        if(button!=null && AutomationProperties.GetName(button)==label) return button;
        foreach(var child in LogicalTreeHelper.GetChildren(root)) {
            var element=child as DependencyObject;
            if(element==null)continue;
            var hit=Find(element,label);
            if(hit!=null)return hit;
        }
        return null;
    }
    static void Measure(Settings s) {
        var content=(FrameworkElement)s.Content;
        content.Measure(new Size(780,656));
        content.Arrange(new Rect(0,0,780,656));
        content.UpdateLayout();
    }
    static void Sample(string stage) {
        // Collection here is for measuring retained data in this test only.
        GC.Collect();GC.WaitForPendingFinalizers();GC.Collect();
        using(var proc=Process.GetCurrentProcess()) {
            Console.WriteLine("Settings {0}: private={1} KiB, resident={2} KiB, managed={3} KiB",
                stage,proc.PrivateMemorySize64/1024,proc.WorkingSet64/1024,GC.GetTotalMemory(false)/1024);
        }
    }
    static void Motion(Settings s) {
        s.ShowInTaskbar=false;s.ShowActivated=false;
        s.WindowStartupLocation=WindowStartupLocation.Manual;
        s.Left=SystemParameters.VirtualScreenLeft-2000;
        s.Top=SystemParameters.VirtualScreenTop-2000;
        s.Show();
        var shell=s.Content;
        foreach(var page in new[]{"Typing","Updates","About","Appearance","Typing"})
            Find(s,page).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        var viewport=(ScrollViewer)typeof(Settings).GetField("viewport",
            System.Reflection.BindingFlags.NonPublic|System.Reflection.BindingFlags.Instance).GetValue(s);
        var move=((StackPanel)viewport.Content).RenderTransform as TranslateTransform;
        var enabled=SystemParameters.ClientAreaAnimation && !SystemParameters.HighContrast;
        if(shell!=s.Content || enabled!=(move!=null))throw new Exception("Incorrect motion or shell");
        var frame=new DispatcherFrame();
        var tick=new DispatcherTimer {Interval=TimeSpan.FromMilliseconds(360)};
        tick.Tick+=(sender,e)=>{tick.Stop();frame.Continue=false;};
        tick.Start();Dispatcher.PushFrame(frame);
        if(move!=null && move.Y!=0)throw new Exception("Motion did not settle");
        if(Find(s,"Shift")==null)throw new Exception("Lost the selected page");
        Console.WriteLine("Rapid navigation settled. Windows motion enabled = "+enabled);
    }
    [STAThread] static void Main(string[] args){
        Lang.Mode=1;
        var s=new Settings(new Preferences(true),null);
        new WindowInteropHelper(s).EnsureHandle();
        Measure(s);
        Sample("initial");
        var timer=Stopwatch.StartNew();
        var collections=GC.CollectionCount(0);
        for(int i=0;i<10;i++){
            foreach(var title in new[]{"Typing","Updates","About","Appearance"}){
                Find(s,title).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
                Measure(s);
            }
        }
        Console.WriteLine("40 page changes: {0} ms; {1} Gen 0 collections",timer.ElapsedMilliseconds,GC.CollectionCount(0)-collections);
        Sample("after navigation");
        if(Array.IndexOf(args,"--motion")>=0)Motion(s);
        s.Close();
    }
}
