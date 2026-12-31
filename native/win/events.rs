use super::*;
use std::{cell::RefCell};
use Event::*;
const STYLE:u32=WS_OVERLAPPED|WS_CAPTION|WS_SYSMENU|WS_MINIMIZEBOX|WS_CLIPCHILDREN;
const SHOW:u32=WM_APP+120;
thread_local!{static CURRENT:RefCell<Option<App>>=const{RefCell::new(None)};}
impl App {
    unsafe fn fit(&mut self){
        (self.width,self.height)=if self.setup{(618,436)}else if self.quick{(618,565)}else{(780,656)};
        self.clear_fonts();
        self.dpi=GetDpiForWindow(self.hwnd).max(96) as i32;
        let mut bounds:RECT=zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA,0,(&mut bounds as *mut RECT).cast(),0);
        let (mut w,mut h);
        loop{
            let mut r=self.rect(0,0,self.width,self.height);
            AdjustWindowRectEx(&mut r,STYLE,0,0);
            (w,h)=(r.right-r.left,r.bottom-r.top);
            if self.dpi<=72 || (h<=bounds.bottom-bounds.top && w<=bounds.right-bounds.left){break}
            self.dpi-=4;
        }
        SetWindowPos(self.hwnd,null_mut(),(bounds.left+bounds.right-w)/2,(bounds.top+bounds.bottom-h)/2,w,h,SWP_NOZORDER|SWP_NOACTIVATE);
        self.palette();
        self.sync_edit();
    }
    unsafe fn sync_edit(&mut self){
        let next=if self.setup{0}else if self.quick{if self.page==0{1}else{0}}else if self.page==2{2}else{0};
        if next!=self.edit_kind{
            if !self.edit.is_null(){DestroyWindow(self.edit);self.edit=null_mut();}
            self.edit_kind=next;
        }
        if next==0{return}
        let test=next==1;
        let rect=if test{self.rect(319,406,245,27)}else{self.rect(221,302,408,27)};
        if self.edit.is_null(){
            let initial=if test{String::new()}else{feed()};
            self.edit=CreateWindowExW(0,w!("EDIT"),wide(&initial).as_ptr(),WS_CHILD|WS_VISIBLE|WS_TABSTOP|ES_AUTOHSCROLL as u32,0,0,0,0,self.hwnd,null_mut(),GetModuleHandleW(null()),null());
            SendMessageW(self.edit,0xc5,1023,0);
        }
        let f=self.font(if test{17}else{14},false);
        SendMessageW(self.edit,WM_SETFONT,f as _,1);
        MoveWindow(self.edit,rect.left,rect.top,rect.right-rect.left,rect.bottom-rect.top,1);
    }
    unsafe fn navigate(&mut self,page:i32){
        self.page=page;
        self.scroll=0;self.end=0;
        self.focus=None;self.hover=None;self.pick=false;
        self.sync_edit();
        self.invalidate();
    }
    unsafe fn spawn(&mut self,task:Task,call:impl FnOnce()->Result<String,()>+Send+'static){
        let(tx,rx)=channel();
        self.work=Some((task,rx));
        std::thread::spawn(move||{let _=tx.send(call());});
        SetTimer(self.hwnd,1,60,None);
    }
    unsafe fn complete(&mut self){
        let Some((task,rx))=&self.work else{return};
        let result=match rx.try_recv(){Ok(r)=>r,Err(std::sync::mpsc::TryRecvError::Empty)=>return,Err(_)=>Err(())};
        let task=*task;
        self.work=None;
        KillTimer(self.hwnd,1);
        match (task,result){
            (Task::Install,Ok(state))=>{
                self.setup=false;
                self.quick=self.fresh || get("Theme",-1)<0;
                self.active=state=="selected";
                self.navigate(0);self.fit();
                if !self.edit.is_null(){SetFocus(self.edit);}
            }
            (Task::Install,Err(_))=>self.message("Setup couldn’t finish"),
            (Task::Check,Ok(version))=>{
                self.available=version;
                self.status=if self.available.is_empty(){self.t("You're up to date.").into()}else{self.t("Version {0} is available.").replace("{0}",&self.available)};
            }
            (Task::Update,Ok(_))=>{self.status=self.t("Rustype has been updated. Reopen Settings to see the new version.").into();self.available.clear()}
            (Task::Settings,Ok(_))=>self.reload(),
            (Task::Settings,Err(_))=>self.message("Settings couldn’t be saved"),
            (_,Err(_))=>{self.status=self.t("Update failed").into();self.available.clear();}
        }
        self.invalidate();
    }
    unsafe fn click(&mut self,action:Event){
        if self.work.is_some() || self.testing{return}
        let picking=self.pick;self.pick=false;
        match action {
            Page(n)=>self.navigate(n),
            Set(key,value)=>{
                if key=="StickyShortcut"{
                    self.spawn(Task::Settings,move||helper(&["--shortcut",if value==1{"1"}else{"0"}]));
                }else{
                    self.save(key,value);
                    if matches!(key,"Theme"|"Language"|"Accent"){self.palette();}
                    if key=="Translations"{self.scroll=self.scroll.saturating_sub(69).max(0)}
                }
            }
            Pick=>{self.pick=!picking;}
            Color=>{
                let mut cfg:CHOOSECOLORW=zeroed();
                let mut custom=[0u32;16];
                cfg.lStructSize=size_of::<CHOOSECOLORW>() as u32;
                cfg.hwndOwner=self.hwnd;
                cfg.rgbResult=bgr(self.colors.solid);cfg.lpCustColors=custom.as_mut_ptr();cfg.Flags=CC_RGBINIT|CC_FULLOPEN;
                if ChooseColorW(&mut cfg)!=0{self.save("Accent",bgr(cfg.rgbResult) as i32);self.palette();}
            }
            Exit=>{PostMessageW(self.hwnd,WM_CLOSE,0,0);}
            Launch=>{
                let first=self.fresh;
                self.spawn(Task::Install,move||{
                    setup::elevate().map_err(|_|())?;
                    Ok(if first&&helper(&["--select"]).is_ok(){"selected"}else{""}.to_owned())
                })
            }
            Next if self.page==2=>{
                self.save("Theme",self.value("Theme"));
                self.quick=false;self.navigate(0);self.fit();
            }
            Next=>self.navigate(self.page+1),
            Back=>self.navigate((self.page-1).max(0)),
            Reset=>{
                if MessageBoxW(self.hwnd,wide(self.t("Restore appearance and typing defaults")).as_ptr(),wide(self.t("Restore defaults")).as_ptr(),MB_YESNO|MB_DEFBUTTON2)==IDYES{
                    for &(key,v) in DEFAULTS{self.save(key,v)}
                    for(k,_) in pages::packs(){self.save(k,0)}
                    self.palette();
                }
            }
            Welcome=>{self.quick=true;self.navigate(0);self.fit();}
            Web(url)=>open(url),
            Backup(op)=>self.spawn(Task::Settings,move||helper(&["--backup",&op.to_string()])),
            Helper(op)=>self.spawn(Task::Settings,move||helper(&[op])),
            SaveSource=>{
                let mut buf=[0;1024];let n=GetWindowTextW(self.edit,buf.as_mut_ptr(),1024);
                let source=String::from_utf16_lossy(&buf[..n as usize]);
                self.available.clear();
                self.status=self.t(if helper(&["--source",&source]).is_err(){"Enter an HTTPS folder or a GitHub owner/repository."}else{"Release source saved."}).into();
            }
            Check=>{
                if self.available.is_empty(){
                    self.status=self.t("Checking for updates…").into();
                    self.spawn(Task::Check,||helper(&["--check"]))
                }else{
                    let version=self.available.clone();
                    self.status=self.t("Downloading…").into();
                    self.spawn(Task::Update,move||helper(&["--update",&version]))
                }
            }
        }
        self.invalidate();
    }
    unsafe fn paint(&mut self,dc:HDC,preview:Option<&std::path::Path>){
        let w=self.scaled(self.width);
        let h=self.scaled(self.height);
        let buffer=CreateCompatibleDC(dc);
        let bitmap=CreateCompatibleBitmap(dc,w,h);
        let orig=SelectObject(buffer,bitmap);
        draw::Canvas{app:self,dc:buffer}.render();
        BitBlt(dc,0,0,w,h,buffer,0,0,SRCCOPY);
        SelectObject(buffer,orig);
        if let Some(path)=preview{
            let mut info:BITMAPINFO=zeroed();
            info.bmiHeader.biSize=40;
            info.bmiHeader.biWidth=w;
            info.bmiHeader.biHeight=h;
            info.bmiHeader.biPlanes=1;
            info.bmiHeader.biBitCount=32;
            let len=w*h*4;
            let mut bytes=vec![0;54+len as usize];
            bytes[..2].copy_from_slice(b"BM");
            bytes[2..6].copy_from_slice(&(54+len).to_le_bytes());
            bytes[10]=54;
            GetDIBits(dc,bitmap,0,h as u32,bytes.as_mut_ptr().add(54).cast(),&mut info,DIB_RGB_COLORS);
            std::ptr::copy_nonoverlapping((&info.bmiHeader as *const BITMAPINFOHEADER).cast::<u8>(),bytes.as_mut_ptr().add(14),40);
            std::fs::write(path,bytes).expect("save Settings preview");
        }
        DeleteObject(bitmap);DeleteDC(buffer);
    }
    unsafe fn key(&mut self,v:u16){
        if self.pick{
            if v!=VK_ESCAPE && (8..=254).contains(&v) && !matches!(v,VK_PROCESSKEY|VK_LWIN|VK_RWIN){
                self.save("SwitchKey",v as i32);
            }
            self.pick=false;self.invalidate();return
        }
        match v{
            VK_ESCAPE=>{PostMessageW(self.hwnd,WM_CLOSE,0,0);}
            VK_TAB if !self.buttons.is_empty()=>{
                let count=self.buttons.len();
                let next=if GetKeyState(VK_SHIFT.into())<0{(self.focus.unwrap_or(0)+count-1)%count}else{(self.focus.unwrap_or(count-1)+1)%count};
                self.focus=Some(next);
                let rect=self.buttons[next].rect;
                if self.end>0 && rect.left>self.scaled(176) {
                    if rect.top<0{self.scroll=(self.scroll+rect.top*96/self.dpi-10).max(0);}
                    if rect.bottom>self.scaled(self.height){self.scroll=(self.scroll+rect.bottom*96/self.dpi-self.height+10).min(self.end);}
                }
                self.invalidate();
            }
            VK_RETURN|VK_SPACE=>{
                if let Some(b)=self.focus.and_then(|i|self.buttons.get(i)){self.click(b.event)}
                else if self.quick{self.click(Next)}
                else if self.setup{self.click(Launch)}
            }
            VK_PRIOR|VK_NEXT=>self.scroll_by(if v==VK_NEXT{380}else{-380}),
            VK_UP|VK_DOWN=>self.scroll_by(if v==VK_DOWN{64}else{-64}),
            _=>{}
        }
    }
    fn scroll_by(&mut self,step:i32){
        self.scroll=(self.scroll+step).clamp(0,self.end);
        self.hover=None;self.invalidate()
    }
    unsafe fn message_loop(&mut self,msg:u32,w:WPARAM,l:LPARAM)->Option<LRESULT>{
        match msg{
            WM_PAINT=>{
                let mut ps=zeroed();let dc=BeginPaint(self.hwnd,&mut ps);
                self.paint(dc,None);EndPaint(self.hwnd,&ps);
            }
            WM_ERASEBKGND=>return Some(1),
            WM_CLOSE=>{if self.work.is_none(){DestroyWindow(self.hwnd);}}
            WM_TIMER=>self.complete(),
            WM_MOUSEWHEEL=>self.scroll_by(-(w as i32>>16)*62/120),
            WM_MOUSEMOVE|WM_LBUTTONUP|WM_LBUTTONDOWN=>{
                let x=l as i16 as i32;
                let y=(l>>16) as i16 as i32;
                let hit=self.buttons.iter().position(|b|x>=b.rect.left&&x<b.rect.right&&y>=b.rect.top&&y<b.rect.bottom);
                let event=hit.map(|i|self.buttons[i].event);
                if msg==WM_MOUSEMOVE{
                    if self.hover!=hit{self.hover=hit;self.invalidate()}
                    if hit.is_some(){SetCursor(LoadCursorW(null_mut(),IDC_HAND));}
                    if w & 1 !=0 && x>=self.scaled(self.width-16) && self.end>0 && self.pressed.is_none(){
                        self.scroll_by(y*self.end/self.scaled(self.height)-self.scroll)
                    }
                }else if msg==WM_LBUTTONDOWN{
                    SetFocus(self.hwnd);self.focus=None;self.pressed=event;SetCapture(self.hwnd);
                }else{
                    ReleaseCapture();
                    if let Some(event)=self.pressed.take().filter(|b|Some(*b)==event){self.click(event)}
                }
            }
            WM_KEYDOWN=>self.key(w as u16),
            WM_SYSKEYDOWN if self.pick=>self.key(w as u16),
            WM_CTLCOLOREDIT=>{
                SetBkColor(w as HDC,bgr(self.colors.card));SetTextColor(w as HDC,bgr(self.colors.ink));
                return Some(self.brush as _)
            }
            WM_SETTINGCHANGE|WM_THEMECHANGED|WM_DWMCOLORIZATIONCOLORCHANGED=>{self.palette();self.invalidate();}
            SHOW=>{if w==1 && !self.quick && !self.setup{self.navigate(2)} ShowWindow(self.hwnd,SW_RESTORE);SetForegroundWindow(self.hwnd);}
            _=>return None
        }
        Some(0)
    }
}

unsafe extern "system" fn procedure(hwnd:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
    if msg==WM_DESTROY{PostQuitMessage(0);return 0}
    let handled=CURRENT.with(|cell|{
        let mut state=cell.try_borrow_mut().ok()?;
        let app=state.as_mut()?;
        if app.hwnd==hwnd{app.message_loop(msg,w,l)}else{None}
    });
    handled.unwrap_or_else(||DefWindowProcW(hwnd,msg,w,l))
}
pub fn run()->i32{
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    let arg=args.first().and_then(|a|a.to_str()).unwrap_or("");
    let setup=setup::payload().is_some();
    match arg{
        "--quiet" if setup && args.len()==1=>return if setup::install().is_ok(){0}else{1},
        "--automatic" if !setup=>return if helper(&["--automatic"]).is_ok(){0}else{1},
        ""|"--check"|"--preview"|"--settings"|"--updates"=>{}
        _=>return 1,
    }
    let testing=matches!(arg,"--check"|"--preview");
    if testing&&setup&&setup::unpack(setup::payload().unwrap(),|_,_|Ok(())).is_err(){return 2}
    unsafe{
        let instance=GetModuleHandleW(null());
        let class=if testing{w!("Rustype.Test.1")}else if setup{w!("Rustype.Setup.Window.2")}else{w!("Rustype.Settings.Window.2")};
        if !testing{
            let mutex=CreateMutexW(null(),0,if setup{w!("Local\\Rustype.Setup.UI.2")}else{w!("Local\\Rustype.Settings.UI.2")});
            if !mutex.is_null() && GetLastError()==ERROR_ALREADY_EXISTS{
                for _ in 0..25{
                    let prev=FindWindowW(class,null());
                    if !prev.is_null(){PostMessageW(prev,SHOW,(arg=="--updates") as _,0);return 0}
                    Sleep(20)
                }
                return 1
            }
        }
        let icon=LoadIconW(instance,1usize as _);
        let wc=WNDCLASSW{lpfnWndProc:Some(procedure),hInstance:instance,hIcon:icon,hCursor:LoadCursorW(null_mut(),IDC_ARROW),lpszClassName:class,..zeroed()};
        if RegisterClassW(&wc)==0{return 3}
        let hwnd=CreateWindowExW(0,class,w!("Rustype"),STYLE,0,0,50,50,null_mut(),null_mut(),instance,null());
        if hwnd.is_null(){return 4}
        let mut app=App::new(setup,testing);
        app.hwnd=hwnd;app.icon=icon;
        app.page=if arg=="--updates"{2}else{0};
        app.quick=!setup && arg.is_empty() && get("Theme",-1)<0;
        app.fit();
        if testing{
            let dc=GetDC(hwnd);
            for lang in 1..=4{
                app.prefs.insert("Language",lang);
                for mode in 1..=2{
                    app.prefs.insert("Theme",mode);
                    for page in 0..if setup{1}else{8}{
                        app.quick=page>=5;
                        app.page=page%5;
                        app.fit();
                        let path=args.get(1).map(|dir|std::path::PathBuf::from(dir).join(format!("{}-{lang}-{mode}-{page}.bmp",if setup{"setup"}else{"settings"})));
                        app.paint(dc,path.as_deref());
                        if app.buttons.is_empty()||app.buttons.iter().any(|b|b.rect.left<0||b.rect.right>app.scaled(app.width)){return 5}
                    }
                }
            }
            ReleaseDC(hwnd,dc);DestroyWindow(hwnd);
            return 0
        }
        CURRENT.with(|c|c.replace(Some(app)));
        ShowWindow(hwnd,SW_SHOW);
        let mut m:MSG=zeroed();
        while GetMessageW(&mut m,null_mut(),0,0)>0{
            if m.message==WM_KEYDOWN && m.wParam==VK_TAB as usize && m.hwnd!=hwnd{SetFocus(hwnd);PostMessageW(hwnd,WM_KEYDOWN,m.wParam,m.lParam);continue}
            TranslateMessage(&m);DispatchMessageW(&m);
        }
    }
    0
}
