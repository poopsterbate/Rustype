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
        // No Windows setting is changed by this test. The shortcut bit is
        // independent of the on/off bit and all latched and locked modifiers.
        for(uint flags=0;flags<512;flags++){
            uint original=flags|0xA5A50000;
            if(FiveShift.UpdatedFlags(original,true)!=(original&~4u) ||
               FiveShift.UpdatedFlags(original,false)!=(original|4u))
                throw new Exception("Unexpected Sticky Keys change");
        }
        string root=System.IO.Path.GetFullPath("artifacts/transfer-"+Guid.NewGuid().ToString("N"));
        System.IO.Directory.CreateDirectory(root);
        Environment.SetEnvironmentVariable("LOCALAPPDATA",root);
        string library=System.IO.Path.GetFullPath("dist/RustypeEngine-x64.dll");
        string words=root+"/词库.rtwords",settingsPath=root+"/Ayarlar.rtprefs";
        int[] values={2,0x123456,110,1,0,1,1,0,1,3,0,700,1,4};
        Array.Resize(ref values,14+Lang.PackKeys.Count); values[14]=1;
        string sample="Rustype words 1\nnihao\t你好\t36\t3\t2\t1\n";
        System.IO.File.WriteAllText(words,sample);
        if(!Transfer.Invoke(library,words,1,values) || !Transfer.Invoke(library,words,1,values) ||
           !Transfer.Invoke(library,words,0,values) || System.IO.File.ReadAllText(words)!=sample ||
           !Transfer.Invoke(library,settingsPath,2,values))throw new Exception("Native backup failed");
        values[2]=0;
        if(!Transfer.Invoke(library,settingsPath,3,values) || values[2]!=110 || values[14]!=1)
            throw new Exception("Native restore failed");
        Console.WriteLine("Native word merge, reimport, Unicode path and preferences passed.");
        bool? shortcut=FiveShift.Disabled();
        var hkcu=new IntPtr(unchecked((int)0x80000001));
        string path=@"Software\Rustype-Test-"+Guid.NewGuid().ToString("N");
        try {
            using (var scratch=Registry.CurrentUser.CreateSubKey(path)) {
                if(RegOverridePredefKey(hkcu,scratch.Handle.DangerousGetHandle())!=0)
                    throw new Exception("Unable to isolate test preferences");
                try {
                    foreach(int language in new[]{1,2,3,4}) {
                        Lang.Mode=language;
                        var first=new Preferences(true){FirstRun=true};
                        if(!first.Automatic)throw new Exception("Automatic updates should default on");
                        first.SetAutomatic(false);
                        if(new Preferences(false).Automatic)throw new Exception("Automatic updates would not turn off");
                        first.SetAutomatic(true);
                        if(!new Preferences(false).Automatic)throw new Exception("Automatic updates would not turn on");
                        if(first.Theme!=0 || first.Traditional || !first.English || !first.Completions || !first.Emoji ||
                           !first.TranslateOnPause || first.HoverMs!=700 || first.SuggestionDelayMs!=0)
                            throw new Exception("First-run defaults");
                        var wizard=new Settings(first,null);
                        Click(wizard,"Next");
                        Click(wizard,"Increase English suggestion delay");
                        Click(wizard,"Next");
                        Click(wizard,"Back");
                        Click(wizard,"Next");
                        Click(wizard,"Increase Translation delay");
                        if(Find(wizard,"Next")!=null)Click(wizard,"Next");
                        Click(wizard,"Done");
                        var result=new Preferences(false);
                        if(result.HoverMs!=800 || result.SuggestionDelayMs!=50 || result.FirstRun)
                            throw new Exception("Setup did not save both delays independently");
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
                        Click(w,"Türkçe "+Lang.T("Off"));
                        if(new Preferences(false).Packs[Lang.PackKeys.IndexOf("Pack.tr")]!=1 || Find(w,Lang.T("Word suggestions")+" "+Lang.T("On"))==null)
                            throw new Exception("Turkish was not selected");
                        Click(w,"Türkçe "+Lang.T("On"));
                        if(Array.IndexOf(new Preferences(false).Packs,1)>=0)throw new Exception("English was not restored");
                        Click(w,"Backup");
                        if(Find(w,"Import")==null || Find(w,"Export")==null)throw new Exception("Backup controls missing");
                        Click(w,"Typing");
                        const string mode = "Show extra 中 / 英 button";
                        Click(w,Lang.T(mode)+" "+Lang.T("Off"));
                        if(!new Preferences(false).ModeButton)throw new Exception("Mode button stayed off");
                        Click(w,Lang.T(mode)+" "+Lang.T("On"));
                        Click(w,Lang.T("Translations")+" "+Lang.T("Off"));
                        if(new Preferences(false).HoverMs!=0)throw new Exception("Translation did not turn off");
                        Click(w,Lang.T("Translations")+" "+Lang.T("Hover only"));
                        if(new Preferences(false).TranslateOnPause || new Preferences(false).HoverMs!=700)throw new Exception("Hover only mode");
                        Click(w,Lang.T("Translations")+" "+Lang.T("On pause"));
                        for(int i=0;i<13;i++)Click(w,"Increase Translation delay");
                        if(new Preferences(false).HoverMs!=2000)throw new Exception("Hover maximum incorrect");
                        if(new Preferences(false).ModeButton)throw new Exception("Mode button stayed on");
                        for(int i=0;i<6;i++)Click(w,"Increase English suggestion delay");
                        for(int i=0;i<6;i++)Click(w,"Decrease English suggestion delay");
                        if(new Preferences(false).SuggestionDelayMs!=0 || Find(w,"Decrease English suggestion delay").IsEnabled)
                            throw new Exception("Immediate English delay did not persist");
                        for(int i=0;i<20;i++)Click(w,"Increase English suggestion delay");
                        var saved=new Preferences(false);
                        if(saved.SuggestionDelayMs!=1000 || saved.Idle!=3 || Find(w,"Increase English suggestion delay").IsEnabled)
                            throw new Exception("Delay maximum or separate idle timer is wrong");
                        if(shortcut.HasValue && Find(w,Lang.T("Disable five-Shift shortcut")+" "+Lang.T(shortcut.Value?"On":"Off"))==null)
                            throw new Exception("Incorrect Windows shortcut state");
                        Check(w,"Shift",16);
                        Click(w,"Shift");
                        if(Find(w,"Press a key…")==null)throw new Exception("Not recording");
                        w.RaiseEvent(new KeyEventArgs(Keyboard.PrimaryDevice,source,Environment.TickCount,Key.F8)
                            {RoutedEvent=Keyboard.PreviewKeyDownEvent});
                        Check(w,"F8",119);
                        Click(w,"F8");
                        Click(w,"Reset"); // Cancel while listening
                        Check(w,"F8",119);
                        Click(w,"Restore appearance and typing defaults");
                        Click(w,"Cancel");
                        Check(w,"F8",119);
                        Click(w,"Restore appearance and typing defaults");
                        Click(w,"Restore defaults");
                        if(new Preferences(false).ModeButton || new Preferences(false).HoverMs!=700)throw new Exception("Wrong default mode button or hover time");
                        if(new Preferences(false).SuggestionDelayMs!=0)
                            throw new Exception("Expected saved 0 ms delay after reset");
                        Check(w,"Shift",16);
                        Click(w,"Reset");
                        Check(w,"Shift",16);
                        Click(w,"About");
                        Click(w,"Quick setup");
                        Click(w,"Next");Click(w,"Next");
                        if(Find(w,"Next")!=null)Click(w,"Next");
                        Click(w,"Done");
                        if(Find(w,"Typing")==null)throw new Exception("Cannot return to settings");
                        w.Close();
                        if(FiveShift.Disabled()!=shortcut)throw new Exception("Reset modified a Windows setting");
                    }
                    Console.WriteLine("All four languages passed navigation, English suggestion delay, key capture, save, cancel and reset.");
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
