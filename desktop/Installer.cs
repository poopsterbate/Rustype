using System;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Reflection;
using System.Threading;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace Rustype {
    sealed class Installer : Ui {
        static readonly string Root = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),"Rustype");
        static readonly string Number = Assembly.GetExecutingAssembly().GetName().Version.ToString(3);
        bool running;
        int result=1;
        Installer() : base("Rustype Setup",516,448) {
            ResizeMode=ResizeMode.CanMinimize;
            Welcome();
        }
        void Welcome() {
            Title=T("Rustype Setup");
            bool installed=File.Exists(Path.Combine(Root,@"channel-v1\current.txt"));
            Screen(installed?"Update Rustype":"Install Rustype",
                "Full Pinyin for Simplified and Traditional Chinese, with local word learning and optional English suggestions.",
                "Your keyboards and Windows default will stay the same.",
                installed?"Update":"Install",Start);
        }
        void Screen(string title,string summary,string note,string action,Action run) {
            var header=Stack(true,Logo(44),Space(Stack(false,Text("Rustype  全拼",19,TextInk,Bold),
                Text("Windows   /   "+Number,12,Muted,Normal)),13,0,0,0));
            var content=Stack(false,header,Space(Text(title,25,TextInk,Bold),0,21,0,8),
                Text(summary,14,Muted,Normal),Space(Box(Text(note,13,TextInk,Normal),Side,8,12,11,Line),0,17,0,0));
            if(run!=null && result!=0) content.Children.Add(Space(Pair(Text("Language",14,TextInk,Bold),Languages(Welcome)),0,15,0,0));
            var actions=Stack(true);
            actions.HorizontalAlignment=HorizontalAlignment.Right;
            if (run!=null) {
                actions.Children.Add(Space(Command(result==0?"Done":"Cancel", Close,false),0,0,10,0));
                actions.Children.Add(Command(action,run,true));
            } else actions.Children.Add(new ProgressBar { IsIndeterminate=true,Width=440,Height=4,Foreground=Primary });
            DockPanel.SetDock(actions,Dock.Bottom);
            var layout=new DockPanel();layout.Children.Add(actions);layout.Children.Add(content);
            Content=Box(layout,Bg,0,29,24);
        }
        async void Start() {
            running=true;
            Screen("Installing…","Setting up the Windows input method and Rustype Settings.",
                "You can leave your apps open.",null,null);
            try {
                await Task.Run((Action)Install);
                result=0;
                // Launch in the desktop account so the theme belongs to the
                // person installing Rustype even if a different admin approved it.
                running=false;
                try {
                    Process.Start(new ProcessStartInfo(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows),"explorer.exe"),
                        "\""+Path.Combine(Root,"RustypeSettings.exe")+"\""){UseShellExecute=false});
                    Close();
                } catch(Win32Exception) {
                    Screen("Rustype is ready","Open Rustype Settings from Start to choose your theme and Chinese output.",
                        "Press Win + Space and select Rustype 全拼.","Done",Close);
                }
            } catch(Exception ex) {
                MessageBox.Show(this,Lang.Error(ex),T("Rustype Setup"),MessageBoxButton.OK,MessageBoxImage.Error);
                Screen("Setup couldn’t finish","Check that your account can install Windows input methods and try again.",
                    "If another installation is running, wait for it to finish.","Retry",Start);
            } finally { running=false; }
        }
        protected override void OnClosing(CancelEventArgs e) {
            if(running)e.Cancel=true;
            base.OnClosing(e);
        }
        static void Install() {
            using(var guard = new Mutex(false, @"Local\Rustype.Setup.1")) {
                try { if(!guard.WaitOne(0)) throw new InvalidOperationException("Setup is already running."); }
                catch(AbandonedMutexException){}
                try { ExtractAndInstall(); } finally { guard.ReleaseMutex(); }
            }
        }
        static void ExtractAndInstall() {
            if(!Environment.Is64BitOperatingSystem) throw new PlatformNotSupportedException("Rustype requires 64-bit Windows.");
            Directory.CreateDirectory(Root);
            if ((File.GetAttributes(Root) & FileAttributes.ReparsePoint)!=0)
                throw new IOException("The Rustype install folder must be a regular directory.");
            var stage = Path.Combine(Root, "setup-"+Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(stage);
            try {
                using(var data = Assembly.GetExecutingAssembly().GetManifestResourceStream("payload"))
                using(var archive = new ZipArchive(data,ZipArchiveMode.Read)) {
                    foreach(var item in archive.Entries) {
                        if(item.Name!=item.FullName || item.Name.Contains(":") || item.Name=="." || item.Name=="..") throw new InvalidDataException();
                        using(var file = new FileStream(Path.Combine(stage,item.Name),FileMode.CreateNew,FileAccess.Write))
                        using(var source = item.Open()) source.CopyTo(file);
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
        [STAThread] static int Main(string[] args) {
            try {
                if(args.Length==1 && args[0]=="--quiet") { Install(); return 0; }
                var app = new Application();
                var window = new Installer();
                app.Run(window);
                return window.result;
            } catch(Exception ex) {
                if(args.Length==0)MessageBox.Show(Lang.Error(ex),T("Rustype Setup"),MessageBoxButton.OK,MessageBoxImage.Error);
                Console.Error.WriteLine(ex.ToString());return 1;
            }
        }
    }
}
