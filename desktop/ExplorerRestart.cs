using System;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
using System.Threading;
using Microsoft.Win32;

namespace Rustype {
    // Used only by the optional action after a successful interactive uninstall.
    static class ExplorerRestart {
        [StructLayout(LayoutKind.Sequential, Pack=4)]
        internal struct Target { internal int Pid; internal long Started; }
        [StructLayout(LayoutKind.Sequential, Pack=4, CharSet=CharSet.Unicode)]
        internal struct Info {
            internal Target Process;
            [MarshalAs(UnmanagedType.ByValTStr,SizeConst=256)] internal string Name;
            [MarshalAs(UnmanagedType.ByValTStr,SizeConst=64)] internal string Service;
            internal uint Kind, Status, Session;
            internal int Restartable;
        }
        const uint RmExplorer=4, OnlyRegistered=0x10;
        [DllImport("user32.dll")] static extern IntPtr GetShellWindow();
        [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string name,string title);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window,out int pid);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("rstrtmgr.dll",CharSet=CharSet.Unicode)] static extern int RmStartSession(out uint handle,uint flags,StringBuilder key);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("rstrtmgr.dll")] static extern int RmRegisterResources(uint handle,uint files,IntPtr paths,uint count,Target[] apps,uint services,IntPtr names);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("rstrtmgr.dll")] static extern int RmGetList(uint handle,out uint needed,ref uint count,[In,Out] Info[] apps,out uint reboot);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("rstrtmgr.dll")] static extern int RmShutdown(uint handle,uint flags,IntPtr progress);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("rstrtmgr.dll")] static extern int RmRestart(uint handle,uint flags,IntPtr progress);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("rstrtmgr.dll")] static extern int RmEndSession(uint handle);

        static int Owner(IntPtr window) {
            int pid;
            return window!=IntPtr.Zero && GetWindowThreadProcessId(window,out pid)!=0 ? pid : 0;
        }
        static int Desktop {get{return Owner(GetShellWindow());}}
        static int Taskbar {get{return Owner(FindWindow("Shell_TrayWnd",null));}}
        internal static bool Safe(Target target,int session,Info app,uint count,uint reboot) {
            return count==1 && reboot==0 && app.Kind==RmExplorer && app.Restartable!=0 &&
                app.Session==session && app.Process.Pid==target.Pid && app.Process.Started==target.Started;
        }
        static bool Ready(int previous,int milliseconds) {
            var timer=Stopwatch.StartNew();
            do {
                int pid=Desktop;
                if(pid!=0 && pid!=previous && pid==Taskbar)return true;
                Thread.Sleep(150);
            }while(timer.ElapsedMilliseconds<milliseconds);
            return false;
        }

        internal static bool Run() {
            int pid=Desktop;
            if(pid==0 || pid!=Taskbar || !Environment.UserInteractive)return false;
            string path=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows),"explorer.exe");
            using(var current=Process.GetCurrentProcess())
            using(var shell=Process.GetProcessById(pid)) {
                if(shell.SessionId!=current.SessionId || !String.Equals(shell.MainModule.FileName,path,StringComparison.OrdinalIgnoreCase))return false;
                var target=new Target {Pid=pid,Started=shell.StartTime.ToFileTime()};
                uint handle;
                if(RmStartSession(out handle,0,new StringBuilder(33))!=0)return false;
                try {
                    if(RmRegisterResources(handle,0,IntPtr.Zero,1,new[]{target},0,IntPtr.Zero)!=0)return false;
                    uint needed, count=1, reboot;
                    var apps=new Info[1];
                    if(RmGetList(handle,out needed,ref count,apps,out reboot)!=0 ||
                        !Safe(target,current.SessionId,apps[0],count,reboot) ||
                        shell.HasExited || !shell.Responding || Desktop!=pid || Taskbar!=pid)return false;
                    // Never force termination. Even a partial shutdown needs RmRestart.
                    try {RmShutdown(handle,OnlyRegistered,IntPtr.Zero);}
                    finally {RmRestart(handle,0,IntPtr.Zero);}
                } finally {RmEndSession(handle);}
            }
            if(Ready(pid,5000))return true;
            // A previous Explorer can outlive both of its shell windows. Restore a
            // missing desktop once, never open a folder or launch an elevated shell.
            if(Desktop==0 && Taskbar==0 && CanStartShell()) {
                using(Process.Start(new ProcessStartInfo(path) {
                    UseShellExecute=false,WorkingDirectory=Path.GetDirectoryName(path),WindowStyle=ProcessWindowStyle.Hidden
                })) {}
            }
            return Ready(pid,7000);
        }
        static bool CanStartShell() {
            using(var identity=WindowsIdentity.GetCurrent()) {
                return !new WindowsPrincipal(identity).IsInRole(WindowsBuiltInRole.Administrator) ||
                    object.Equals(Registry.GetValue(@"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System","EnableLUA",1),0);
            }
        }
    }
}
