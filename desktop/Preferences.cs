using Microsoft.Win32;
using System;
using System.IO;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Reflection;
using System.Security.Principal;
using System.Globalization;

namespace Rustype {
    // This is a Windows account preference, not an engine preference.
    // Only an explicit click writes it. No hook, polling or startup changes.
    static class FiveShift {
        const uint GetStickyKeys=58,SetStickyKeys=59,HotkeyActive=4;
        const uint UpdateProfile=1,SendChange=2;
        [StructLayout(LayoutKind.Sequential)]
        struct StickyKeys { internal uint Size, Flags; }
        [DllImport("user32.dll", SetLastError=true)]
        static extern bool SystemParametersInfoW(uint action,uint size,ref StickyKeys keys,uint options);
        static bool Read(out StickyKeys keys) {
            keys=new StickyKeys { Size=(uint)Marshal.SizeOf(typeof(StickyKeys)) };
            return SystemParametersInfoW(GetStickyKeys,keys.Size,ref keys,0);
        }
        internal static bool? Disabled() {
            StickyKeys keys;
            if(!Read(out keys))return null;
            return (keys.Flags&HotkeyActive)==0;
        }
        internal static uint UpdatedFlags(uint flags,bool disable) {
            return disable?flags&~HotkeyActive:flags|HotkeyActive;
        }
        const string Profile=@"HKEY_CURRENT_USER\Control Panel\Accessibility\StickyKeys";
        static uint? SavedFlags() {
            uint saved;
            return uint.TryParse(Registry.GetValue(Profile,"Flags",null) as string,out saved)
                ?(uint?)saved:null;
        }
        internal static bool SetDisabled(bool disable) {
            StickyKeys keys;
            if(!Read(out keys))return false;
            uint desired=UpdatedFlags(keys.Flags,disable);
            try {
                var saved=SavedFlags();
                if(desired==keys.Flags && (!saved.HasValue || UpdatedFlags(saved.Value,disable)==saved))return true;
                keys.Flags=desired;
                if(!SystemParametersInfoW(SetStickyKeys,keys.Size,ref keys,UpdateProfile|SendChange))return false;
                // Windows persists the entire runtime flags word. A session can
                // have a different Sticky Keys on/off state than the profile.
                // Preserve that difference, but never overwrite a concurrent edit.
                if(saved.HasValue) {
                    uint expected=UpdatedFlags(saved.Value,disable);
                    if(expected!=desired && SavedFlags()==desired)
                        Registry.SetValue(Profile,"Flags",expected.ToString(CultureInfo.InvariantCulture));
                    if(SavedFlags()!=expected)return false;
                }
                return Disabled()==disable;
            } catch(UnauthorizedAccessException){return false;}
              catch(System.Security.SecurityException){return false;}
              catch(IOException){return false;}
        }
    }

    sealed class Preferences {
        internal const string Key = @"Software\Rustype";
        internal int Theme, Accent, Scale, Spacing, Idle, SwitchKey, SuggestionDelayMs;
        internal const int DefaultDelay = 300, MaxDelay = 1000, DelayStep = 50;
        internal bool English, Completions, Emoji, Daily, Traditional, FirstRun, SwitchPopup, ModeButton;
        internal string Source;
        public Preferences(bool defaults) {
            Reset();
            using (var k = Registry.CurrentUser.OpenSubKey(Key)) {
                Source = Build.Feed;
                FirstRun = !defaults && (k==null || k.GetValue("Theme")==null);
                if (defaults || k == null) return;
                Func<string,int,int> read = (name, fallback) => {
                    object value = k.GetValue(name);
                    return value is int ? (int)value : fallback;
                };
                Theme = Math.Max(0, Math.Min(2, read("Theme",0)));
                Traditional = read("Traditional",0)==1;
                Accent = read("Accent",-1);
                Scale = Math.Max(80, Math.Min(180, read("Scale",100)));
                Spacing = Math.Max(0, Math.Min(2, read("Spacing",1)));
                Idle = Math.Max(0, Math.Min(60, read("IdleSeconds",3)));
                SuggestionDelayMs = Math.Max(0,Math.Min(MaxDelay,read("SuggestionDelayMs",DefaultDelay)));
                int key=read("SwitchKey",16);
                SwitchKey=key>=8 && key<=254 ? key : 16;
                SwitchPopup=read("SwitchPopup",1)!=0;
                ModeButton=read("ModeButton",1)!=0;
                English = read("AutoEnglish",1) != 0;
                Completions = read("Completions",1) != 0;
                Emoji = read("Emoji",1) != 0;
                Daily = read("Daily",0) == 1;
                Source = k.GetValue("Source", Source) as string ?? "";
            }
        }
        internal void Reset() {
            Theme = 0; Accent = -1; Scale = 100; Spacing = 1; Idle = 3; SwitchKey=16;
            SuggestionDelayMs = DefaultDelay;
            English = Completions = Emoji = SwitchPopup = ModeButton = true; Traditional = false;
        }
        delegate bool EnumProc(IntPtr hwnd, IntPtr unused);
        [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc handler, IntPtr unused);
        [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder name, int length);
        [DllImport("user32.dll")] static extern bool PostMessage(IntPtr hwnd, int msg, IntPtr wparam, IntPtr lparam);
        internal void Save() {
            using (var k = Registry.CurrentUser.CreateSubKey(Key)) {
                k.SetValue("Theme", Theme); k.SetValue("Accent", Accent);
                k.SetValue("Traditional",Traditional ? 1 : 0);
                k.SetValue("SwitchKey",SwitchKey);
                k.SetValue("SwitchPopup",SwitchPopup ? 1 : 0);
                k.SetValue("ModeButton",ModeButton ? 1 : 0);
                k.SetValue("Scale", Scale); k.SetValue("Spacing", Spacing);
                k.SetValue("IdleSeconds", Idle); k.SetValue("AutoEnglish", English ? 1 : 0);
                k.SetValue("SuggestionDelayMs",SuggestionDelayMs);
                k.SetValue("Completions", Completions ? 1 : 0); k.SetValue("Emoji", Emoji ? 1 : 0);
            }
            var name = new StringBuilder(128);
            EnumWindows((hwnd,unused) => {
                if (GetClassName(hwnd,name,128) > 0 && name.ToString().StartsWith("Rustype.Candidates.", StringComparison.Ordinal))
                    PostMessage(hwnd,0x1A,IntPtr.Zero,IntPtr.Zero); // WM_SETTINGCHANGE
                return true;
            }, IntPtr.Zero);
        }
        internal void SetSource(string address) {
            Release.Normalize(address);
            if (Daily && string.IsNullOrWhiteSpace(address)) Schedule(false);
            using (var k = Registry.CurrentUser.CreateSubKey(Key)) k.SetValue("Source",address.Trim());
            Source = address.Trim();
        }
        internal void Schedule(bool enable) {
            // One unprivileged on-demand process per day, only for this signed-in account.
            var sid = WindowsIdentity.GetCurrent().User.Value;
            string name = "Rustype Updates " + sid;
            dynamic service = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service"));
            service.Connect();
            dynamic root = service.GetFolder(@"\");
            if (enable) {
                dynamic task = service.NewTask(0);
                task.RegistrationInfo.Description = "Check the selected Rustype release source for signed updates.";
                task.Principal.UserId = sid;
                task.Principal.LogonType = 3; // TASK_LOGON_INTERACTIVE_TOKEN
                task.Principal.RunLevel = 0;
                task.Settings.StartWhenAvailable = true;
                task.Settings.DisallowStartIfOnBatteries = false;
                task.Settings.StopIfGoingOnBatteries = false;
                task.Settings.ExecutionTimeLimit = "PT30M";
                dynamic trigger = task.Triggers.Create(2);
                trigger.StartBoundary = DateTime.Now.AddDays(1).ToString("yyyy-MM-ddTHH:mm:ss",CultureInfo.InvariantCulture);
                trigger.DaysInterval = (short)1;
                dynamic action = task.Actions.Create(0);
                action.Path = Assembly.GetExecutingAssembly().Location;
                action.Arguments = "--daily";
                root.RegisterTaskDefinition(name, task, 6, sid, null, 3);
            } else {
                try { root.DeleteTask(name,0); } catch (FileNotFoundException) { }
            }
            using (var k = Registry.CurrentUser.CreateSubKey(Key)) k.SetValue("Daily",enable ? 1 : 0);
            Daily = enable;
        }
    }
}
