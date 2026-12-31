using System;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace Rustype {
    // Setup loads this assembly into memory before removing the installed files.
    // Keep all UI in the requesting user's process, outside the elevation step.
    public static class Removal {
        public static bool Confirm() {
            return new RemovalWindow(false, null).ShowDialog()==true;
        }
        public static void Complete() {
            new RemovalWindow(true, ExplorerRestart.Run).ShowDialog();
        }
    }

    sealed class RemovalWindow : Ui {
        readonly Func<bool> restart;
        readonly Button finish;
        bool busy;

        internal RemovalWindow(bool removed, Func<bool> restart) : base("Uninstall Rustype",512,320) {
            this.restart=restart;
            var prefs=new Preferences(false);
            Colors(prefs.Theme==0?IsDark():prefs.Theme==2,prefs.Accent);
            ResizeMode=ResizeMode.NoResize;
            SizeToContent=SizeToContent.Height;

            var heading=Text(removed?"Rustype has been removed":"Remove Rustype from Windows?",21,TextInk,Bold);
            var content=Stack(false,Stack(true,Logo(36),Space(heading,13,0,0,0)));
            content.Children.Add(Space(Text(removed?"Your preferences and learned words are still on this PC.":
                "Finish typing before you continue. Your preferences and learned words will be kept.",14,Muted,Normal),0,14,0,0));
            var actions=Stack(true);
            actions.HorizontalAlignment=HorizontalAlignment.Right;
            finish=Command(removed?"Finish":"Cancel",Close,removed);
            finish.MinWidth=100;
            finish.IsDefault=true;
            finish.IsCancel=true;
            if(removed) {
                var title=Text("If suggestions are missing",14,TextInk,Bold);
                var detail=Text("Restarting Windows Explorer may bring back your keyboard suggestions. The taskbar will briefly disappear. Folder windows may close and file transfers may be interrupted.",14,Muted,Normal);
                var card=Box(Stack(false,title,Space(detail,0,6,0,0)),Panel,10,16,14,Line);
                content.Children.Add(Space(card,0,20,0,0));
                var refresh=Command("Restart Explorer",()=>RefreshExplorer(actions,title,detail),false);
                actions.Children.Add(Space(refresh,0,0,10,0));
                actions.Children.Add(finish);
            } else {
                actions.Children.Add(Space(finish,0,0,10,0));
                actions.Children.Add(Command("Uninstall",()=>DialogResult=true,true));
            }
            content.Children.Add(Space(actions,0,24,0,0));
            ScreenContent(Space(content,26,24,26,24));
            ContentRendered+=(s,e)=>finish.Focus();
            Closing+=(s,e)=>{if(busy)e.Cancel=true;};
        }

        async void RefreshExplorer(StackPanel actions,TextBlock title,TextBlock detail) {
            if(busy)return;
            busy=true;
            actions.IsEnabled=false;
            title.Text=T("Restarting Windows Explorer…");
            bool ok;
            try {ok=await Task.Run(restart);}
            catch(Exception) {ok=false;}
            busy=false;
            if(ok){Close();return;}
            // Removal has already succeeded. Do not loop or repeat a partial restart.
            title.Text=T("Windows Explorer could not restart");
            detail.Text=T("Save your work and sign out of Windows, then sign back in. If the taskbar is missing, press Ctrl + Shift + Esc and run explorer.exe from Task Manager.");
            actions.Children.RemoveAt(0);
            actions.IsEnabled=true;
            finish.Focus();
        }
    }
}
