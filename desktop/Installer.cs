using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace Rustype {
    sealed class Installer : Settings {
        static readonly string Root = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"Rustype");
        static readonly string Number = Assembly.GetExecutingAssembly().GetName().Version.ToString(3);
        bool running;
        int result=1;
        static bool Installed {get{return File.Exists(Path.Combine(Root,@"channel-v1\current.txt"));}}
        Installer() : base("Rustype Setup",SetupWidth,SetupHeight) {
            ResizeMode=ResizeMode.CanMinimize;
            var p=new Preferences(false);
            Colors(p.Theme==0?IsDark():p.Theme==2,p.Accent);
            Welcome();
        }
        void Welcome() {
            Title=T("Rustype Setup");
            bool installed=Installed;
            Screen(installed?"Update Rustype":"Install Rustype",
                "Full Pinyin with offline learning and translations. Automatic updates are on by default. Change this in Settings.",
                installed?"Your keyboards and Windows default will stay the same.":"Setup will switch to Rustype so you can try it. Your Windows default stays the same.",
                installed?"Update":"Install",Start);
        }
        TextBlock stageLabel;
        ScaleTransform extraction;
        void Screen(string title,string summary,string note,string action,Action run,string detail=null) {
            bool error=detail!=null,finished=result==0,working=run==null;
            var version=Box(Text("Windows   ·   "+Number,12,Muted,Normal),Side,7,10,5,Line);
            version.VerticalAlignment=VerticalAlignment.Center;
            var brand=Pair(Stack(true,Logo(44),Space(Text("Rustype  全拼",18,TextInk,Bold),14,0,0,0)),version);
            var content=Stack(false,Text(title,25,TextInk,Bold),Space(Text(summary,14,Muted,Normal),0,7,0,19));
            if(!working && !error && !finished) {
                var example=Pair(Stack(true,Text("nihao",16,Primary,Bold),Space(Text("nǐ hǎo",15,Muted,Normal),15,0,0,0)),
                    Text("hello / hi",14,Muted,Normal));
                var row=Stack(true,Box(Text("1   你好",18,Primary,Bold),Pale,6,9,5),
                    Space(Text("2   你      3   拟      4   尼",17,TextInk,Normal),20,0,0,0));
                content.Children.Add(Space(Box(Stack(false,example,Space(row,0,11,0,0)),Panel,10,16,14,Line),0,0,0,15));
            }
            if(working) {
                stageLabel=Text("Preparing files…",14,TextInk,Bold);
                extraction=new ScaleTransform(0,1);
                var bar=Box(null,Primary,2,0,0);bar.RenderTransform=extraction;
                var rail=Box(bar,Line,2,0,0);rail.Height=5;
                content.Children.Add(Space(Box(Stack(false,stageLabel,Space(rail,0,15,0,0)),Panel,10,18,18,Line),0,0,0,14));
            }
            var info=new DockPanel();
            var icon=Glyph(error?"\uE7BA":finished?"\uE73E":working?"\uE946":"\uE765",17,
                error?Warning:finished?Good:Primary);
            info.Children.Add(Space(icon,0,0,11,0));
            info.Children.Add(Text(note,13,TextInk,Normal));
            var panel=Box(info,working?Bg:Panel,9,working?1:14,12,working?null:Line);
            if(error)panel.ToolTip=detail;
            content.Children.Add(panel);
            if(!working && !finished) {
                content.Children.Add(Space(Pair(Text("Language",14,TextInk,Bold),Languages(Welcome)),0,16,0,0));
            }
            var layout=new DockPanel();
            DockPanel.SetDock(brand,Dock.Top);layout.Children.Add(Space(brand,0,0,0,23));
            if(!working) {
                var actions=Stack(true);actions.HorizontalAlignment=HorizontalAlignment.Right;
                if(!finished) {
                    var cancel=Command("Cancel",Close,false);cancel.IsCancel=true;
                    actions.Children.Add(Space(cancel,0,0,10,0));
                }
                var primary=Command(action,run,true);primary.MinWidth=104;primary.IsDefault=true;
                actions.Children.Add(primary);
                DockPanel.SetDock(actions,Dock.Bottom);layout.Children.Add(actions);
            }
            layout.Children.Add(content);
            ScreenContent(Box(layout,Bg,0,24,24));
            if(working || finished || error)Reveal(content);
        }
        void ProgressChanged(int value) {
            if(!running)return;
            extraction.ScaleX=value/100.0;
            if(value==100)stageLabel.Text=T("Registering the keyboard…");
        }
        async void Start() {
            if(running)return;
            bool fresh=!Installed;
            running=true;
            Screen("Installing…","Setting up the Windows input method and Rustype Settings.",
                "You can leave your apps open.",null,null);
            try {
                var progress=new Progress<int>(ProgressChanged);
                if(Elevated)await Task.Run(()=>Install(progress));
                else {
                    // Keep this user window alive. Only file installation and
                    // registration need administrator rights, never user choices.
                    ProgressChanged(12);
                    stageLabel.Text=T("Waiting for administrator approval…");
                    var handle=new System.Windows.Interop.WindowInteropHelper(this).Handle;
                    using(var helper=await Task.Run(()=>Elevate(handle))) {
                        stageLabel.Text=T("Registering the keyboard…");
                        ProgressChanged(60);
                        await Task.Run(()=>helper.WaitForExit());
                        if(helper.ExitCode!=0)throw new InvalidOperationException("Windows registration failed.");
                    }
                }
                ProgressChanged(100);
                result=0;
                running=false;
                try {
                    if(fresh)Keyboards.Select();
                    var p=new Preferences(false);
                    if(fresh)p.FirstRun=true;
                    if(Open(p,null,null,this)==null){Close();return;}
                    Reveal(Content as UIElement);
                    if(fresh)BeginTyping();
                } catch(Exception) {
                    Screen("Rustype is ready","Open Rustype Settings from Start to customize typing and translations.",
                        "Press Win + Space and select Rustype 全拼.","Done",Close);
                }
            } catch(Exception ex) {
                var cancel=ex as Win32Exception;
                if(cancel!=null && cancel.NativeErrorCode==1223){Welcome();return;}
                var reason=Lang.Error(ex);
                string first=reason.Split('\n')[0].Trim();
                Screen("Setup couldn’t finish","Check that your account can install Windows input methods and try again.",
                    first.Length>88?first.Substring(0,85)+"…":first,"Retry",Start,reason);
            } finally { running=false; }
        }
        static bool Elevated {get{return new WindowsPrincipal(WindowsIdentity.GetCurrent()).IsInRole(WindowsBuiltInRole.Administrator);}}
        static Process Elevate(IntPtr owner) {
            using(var self=Process.GetCurrentProcess())
                return Process.Start(new ProcessStartInfo(self.MainModule.FileName,"--quiet"){
                    Verb="runas",UseShellExecute=true,ErrorDialogParentHandle=owner,WorkingDirectory=Environment.SystemDirectory});
        }
        protected override void OnClosing(CancelEventArgs e) {
            if(running)e.Cancel=true;
            base.OnClosing(e);
        }
        static void Install(IProgress<int> progress=null) {
            using(var guard = new Mutex(false, @"Local\Rustype.Setup.1")) {
                try { if(!guard.WaitOne(0)) throw new InvalidOperationException("Setup is already running."); }
                catch(AbandonedMutexException){}
                try { ExtractAndInstall(progress); } finally { guard.ReleaseMutex(); }
            }
        }
        static void ExtractAndInstall(IProgress<int> progress) {
            if(!Environment.Is64BitOperatingSystem) throw new PlatformNotSupportedException("Rustype requires 64-bit Windows.");
            Directory.CreateDirectory(Root);
            if ((File.GetAttributes(Root) & FileAttributes.ReparsePoint)!=0)
                throw new IOException("The Rustype install folder must be a regular directory.");
            var stage = Path.Combine(Root, "setup-"+Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(stage);
            try {
                using(var data = Payload())
                using(var archive = new ZipArchive(data,ZipArchiveMode.Read)) {
                    long total=0,extracted=0;
                    if(progress!=null)foreach(var item in archive.Entries)total+=item.Length;
                    foreach(var item in archive.Entries) {
                        if(item.Name!=item.FullName || item.Name.Contains(":") || item.Name=="." || item.Name=="..") throw new InvalidDataException();
                        using(var file = new FileStream(Path.Combine(stage,item.Name),FileMode.CreateNew,FileAccess.Write))
                        using(var source = item.Open()) source.CopyTo(file);
                        if(progress!=null && total>0)progress.Report((int)((extracted+=item.Length)*100/total));
                    }
                }
                var info = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory,@"WindowsPowerShell\v1.0\powershell.exe"),
                    "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File \""+Path.Combine(stage,"Setup.ps1")+"\"") {
                    UseShellExecute=false,CreateNoWindow=true,WorkingDirectory=stage,
                    RedirectStandardError=true,RedirectStandardOutput=true
                };
                // A caller using PowerShell 7 may pass an incompatible module path.
                info.EnvironmentVariables["PSModulePath"] = Path.Combine(Environment.SystemDirectory,@"WindowsPowerShell\v1.0\Modules");
                using(var proc=Process.Start(info)) {
                    var output=proc.StandardOutput.ReadToEndAsync();
                    var error=proc.StandardError.ReadToEnd();
                    proc.WaitForExit();
                    if(proc.ExitCode!=0) throw new InvalidOperationException("Windows registration failed.\n"+error);
                    Console.WriteLine(output.Result);
                }
            } finally {
                foreach(var file in Directory.GetFiles(stage)) File.Delete(file);
                Directory.Delete(stage);
            }
        }
        [DllImport("kernel32.dll",EntryPoint="FindResourceW")] static extern IntPtr FindResource(IntPtr module,IntPtr name,IntPtr type);
        [DllImport("kernel32.dll")] static extern IntPtr LoadResource(IntPtr module,IntPtr resource);
        [DllImport("kernel32.dll")] static extern IntPtr LockResource(IntPtr data);
        [DllImport("kernel32.dll")] static extern uint SizeofResource(IntPtr module,IntPtr resource);
        // The archive stays mapped in the read-only resources of the launcher.
        static unsafe Stream Payload() {
            IntPtr resource=FindResource(IntPtr.Zero,(IntPtr)102,(IntPtr)10);
            uint size=SizeofResource(IntPtr.Zero,resource);
            IntPtr data=LockResource(LoadResource(IntPtr.Zero,resource));
            if(size==0 || data==IntPtr.Zero)throw new InvalidDataException();
            return new UnmanagedMemoryStream((byte*)data,size);
        }
        [STAThread] static int Main() {
            var args=Environment.GetCommandLineArgs();
            try {
                if(args.Length==2 && args[1]=="--check") {
                    using(var data=Payload())using(var archive=new ZipArchive(data,ZipArchiveMode.Read))
                        if(archive.GetEntry("RustypeSettings.exe")==null)return 1;
                    var probe=new Application();
                    var test=new Installer {ShowActivated=false,ShowInTaskbar=false,
                        WindowStartupLocation=WindowStartupLocation.Manual,Left=-30000,Top=-30000};
                    test.ContentRendered+=(s,e)=>test.Close();
                    return probe.Run(test);
                }
                if(args.Length==2 && args[1]=="--quiet") {
                    if(!Elevated)return 5;
                    Install();return 0;
                }
                if(args.Length!=1)return 1;
                var app = new Application();
                var window = new Installer();
                app.Run(window);
                return window.result;
            } catch(Exception ex) {
                if(args.Length==1)MessageBox.Show(Lang.Error(ex),T("Rustype Setup"),MessageBoxButton.OK,MessageBoxImage.Error);
                Console.Error.WriteLine(ex.ToString());return 1;
            }
        }
    }
}
