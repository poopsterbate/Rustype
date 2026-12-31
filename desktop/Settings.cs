using System;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Automation;
using System.ComponentModel;
using System.Threading.Tasks;

namespace Rustype {
    class Settings : Ui {
        // One settings editor per interactive Windows session.
        System.Threading.EventWaitHandle bringForward,showUpdates;
        System.Threading.RegisteredWaitHandle bringWait,updateWait;
        internal static Settings Open(Preferences prefs,Release release,string startPage,Settings existing=null) {
            string name=@"Local\Rustype.Settings."+System.Security.Principal.WindowsIdentity.GetCurrent().User.Value;
            bool primary;
            var updates=new System.Threading.EventWaitHandle(false,System.Threading.EventResetMode.AutoReset,name+".Updates");
            var front=new System.Threading.EventWaitHandle(false,System.Threading.EventResetMode.AutoReset,name,out primary);
            if(!primary) {
                (startPage=="--updates"?updates:front).Set();
                front.Dispose();updates.Dispose();
                return null;
            }
            var ui=existing??new Settings(prefs,release,startPage);
            if(existing!=null)ui.InitializeSettings(prefs,release,startPage);
            ui.bringForward=front;ui.showUpdates=updates;
            ui.bringWait=ui.Listen(front,false);
            ui.updateWait=ui.Listen(updates,true);
            ui.Closed+=(s,e)=>ui.ReleaseWindow();
            return ui;
        }
        System.Threading.RegisteredWaitHandle Listen(System.Threading.EventWaitHandle signal,bool updates) {
            return System.Threading.ThreadPool.RegisterWaitForSingleObject(signal,(state,timeout)=>{
                Dispatcher.BeginInvoke(new Action(()=>{
                    if(bringForward==null)return;
                    if(updates && !busy && !quick && page!=2) {
                        page=2;
                        if(picking)SetPicking(false);else Draw();
                    }
                    if(WindowState==WindowState.Minimized)WindowState=WindowState.Normal;
                    Activate();
                }));
            },null,System.Threading.Timeout.Infinite,false);
        }
        void ReleaseWindow() {
            if(bringForward==null)return;
            bringWait.Unregister(null);updateWait.Unregister(null);
            bringForward.Dispose();showUpdates.Dispose();bringForward=null;
        }
        Preferences prefs;
        int page;
        readonly string[] pages = { "Appearance", "Typing", "Updates", "About", "Backup" };
        readonly string[] icons = { "\uE790", "\uE765", "\uE895", "\uE946", "\uE74E" };
        readonly int[] accents = { -1, 0x1476D4, 0x008577, 0x7354C7, 0xBF3678, 0xC85525 };
        readonly string[] swatches = { "Windows", "Blue", "Teal", "Violet", "Rose", "Orange" };
        Release available;
        bool busy;
        enum UpdateState { Ready, Checking, Available, Current, Downloading, Complete, Canceled, Failed, Saved, Invalid }
        UpdateState state;
        string error, updated;
        int percent;
        DockPanel sidebar;
        StackPanel nav;
        ScrollViewer viewport;
        int lastPage=-1, language;
        bool? sample;
        Button check;
        TextBox source;
        Border statusCard;
        StackPanel updateOptions;
        TextBlock progressText, statusTitle, statusDetail;
        ScaleTransform meter;
        bool quick, reopened;
        int setupStep;
        bool picking;
        System.Collections.Generic.List<Keyboards.Choice> keyboards;
        TextBox practice;
        bool selected;
        protected const int SetupWidth=550, SetupHeight=594;
        protected Settings(string name,int width,int height) : base(name,width,height) {}
        public Settings(Preferences p, Release release, string startPage = null) : this("Rustype Settings",796,695) {
            InitializeSettings(p,release,startPage);
        }
        void InitializeSettings(Preferences p,Release release,string startPage) {
            prefs = p;
            PreviewKeyDown+=CaptureKey;
            Deactivated+=(s,e)=>{ if(picking) SetPicking(false); };
            quick = p.FirstRun && release==null && startPage==null;
            if (startPage=="--updates") page=2;
            if (quick) SizeForSetup();
            else if(IsVisible)SizeForSettings();
            else {MinWidth = 748; MinHeight = 560;}
            if(IsVisible)WatchTheme();
            else SourceInitialized += (sender,e) => WatchTheme();
            if (release != null) {
                available = release; page = 2;
                state=UpdateState.Available;
            }
            Draw();
        }
        void WatchTheme() {
            var source=System.Windows.Interop.HwndSource.FromHwnd(new System.Windows.Interop.WindowInteropHelper(this).Handle);
            source.AddHook(ThemeChanged);
        }
        protected async void BeginTyping() {
            // Activation can be delivered by TSF after the next message pump.
            // Never take the language back if the user switches while testing.
            if(!quick || setupStep!=0)return;
            if(practice!=null)practice.Focus();
            if(!selected) {
                for(int i=0;i<6;i++){
                    await Task.Delay(90);
                    if(!IsVisible || !quick || setupStep!=0 || selected)return;
                    if(Keyboards.Active()){selected=true;Draw();practice.Focus();return;}
                }
            }
        }
        IntPtr ThemeChanged(IntPtr hwnd,int msg,IntPtr wp,IntPtr lp,ref bool handled) {
            if (((msg==0x1a || msg==0x31a) && prefs.Theme==0 && IsDark()!=Dark) || (msg==0x320 && prefs.Accent<0))
                Dispatcher.BeginInvoke(new Action(Draw));
            return IntPtr.Zero;
        }
        void SizeForSetup() {
            Title = "Rustype · Quick setup";
            MinWidth=0; MinHeight=0; Width=SetupWidth; Height=SetupHeight;
            ResizeMode=ResizeMode.CanMinimize;
            selected=Keyboards.Active();
            keyboards=Keyboards.Others();
        }
        FrameworkElement ThemePicker() {
            return Choices("Theme",new[]{"System","Light","Dark"},prefs.Theme,i=>prefs.Theme=i);
        }
        FrameworkElement ScriptPicker() {
            return Choices("Chinese output",new[]{"简体  Simplified","繁體  Traditional"},prefs.Traditional?1:0,i=>prefs.Traditional=i==1);
        }
        void FinishSetup(bool more) {
            try {prefs.Save();}catch(Exception ex){Prompt("Settings couldn’t be saved",Lang.Error(ex));return;}
            if(!more){ Close();return; }
            picking=false;
            System.Windows.Input.InputMethod.SetIsInputMethodEnabled(this,true);
            quick=false; Title="Rustype Settings";
            practice=null;
            SizeForSettings();
            Draw();
            Reveal(Content as UIElement);
        }
        void SizeForSettings() {
            var area=SystemParameters.WorkArea;
            ResizeMode=ResizeMode.CanResize;
            Width=796; Height=695; MinWidth=748; MinHeight=560;
            Left=area.Left+(area.Width-Width)/2; Top=area.Top+Math.Max(0,(area.Height-Height)/2);
        }
        void SetupPage(int index) {
            picking=false;
            System.Windows.Input.InputMethod.SetIsInputMethodEnabled(this,true);
            setupStep=index;
            Draw();
            Reveal(Content as UIElement);
        }
        int Steps { get {return keyboards!=null && keyboards.Count>0?4:3;} }
        void OtherKeyboards(Panel body) {
            foreach(var item in keyboards) {
                var action=Command(item.Removed?"Add back":"Remove",()=>{
                    Action change=()=>{
                        if(!Keyboards.Change(item)){
                            Prompt("Keyboard unchanged","Select Rustype first, then try again or use Windows language settings.");
                            return;
                        }
                        Draw();
                    };
                    if(item.Removed)change();
                    else Prompt("Remove keyboard",item.Name+"\n\n"+T("Remove this keyboard from your input menu? The language and app stay installed. You can add it back in Windows language settings."),change);
                },false);
                body.Children.Add(Row(item.Name,item.Removed?"Removed from input menu":null,action));
            }
            body.Children.Add(Space(Text("Keep any keyboards you still use. You can add them back in Windows language settings.",13,Muted,Normal),2,8,2,0));
        }
        void QuickSetup() {
            var headings=new[]{"Welcome to Rustype","Typing","Translations","Other Pinyin keyboards"};
            var hints=new[]{selected?"Rustype is active. Try typing below.":"Press Win + Space and choose Rustype 全拼.",
                (HasPack?"Space ends the word and returns to Pinyin.":"Space ends automatic English and returns to Pinyin."),
                "Look up words offline before pressing Space.","Want to use only Rustype? Removing other keyboards is optional."};
            var badge=Box(Text((setupStep+1)+" / "+Steps,13,Primary,Bold),Pale,6,10,5);
            badge.VerticalAlignment=VerticalAlignment.Center;
            var heading=Stack(false,Text(headings[setupStep],22,TextInk,Bold),Space(Text(hints[setupStep],13,Muted,Normal),0,3,0,0));
            var header=Pair(Space(heading,14,0,8,0),badge);
            var logo=Logo(44);DockPanel.SetDock(logo,Dock.Left);header.Children.Insert(0,logo);
            var body=Stack(false,Space(header,0,0,0,21));
            if(setupStep==0) {
                body.Children.Add(Row("Language",null,Languages(Draw)));
                body.Children.Add(Row("Theme",null,ThemePicker()));
                body.Children.Add(AccentRow());
                body.Children.Add(Row("Chinese output",null,ScriptPicker()));
                var value=practice==null?"":practice.Text;
                practice=new TextBox {Text=value,FontSize=16,FontFamily=Chinese,Background=Panel,Foreground=TextInk,CaretBrush=TextInk,
                    BorderThickness=new Thickness(0),VerticalContentAlignment=VerticalAlignment.Center,MaxLength=120,MinHeight=28};
                const string tip="Try nihao + Space → 你好";
                AutomationProperties.SetName(practice,T(tip));
                var field=Box(practice,Panel,8,11,5,Primary);field.Width=242;
                body.Children.Add(Space(Pair(Text(tip,13,Muted,Normal),field),2,4,2,0));
            } else if(setupStep==1) Typing(body);
            else if(setupStep==2) Translations(body);
            else OtherKeyboards(body);
            var buttons=Stack(true);
            if(setupStep>0) buttons.Children.Add(Space(Command("Back",()=>SetupPage(setupStep-1),false),0,0,9,0));
            if(setupStep+1<Steps) buttons.Children.Add(Command("Next",()=>SetupPage(setupStep+1),true));
            else buttons.Children.Add(Command("Done",()=>FinishSetup(reopened),true));
            var settings=ButtonOf(Text("More settings",13,Primary,Bold),"More settings",()=>FinishSetup(true),Brushes.Transparent,2,6);
            settings.HorizontalAlignment=HorizontalAlignment.Left;
            var footer=Space(Pair(settings,buttons),0,9,0,0);
            var layout=new DockPanel();
            DockPanel.SetDock(footer,Dock.Bottom);layout.Children.Add(footer);
            layout.Children.Add(new ScrollViewer{Content=body,VerticalScrollBarVisibility=ScrollBarVisibility.Auto});
            ScreenContent(Box(layout,Bg,0,24,24));
        }
        void BuildShell() {
            language=Lang.Mode;
            var root = new DockPanel { Background = Bg };
            sidebar = new DockPanel { Width = 174, Background = Side, LastChildFill = true };
            var brand = Space(Stack(true, Logo(38), Space(Stack(false,Text("Rustype",18,TextInk,Bold),
                Text("Full Pinyin",12,Muted,Normal)),12,0,0,0)),20,26,8,31);
            DockPanel.SetDock(brand,Dock.Top); sidebar.Children.Add(brand);
            var info = Space(Stack(false,Text("Win + Space",13,TextInk,Bold),
                Space(Text("Switch keyboards",12,Muted,Normal),0,2,0,15),
                Text("Rustype  " + Release.Current,12,Muted,Normal)),22,0,0,23);
            DockPanel.SetDock(info,Dock.Bottom); sidebar.Children.Add(info);
            nav = new StackPanel();
            for (int i=0;i<pages.Length;i++) {
                int index = i;
                var btn = ButtonOf(null,pages[i], () => {
                    if (page==index || busy)return;
                    page=index;
                    if(picking)SetPicking(false);else Draw();
                },Brushes.Transparent,0,11);
                btn.HorizontalContentAlignment = HorizontalAlignment.Left;
                nav.Children.Add(Space(btn,12,0,12,4));
                Highlight(i);
            }
            sidebar.Children.Add(nav); DockPanel.SetDock(sidebar,Dock.Left); root.Children.Add(sidebar);
            viewport=new ScrollViewer { VerticalScrollBarVisibility=ScrollBarVisibility.Auto,
                HorizontalScrollBarVisibility=ScrollBarVisibility.Disabled };
            root.Children.Add(viewport);ScreenContent(root);
        }
        void Highlight(int i) {
            bool on=page==i;
            var btn=(Button)nav.Children[i];
            btn.Background=on?Pale:Brushes.Transparent;
            var mark=Box(null,on?Primary:Brushes.Transparent,2,0,0); mark.Width=3;mark.Height=18;
            btn.Content=Stack(true,mark,Space(Glyph(icons[i],16,on?Primary:Muted),12,0,12,0),
                Text(pages[i],14,TextInk,on?Bold:Normal));
        }
        void Draw() {
            Title=T(quick?"Rustype · Quick setup":"Rustype Settings");
            Colors(sample ?? (prefs.Theme == 0 ? IsDark() : prefs.Theme == 2),prefs.Accent);
            if (quick) {sidebar=null;QuickSetup();return;}
            bool changed=lastPage!=page;
            if(sidebar==null || sidebar.Background!=Side || Lang.Mode!=language)BuildShell();
            else if(changed) { Highlight(lastPage);Highlight(page); }
            lastPage=page;
            // References to a previous control keep its entire visual tree alive.
            source=null;check=null;statusCard=null;updateOptions=null;progressText=null;meter=null;
            statusTitle=null;statusDetail=null;
            var body = new StackPanel { MaxWidth=780 };
            body.Children.Add(Space(Text(pages[page],27,TextInk,Bold),0,0,0,20));
            if (page == 0) Appearance(body);
            if (page == 1) Typing(body);
            if (page == 2) Updates(body);
            if (page == 3) About(body);
            if (page == 4) Backup(body);
            if (page < 2) {
                var reset = ButtonOf(Text("Restore defaults",13,Primary,Bold),"Restore appearance and typing defaults",()=> {
                    Prompt("Restore defaults","Reset appearance and typing preferences? Your learned words and update settings will stay in place.",
                        ()=>{prefs.Reset();Save();});
                },Brushes.Transparent,5,6);
                var hint=page==1?"Only completed Chinese selections are learned. Your history stays on this PC."
                    :"Changes apply to your next word.";
                body.Children.Add(Space(Pair(Space(Text(hint,12,Muted,Normal),0,0,8,0),reset),0,9,0,0));
            }
            viewport.Content=Space(body,30,22,30,12);
            if(changed){ viewport.ScrollToTop();Reveal(body); }
        }
        void Save() {
            if(quick){Draw();return;}
            try { prefs.Save(); } catch(Exception ex) {
                Prompt("Settings couldn’t be saved",Lang.Error(ex));return;
            }
            Draw();
        }
        Border Row(string title, string desc, FrameworkElement right) {
            var labels = Stack(false,Text(title,14,TextInk,Bold));
            labels.VerticalAlignment = VerticalAlignment.Center;
            if (desc != null) labels.Children.Add(Space(Text(desc,12.5,Muted,Normal),0,4,0,0));
            right.VerticalAlignment = VerticalAlignment.Center;
            bool typing = quick ? setupStep>0 : page==1;
            var row = Box(Pair(Space(labels,0,0,12,0),right),Panel,9,16,typing?8:13,Line);
            row.MinHeight = typing?58:68;
            return Space(row,0,0,0,typing?6:8);
        }
        FrameworkElement Choices(string title, string[] options, int selected, Action<int> change) {
            var list = new StackPanel { Orientation = Orientation.Horizontal };
            for (int i=0;i<options.Length;i++) {
                bool active = i==selected; int index=i;
                var btn = ButtonOf(Text(options[i],13,active?Primary:TextInk,active?Bold:Normal),
                    T(title)+" "+T(options[i])+(active?" ✓":""),()=>{change(index);Save();},active?Panel:Brushes.Transparent,11,5,
                    active ? Line : Brushes.Transparent);
                list.Children.Add(btn);
            }
            return Box(list,Side,8,3,3);
        }
        Button Switch(string title, bool on, Action toggle) {
            var knob = Box(null,on ? OnPrimary : Muted,8,0,0);
            knob.Width=14; knob.Height=14; knob.HorizontalAlignment=on?HorizontalAlignment.Right:HorizontalAlignment.Left;
            var track = Box(knob,on ? Primary : Side,11,4,3,on ? Primary : Muted); track.Width=44;
            var b = ButtonOf(Stack(true,Space(Text(on?"On":"Off",13,Muted,Normal),0,0,9,0),track),
                T(title)+" "+T(on?"On":"Off"),toggle,Brushes.Transparent,0,5);
            return b;
        }
        FrameworkElement Step(string name,string value,Action less,Action more,bool canLess,bool canMore) {
            var down = ButtonOf(Glyph("\uE738",12,TextInk),"Decrease "+name,less,Side,10,10);
            var up = ButtonOf(Glyph("\uE710",12,TextInk),"Increase "+name,more,Side,10,10);
            down.IsEnabled=canLess; up.IsEnabled=canMore;
            var readout = Text(value,14,TextInk,Bold); readout.Width=86;readout.TextAlignment=TextAlignment.Center;
            return Stack(true,down,readout,up);
        }
        void Appearance(Panel body) {
            body.Children.Add(Row("Language",null,Languages(Draw)));
            var preview = Preview(prefs.Theme == 0 ? Dark : prefs.Theme == 2,prefs.Accent,prefs.Scale,prefs.Spacing);
            body.Children.Add(Space(preview,0,0,0,18));
            body.Children.Add(Row("Theme",null,ThemePicker()));
            body.Children.Add(AccentRow());
            body.Children.Add(Row("Candidate size","Relative to the Windows font",Step("size",prefs.Scale+"%",
                ()=>{prefs.Scale=Math.Max(80,prefs.Scale-10);Save();},()=>{prefs.Scale=Math.Min(180,prefs.Scale+10);Save();},
                prefs.Scale>80,prefs.Scale<180)));
            body.Children.Add(Row("Character spacing",null,Choices("Spacing",new[]{"Compact","Regular","Wide"},prefs.Spacing,i=>prefs.Spacing=i)));
        }
        Border AccentRow() {
            var dots = new StackPanel { Orientation = Orientation.Horizontal };
            for (int i=0;i<accents.Length;i++) {
                int index=i; bool active = prefs.Accent==accents[i];
                System.Windows.Controls.Primitives.UniformGrid windows=null;
                if(i==0){
                    windows=new System.Windows.Controls.Primitives.UniformGrid { Rows=2,Columns=2 };
                    for(int tile=0;tile<4;tile++) windows.Children.Add(Space(Box(null,TextInk,0,0,0),0,0,1,1));
                }
                var dot = Box(windows,i==0 ? Side : Tint(accents[i]),15,6,6);
                dot.Width=dot.Height=26;
                var ring=Box(dot,Panel,18,2,2,active?Primary:Brushes.Transparent);
                ring.BorderThickness = new Thickness(2);
                var button=ButtonOf(ring,T(swatches[i])+(active?" ✓":""),()=>{prefs.Accent=accents[index]; Save();},Brushes.Transparent,2,0);
                button.ToolTip = T(i==0 ? "Use Windows accent" : swatches[i]); dots.Children.Add(button);
            }
            var color = Array.IndexOf(accents,prefs.Accent);
            var pick=ButtonOf(Text("RGB",13,TextInk,Bold),"Custom color",()=>{
                var chooser=new ColorPicker(prefs.Accent<0?SystemAccent():prefs.Accent,Dark){Owner=this};
                if(chooser.ShowDialog()==true){prefs.Accent=chooser.Value;Save();}
            },Side,10,6,color<0?Tint(prefs.Accent):Line);
            pick.ToolTip=T("Custom color");dots.Children.Add(Space(pick,6,0,0,0));
            return Row("Accent color",color>=0 ? swatches[color] : "#"+prefs.Accent.ToString("X6"),dots);
        }
        Border Preview(bool dark,int accent,int scale,int spacing) {
            Brush accentInk = Tint(accent < 0 ? SystemAccent() : accent);
            var color = ((SolidColorBrush)accentInk).Color;
            var highlight = new SolidColorBrush(Color.FromArgb(50,color.R,color.G,color.B));
            var fg = Ink(dark ? "F5F5F5" : "191919");
            var sub = Ink(dark ? "BAC1C8" : "666E79");
            var plate = Ink(dark ? "292929" : "FAFAFA");
            var caret = Box(null,accentInk,0,0,0); caret.Width=2; caret.Height=18;
            var heading=Pair(Stack(true,Text("ni'hao",16,fg,Normal),Space(caret,3,0,0,0)),
                Stack(true,Glyph("\uE76B",12,sub),Space(Text("1 / 6",14,sub,Normal),13,0,13,0),Glyph("\uE76C",12,sub)));
            var line=Box(null,Ink(dark?"424242":"E3E3E3"),0,0,0);line.Height=1;
            var list = new StackPanel { Orientation = Orientation.Horizontal };
            int i=0;
            foreach (string word in new[]{"你好",prefs.Traditional?"擬好":"拟好","你","好","尼"}) {
                var slot=Stack(true);
                var bar=Box(null,i==0?accentInk:Brushes.Transparent,2,0,0); bar.Width=3;bar.Height=20;
                slot.Children.Add(bar);
                slot.Children.Add(Space(Text((i+1).ToString(),14,i==0?accentInk:sub,Normal),5,0,7,0));
                var chars = Stack(true);
                for (int j=0;j<word.Length;j++) {
                    var ch=Text(word[j].ToString(),16,fg,Normal); ch.FontFamily=Chinese;
                    chars.Children.Add(Space(ch,j>0?spacing*1.5:0,0,0,0));
                }
                slot.Children.Add(chars);
                var option = Box(slot,i==0?highlight:Brushes.Transparent,6,0,7); option.Width=68+spacing*4;
                list.Children.Add(option); i++;
            }
            var card=Box(Stack(false,Space(heading,6,4,6,9),Space(line,5,0,5,5),list),plate,9,6,6,Line);
            var holder=new Viewbox { Stretch=Stretch.Uniform, Child=card };
            holder.Height=85*scale/100.0;
            var area=Box(holder,Side,12,14,6,Line);area.Height=112;
            return area;
        }
        void SetPicking(bool capture) {
            picking=capture;
            System.Windows.Input.InputMethod.SetIsInputMethodEnabled(this,!capture);
            Draw();
            if(capture)System.Windows.Input.Keyboard.Focus(this);
        }
        void CaptureKey(object sender,System.Windows.Input.KeyEventArgs e) {
            if(!picking)return;
            e.Handled=true;
            if(e.IsRepeat)return;
            var k=e.Key;
            if(k==System.Windows.Input.Key.System)k=e.SystemKey;
            if(k==System.Windows.Input.Key.ImeProcessed)k=e.ImeProcessedKey;
            int code=System.Windows.Input.KeyInterop.VirtualKeyFromKey(k);
            if(code==160 || code==161)code=16;
            if(code==162 || code==163)code=17;
            if(code==164 || code==165)code=18;
            if(code<8 || code>254 || code==229)return;
            prefs.SwitchKey=code;
            picking=false; System.Windows.Input.InputMethod.SetIsInputMethodEnabled(this,true);
            Save();
        }
        static string KeyName(int code) {
            switch(code) {
                case 16:return "Shift"; case 17:return "Ctrl"; case 18:return "Alt"; case 20:return "Caps Lock";
                case 32:return "Space"; case 13:return "Enter"; case 27:return "Esc";
            }
            var key=System.Windows.Input.KeyInterop.KeyFromVirtualKey(code);
            return new System.Windows.Input.KeyConverter().ConvertToInvariantString(key) ?? key.ToString();
        }
        bool HasPack { get {return Lang.PackIds.IndexOf(prefs.Pack)>0;} }
        FrameworkElement PackPicker() {
            int current=Math.Max(0,Lang.PackIds.IndexOf(prefs.Pack));
            if(Lang.PackIds.Count<=3)
                return Choices("Second language",Lang.PackNames.ToArray(),current,i=>prefs.Pack=Lang.PackIds[i]);
            var picker=Command(Lang.PackNames[current]+"  ▾",()=>{},false);
            picker.Click+=(s,e)=>{
                var menu=new ContextMenu{PlacementTarget=picker};
                for(int i=0;i<Lang.PackNames.Count;i++){
                    int index=i;
                    var item=new MenuItem{Header=T(Lang.PackNames[i]),IsChecked=current==i};
                    item.Click+=(sender,args)=>{prefs.Pack=Lang.PackIds[index];Save();};
                    menu.Items.Add(item);
                }
                menu.IsOpen=true;
            };
            return picker;
        }
        void Typing(Panel body) {
            if(!quick)body.Children.Add(Row("Second language","Suggestions and offline meanings.",PackPicker()));
            if(!quick)body.Children.Add(Row("Chinese output","Full Pinyin",ScriptPicker()));
            var keyButton=Command(picking?"Press a key…":KeyName(prefs.SwitchKey),()=>SetPicking(true),picking);
            keyButton.ToolTip=T("Change key");
            var reset=ButtonOf(Text(picking?"Cancel":"Reset",13,Primary,Bold),"Reset",()=>{
                if(picking){SetPicking(false);return;}
                prefs.SwitchKey=16; Save();
            },Brushes.Transparent,7,7);
            body.Children.Add(Row((HasPack?"Switch typing language":"Switch Chinese / English"),"Tap once to switch. Tap again to return.", Stack(true,keyButton,Space(reset,5,0,0,0))));
            if(!quick) {
                body.Children.Add(Row("Show language on switch",(HasPack?"Show the language above the cursor.":"Briefly show 中文 or English above the cursor."),
                    Switch("Show language on switch",prefs.SwitchPopup,()=>{prefs.SwitchPopup=!prefs.SwitchPopup;Save();})));
                body.Children.Add(Row((HasPack?"Show extra language button":"Show extra 中 / 英 button"),"Left-click to switch. Right-click for Settings.",
                    Switch((HasPack?"Show extra language button":"Show extra 中 / 英 button"),prefs.ModeButton,()=>{prefs.ModeButton=!prefs.ModeButton;Save();})));
                const string shortcut="Disable five-Shift shortcut";
                bool? disabled=FiveShift.Disabled();
                FrameworkElement shortcutControl;
                if(disabled.HasValue) {
                    shortcutControl=Switch(shortcut,disabled.Value,()=>{
                        bool ok=FiveShift.SetDisabled(!disabled.Value);
                        Draw();
                        if(!ok)Prompt(shortcut,"Windows couldn’t change the Sticky Keys shortcut.");
                    });
                }else shortcutControl=Text("Unavailable",13,Muted,Normal);
                body.Children.Add(Row(shortcut,"Stops the Windows Sticky Keys prompt in all apps.",shortcutControl));
            }
            body.Children.Add(Row((HasPack?"Automatic switching":"Automatic English"),(HasPack?"Switch only for a recognized word.":"Switch only for a recognized English word."),
                Switch((HasPack?"Automatic switching":"Automatic English"),prefs.English,()=>{prefs.English=!prefs.English;Save();})));
            if(!quick) {
                var idle=Step("English timeout",prefs.Idle==0?"Off":prefs.Idle+" "+T("sec"),
                    ()=>{prefs.Idle--; Save();},()=>{prefs.Idle++;Save();},prefs.Idle>0,prefs.Idle<60);
                idle.IsEnabled=prefs.English;
                body.Children.Add(Row("Return to Pinyin after a pause",(HasPack?"Keep your text. Space ends the word.":"Keeps your English text. Space ends the word."),idle));
            }
            var complete=Switch((HasPack?"Word suggestions":"English suggestions"),prefs.Completions,()=>{prefs.Completions=!prefs.Completions;Save();});
            body.Children.Add(Row((HasPack?"Word suggestions":"English suggestions"),(HasPack?"Press Tab for completions and spelling fixes.":"Tab accepts a completion, spelling or punctuation fix."),complete));
            int delay=prefs.SuggestionDelayMs;
            var pause=Step((HasPack?"Word suggestion delay":"English suggestion delay"),delay+" "+T("ms"),
                ()=>{prefs.SuggestionDelayMs=Math.Max(0,delay-Preferences.DelayStep);Save();},
                ()=>{prefs.SuggestionDelayMs=Math.Min(Preferences.MaxDelay,delay+Preferences.DelayStep);Save();},
                delay>0,delay<Preferences.MaxDelay);
            body.Children.Add(Row((HasPack?"Word suggestion delay":"English suggestion delay"),"Set to 0 ms for immediate suggestions.",pause));
            body.Children.Add(Row("Emoji suggestions","Show matching emoji alongside words.",
                Switch("Emoji suggestions",prefs.Emoji,()=>{prefs.Emoji=!prefs.Emoji;Save();})));
            if(!quick)Translations(body);
        }
        void Translations(Panel body) {
            int delay=prefs.HoverMs;
            int mode=delay==0?0:prefs.TranslateOnPause?2:1;
            body.Children.Add(Row("Translations",null,Choices("Translations",new[]{"Off","Hover only","On pause"},mode,i=>{
                if(i==0)prefs.HoverMs=0;
                else {prefs.TranslateOnPause=i==2; if(delay==0)prefs.HoverMs=700;}
            })));
            if(mode!=0) {
                var dwell=Step("Translation delay",delay+" "+T("ms"),
                    ()=>{prefs.HoverMs=Math.Max(100,delay-100);Save();},
                    ()=>{prefs.HoverMs=Math.Min(2000,delay+100);Save();},delay>100,delay<2000);
                body.Children.Add(Row("Translation delay",mode==2?"Pause on a word or hover over a suggestion.":"Move the pointer over a suggestion and wait.",dwell));
            }
            if(!quick)return;
            if(mode==0){
                body.Children.Add(Space(Text("You can turn translations back on in Typing.",14,Muted,Normal),2,12,2,0));
                return;
            }
            var sample=Stack(false,Text("nihao",13,Primary,Bold),
                Space(Text("你好    nǐ hǎo    ·    hello / hi",17,TextInk,Bold),0,3,0,14),
                Text(mode==2?"number":"numbe → number",13,Primary,Bold),
                Space(Text(prefs.Traditional?"數字    ·    shù zì":"数字    ·    shù zì",17,TextInk,Bold),0,3,0,0));
            body.Children.Add(Space(Box(sample,Side,10,18,14,Line),0,6,0,0));
            body.Children.Add(Space(Text(mode==2?(HasPack?"Pause on the highlighted word or a complete word to look it up offline.":"Pause on the highlighted word or a complete English word. Only dictionary matches appear."):(HasPack?"Hover over a suggestion to look it up offline.":"Hover over a Chinese or English suggestion. Only dictionary matches appear."),13,Muted,Normal),2,12,2,0));
        }
        const string Repository="https://github.com/poopsterbate/Rustype";
        void OpenProject(bool licenses) {
            var url=Repository+(licenses?"/blob/main/README.md#data-and-licenses--数据与许可":"");
            try {
                using(var browser=System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(url){UseShellExecute=true})){}
            } catch (Exception) { Prompt("Couldn’t open the link",url); }
        }
        void About(Panel body) {
            var brand=Stack(false,Text("Rustype Chinese Pinyin",18,TextInk,Bold),
                Space(Text("Made with Love by V-技术  ·  GPLv3",13,Muted,Normal),0,4,0,0));
            var version=Box(Text("v"+Release.Current,13,Primary,Bold),Pale,6,10,5);
            version.VerticalAlignment=VerticalAlignment.Center;
            var product=Pair(Stack(true,Logo(48),Space(brand,14,0,0,0)),version);
            body.Children.Add(Box(product,Panel,12,18,16,Line));
            body.Children.Add(Space(Text("Privacy policy",18,TextInk,Bold),0,22,0,12));
            var policy=Stack(false);
            Action<string,string> section=(title,copy)=>{
                policy.Children.Add(Text(title,14,TextInk,Bold));
                policy.Children.Add(Space(Text(copy,13,Muted,Normal),0,4,0,0));
            };
            section("Typing and translation","Suggestions and translations run on this device. Rustype skips fields marked as protected. It sends no typing data or usage analytics.");
            policy.Children.Add(new Border { Height=16 });
            section("Local learning","To rank suggestions, Rustype saves confirmed Chinese choices, their Pinyin and usage on this device. Uninstalling keeps this history.");
            policy.Children.Add(Space(Text(@"%LOCALAPPDATA%\Rustype\choices.sqlite3",12,Muted,Normal),0,4,0,16));
            section("Update checks","By default, Rustype checks GitHub every 15 minutes. Download servers can see your IP address. Turn off automatic checks in Updates.");
            policy.Children.Add(Space(Text("Manual checks use the source you set in Updates.",13,Muted,Normal),0,3,0,0));
            body.Children.Add(Box(policy,Panel,12,18,16,Line));
            body.Children.Add(Space(Stack(true,Command("View on GitHub",()=>OpenProject(false),true),
                Space(Command("Licenses",()=>OpenProject(true),false),10,0,0,0),
                Space(Command("Quick setup",()=>{quick=true;reopened=true;SizeForSetup();SetupPage(0);},false),10,0,0,0)),0,18,0,0));
        }
        void Backup(Panel body) {
            foreach (bool words in new[]{true,false}) {
                var buttons=Stack(true,Command("Import",()=>PickBackup(words,true),false),
                    Space(Command("Export",()=>PickBackup(words,false),false),8,0,0,0));
                body.Children.Add(Row(words?"Personal dictionary":"Preferences",
                    words?"Merge learned words and usage counts.":"Appearance, language and typing options.",buttons));
            }
            var note=Stack(false,Text("Keep your backup private",15,TextInk,Bold),
                Space(Text("Files are readable text. Save them in a private folder. Rustype does not upload them.",13,Muted,Normal),0,7,0,0),
                Space(Text("Windows and Mac share the same format. Shortcuts, update settings and system keyboards stay unchanged.",13,Muted,Normal),0,9,0,0));
            body.Children.Add(Space(Box(note,Panel,12,18,16,Line),0,10,0,0));
        }
        void PickBackup(bool words,bool read) {
            string ext=words?"rtwords":"rtprefs";
            Microsoft.Win32.FileDialog dialog=read?(Microsoft.Win32.FileDialog)new Microsoft.Win32.OpenFileDialog():
                new Microsoft.Win32.SaveFileDialog{FileName=words?"Rustype-words":"Rustype-settings",OverwritePrompt=true};
            dialog.DefaultExt="."+ext;
            dialog.Filter=T(words?"Personal dictionary":"Preferences")+" (*."+ext+")|*."+ext;
            if(dialog.ShowDialog(this)!=true)return;
            Action transfer=()=>RunTransfer(dialog.FileName,(words?0:2)+(read?1:0));
            if(read)Prompt("Import",words?"Merge this dictionary? Existing words are kept.":"Replace appearance and typing preferences with this backup?",transfer);
            else transfer();
        }
        async void RunTransfer(string path,int operation) {
            var p=prefs;
            int[] values={p.Theme,p.Accent,p.Scale,p.Spacing,p.Traditional?1:0,p.English?1:0,p.Completions?1:0,p.Emoji?1:0,
                p.SwitchPopup?1:0,p.Idle,p.SuggestionDelayMs,p.HoverMs,p.TranslateOnPause?1:0,Lang.Mode,p.Pack};
            IsEnabled=false;
            try {
                bool ok=await Task.Run(()=>Transfer.Run(path,operation,values));
                if(!ok)throw new InvalidDataException();
                if(operation==3) {
                    var next=new Preferences(false) {
                        Theme=values[0],Accent=values[1],Scale=values[2],Spacing=values[3],Traditional=values[4]!=0,
                        English=values[5]!=0,Completions=values[6]!=0,Emoji=values[7]!=0,SwitchPopup=values[8]!=0,
                        Idle=values[9],SuggestionDelayMs=values[10],HoverMs=values[11],TranslateOnPause=values[12]!=0,Pack=values[14]
                    };
                    next.Save(); Lang.Choose(values[13]); prefs=next; Draw();
                }
                Prompt("Backup",operation%2==1?"Import complete.":"Export complete.");
            } catch(Exception) {Prompt("Backup","Transfer failed. Check the file, folder and installed version, then try again.");}
            finally {IsEnabled=true;}
        }
        void Updates(Panel body) {
            statusCard=Box(null,Panel,12,20,18,Line);
            statusCard.MinHeight=142;
            body.Children.Add(Space(statusCard,0,0,0,16));
            updateOptions=Stack(false);
            body.Children.Add(updateOptions);
            var auto=Switch("Automatic updates",prefs.Automatic,()=>{
                try { prefs.SetAutomatic(!prefs.Automatic);Draw(); }
                catch(Exception ex){Prompt("Settings couldn’t be saved",Lang.Error(ex));}
            });
            updateOptions.Children.Add(Row("Automatic updates","Check every 15 minutes and install signed releases.",auto));
            var container=Stack(false,Text("Manual update source",14,TextInk,Bold),
                Space(Text("Enter a GitHub owner/repository or an HTTPS folder.",13,Muted,Normal),0,4,0,12));
            source = new TextBox { Text=prefs.Source,FontSize=14,Foreground=TextInk,Background=Side,BorderThickness=new Thickness(0),
                CaretBrush=TextInk, VerticalContentAlignment=VerticalAlignment.Center, MaxLength=512 };
            AutomationProperties.SetName(source,T("Manual update source"));
            var save=Command("Save",()=>{
                try {
                    prefs.SetSource(source.Text);
                    available=null; state=UpdateState.Saved;Draw();
                } catch(Exception ex){
                    error=Lang.Error(ex);state=UpdateState.Invalid;available=null;ShowStatus(true);
                }
            },false);
            container.Children.Add(Pair(Space(Box(source,Side,6,9,8,Line),0,0,10,0),save));
            updateOptions.Children.Add(Box(container,Panel,9,16,14,Line));
            source.TextChanged+=(s,e)=>{
                if(check!=null && s==source)check.IsEnabled=CanCheck();
            };
            body.Children.Add(Space(StackNote(),3,18,3,0));
            ShowStatus(false);
        }
        DockPanel StackNote() {
            var row=new DockPanel();
            var shield=Glyph("\uEA18",16,Muted);shield.VerticalAlignment=VerticalAlignment.Top;
            row.Children.Add(Space(shield,0,2,10,0));
            row.Children.Add(Text("Automatic updates use official GitHub releases. Manual installs may ask for Windows permission.",12.5,Muted,Normal));
            return row;
        }
        bool CanCheck() {
            return !busy && (state==UpdateState.Complete || prefs.Source.Length>0 && source.Text.Trim()==prefs.Source);
        }
        void ShowStatus(bool animate) {
            string heading="Rustype Chinese Pinyin";
            string subtitle=prefs.Source.Length==0?"Save a source to enable updates.":"Windows  ·  Stable";
            string icon="\uE895",action="Check for updates";
            Brush ink=Primary;
            bool done=state==UpdateState.Complete;
            switch(state) {
                case UpdateState.Checking: heading="Checking for updates…"; break;
                case UpdateState.Current: heading="You're up to date.";icon="\uE73E";ink=Good;break;
                case UpdateState.Available:
                    heading=String.Format(T("Version {0} is available."),available.Version.ToString(3));
                    icon="\uE896";action="Install update";break;
                case UpdateState.Downloading:
                    heading="Downloading…";icon="\uE896";subtitle="Keep typing while the update downloads.";break;
                case UpdateState.Complete:
                    heading="Update installed";icon="\uE73E";ink=Good;action="Reopen Settings";
                    subtitle="You can leave your apps open.";break;
                case UpdateState.Canceled:
                    heading="Update canceled";action="Retry";break;
                case UpdateState.Invalid:
                case UpdateState.Failed:
                    heading=state==UpdateState.Invalid?"Check the release source":"Update failed";
                    icon="\uE7BA";ink=Warning;subtitle=error;
                    if(state==UpdateState.Failed)action="Retry";break;
                case UpdateState.Saved:
                    heading=prefs.Source.Length>0?"Release source saved.":"No release source configured.";break;
            }
            nav.IsEnabled=!busy && !done;
            updateOptions.IsEnabled=!busy && !done;
            statusTitle=Text(heading,19,TextInk,Bold);
            statusDetail=Text(subtitle,13,Muted,Normal);
            var labels=Stack(false,statusTitle,Space(statusDetail,0,4,0,0));
            var row=new DockPanel();
            row.Children.Add(Space(Emblem(icon,ink),0,0,14,0));row.Children.Add(labels);
            var box=Stack(false,row);
            box.VerticalAlignment=VerticalAlignment.Center;
            check=null;meter=null;progressText=null;
            if(state==UpdateState.Downloading) {
                meter=new ScaleTransform(0,1);
                var fill=Box(null,Primary,2,0,0);fill.RenderTransform=meter;
                var rail=Box(fill,Side,2,0,0);rail.Height=5;rail.VerticalAlignment=VerticalAlignment.Center;
                progressText=Text("",13,Primary,Bold);
                progressText.Width=47;progressText.TextAlignment=TextAlignment.Right;
                var track=Pair(rail,progressText);track.Height=37;
                box.Children.Add(Space(track,0,14,0,0));
                ProgressChanged(percent);
            } else {
                check=Command(action,RunUpdate,true);
                check.IsEnabled=CanCheck();
                string version=done?updated:Release.Current;
                box.Children.Add(Space(Pair(Text(T("Installed version")+"   "+version,13,Muted,Normal),check),0,14,0,0));
            }
            AutomationProperties.SetName(statusCard,T(heading)+" "+T(subtitle));
            statusCard.Child=box;
            if(animate)Reveal(row);
        }
        void ProgressChanged(int value) {
            if(state!=UpdateState.Downloading || meter==null)return;
            percent=value;
            meter.ScaleX=value/100.0;
            progressText.Text=value+"%";
            if(value==100) {
                // Change status once, leaving the progress bar in place.
                statusTitle.Text=T("Verifying and installing…");
                statusDetail.Text=T("Approve the Windows prompt to finish updating.");
                AutomationProperties.SetName(statusCard,T("Verifying and installing…"));
            }
        }
        async void RunUpdate() {
            if(!CanCheck())return;
            if(state==UpdateState.Complete) {
                try {
                    ReleaseWindow();
                    System.Diagnostics.Process.Start(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles),@"Rustype\RustypeSettings.exe"),"--updates");
                    Close();
                } catch(Exception ex){Prompt("Reopen Settings",Lang.Error(ex));}
                return;
            }
            var release=available;
            busy=true;percent=0;
            state=release==null?UpdateState.Checking:UpdateState.Downloading;
            ShowStatus(false);
            try {
                if(release==null) {
                    var next=await Release.Check(prefs.Source);
                    if(next.Version>Release.Installed) {
                        available=next;state=UpdateState.Available;
                    }else state=UpdateState.Current;
                }else {
                    var progress=new Progress<int>(ProgressChanged);
                    await Task.Run(()=>release.Install(progress));
                    updated=release.Version.ToString(3);
                    state=UpdateState.Complete;available=null;
                }
            } catch(Exception ex) {
                var win=ex as Win32Exception;
                if(win!=null && win.NativeErrorCode==1223) state=UpdateState.Canceled;
                else {
                    state=UpdateState.Failed;
                    error=ex is TaskCanceledException?"The update check timed out.":Lang.Error(ex);
                    available=null;
                }
            } finally {busy=false;}
            ShowStatus(true);
        }
        protected override void OnClosing(CancelEventArgs e) {
            if (busy && available!=null) e.Cancel=true;
            base.OnClosing(e);
        }
        [STAThread] static int Main(string[] args) {
            try {
                if (args.Length==2 && args[0]=="--preview") {
                    if(Lang.Resolve("zh-HK")!=3 || Lang.Resolve("zh-TW")!=3 || Lang.Resolve("zh-Hans-SG")!=2 || Lang.Resolve("zh-Hant")!=3 || Lang.Resolve("de-DE")!=1) return 2;
                    Lang.Mode=1;
                    var ui=new Settings(new Preferences(true),null);
                    for(int i=0;i<4;i++) {
                        ui.page=i%3;ui.sample=i==3;
                        ui.Draw();ui.Snapshot(Path.Combine(args[1],"settings-"+i+".png"),780,656);
                    }
                    ui.quick=true; ui.SizeForSetup();
                    for(int step=0;step<3;step++){
                        ui.setupStep=step;ui.Draw();ui.Snapshot(Path.Combine(args[1],"welcome-"+step+".png"),534,555);
                    }
                    for(int i=0;i<2;i++) {
                        ui.sample=i==1;ui.prefs.Theme=i==0?0:2;ui.prefs.Traditional=i==1;
                        Lang.Mode=i==0?2:3;
                        for(int step=0;step<3;step++){
                            ui.setupStep=step;ui.Draw();ui.Snapshot(Path.Combine(args[1],"quick-"+i+(step==0?"":"-"+step)+".png"),534,555);
                        }
                        new ColorPicker(0x1476d4,i==1).Render(Path.Combine(args[1],"rgb-"+i+".png"));
                        ui.quick=false;ui.page=i+1;ui.Draw();ui.Snapshot(Path.Combine(args[1],"localized-"+i+".png"),780,656);ui.quick=true;
                    }
                    return 0;
                }
                var prefs=new Preferences(false);
                if(args.Length==1 && args[0]=="--automatic") {
                    if(!prefs.Automatic)return 0;
                    return Task.Run(()=>Release.Automatic()).GetAwaiter().GetResult();
                }
                var app = new Application();
                string page=args.Length==1 && (args[0]=="--updates" || args[0]=="--settings") ? args[0] : null;
                var window=Open(prefs,null,page);
                return window==null?0:app.Run(window);
            } catch (Exception ex) {
                if (args.Length==2 && args[0]=="--preview") File.WriteAllText(Path.Combine(args[1],"preview-error.txt"),ex.ToString());
                if (args.Length==0) MessageBox.Show(Lang.Error(ex),T("Rustype Settings"),MessageBoxButton.OK,MessageBoxImage.Error);
                return 1;
            }
        }
    }
}
