using System;
using System.IO;
using System.Reflection;
using System.Threading;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Threading;
using Rustype;

class RemovalTest {
    static Button Find(DependencyObject root,string name) {
        var button=root as Button;
        if(button!=null && AutomationProperties.GetName(button)==Lang.T(name))return button;
        foreach(var child in LogicalTreeHelper.GetChildren(root)){
            var element=child as DependencyObject;
            if(element==null)continue;
            var nested=Find(element,name);
            if(nested!=null)return nested;
        }
        return null;
    }
    static void Snapshot(Window window,string file) {
        var content=(FrameworkElement)window.Content;
        content.Measure(new Size(496,double.PositiveInfinity));
        int height=(int)Math.Ceiling(content.DesiredSize.Height);
        typeof(Ui).GetMethod("Snapshot",BindingFlags.NonPublic|BindingFlags.Instance)
            .Invoke(window,new object[]{file,496,height});
    }
    static void Check(bool condition) {
        if(!condition)throw new Exception("Uninstall action or language mismatch");
    }
    static void Click(Button button){button.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));}
    static void Dialog(int language,int action,string path){
        Lang.Mode=language;
        int calls=0;
        bool closed=false;
        var window=new RemovalWindow(action!=0,()=>{Interlocked.Increment(ref calls);return action==2;});
        window.Closed+=(s,e)=>closed=true;
        var done=Find(window,action==0?"Cancel":"Finish");
        var other=Find(window,action==0?"Uninstall":"Restart Explorer");
        Check(done!=null && other!=null && done.IsDefault && done.IsCancel && !other.IsDefault && !other.IsCancel);
        if(action<=1)Snapshot(window,Path.Combine(path,(action==0?"remove-":"removed-")+language+".png"));
        if(action==0 || action==1){
            Click(done);
            Check(closed && calls==0);
            return;
        }
        // Exercise the same async event handler with a substitute for Restart Manager.
        Click(other);
        var timeout=DateTime.UtcNow.AddSeconds(4);
        while(!closed && !done.IsEnabled && DateTime.UtcNow<timeout){
            Dispatcher.CurrentDispatcher.Invoke(DispatcherPriority.Background,new Action(()=>{}));
            Thread.Sleep(5);
        }
        Check(calls==1 && closed==(action==2));
        if(!closed){
            Check(done.IsEnabled && Find(window,"Restart Explorer")==null);
            Click(done);
            Check(closed && calls==1);
        }
    }
    [STAThread] static int Main(string[] args){
        try { Run(args); return 0; }
        catch(Exception e){ Console.Error.WriteLine(e); return 1; }
    }
    static void Run(string[] args){
        SynchronizationContext.SetSynchronizationContext(new DispatcherSynchronizationContext());
        for(int lang=1;lang<=4;lang++)for(int action=0;action<4;action++)Dialog(lang,action,args[0]);
        var target=new ExplorerRestart.Target{Pid=123,Started=123456789};
        var app=new ExplorerRestart.Info{Process=target,Kind=4,Session=1,Restartable=1};
        Check(ExplorerRestart.Safe(target,1,app,1,0));
        Check(!ExplorerRestart.Safe(target,2,app,1,0));
        Check(!ExplorerRestart.Safe(target,1,app,2,0));
        Check(!ExplorerRestart.Safe(target,1,app,1,1));
        app.Process.Started++;
        Check(!ExplorerRestart.Safe(target,1,app,1,0));
        app.Process=target;app.Kind=1;
        Check(!ExplorerRestart.Safe(target,1,app,1,0));
        app.Kind=4;app.Restartable=0;
        Check(!ExplorerRestart.Safe(target,1,app,1,0));
        Console.WriteLine("Removal prompts, defaults, simulated restart, failure and shell selection checks passed.");
    }
}
