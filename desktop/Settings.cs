using System;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Automation;
using System.ComponentModel;
using System.Threading.Tasks;

namespace Rustype {
    // One short-lived window for the optional daily check. Never open the
    // settings editor in front of someone who is typing.
    sealed class UpdateNotice : Ui {
        [System.Runtime.InteropServices.DllImport("user32.dll")]
        static extern bool SystemParametersInfoW(uint action,uint param,out uint value,uint flags);
        internal UpdateNotice(Preferences prefs,Release release) : base("Rustype",380,136) {
            Colors(prefs.Theme==0?IsDark():prefs.Theme==2,prefs.Accent);
            ShowInTaskbar=false;ShowActivated=false;Topmost=true;
            WindowStyle=WindowStyle.None;ResizeMode=ResizeMode.NoResize;
            WindowStartupLocation=WindowStartupLocation.Manual;
            var area=SystemParameters.WorkArea;
            Left=Math.Max(area.Left,area.Right-Width-16);
            Top=Math.Max(area.Top,area.Bottom-Height-16);
            var dismiss=ButtonOf(Glyph("\uE711",12,Muted),"Close",Close,Brushes.Transparent,8,8);
            dismiss.IsCancel=true;
            var label=String.Format(T("Version {0} is available."),release.Version.ToString(3));
            var header=Pair(Stack(true,Logo(30),Space(Text("Rustype",16,TextInk,Bold),11,0,0,0)),dismiss);
            var open=ButtonOf(Stack(true,Text("Updates",13,OnPrimary,Bold),Space(Glyph("\uE72A",13,OnPrimary),10,0,0,0)),
                "Updates",()=>{
                    var settings=Settings.Open(prefs,release,"--updates");
                    if(settings!=null) {
                        Application.Current.MainWindow=settings;
                        settings.Show();
                    }
                    Close();
                },Primary,14,9);
            var row=Pair(Space(Text(label,14,TextInk,Normal),0,0,12,0),open);
            Content=Box(Stack(false,header,Space(row,0,19,0,0)),Panel,8,20,20,Line);
            uint seconds;
            if(!SystemParametersInfoW(0x2016,0,out seconds,0))seconds=12; // SPI_GETMESSAGEDURATION
            var timer=new System.Windows.Threading.DispatcherTimer {
                Interval=TimeSpan.FromSeconds(Math.Max(12,Math.Min(3600,seconds)))
            };
            timer.Tick+=(s,e)=>{timer.Stop();Close();};
            Loaded+=(s,e)=>{if(!IsMouseOver)timer.Start();};
            MouseEnter+=(s,e)=>timer.Stop();
            MouseLeave+=(s,e)=>{if(!IsKeyboardFocusWithin)timer.Start();};
            GotKeyboardFocus+=(s,e)=>timer.Stop();
            Deactivated+=(s,e)=>{if(!IsMouseOver)timer.Start();};
            Closed+=(s,e)=>timer.Stop();
        }
    }

    sealed class Settings : Ui {
        // The notification is independent. All entry points into the actual
        // settings editor share one window per interactive Windows session.
        System.Threading.EventWaitHandle bringForward,showUpdates;
        System.Threading.RegisteredWaitHandle bringWait,updateWait;
        internal static Settings Open(Preferences prefs,Release release,string startPage) {
            string name=@"Local\Rustype.Settings."+System.Security.Principal.WindowsIdentity.GetCurrent().User.Value;
            bool primary;
            var updates=new System.Threading.EventWaitHandle(false,System.Threading.EventResetMode.AutoReset,name+".Updates");
            var front=new System.Threading.EventWaitHandle(false,System.Threading.EventResetMode.AutoReset,name,out primary);
            if(!primary) {
                (startPage=="--updates"?updates:front).Set();
                front.Dispose();updates.Dispose();
                return null;
            }
            var ui=new Settings(prefs,release,startPage);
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
        readonly Preferences prefs;
        int page;
        readonly string[] pages = { "Appearance", "Typing", "Updates" };
        readonly string[] icons = { "\uE790", "\uE765", "\uE895" };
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
        bool quick;
        bool picking;
        public Settings(Preferences p, Release release, string startPage = null) : base("Rustype Settings", 796, 695) {
            prefs = p;
            PreviewKeyDown+=CaptureKey;
            Deactivated+=(s,e)=>{ if(picking) SetPicking(false); };
            quick = p.FirstRun && release==null && startPage==null;
            if (startPage=="--updates") page=2;
            if (quick) SizeForSetup();
            else {MinWidth = 748; MinHeight = 560;}
            SourceInitialized += (sender,e) => {
                var source = System.Windows.Interop.HwndSource.FromHwnd(new System.Windows.Interop.WindowInteropHelper(this).Handle);
                source.AddHook(ThemeChanged);
            };
            if (release != null) {
                available = release; page = 2;
                state=UpdateState.Available;
            }
            Draw();
        }
        IntPtr ThemeChanged(IntPtr hwnd,int msg,IntPtr wp,IntPtr lp,ref bool handled) {
            if (((msg==0x1a || msg==0x31a) && prefs.Theme==0 && IsDark()!=Dark) || (msg==0x320 && prefs.Accent<0))
                Dispatcher.BeginInvoke(new Action(Draw));
            return IntPtr.Zero;
        }
        void SizeForSetup() {
            Title = "Rustype · Quick setup";
            MinWidth=0; MinHeight=0; Width=530; Height=566;
            ResizeMode=ResizeMode.CanMinimize;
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
            quick=false; Title="Rustype Settings";
            var area=SystemParameters.WorkArea;
            ResizeMode=ResizeMode.CanResize;
            Width=796; Height=695; MinWidth=748; MinHeight=560;
            Left=area.Left+(area.Width-Width)/2; Top=area.Top+Math.Max(0,(area.Height-Height)/2);
            Draw();
            Reveal(Content as UIElement);
        }
        void QuickSetup() {
            var header = Stack(true,Logo(44),Space(Stack(false,Text("Welcome to Rustype",22,TextInk,Bold),
                Text("Press Win + Space and choose Rustype 全拼.",13,Muted,Normal)),14,0,0,0));
            var buttons=Stack(true,Command("More settings",()=>FinishSetup(true),false),
                Space(Command("Done",()=>FinishSetup(false),true),10,0,0,0));
            buttons.HorizontalAlignment=HorizontalAlignment.Right;
            var body=Stack(false,Space(header,0,0,0,23),
                Row("Language",null,Languages(Draw)),
                Row("Theme",null,ThemePicker()),
                AccentRow(),
                Row("Chinese output",null,ScriptPicker()),
                Space(Text("Try typing nihao and press Space for 你好. You can change these options anytime in Rustype Settings.",13,Muted,Normal),2,6,2,0));
            var layout=new DockPanel();
            DockPanel.SetDock(buttons,Dock.Bottom);
            layout.Children.Add(buttons); layout.Children.Add(body);
            ScreenContent(Box(layout,Bg,0,24,24));
        }
        void BuildShell() {
            language=Lang.Mode;
            var root = new DockPanel { Background = Bg };
            sidebar = new DockPanel { Width = 174, Background = Side, LastChildFill = true };
            var brand = Space(Stack(true, Logo(38), Space(Stack(false,Text("Rustype",18,TextInk,Bold),
                Text("全拼",12,Muted,Normal)),12,0,0,0)),20,26,8,31);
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
            if (page != 2) {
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
            bool typing = !quick && page == 1;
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
        void Typing(Panel body) {
            body.Children.Add(Row("Chinese output","Full Pinyin",ScriptPicker()));
            var keyButton=Command(picking?"Press a key…":KeyName(prefs.SwitchKey),()=>SetPicking(true),picking);
            keyButton.ToolTip=T("Change key");
            var reset=ButtonOf(Text(picking?"Cancel":"Reset",13,Primary,Bold),"Reset",()=>{
                if(picking){SetPicking(false);return;}
                prefs.SwitchKey=16; Save();
            },Brushes.Transparent,7,7);
            body.Children.Add(Row("Switch Chinese / English","Tap once to switch. Tap again to return.", Stack(true,keyButton,Space(reset,5,0,0,0))));
            body.Children.Add(Row("Show language on switch","Briefly show 中文 or English near the cursor.",
                Switch("Show language on switch",prefs.SwitchPopup,()=>{prefs.SwitchPopup=!prefs.SwitchPopup;Save();})));
            body.Children.Add(Row("Show 中 / EN on the taskbar","Left-click to switch. Right-click for Settings.",
                Switch("Show 中 / EN on the taskbar",prefs.ModeButton,()=>{prefs.ModeButton=!prefs.ModeButton;Save();})));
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
            body.Children.Add(Row("Automatic English","Switch only for a recognized English word.",
                Switch("Automatic English",prefs.English,()=>{prefs.English=!prefs.English;Save();})));
            var idle=Step("English timeout",prefs.Idle==0?"Off":prefs.Idle+" "+T("sec"),
                ()=>{prefs.Idle--; Save();},()=>{prefs.Idle++;Save();},prefs.Idle>0,prefs.Idle<60);
            idle.IsEnabled=prefs.English;
            body.Children.Add(Row("Return to Pinyin after a pause","Keeps your English text. Space ends the word.",idle));
            var complete=Switch("English suggestions",prefs.Completions,()=>{prefs.Completions=!prefs.Completions;Save();});
            body.Children.Add(Row("English suggestions","Tab accepts a completion, spelling or punctuation fix.",complete));
            int delay=prefs.SuggestionDelayMs;
            var pause=Step("English suggestion delay",delay+" "+T("ms"),
                ()=>{prefs.SuggestionDelayMs=Math.Max(0,delay-Preferences.DelayStep);Save();},
                ()=>{prefs.SuggestionDelayMs=Math.Min(Preferences.MaxDelay,delay+Preferences.DelayStep);Save();},
                delay>0,delay<Preferences.MaxDelay);
            body.Children.Add(Row("English suggestion delay","Set to 0 ms for immediate suggestions.",pause));
            body.Children.Add(Row("Emoji suggestions","Show matching emoji alongside words.",
                Switch("Emoji suggestions",prefs.Emoji,()=>{prefs.Emoji=!prefs.Emoji;Save();})));
        }
        void Updates(Panel body) {
            statusCard=Box(null,Panel,12,20,18,Line);
            statusCard.MinHeight=142;
            body.Children.Add(Space(statusCard,0,0,0,16));
            updateOptions=Stack(false);
            body.Children.Add(updateOptions);
            var daily=Switch("Daily update check",prefs.Daily,()=>{
                try { prefs.Schedule(!prefs.Daily);Draw(); }
                catch(Exception ex){Prompt("Settings couldn’t be saved",Lang.Error(ex));}
            });
            daily.IsEnabled=prefs.Source.Length>0 || prefs.Daily;
            updateOptions.Children.Add(Row("Check daily","Show an update when one is available.",daily));
            var container=Stack(false,Text("Release source",14,TextInk,Bold),
                Space(Text("Enter a GitHub owner/repository or an HTTPS folder.",13,Muted,Normal),0,4,0,12));
            source = new TextBox { Text=prefs.Source,FontSize=14,Foreground=TextInk,Background=Side,BorderThickness=new Thickness(0),
                CaretBrush=TextInk, VerticalContentAlignment=VerticalAlignment.Center, MaxLength=512 };
            AutomationProperties.SetName(source,T("Release source"));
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
            row.Children.Add(Text("Rustype verifies the publisher signature and installer before installation. Windows will ask for permission to update.",12.5,Muted,Normal));
            return row;
        }
        bool CanCheck() {
            return !busy && (state==UpdateState.Complete || prefs.Source.Length>0 && source.Text.Trim()==prefs.Source);
        }
        void ShowStatus(bool animate) {
            string heading="Rustype  全拼";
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
                    System.Diagnostics.Process.Start(Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"RustypeSettings.exe"),"--updates");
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
                    for(int i=0;i<2;i++) {
                        ui.sample=i==1;ui.prefs.Theme=i==0?0:2;ui.prefs.Traditional=i==1;
                        Lang.Mode=i==0?2:3;
                        ui.Draw();ui.Snapshot(Path.Combine(args[1],"quick-"+i+".png"),514,527);
                        new ColorPicker(0x1476d4,i==1).Render(Path.Combine(args[1],"rgb-"+i+".png"));
                        ui.quick=false;ui.page=i+1;ui.Draw();ui.Snapshot(Path.Combine(args[1],"localized-"+i+".png"),780,656);ui.quick=true;
                    }
                    return 0;
                }
                var prefs=new Preferences(false);
                Release next=null;
                if (args.Length==1 && args[0]=="--daily") {
                    if (!prefs.Daily || prefs.Source.Length==0) return 0;
                    next=Task.Run(()=>Release.Check(prefs.Source)).GetAwaiter().GetResult();
                    if (next.Version<=Release.Installed) return 0;
                }
                var app = new Application();
                string page=args.Length==1 && (args[0]=="--updates" || args[0]=="--settings") ? args[0] : null;
                if(next!=null)return app.Run(new UpdateNotice(prefs,next));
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
