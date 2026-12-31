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
                "Full Pinyin with offline learning and translations. Automatic updates are on by default. Change this in Settings.",
                "Your keyboards and Windows default will stay the same.",
                installed?"Update":"Install",Start);
        }
        TextBlock stageLabel;
        ScaleTransform extraction;
        void Screen(string title,string summary,string note,string action,Action run,string detail=null) {
            bool error=detail!=null,finished=result==0,working=run==null;
            var version=Box(Text("Windows   ·   "+Number,12,Muted,Normal),Side,7,10,5,Line);
            version.VerticalAlignment=VerticalAlignment.Center;
            var brand=Pair(Stack(true,Logo(34),Space(Text("Rustype  全拼",16,TextInk,Bold),11,0,0,0)),version);
            var content=Stack(false,Text(title,25,TextInk,Bold),Space(Text(summary,14,Muted,Normal),0,7,0,19));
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
            ScreenContent(Box(layout,Bg,0,27,24));
            if(working || finished || error)Reveal(content);
        }
        void ProgressChanged(int value) {
            if(!running)return;
            extraction.ScaleX=value/100.0;
            if(value==100)stageLabel.Text=T("Registering the keyboard…");
        }
        async void Start() {
            running=true;
            Screen("Installing…","Setting up the Windows input method and Rustype Settings.",
                "You can leave your apps open.",null,null);
            try {
                var progress=new Progress<int>(ProgressChanged);
                await Task.Run(()=>Install(progress));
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
                var reason=Lang.Error(ex);
                string first=reason.Split('\n')[0].Trim();
                Screen("Setup couldn’t finish","Check that your account can install Windows input methods and try again.",
                    first.Length>88?first.Substring(0,85)+"…":first,"Retry",Start,reason);
            } finally { running=false; }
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
                using(var data = Assembly.GetExecutingAssembly().GetManifestResourceStream("payload"))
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
