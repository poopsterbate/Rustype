use super::*;
use Event::*;
pub(super) struct Canvas<'a>{pub app:&'a mut App,pub dc:HDC}
impl Canvas<'_>{
    fn panel(&self,x:i32,y:i32,w:i32,h:i32,r:i32,color:u32,line:u32){
        let b=self.app.rect(x,y,w,h);
        unsafe{
            let brush=CreateSolidBrush(bgr(color));
            let pen=CreatePen(PS_SOLID,1,bgr(line));
            let oldb=SelectObject(self.dc,brush);
            let oldp=SelectObject(self.dc,pen);
            let radius=self.app.scaled(2*r);
            RoundRect(self.dc,b.left,b.top,b.right,b.bottom,radius,radius);
            SelectObject(self.dc,oldb);SelectObject(self.dc,oldp);
            DeleteObject(brush);DeleteObject(pen);
        }
    }
    fn label(&mut self,x:i32,y:i32,w:i32,h:i32,s:&str,size:i32,bold:bool,color:u32,center:bool){
        if w<=0 || h<=0{return}
        let mut rect=self.app.rect(x,y,w,h);
        let name=wide(self.app.t(s));
        let mut flags=DT_NOPREFIX|DT_END_ELLIPSIS|if center{DT_CENTER}else{DT_LEFT};
        if h>=size*2+3 && !center{flags|=DT_WORDBREAK}else{flags|=DT_SINGLELINE|DT_VCENTER}
        unsafe {
            let font=self.app.font(size,bold);
            let last=SelectObject(self.dc,font);
            SetTextColor(self.dc,bgr(color));SetBkMode(self.dc,TRANSPARENT as i32);
            DrawTextW(self.dc,name.as_ptr(),-1,&mut rect,flags);SelectObject(self.dc,last);
        }
    }
    fn action(&mut self,x:i32,y:i32,w:i32,h:i32,event:Event)->(bool,bool){
        let n=self.app.buttons.len();
        self.app.buttons.push(Button{rect:self.app.rect(x,y,w,h),event});
        (self.app.hover==Some(n),self.app.focus==Some(n))
    }
    fn button(&mut self,x:i32,y:i32,w:i32,h:i32,title:&str,event:Event,selected:bool,primary:bool){
        let p=self.app.colors;
        let (hot,focus)=self.action(x,y,w,h,event);
        let bg=if primary{p.solid}else if selected{mix(p.card,p.accent,13)}else if hot{mix(p.side,p.accent,10)}else{p.side};
        self.panel(x,y,w,h,7,bg,if focus{p.accent}else if selected{mix(p.card,p.accent,42)}else{bg});
        self.label(x+2,y,w-4,h,title,13,primary||selected,if primary{p.contrast}else if selected{p.accent}else{p.ink},true);
    }
    fn card(&mut self,x:i32,y:i32,w:i32,h:i32,title:&str,hint:&str,space:i32){
        let p=self.app.colors;
        self.panel(x,y,w,h,10,p.card,p.edge);
        let width=w-32-space;
        if hint.is_empty(){
            self.label(x+16,y,width,h,title,14,true,p.ink,false);
        }else{
            self.label(x+16,y+8,width,22,title,14,true,p.ink,false);
            self.label(x+16,y+30,width,h-33,hint,13,false,p.muted,false);
        }
    }
    fn row(&mut self,x:i32,y:i32,w:i32,r:Row){
        let p=self.app.colors;
        let current=self.app.value(r.key);
        let right=x+w-14;
        match r.kind{
            Kind::Select(values)=>{
                let widths=match r.key{
                    "Language"=>vec![74,74,70,70,70],
                    "Traditional"=>vec![134,146],
                    "Translations"=>vec![80,137,121],
                    "Spacing"=>vec![88,89,76],
                    _=>vec![94,78,78],
                };
                let total=widths.iter().sum::<i32>()+3*(values.len() as i32-1);
                let mut pos=right-total;
                self.card(x,y,w,62,r.label,"",total);
                for (n,value) in values.iter().enumerate(){
                    self.button(pos,y+14,widths[n],34,value,Set(r.key,n as i32),current==n as i32,false);
                    pos+=widths[n]+3;
                }
            }
            Kind::Color=>{
                self.card(x,y,w,62,r.label,"",322);
                for(i,c) in [-1,0x1476d4,0x008577,0x7354c7,0xbf3678,0xc85525].into_iter().enumerate(){
                    let a=right-307+i as i32*36;
                    let(hot,focus)=self.action(a,y+13,34,36,Set("Accent",c));
                    let ink=if c<0{Palette::new(false,-1).solid}else{c as u32};
                    if hot||focus||current==c{self.panel(a+1,y+15,32,32,16,p.card,p.accent)}
                    self.panel(a+5,y+19,24,24,12,ink,mix(ink,p.ink,15));
                    if c<0||c==current{self.label(a,y+16,34,29,if c<0{"⊞"}else{"✓"},15,true,if dark(ink){0xffffff}else{0},true)}
                }
                self.button(right-89,y+14,89,34,"Custom",Color,false,false);
            }
            Kind::Step(min,max,by)=>{
                self.card(x,y,w,62,r.label,r.hint,158);
                self.button(right-151,y+15,32,32,"−",Set(r.key,current.saturating_sub(by).clamp(min,max)),false,false);
                let unit=match r.key{"IdleSeconds"=>"sec","Scale"=>"%",_=>"ms"};
                let text=if unit=="sec"&&current==0{self.app.t("Off").to_owned()}else{format!("{} {}",current.clamp(min,max),self.app.t(unit))};
                self.label(right-118,y+13,84,36,&text,14,true,p.ink,true);
                self.button(right-32,y+15,32,32,"+",Set(r.key,current.saturating_add(by).clamp(min,max)),false,false);
            }
            Kind::Shortcut=>{
                self.card(x,y,w,62,r.label,r.hint,203);
                let key=key_name(current);
                self.button(right-197,y+13,115,36,if self.app.pick{"Press a key…"}else{&key},Pick,self.app.pick,false);
                self.button(right-77,y+13,77,36,if self.app.pick{"Cancel"}else{"Reset"},Set(r.key,if self.app.pick{current}else{16}),false,false);
            }
            Kind::Switch=>{
                self.card(x,y,w,62,r.label,r.hint,116);
                if current<0{self.label(right-115,y,115,62,"Unavailable",12,false,p.muted,true);return}
                let on=current!=0;
                let(hot,focus)=self.action(right-114,y+7,114,48,Set(r.key,!on as i32));
                self.label(right-112,y+12,60,38,if on{"On"}else{"Off"},13,false,p.muted,true);
                let fill=if on{p.accent}else{p.side};
                self.panel(right-45,y+20,45,23,12,fill,if focus||hot||on{p.accent}else{p.muted});
                let knob=if on{if dark(fill){0xffffff}else{0x15202b}}else{p.muted};
                self.panel(if on{right-20}else{right-41},y+24,15,15,8,knob,knob);
            }
            Kind::Info=>self.card(x,y,w,62,r.label,r.hint,0),
            Kind::Sample=>{
                self.panel(x,y,w,104,10,p.card,p.edge);
                self.label(x+20,y+9,w-40,27,"nihao     ·     nǐ hǎo",15,true,p.accent,false);
                let size=18*self.app.value("Scale").clamp(80,180)/100;
                let a=if self.app.value("Traditional")==1{"中國"}else{"中国"};
                for(i,word) in ["你好",a,"世界"].iter().enumerate(){
                    let left=x+17+i as i32*134;
                    if i==0{self.panel(left,y+43,122,48,8,mix(p.card,p.accent,14),p.card);}
                    self.label(left+6,y+44,19,46,&(i+1).to_string(),14,true,p.accent,true);
                    for (n,ch) in word.chars().enumerate(){
                        self.label(left+28+n as i32*(size+self.app.value("Spacing").clamp(0,2)*2),y+44,size+8,46,&ch.to_string(),size,false,p.ink,false);
                    }
                }
            }
        }
    }
    fn rows(&mut self,x:i32,mut y:i32,w:i32){
        let multi=pages::packs().any(|(key,_)|self.app.value(key)!=0);
        pages::rows(self.app.page,self.app.quick,multi,self.app.value("HoverMs"),self.app.value("TranslateOnPause")==1,|r|{
            self.row(x,y,w,r);
            y+=if r.kind==Kind::Sample{112}else{69};
        });
        self.app.end=(y+self.app.scroll+16-self.app.height).max(0);
    }
    fn mark(&self,x:i32,y:i32,s:i32){
        let d=self.app.scaled(s);
        unsafe{DrawIconEx(self.dc,self.app.scaled(x),self.app.scaled(y),self.app.icon,d,d,0,null_mut(),DI_NORMAL);}
    }
    fn welcome(&mut self){
        let p=self.app.colors;
        let w=self.app.width;
        let h=self.app.height;
        self.mark(31,29,44);
        let busy=self.app.work.is_some();
        if self.app.setup{
            self.label(88,24,320,50,"Rustype  全拼",22,true,p.ink,false);
            self.label(w-165,28,145,36,&format!("Windows   ·   {}",env!("CARGO_PKG_VERSION")),13,false,p.muted,true);
            self.label(32,101,w-64,40,if busy{"Installing…"}else if self.app.fresh{"Install Rustype"}else{"Update Rustype"},25,true,p.ink,false);
            self.label(33,153,w-66,62,"Full Pinyin with offline learning and translations. Automatic updates are on by default. Change this in Settings.",15,false,p.muted,false);
            self.row(32,222,w-64,Row{key:"Language",label:"Language",hint:"",kind:Kind::Select(pages::LANGUAGES)});
            self.label(33,310,w-66,58,if busy{"You can leave your apps open."}else if self.app.fresh{"Setup will switch to Rustype so you can try it. Your Windows default stays the same."}else{"Your keyboards and Windows default will stay the same."},14,false,p.muted,false);
            self.button(w-276,h-66,104,40,"Cancel",Exit,false,false);
            self.button(w-158,h-66,126,40,if self.app.fresh{"Install"}else{"Update"},Launch,false,true);
            return
        }
        let page=self.app.page as usize;
        self.label(90,20,w-188,35,["Welcome to Rustype","Typing","Translations"][page],23,true,p.ink,false);
        self.label(90,58,w-136,40,[if self.app.active{"Rustype is active. Try typing below."}else{"Choose your theme and Chinese output. You can change these later in Rustype Settings."},"Space ends automatic English and returns to Pinyin.","Look up words offline before pressing Space."][page],14,false,p.muted,false);
        self.label(w-100,21,78,35,&format!("{} / 3",page+1),14,true,p.accent,true);
        self.rows(28,107,w-56);
        if page==0{
            self.card(28,388,w-56,60,"Try nihao + Space → 你好","",270);
            self.label(31,460,w-62,38,"Press Win + Space and select Rustype 全拼.",13,false,p.muted,false);
        }
        if page==2{
            self.card(28,260,w-56,77,"Candidate shortcuts",pages::RANK_HINT,0);
            self.card(28,347,w-56,104,"Other Pinyin keyboards","Want to use only Rustype? Removing other keyboards is optional.",198);
            self.button(w-227,378,180,37,"Keyboard Settings",Helper("--keyboards"),false,false);
        }
        if page>0{self.button(w-258,h-62,100,38,"Back",Back,false,false);}
        self.button(w-146,h-62,118,38,if page==2{"Done"}else{"Next"},Next,false,true);
    }
    fn settings(&mut self){
        let p=self.app.colors;
        self.panel(0,0,176,self.app.height,0,p.side,p.side);
        self.mark(18,26,38);
        self.label(67,23,100,26,"Rustype",18,true,p.ink,false);
        self.label(67,49,104,21,"Full Pinyin",12,false,p.muted,false);
        for (i,name) in TABS.iter().enumerate(){
            let y=100+i as i32*48;
            let(hot,focus)=self.action(9,y,158,42,Page(i as i32));
            let selected=i as i32==self.app.page;
            if selected||hot||focus{
                let fill=mix(p.side,p.accent,if selected{14}else{8});
                self.panel(9,y,158,42,8,fill,if focus{p.accent}else{fill});
                if selected{self.panel(9,y+11,3,20,2,p.accent,p.accent)}
            }
            self.label(15,y+1,32,40,["◒","⌨","⟳","ⓘ","⇅"][i],18,false,p.accent,true);
            self.label(51,y,112,42,name,14,selected,p.ink,false);
        }
        self.label(19,553,145,24,"Win + Space",14,true,p.ink,false);
        self.label(19,578,149,22,"Switch keyboards",13,false,p.muted,false);
        self.label(19,614,148,20,&format!("Rustype {}",env!("CARGO_PKG_VERSION")),12,false,p.muted,false);
        let x=203;
        let w=548;
        let y=80-self.app.scroll;
        self.label(x,19-self.app.scroll,w,46,TABS[self.app.page as usize],27,true,p.ink,false);
        match self.app.page{
            0|1=>{
                self.rows(x,y,w);
                if self.app.page==0{
                    self.label(x+1,566,326,36,"Changes apply to your next word.",13,false,p.muted,false);
                    self.button(x+w-179,566,179,36,"Restore defaults",Reset,false,false);
                }
            }
            2=>{
                self.card(x,y,w,78,"Installed version",&format!("Rustype {}   ·   Windows",env!("CARGO_PKG_VERSION")),0);
                self.row(x,y+88,w,Row{key:"AutomaticUpdates",label:"Automatic updates",hint:"Automatic updates every 15 minutes",kind:Kind::Switch});
                self.card(x,y+160,w,103,"Manual update source","",0);
                self.button(x+w-104,y+218,89,34,"Save",SaveSource,false,false);
                self.panel(x,y+275,w,148,10,p.card,p.edge);
                let status=self.app.status.clone();self.label(x+17,y+290,w-34,54,if status.is_empty(){"Ready to check for updates."}else{&status},15,true,p.ink,false);
                self.button(x+16,y+358,226,43,if self.app.available.is_empty(){"Check for updates"}else{"Install update"},Check,false,true);
                self.label(x,y+446,w,69,"By default, Rustype checks GitHub every 15 minutes. Download servers can see your IP address. Turn off automatic checks in Updates.",14,false,p.muted,false);
            }
            3=>{
                self.card(x,y,w,85,"Rustype Chinese Pinyin","Made with Love by V-技术  ·  GPLv3",90);self.mark(x+w-68,y+18,48);
                self.label(x,y+103,w,32,"Privacy policy",19,true,p.ink,false);
                for(i,(title,hint)) in [
                    ("Typing and translation","Suggestions and translations run on this device. Rustype skips fields marked as protected. It sends no typing data or usage analytics."),
                    ("Local learning","To rank suggestions, Rustype saves confirmed Chinese choices, their Pinyin and usage on this device. Uninstalling keeps this history."),
                    ("Update checks","By default, Rustype checks GitHub every 15 minutes. Download servers can see your IP address. Turn off automatic checks in Updates.")].iter().enumerate(){
                    self.card(x,y+146+i as i32*108,w,99,title,hint,0);
                }
                self.button(x,y+491,176,40,"View on GitHub",Web(SITE),false,true);
                self.button(x+190,y+491,140,40,"Licenses",Web("https://github.com/poopsterbate/Rustype/blob/main/NOTICE.txt"),false,false);
                self.button(x+346,y+491,190,40,"Quick setup",Welcome,false,false);
            }
            _=>{
                for (i,(title,hint)) in [("Personal dictionary","Merge learned words and usage counts."),("Preferences","Appearance, language and typing options.")].iter().enumerate(){
                    let yy=y+i as i32*94;
                    self.card(x,yy,w,84,title,hint,212);
                    self.button(x+w-218,yy+24,96,36,"Import",Backup(i as i32*2+1),false,false);
                    self.button(x+w-111,yy+24,96,36,"Export",Backup(i as i32*2),false,false);
                }
                self.card(x,y+194,w,116,"Keep your backup private","Files are readable text. Save them in a private folder. Rustype does not upload them.",0);
                self.label(x+16,y+337,w-32,87,"Windows and Mac share the same format. Shortcuts, update settings and system keyboards stay unchanged.",14,false,p.muted,false);
            }
        }
        if self.app.end>0{
            let h=self.app.height-16;
            let thumb=h*h/(self.app.end+h);
            let top=8+(h-thumb)*self.app.scroll/self.app.end;
            self.panel(self.app.width-10,top,5,thumb,3,mix(p.paper,p.accent,71),p.paper);
        }
    }
    pub fn render(&mut self){
        self.app.buttons.clear();self.app.end=0;
        let p=self.app.colors;
        self.panel(-2,-2,self.app.width+4,self.app.height+4,0,p.paper,p.paper);
        if self.app.setup||self.app.quick{self.welcome()}else{self.settings()}
        if self.app.work.is_some(){
            self.panel(0,self.app.height-4,self.app.width,4,0,p.accent,p.accent);
        }
    }
}
