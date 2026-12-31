using System;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using Microsoft.Win32;
using Rustype;

// Exercise the real Settings controls without showing a window or altering
// the real Rustype profile. The registry override affects this process only.
static class ShortcutTest {
    [DllImport("advapi32.dll")]
    static extern int RegOverridePredefKey(IntPtr key, IntPtr replacement);

    static Button Find(DependencyObject root, string name) {
        var b=root as Button;
        if (b!=null && AutomationProperties.GetName(b)==Lang.T(name)) return b;
        foreach (object o in LogicalTreeHelper.GetChildren(root)) {
            if (!(o is DependencyObject)) continue;
            var match=Find((DependencyObject)o,name);
            if(match!=null) return match;
        }
        return null;
    }
    static void Click(Window w,string name) {
        var b=Find(w,name);
        if(b==null) throw new Exception("Missing button "+name);
        b.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
    }
    static void Check(Window w, string label, int key){
        if (Find(w,label)==null || new Preferences(false).SwitchKey!=key)
            throw new Exception("Expected saved key "+label);
    }
    [STAThread]
    static int Main() {
        var hkcu=new IntPtr(unchecked((int)0x80000001));
        string path=@"Software\Rustype-Test-"+Guid.NewGuid().ToString("N");
        try {
            using (var scratch=Registry.CurrentUser.CreateSubKey(path)) {
                if(RegOverridePredefKey(hkcu,scratch.Handle.DangerousGetHandle())!=0)
                    throw new Exception("Unable to isolate test preferences");
                try {
                    foreach(int language in new[]{1,2,3}) {
                        Lang.Mode=language;
                        var first=new Preferences(true){FirstRun=true};
                        var updates=new Settings(first,null,"--updates");
                        if(Find(updates,"Check for updates")==null)
                            throw new Exception("Taskbar Updates opens wrong page");
                        updates.Close();
                        var settings=new Settings(first,null,"--settings");
                        if(Find(settings,"Typing")==null)
                            throw new Exception("Taskbar Settings opens wrong page");
                        settings.Close();
                        var w=new Settings(new Preferences(true),null);
                        var source=HwndSource.FromHwnd(new WindowInteropHelper(w).EnsureHandle());
                        Click(w,"Typing");
                        Check(w,"Shift",16);
                        Click(w,"Shift");
                        if(Find(w,"Press a key…")==null)throw new Exception("Not recording");
                        w.RaiseEvent(new KeyEventArgs(Keyboard.PrimaryDevice,source,Environment.TickCount,Key.F8)
                            {RoutedEvent=Keyboard.PreviewKeyDownEvent});
                        Check(w,"F8",119);
                        Click(w,"F8");
                        Click(w,"Reset"); // Cancel while listening
                        Check(w,"F8",119);
                        Click(w,"Reset");
                        Check(w,"Shift",16);
                        w.Close();
                    }
                    Console.WriteLine("All three languages passed Settings and Updates navigation, key capture, save, cancel and reset.");
                } finally {
                    if(RegOverridePredefKey(hkcu,IntPtr.Zero)!=0) throw new Exception("Cannot restore registry");
                }
            }
            return 0;
        } catch (Exception e) {
            Console.Error.WriteLine(e); return 1;
        } finally {
            Registry.CurrentUser.DeleteSubKeyTree(path,false);
        }
    }
}
