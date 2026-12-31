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
    sealed class Preferences {
        internal const string Key = @"Software\Rustype";
        internal int Theme, Accent, Scale, Spacing, Idle, SwitchKey;
        internal bool English, Completions, Emoji, Daily, Traditional, FirstRun, SwitchPopup;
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
                int key=read("SwitchKey",16);
                SwitchKey=key>=8 && key<=254 ? key : 16;
                SwitchPopup=read("SwitchPopup",1)!=0;
                English = read("AutoEnglish",1) != 0;
                Completions = read("Completions",1) != 0;
                Emoji = read("Emoji",1) != 0;
                Daily = read("Daily",0) == 1;
                Source = k.GetValue("Source", Source) as string ?? "";
            }
        }
        internal void Reset() {
            Theme = 0; Accent = -1; Scale = 100; Spacing = 1; Idle = 3; SwitchKey=16;
            English = Completions = Emoji = SwitchPopup = true; Traditional = false;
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
                k.SetValue("Scale", Scale); k.SetValue("Spacing", Spacing);
                k.SetValue("IdleSeconds", Idle); k.SetValue("AutoEnglish", English ? 1 : 0);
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
