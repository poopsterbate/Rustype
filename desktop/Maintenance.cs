// Short-lived adapter for Windows profile APIs, the existing signed update
// protocol and the file chooser. The input service never launches this helper.
using System;
using System.IO;
using System.Text;
using System.Windows;
using Microsoft.Win32;
namespace Rustype {
    static class Maintenance {
        static string T(string text){return Lang.T(text);}
        static void Backup(int operation){
            bool words=operation<2,read=operation%2==1;
            string ext=words?"rtwords":"rtprefs";
            FileDialog dialog=read?(FileDialog)new OpenFileDialog():
                new SaveFileDialog{FileName=words?"Rustype-words":"Rustype-settings",OverwritePrompt=true};
            dialog.DefaultExt="."+ext;
            dialog.Filter=T(words?"Personal dictionary":"Preferences")+" (*."+ext+")|*."+ext;
            if(dialog.ShowDialog()!=true)return;
            if(read && MessageBox.Show(T(words?"Merge this dictionary? Existing words are kept.":
                "Replace appearance and typing preferences with this backup?"),T("Import"),
                MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)!=MessageBoxResult.Yes)return;
            var p=new Preferences(false);
            int[] values={p.Theme,p.Accent,p.Scale,p.Spacing,p.Traditional?1:0,p.English?1:0,p.Completions?1:0,p.Emoji?1:0,
                p.SwitchPopup?1:0,p.Idle,p.SuggestionDelayMs,p.HoverMs,p.TranslateOnPause?1:0,Lang.Mode};
            Array.Resize(ref values,14+p.Packs.Length);
            p.Packs.CopyTo(values,14);
            if(!Transfer.Run(dialog.FileName,operation,values))throw new InvalidDataException();
            if(operation==3) {
                var next=new Preferences(false) {
                    Theme=values[0],Accent=values[1],Scale=values[2],Spacing=values[3],Traditional=values[4]!=0,
                    English=values[5]!=0,Completions=values[6]!=0,Emoji=values[7]!=0,SwitchPopup=values[8]!=0,
                    Idle=values[9],SuggestionDelayMs=values[10],HoverMs=values[11],TranslateOnPause=values[12]!=0
                };
                Array.Copy(values,14,next.Packs,0,next.Packs.Length);
                next.Save();Lang.Choose(values[13]);
            }
            MessageBox.Show(T(read?"Import complete.":"Export complete."),T("Backup"));
        }
        [STAThread] static int Main(string[] args){
            if(args.Length==0)return 1;
            try {
                var p=new Preferences(false);
                switch(args[0]){
                case "--automatic":return p.Automatic?Release.Automatic().GetAwaiter().GetResult():0;
                case "--source":p.SetSource(args[1]);return 0;
                case "--check":
                case "--update":
                    var release=Release.Check(p.Source).GetAwaiter().GetResult();
                    if(release.Version<=Release.Installed)return 0;
                    if(args[0]=="--check"){
                        Console.Write(release.Version.ToString(3));return 0;
                    }
                    if(args.Length!=2 || release.Version.ToString(3)!=args[1])return 1;
                    release.Install(null).GetAwaiter().GetResult();
                    return 0;
                case "--backup":
                    int op=int.Parse(args[1]);
                    if(op<0||op>3)return 1;
                    Backup(op);return 0;
                case "--shortcut":return FiveShift.SetDisabled(args[1]=="1")?0:1;
                case "--select":return Keyboards.Select()?0:1;
                case "--keyboards":
                    if(!Keyboards.Active() && !Keyboards.Select())return 1;
                    var list=Keyboards.Others();
                    foreach(var other in list) {
                        if(MessageBox.Show(other.Name+"\n\n"+T("Remove this keyboard from your input menu? The language and app stay installed. You can add it back in Windows language settings."),
                            T("Remove keyboard"),MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)!=MessageBoxResult.Yes)continue;
                        if(!Keyboards.Change(other))return 1;
                        if(MessageBox.Show(other.Name+"\n"+T("Removed from input menu")+"\n\n"+T("Add back")+"?",T("Other Pinyin keyboards"),MessageBoxButton.YesNo,MessageBoxImage.Information,MessageBoxResult.No)==MessageBoxResult.Yes &&
                            !Keyboards.Change(other))return 1;
                    }
                    if(list.Count==0)System.Diagnostics.Process.Start("ms-settings:regionlanguage");
                    return 0;
                case "--test":return T("Backup").Length>0 && Release.Current.Length>0?0:1;
                }
            }catch(Exception e){Console.Error.WriteLine(Lang.Error(e));}
            return 1;
        }
    }
}
