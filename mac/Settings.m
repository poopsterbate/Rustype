#import "Common.h"
#import <dlfcn.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <Carbon/Carbon.h>
#import "Release.h"
#import "Keyboards.h"
#import <QuartzCore/QuartzCore.h>



static NSString *KeyName(NSEvent *event) {
    switch(SingleKey(event.keyCode)){
        case 56:return @"Shift";case 57:return @"Caps Lock";case 58:return @"Option";
        case 59:return @"Control";case 55:return @"Command";case 63:return @"Fn";
        case 36:return @"Return";case 49:return @"Space";case 48:return @"Tab";case 53:return @"Esc";
        case 51:return @"Delete";case 123:return @"←";case 124:return @"→";case 125:return @"↓";case 126:return @"↑";
    }
    if(event.type==NSEventTypeKeyDown && event.charactersIgnoringModifiers.length){
        unichar c=[event.charactersIgnoringModifiers characterAtIndex:0];
        if(c>=NSF1FunctionKey && c<=NSF35FunctionKey) return [NSString stringWithFormat:@"F%d",c-NSF1FunctionKey+1];
        if(c>=32 && c<0xf700) return event.charactersIgnoringModifiers.uppercaseString;
    }
    return [NSString stringWithFormat:@"#%d",event.keyCode];
}
@interface PickerWindow : NSWindow
@property(copy) void (^pick)(NSEvent *);
@end
@implementation PickerWindow
- (void)sendEvent:(NSEvent *)event {
    if(self.pick && (event.type==NSEventTypeKeyDown || event.type==NSEventTypeFlagsChanged)){
        if(event.type==NSEventTypeKeyDown && event.isARepeat)return;
        if(event.type==NSEventTypeFlagsChanged && event.keyCode!=57 && !(event.modifierFlags&ModifierFlag(event.keyCode)))return;
        self.pick(event);return;
    }
    [super sendEvent:event];
}
- (void)resignKeyWindow {if(self.pick)self.pick(nil);[super resignKeyWindow];}
@end

#import "Style.h"

@interface Settings : NSObject <NSApplicationDelegate>
- (BOOL)verifyPages;
@end
extern char *rt_pack_fetch(const char *);
extern bool rt_pack_finish(char *,bool);
extern bool rt_pack_remove(const char *);
@implementation Settings {
    BOOL _fetchingPack;
    PickerWindow *_window;
    NSView *_body;
    RTCanvas *_root;
    NSScrollView *_scroll;
    NSInteger _tab,_page,_setupStep;
    BOOL _quick,_busy;
    BOOL _selected;
    NSDictionary *_otherKeyboards;
    NSMutableSet *_removed;
    NSTextField *_practice;
    BOOL _failure,_success;
    NSString *_status;
    NSData *_expected;
    NSUInteger _length;
    NSURLSessionDownloadTask *_download;
    NSProgressIndicator *_progress;
    NSTimer *_progressTimer;
}
- (void)createWindow {
    _page=-2;
    _window=[[PickerWindow alloc] initWithContentRect:NSMakeRect(0,0,548,470)
        styleMask:NSWindowStyleMaskTitled|NSWindowStyleMaskClosable|NSWindowStyleMaskMiniaturizable
        backing:NSBackingStoreBuffered defer:NO];
    _window.releasedWhenClosed=NO;
}
- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    _quick=![Prefs() boolForKey:@"Started"];
    [self createWindow];
    if(_quick){_otherKeyboards=OtherKeyboards();_removed=[NSMutableSet set];}
    [self draw];[_window center];[_window makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
    if(_quick)dispatch_async(dispatch_get_main_queue(),^{
        if(!self->_quick || self->_setupStep || !self->_window.visible)return;
        self->_selected=SelectRustype();
        [self draw];
        [self->_window makeFirstResponder:self->_practice];
    });
}
- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)application{return YES;}
- (void)notify {
    [Prefs() synchronize];
    [NSDistributedNotificationCenter.defaultCenter postNotificationName:RTChange object:nil userInfo:nil deliverImmediately:YES];
}
- (void)choosePage:(RTButton *)sender {
    if(sender.value==_tab)return;
    _window.pick=nil;_tab=sender.value;[self draw];
}
- (void)setOption:(RTButton *)sender {
    NSString *key=sender.identifier;
    NSInteger index=sender.value;
    if([key isEqual:@"Translations"]){
        if(!index)[Prefs() setInteger:0 forKey:@"HoverMs"];
        else {
            if(!TranslationDelayMs())[Prefs() setInteger:700 forKey:@"HoverMs"];
            [Prefs() setBool:index==2 forKey:@"TranslateOnPause"];
        }
    }else if([key hasPrefix:@"Pack."])[Prefs() setInteger:sender.chosen?0:1 forKey:key];
    else if(sender.kind==RTSwitch)[Prefs() setBool:!sender.chosen forKey:key];
    else [Prefs() setInteger:index forKey:key];
    [self notify];[self draw];
}
- (void)applyColor:(id)sender {
    NSColor *color=[sender color];
    NSData *data=[NSKeyedArchiver archivedDataWithRootObject:[color colorWithAlphaComponent:1] requiringSecureCoding:YES error:nil];
    if(data)[Prefs() setObject:data forKey:@"Accent"];
    [self notify];[self draw];
}
- (void)swatch:(RTButton *)sender {
    if(!sender.dotColor){[self resetColor:sender];return;}
    NSData *data=[NSKeyedArchiver archivedDataWithRootObject:sender.dotColor requiringSecureCoding:YES error:nil];
    if(data)[Prefs() setObject:data forKey:@"Accent"];
    [self notify];[self draw];
}
- (void)customColor:(id)sender {
    NSColorPanel *panel=NSColorPanel.sharedColorPanel;
    [panel setTarget:nil];panel.color=Accent();panel.showsAlpha=NO;
    [panel setTarget:self];[panel setAction:@selector(applyColor:)];
    [panel makeKeyAndOrderFront:nil];
}
- (void)restoreDefaults:(id)sender {
    NSAlert *ask=[NSAlert new];ask.messageText=Tr(@"Restore defaults");
    ask.informativeText=Tr(@"Reset appearance and typing preferences? Your learned words and update settings will stay in place.");
    [ask addButtonWithTitle:Tr(@"Cancel")];[ask addButtonWithTitle:Tr(@"Reset")];
    if(ask.runModal!=NSAlertSecondButtonReturn)return;
    for(NSString *key in Packs())[Prefs() removeObjectForKey:key];
    for(NSString *key in @[@"Theme",@"Accent",@"Scale",@"Spacing",@"Traditional",@"SwitchLabel",@"SwitchKey",@"IdleSeconds",
        @"SwitchPopup",@"AutoEnglish",@"Completions",RTDelayKey,@"HoverMs",@"TranslateOnPause",@"Emoji"])
        [Prefs() removeObjectForKey:key];
    [self notify];[self draw];
}
- (void)chooseKey:(id)sender {
    __weak Settings *weakSelf=self;
    _window.pick=^(NSEvent *event){
        Settings *settings=weakSelf;
        if(!settings)return;
        settings->_window.pick=nil;
        if(event) {
            [Prefs() setInteger:SingleKey(event.keyCode) forKey:@"SwitchKey"];
            [Prefs() setObject:KeyName(event) forKey:@"SwitchLabel"];
            [settings notify];
        }
        [settings draw];
    };
    [self draw];
}
- (void)defaultKey:(id)sender {
    if(_window.pick){_window.pick(nil);return;}
    [Prefs() removeObjectForKey:@"SwitchKey"];[Prefs() removeObjectForKey:@"SwitchLabel"];
    [self notify];[self draw];
}
- (CGFloat)rowHeight {return !_quick && _tab==0 ? 68 : _quick && _setupStep==0?68:58;}
- (void)segments:(NSString *)title key:(NSString *)key values:(NSArray *)values y:(CGFloat)y {
    CGFloat height=self.rowHeight;
    if([key isEqual:@"Language"] && Packs().count){
        CGFloat w=NSWidth(_body.bounds);
        RTCard(_body,y,height,title,nil,w-260);
        NSPopUpButton *menu=[[NSPopUpButton alloc] initWithFrame:NSMakeRect(w-246,y+(height-32)/2,230,32) pullsDown:NO];
        for(NSString *text in values){ [menu addItemWithTitle:Tr(text)];menu.lastItem.tag=menu.numberOfItems-1; }
        for(NSString *code in PackKeys()){
            [menu addItemWithTitle:Packs()[code]];menu.lastItem.tag=PackMode([code substringFromIndex:5]);
        }
        [menu selectItemWithTag:[Prefs() integerForKey:@"Language"]];
        menu.target=self;menu.action=@selector(selectLocale:);[_body addSubview:menu];return;
    }
    CGFloat width=0,sizes[5]={};
    NSAssert(values.count<=5,@"Unexpected number of segments");
    NSInteger selected=[Prefs() integerForKey:key];
    if([key isEqual:@"Translations"])selected=!TranslationDelayMs()?0:TranslateOnPause()?2:1;
    for(NSUInteger i=0;i<values.count;i++) {
        sizes[i]=MAX(53,ceil([Tr(values[i]) sizeWithAttributes:@{NSFontAttributeName:RTFace(13,YES)}].width)+(values.count==5?13:21));
        width+=sizes[i];
    }
    CGFloat x=NSWidth(_body.bounds)-22-width,top=y+(height-34)/2;
    NSString *hint=!_quick && [key isEqual:@"Traditional"]?@"Full Pinyin":nil;
    RTCard(_body,y,height,title,hint,x-30);
    RTBox(_body,NSMakeRect(x,top,width+6,34),RTSide(),8,nil);
    x+=3;
    for(NSUInteger i=0;i<values.count;i++){
        RTButton *b=MakeButton(_body,self,values[i],@selector(setOption:),NSMakeRect(x,top+3,sizes[i],28),RTSegment);
        b.identifier=key;b.value=i;b.chosen=i==selected;
        [b setAccessibilityLabel:[NSString stringWithFormat:@"%@ · %@",Tr(title),Tr(values[i])]];
        [b setAccessibilityValue:@(b.chosen)];x+=sizes[i];
    }
}
- (void)colors:(CGFloat)y {
    NSArray *names=@[@"System",@"Blue",@"Teal",@"Violet",@"Rose",@"Orange"];
    unsigned codes[]={0,0x1476d4,0x008577,0x7354c7,0xbf3678,0xc85525};
    NSColor *accent=[Accent() colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
    unsigned code=accent?((unsigned)round(255*accent.redComponent)<<16)|((unsigned)round(255*accent.greenComponent)<<8)|(unsigned)round(255*accent.blueComponent):0;
    NSInteger chosen=[Prefs() dataForKey:@"Accent"]?-1:0;
    if(chosen)for(int i=1;i<6;i++)if(codes[i]==code)chosen=i;
    CGFloat x=NSWidth(_body.bounds)-297;
    RTCard(_body,y,68,@"Accent color",chosen<0?@"Custom":names[chosen],x-27);
    for(int i=0;i<6;i++,x+=38){
        RTButton *b=MakeButton(_body,self,names[i],@selector(swatch:),NSMakeRect(x,y+17,34,34),RTDot);
        b.chosen=i==chosen;b.toolTip=Tr(names[i]);
        if(!i)b.symbol=@"circle.lefthalf.filled";else b.dotColor=RTRGB(codes[i]);
        [b setAccessibilityValue:@(b.chosen)];
    }
    RTButton *picker=MakeButton(_body,self,@"RGB",@selector(customColor:),NSMakeRect(x+2,y+18,51,32),RTPlain);
    picker.toolTip=Tr(@"Custom color");
}
- (void)toggle:(NSString *)title key:(NSString *)key hint:(NSString *)hint y:(CGFloat)y {
    BOOL automatic=[key isEqual:@"Automatic"];
    CGFloat h=automatic?68:self.rowHeight,w=NSWidth(_body.bounds);
    RTCard(_body,y,h,title,hint,w-137);
    BOOL on=automatic?![NSFileManager.defaultManager fileExistsAtPath:RT_PAUSE]:[Prefs() boolForKey:key];
    NSTextField *value=RTLabel(_body,on?@"On":@"Off",NSMakeRect(w-113,y+h/2-9,42,19),13,NO,RTDetail());
    value.alignment=NSTextAlignmentRight;
    RTButton *b=MakeButton(_body,self,title,automatic?@selector(automatic:):@selector(setOption:),NSMakeRect(w-61,y+h/2-11,44,22),RTSwitch);
    b.identifier=key;b.chosen=on;
    [b setAccessibilityRole:NSAccessibilityCheckBoxRole];[b setAccessibilityValue:@(on)];
}
- (void)step:(NSString *)title key:(NSString *)key hint:(NSString *)hint y:(CGFloat)y min:(NSInteger)minimum max:(NSInteger)maximum by:(NSInteger)by {
    CGFloat h=self.rowHeight,w=NSWidth(_body.bounds);
    RTCard(_body,y,h,title,hint,w-207);
    NSInteger value=MAX(minimum,MIN(maximum,[Prefs() integerForKey:key]));
    BOOL delay=[key isEqual:@"HoverMs"]||[key isEqual:RTDelayKey];
    NSString *readout=delay?[NSString stringWithFormat:@"%ld %@",(long)value,Tr(@"ms")]:
        [key isEqual:@"Scale"]?[NSString stringWithFormat:@"%ld%%",(long)value]:
        value?[NSString stringWithFormat:@"%ld %@",(long)value,Tr(@"sec")]:@"Off";
    NSTextField *number=RTLabel(_body,readout,NSMakeRect(w-133,y+h/2-9,82,20),13,YES,RTInk());
    number.alignment=NSTextAlignmentCenter;
    for(int d=-1;d<=1;d+=2) {
        RTButton *b=MakeButton(_body,self,d>0?@"+":@"−",@selector(setOption:),
            NSMakeRect(w-(d>0?49:167),y+h/2-16,32,32),RTStep);
        b.identifier=key;b.value=MAX(minimum,MIN(maximum,value+d*by));b.enabled=b.value!=value;
        [b setAccessibilityLabel:[NSString stringWithFormat:@"%@ %@",b.title,Tr(title)]];
    }
}
- (void)sample:(CGFloat)y {
    CGFloat w=NSWidth(_body.bounds);
    RTBox(_body,NSMakeRect(0,y,w,112),RTSide(),12,BorderInk());
    CGFloat size=15*[Prefs() integerForKey:@"Scale"]/100.0;
    CGFloat gap=0.95*[Prefs() integerForKey:@"Spacing"];
    CGFloat width=MIN(w-18,round(356+MAX(0,size-15)*7+gap*3));
    NSView *panel=RTBox(_body,NSMakeRect(round((w-width)/2),y+14,width,84),PairColor(0xf9f9f9,0x292929),9,BorderInk());
    RTLabel(panel,@"ni'hao",NSMakeRect(12,11,56,20),15,NO,RTInk());
    RTBox(panel,NSMakeRect(57,12,2,17),ActionInk(),0,nil);
    RTLabel(panel,@"‹    1 / 6    ›",NSMakeRect(width-91,12,87,19),13,NO,RTDetail());
    RTBox(panel,NSMakeRect(9,39,width-18,1),BorderInk(),0,nil);
    NSArray *items=@[@"你好",@"拟好",@"你",@"好",@"尼"];
    CGFloat unit=(width-14)/5;
    RTBox(panel,NSMakeRect(6,44,unit,34),[ActionInk() colorWithAlphaComponent:0.14],6,nil);
    RTBox(panel,NSMakeRect(6,51,3,20),ActionInk(),1.5,nil);
    for(int i=0;i<5;i++){
        CGFloat x=6+i*unit;
        RTLabel(panel,@(i+1).stringValue,NSMakeRect(x+7,53,14,18),12,NO,i?RTDetail():ActionInk());
        NSTextField *word=RTLabel(panel,@"",NSMakeRect(x+21,round(61-size*0.65),unit-21,37),size,NO,RTInk());
        word.attributedStringValue=[[NSAttributedString alloc]initWithString:Output(items[i])
            attributes:@{NSFontAttributeName:RTFace(size,NO),NSKernAttributeName:@(gap),NSForegroundColorAttributeName:RTInk()}];
    }
}
// AppKit owns the views. Rust supplies the same control tree, order and
// ranges as the Win32 renderer, including optional language packs.
typedef struct {
    const char *key,*label,*hint,*values;
    int kind,y,minimum,maximum,step;
} RTControl;
extern int rt_panel(int,bool,bool,int,bool,void *,void (*)(void *,const RTControl *));
- (void)mount:(const RTControl *)r {
    NSString *key=@(r->key),*label=@(r->label),*hint=@(r->hint);
    CGFloat w=NSWidth(_body.bounds),y=r->y;
    switch(r->kind){
        case 0:[self segments:label key:key values:[@(r->values) componentsSeparatedByString:@"\t"] y:y];break;
        case 1:[self toggle:label key:key hint:hint y:y];break;
        case 2:[self step:label key:key hint:hint y:y min:r->minimum max:r->maximum by:r->step];break;
        case 3:[self colors:y];break;
        case 4:[self sample:y];break;
        case 5:
            RTCard(_body,y,58,label,hint,w-218);
            MakeButton(_body,self,_window.pick?@"Press a key…":([Prefs() stringForKey:@"SwitchLabel"]?:@"Caps Lock"),@selector(chooseKey:),NSMakeRect(w-195,y+11,118,36),RTPlain);
            MakeButton(_body,self,_window.pick?@"Cancel":@"Reset",@selector(defaultKey:),NSMakeRect(w-77,y+11,68,36),RTLink);
            break;
        case 6:
            RTBox(_body,NSMakeRect(0,y,w,84),RTSurface(),10,BorderInk());
            RTLabel(_body,label,NSMakeRect(18,y+10,w-36,22),14,YES,RTInk());
            RTLabel(_body,hint,NSMakeRect(18,y+33,w-36,44),13,NO,RTDetail());break;
    }
}
static void mountControl(void *owner,const RTControl *row){[(__bridge Settings *)owner mount:row];}
- (void)controls {
    rt_panel((int)(_quick?_setupStep:_tab),_quick,HasPack(),(int)TranslationDelayMs(),TranslateOnPause(),(__bridge void *)self,mountControl);
}
- (void)selectLocale:(NSPopUpButton *)button {
    [Prefs() setInteger:button.selectedItem.tag forKey:@"Language"];[self notify];[self draw];
}
- (void)packChanged:(NSString *)code added:(BOOL)added {
    [Prefs() setInteger:added?1:0 forKey:[@"Pack." stringByAppendingString:code]];
    if(!added && [Prefs() integerForKey:@"Language"]==PackMode(code))[Prefs() removeObjectForKey:@"Language"];
    [Prefs() setInteger:1+[Prefs() integerForKey:@"PackGeneration"] forKey:@"PackGeneration"];
    [self notify];[self draw];
}
- (void)removePack:(RTButton *)sender {
    NSString *code=sender.identifier;
    NSAlert *ask=[NSAlert new];ask.messageText=Tr(@"Remove language pack?");
    ask.informativeText=Packs()[[@"Pack." stringByAppendingString:code]];
    [ask addButtonWithTitle:Tr(@"Cancel")];[ask addButtonWithTitle:Tr(@"Remove")];
    if(ask.runModal==NSAlertSecondButtonReturn && rt_pack_remove(code.UTF8String))[self packChanged:code added:NO];
}
- (void)addPack:(RTButton *)sender {
    if(_fetchingPack)return;
    NSAlert *ask=[NSAlert new];ask.messageText=Tr(@"Add from GitHub");
    ask.informativeText=Tr(@"Paste a public GitHub repository link. Only install packs from authors you trust.");
    NSTextField *field=[[NSTextField alloc]initWithFrame:NSMakeRect(0,0,336,26)];
    field.placeholderString=@"https://github.com/owner/repository";ask.accessoryView=field;
    [ask.window setInitialFirstResponder:field];
    [ask addButtonWithTitle:Tr(@"Next")];[ask addButtonWithTitle:Tr(@"Cancel")];
    if(ask.runModal!=NSAlertFirstButtonReturn)return;
    NSString *repo=[field.stringValue copy];
    _fetchingPack=YES;[self draw];
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0),^{
        char *data=rt_pack_fetch(repo.UTF8String);
        dispatch_async(dispatch_get_main_queue(),^{
            self->_fetchingPack=NO;[self draw];
            if(data){
                NSArray *header=[[[NSString stringWithUTF8String:data] componentsSeparatedByString:@"\n"].firstObject componentsSeparatedByString:@"\t"];
                NSAlert *confirm=[NSAlert new];confirm.messageText=header[2];
                confirm.informativeText=[NSString stringWithFormat:@"%@\nGitHub · %@",header[1],repo];
                [confirm addButtonWithTitle:Tr(@"Cancel")];[confirm addButtonWithTitle:Tr(@"Install")];
                BOOL save=confirm.runModal==NSAlertSecondButtonReturn;
                BOOL ok=rt_pack_finish(data,save);
                if(!save)return;
                if(ok){[self packChanged:header[1] added:YES];return;}
            }
            NSAlert *failure=[NSAlert new];failure.messageText=Tr(@"Could not add this pack. Check the link and the latest release.");[failure runModal];
        });
    });
}
- (void)languagePacks {
    RTBox(_body,NSMakeRect(0,79,546,138),RTSurface(),10,BorderInk());
    RTLabel(_body,@"Paste a public GitHub repository link. Only install packs from authors you trust.",NSMakeRect(18,96,510,52),14,NO,RTDetail());
    MakeButton(_body,self,_fetchingPack?@"Downloading…":@"Add from GitHub",@selector(addPack:),NSMakeRect(18,159,200,38),RTPrimary);
    int y=229;
    for(NSString *key in PackKeys()){
        RTCard(_body,y,68,Packs()[key],@"Use alongside Chinese and English.",370);
        RTButton *b=MakeButton(_body,self,@"Remove",@selector(removePack:),NSMakeRect(404,y+16,119,36),RTPlain);
        b.identifier=[key substringFromIndex:5];y+=76;
    }
}
- (void)appearancePage {
    [self controls];
    RTLabel(_body,@"Changes apply to your next word.",NSMakeRect(0,605,350,24),12,NO,RTDetail());
    MakeButton(_body,self,@"Restore defaults",@selector(restoreDefaults:),NSMakeRect(407,596,139,33),RTLink);
}
- (void)navigation:(NSArray *)pages {
    NSArray *icons=@[@"paintpalette",@"keyboard",@"arrow.triangle.2.circlepath",@"info.circle",@"externaldrive",@"globe"];
    NSView *side=RTBox(_root,NSMakeRect(0,0,174,656),RTSide(),0,nil);
    RTMark(side,20,27,38);
    RTLabel(side,@"Rustype",NSMakeRect(70,28,95,25),18,YES,RTInk());
    RTLabel(side,@"Full Pinyin",NSMakeRect(70,51,99,18),12,NO,RTDetail());
    for(NSUInteger i=0;i<pages.count;i++){
        RTButton *item=MakeButton(side,self,pages[i],@selector(choosePage:),NSMakeRect(12,97+45*i,150,41),RTNavigation);
        item.symbol=icons[i];item.value=i;item.chosen=_tab==i;
        [item setAccessibilityValue:@(item.chosen)];
    }
    MakeButton(side,self,@"Keyboard Settings",@selector(keyboard:),NSMakeRect(12,551,150,33),RTPlain);
    RTLabel(side,@"Switch keyboards",NSMakeRect(21,588,150,20),12,NO,RTDetail());
    RTLabel(side,[NSString stringWithFormat:@"Rustype   %@",Version()],NSMakeRect(21,619,150,22),12,NO,RTDetail());
}
- (void)draw {
    _window.appearance=Theme();_window.title=Tr(_quick?@"Rustype · Quick setup":@"Rustype Settings");
    _window.backgroundColor=RTPaper();
    NSInteger page=_quick?-1-_setupStep:_tab;
    BOOL changing=page!=_page,resize=!_root || _quick!=(_page<0);
    CGFloat previous=changing?0:_scroll.contentView.bounds.origin.y;
    _page=page;
    NSSize size=_quick?NSMakeSize(534,555):NSMakeSize(780,656);
    if(resize) {
        [_window setContentSize:size];
        if(_window.visible)[_window center];
    }
    [_root removeFromSuperview];
    _root=RTBox(_window.contentView,NSMakeRect(0,0,size.width,size.height),RTPaper(),0,nil);
    _progress=nil;_scroll=nil;
    NSArray *pages=@[@"Appearance",@"Typing",@"Updates",@"About",@"Backup",@"Language packs"];
    if(_quick){
        _body=RTBox(_root,NSMakeRect(24,0,486,555),RTPaper(),0,nil);
        [self setup];
    }else{
        [self navigation:pages];
        _scroll=[[NSScrollView alloc]initWithFrame:NSMakeRect(174,0,606,656)];
        _scroll.hasVerticalScroller=YES;_scroll.autohidesScrollers=YES;
        _scroll.drawsBackground=NO;_scroll.scrollerStyle=NSScrollerStyleOverlay;
        _scroll.borderType=NSNoBorder;
        [_root addSubview:_scroll];
        CGFloat height=_tab==5?MAX(656,250+76*Packs().count):_tab==1?rt_panel(1,false,HasPack(),(int)TranslationDelayMs(),TranslateOnPause(),NULL,NULL):656;
        RTCanvas *doc=[[RTCanvas alloc]initWithFrame:NSMakeRect(0,0,592,height)];
        doc.fill=RTPaper();_scroll.documentView=doc;
        _body=RTBox(doc,NSMakeRect(30,0,546,height),RTPaper(),0,nil);
        RTLabel(_body,pages[_tab],NSMakeRect(0,23,540,38),27,YES,RTInk());
        if(_tab==0)[self appearancePage];
        else if(_tab==1)[self controls];
        else if(_tab==2)[self updates];
        else if(_tab==3)[self about];
        else if(_tab==4)[self backup];
        else [self languagePacks];
        [doc scrollPoint:NSMakePoint(0,MIN(height-656,previous))];
    }
    if(changing && _window.visible && !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion) {
        _body.wantsLayer=YES;
        CABasicAnimation *slide=[CABasicAnimation animationWithKeyPath:@"transform.translation.y"];
        slide.fromValue=@(-6);slide.toValue=@0;slide.duration=0.135;
        slide.timingFunction=[CAMediaTimingFunction functionWithName:kCAMediaTimingFunctionEaseOut];
        [_body.layer addAnimation:slide forKey:@"RustypePage"];
    }
}
- (void)changeKeyboard:(NSButton *)sender {
    NSString *key=sender.identifier;
    if(!_otherKeyboards[key])return;
    BOOL restore=[_removed containsObject:key];
    if(!restore) {
        NSAlert *ask=[NSAlert new];
        ask.messageText=[NSString stringWithFormat:@"%@ · %@",Tr(@"Remove keyboard"),_otherKeyboards[key]];
        ask.informativeText=Tr(@"Remove this input source? Its app stays installed. You can add it back in Keyboard Settings.");
        [ask addButtonWithTitle:Tr(@"Cancel")];
        [ask addButtonWithTitle:Tr(@"Remove")];
        if(ask.runModal!=NSAlertSecondButtonReturn)return;
    }
    if(!ChangeKeyboard(key,restore)){
        NSAlert *failure=[NSAlert new];
        failure.messageText=Tr(@"Keyboard unchanged");
        failure.informativeText=Tr(@"Select Rustype first, then try again or open Keyboard Settings.");
        [failure runModal];return;
    }
    if(restore)[_removed removeObject:key];else [_removed addObject:key];
    [self draw];
}
- (void)otherKeyboards {
    NSScrollView *scroll=[[NSScrollView alloc] initWithFrame:NSMakeRect(0,98,486,320)];
    scroll.hasVerticalScroller=YES;scroll.autohidesScrollers=YES;scroll.drawsBackground=NO;
    RTCanvas *rows=[[RTCanvas alloc]initWithFrame:NSMakeRect(0,0,470,MAX(320,_otherKeyboards.count*64))];
    CGFloat y=0;
    for(NSString *key in [_otherKeyboards.allKeys sortedArrayUsingSelector:@selector(compare:)]){
        BOOL removed=[_removed containsObject:key];
        RTCard(rows,y,58,_otherKeyboards[key],removed?@"Removed from input menu":nil,298);
        RTButton *button=MakeButton(rows,self,removed?@"Add back":@"Remove",@selector(changeKeyboard:),NSMakeRect(335,y+10,120,37),RTPlain);
        button.identifier=key;y+=64;
    }
    scroll.documentView=rows;[_body addSubview:scroll];
    RTLabel(_body,@"You can add keyboards back in Keyboard Settings.",NSMakeRect(0,430,482,38),13,NO,RTDetail());
}
- (void)setup {
    NSArray *titles=@[@"Welcome to Rustype",@"Typing",@"Translations",@"Other Pinyin keyboards"];
    NSArray *hints=@[_selected?@"Rustype is active. Try typing below.":@"Choose your theme and Chinese output. You can change these later in Rustype Settings.",
        (HasPack()?@"Space ends the word and returns to Pinyin.":@"Space ends automatic English and returns to Pinyin."),@"Look up words offline before pressing Space.",
        @"Want to use only Rustype? Removing other keyboards is optional."];
    NSInteger steps=_otherKeyboards.count?4:3;
    RTMark(_body,0,26,44);
    RTLabel(_body,titles[_setupStep],NSMakeRect(58,22,370,29),22,YES,RTInk());
    RTLabel(_body,hints[_setupStep],NSMakeRect(58,52,376,38),13,NO,RTDetail());
    RTBox(_body,NSMakeRect(433,33,53,29),[ActionInk() colorWithAlphaComponent:0.11],6,nil);
    NSTextField *progress=RTLabel(_body,[NSString stringWithFormat:@"%ld / %ld",(long)_setupStep+1,(long)steps],NSMakeRect(433,39,53,20),13,YES,ActionInk());
    progress.alignment=NSTextAlignmentCenter;
    if(!_setupStep){
        [self controls];
        if(!_practice)_practice=[NSTextField textFieldWithString:@""];
        _practice.frame=NSMakeRect(255,412,219,24);_practice.bordered=NO;_practice.drawsBackground=NO;
        _practice.font=RTFace(16,NO);_practice.textColor=RTInk();_practice.focusRingType=NSFocusRingTypeNone;
        [_practice setAccessibilityLabel:Tr(@"Try nihao + Space → 你好")];
        RTBox(_body,NSMakeRect(244,403,242,40),RTSurface(),8,ActionInk());
        RTLabel(_body,@"Try nihao + Space → 你好",NSMakeRect(2,414,238,23),13,NO,RTDetail());
        [_body addSubview:_practice];
        if(!_selected)RTLabel(_body,@"Add Rustype in Keyboard → Text Input → Edit → +. Look under Chinese, Simplified. If it is missing, log out and back in.",NSMakeRect(2,450,481,42),12,NO,RTDetail());
    }else if(_setupStep==1)[self controls];
    else if(_setupStep==3)[self otherKeyboards];
    else {
        [self controls];
        if(TranslationDelayMs()){
            RTBox(_body,NSMakeRect(0,232,486,174),RTSide(),10,BorderInk());
            RTLabel(_body,@"nihao     →     你好    nǐ hǎo    ·    hello / hi",NSMakeRect(20,251,450,28),16,YES,RTInk());
            RTLabel(_body,Output(TranslateOnPause()?@"number     →     数字    ·    shù zì":@"numbe → number     →     数字    ·    shù zì"),NSMakeRect(20,291,450,28),16,YES,RTInk());
            RTLabel(_body,TranslateOnPause()?(HasPack()?@"Pause on the highlighted word or a complete word to look it up offline.":@"Pause on the highlighted word or a complete English word. Only dictionary matches appear."):(HasPack()?@"Hover over a suggestion to look it up offline.":@"Hover over a Chinese or English suggestion. Only dictionary matches appear."),NSMakeRect(20,336,448,59),13,NO,RTDetail());
        }else RTLabel(_body,@"You can turn translations back on in Typing.",NSMakeRect(2,182,466,52),13,NO,RTDetail());
    }
    MakeButton(_body,self,@"Open Keyboard Settings",@selector(keyboard:),NSMakeRect(0,494,181,37),RTLink);
    if(_setupStep)MakeButton(_body,self,@"Back",@selector(previous:),NSMakeRect(298,494,88,37),RTPlain);
    BOOL more=_setupStep+1<steps;
    MakeButton(_body,self,more?@"Next":@"Done",more?@selector(next:):@selector(done:),NSMakeRect(396,494,90,37),RTPrimary);
}
- (void)previous:(id)sender { _window.pick=nil;_setupStep--;[self draw]; }
- (void)next:(id)sender { _window.pick=nil;_setupStep++;[self draw]; }
- (void)reopenSetup:(id)sender {
    if(sender){_otherKeyboards=OtherKeyboards();_removed=[NSMutableSet set];_selected=RustypeSelected();}
    _quick=YES;_setupStep=0;[self draw];
}
- (void)project:(NSButton *)sender {
    NSString *address=@"https://github.com/poopsterbate/Rustype";
    if(sender.action==@selector(licenses:))
        address=[address stringByAppendingString:@"/blob/main/README.md#data-and-licenses--%E6%95%B0%E6%8D%AE%E4%B8%8E%E8%AE%B8%E5%8F%AF"];
    if(![NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:address]]) {
        NSAlert *alert=[NSAlert new];alert.messageText=Tr(@"Couldn’t open the link");
        alert.informativeText=address;[alert beginSheetModalForWindow:_window completionHandler:nil];
    }
}
- (void)licenses:(NSButton *)sender { [self project:sender]; }
- (void)about {
    RTBox(_body,NSMakeRect(0,79,546,82),RTSurface(),12,BorderInk());
    RTMark(_body,18,96,48);
    RTLabel(_body,@"Rustype Chinese Pinyin",NSMakeRect(81,98,366,25),18,YES,RTInk());
    RTLabel(_body,@"Made with Love by V-技术  ·  GPLv3",NSMakeRect(81,126,360,23),13,NO,RTDetail());
    RTBox(_body,NSMakeRect(445,105,81,30),[ActionInk() colorWithAlphaComponent:0.1],6,nil);
    RTLabel(_body,[@"v" stringByAppendingString:Version()],NSMakeRect(445,112,81,20),13,YES,ActionInk()).alignment=NSTextAlignmentCenter;
    RTLabel(_body,@"Privacy policy",NSMakeRect(0,185,500,25),18,YES,RTInk());
    RTBox(_body,NSMakeRect(0,220,546,300),RTSurface(),12,BorderInk());
    RTLabel(_body,@"Typing and translation",NSMakeRect(18,237,510,22),14,YES,RTInk());
    RTLabel(_body,@"Suggestions and translations run on this device. Rustype skips fields marked as protected. It sends no typing data or usage analytics.",NSMakeRect(18,261,510,55),13,NO,RTDetail());
    RTLabel(_body,@"Local learning",NSMakeRect(18,319,510,22),14,YES,RTInk());
    RTLabel(_body,@"To rank suggestions, Rustype saves confirmed Chinese choices, their Pinyin and usage on this device. Uninstalling keeps this history.",NSMakeRect(18,343,510,53),13,NO,RTDetail());
    RTLabel(_body,@"~/Library/Application Support/Rustype/choices.sqlite3",NSMakeRect(18,392,510,21),12,NO,RTDetail());
    RTLabel(_body,@"Update checks",NSMakeRect(18,427,510,22),14,YES,RTInk());
    RTLabel(_body,@"By default, Rustype checks GitHub every 15 minutes. Download servers can see your IP address. Turn off automatic checks in Updates.",NSMakeRect(18,451,510,57),13,NO,RTDetail());
    MakeButton(_body,self,@"View on GitHub",@selector(project:),NSMakeRect(0,538,144,38),RTPrimary);
    MakeButton(_body,self,@"Licenses",@selector(licenses:),NSMakeRect(155,538,136,38),RTPlain);
    MakeButton(_body,self,@"Quick setup",@selector(reopenSetup:),NSMakeRect(302,538,131,38),RTPlain);
}
- (void)backup {
    for(int i=0;i<2;i++) {
        CGFloat y=79+76*i;
        RTCard(_body,y,68,i?@"Preferences":@"Personal dictionary",
            i?@"Appearance, language and typing options.":@"Merge learned words and usage counts.",305);
        MakeButton(_body,self,@"Import",@selector(pickBackup:),NSMakeRect(332,y+16,94,36),RTPlain).value=2*i+1;
        MakeButton(_body,self,@"Export",@selector(pickBackup:),NSMakeRect(435,y+16,94,36),RTPlain).value=2*i;
    }
    RTBox(_body,NSMakeRect(0,241,546,175),RTSurface(),12,BorderInk());
    RTLabel(_body,@"Keep your backup private",NSMakeRect(18,259,510,24),15,YES,RTInk());
    RTLabel(_body,@"Files are readable text. Save them in a private folder. Rustype does not upload them.",NSMakeRect(18,292,510,46),13,NO,RTDetail());
    RTLabel(_body,@"Windows and Mac share the same format. Shortcuts, update settings and system keyboards stay unchanged.",NSMakeRect(18,344,510,55),13,NO,RTDetail());
}
- (void)pickBackup:(RTButton *)button {
    int op=(int)button.value;
    BOOL words=op<2,read=op%2;
    NSString *ext=words?@"rtwords":@"rtprefs";
    NSSavePanel *panel=read?NSOpenPanel.openPanel:NSSavePanel.savePanel;
    panel.allowedContentTypes=@[[UTType typeWithFilenameExtension:ext]];
    if(!read)panel.nameFieldStringValue=words?@"Rustype-words.rtwords":@"Rustype-settings.rtprefs";
    if([panel runModal]!=NSModalResponseOK || !panel.URL.isFileURL)return;
    if(read) {
        NSAlert *confirm=[NSAlert new];confirm.messageText=Tr(@"Import");
        confirm.informativeText=Tr(words?@"Merge this dictionary? Existing words are kept.":@"Replace appearance and typing preferences with this backup?");
        [confirm addButtonWithTitle:Tr(@"Cancel")];[confirm addButtonWithTitle:Tr(@"Import")];
        if(confirm.runModal!=NSAlertSecondButtonReturn)return;
    }
    NSArray *keys=[@[@"Theme",@"Accent",@"Scale",@"Spacing",@"Traditional",@"AutoEnglish",@"Completions",@"Emoji",
        @"SwitchPopup",@"IdleSeconds",RTDelayKey,@"HoverMs",@"TranslateOnPause",@"Language"] arrayByAddingObjectsFromArray:PackKeys()];
    NSMutableData *values=[NSMutableData dataWithLength:keys.count*sizeof(int32_t)];
    int32_t *p=values.mutableBytes;
    for(NSUInteger i=0;i<keys.count;i++)if(i!=1)p[i]=(int32_t)[Prefs() integerForKey:keys[i]];
    NSColor *c=[Prefs() dataForKey:@"Accent"]?[Accent() colorUsingColorSpace:NSColorSpace.sRGBColorSpace]:nil;
    p[1]=c?(int32_t)((lround(c.redComponent*255)<<16)|(lround(c.greenComponent*255)<<8)|lround(c.blueComponent*255)):-1;
    NSString *lib=[NSString stringWithFormat:@"/Library/Input Methods/Rustype.app/Contents/Frameworks/RustypeEngine-%@.dylib",Version()];
    NSString *path=panel.URL.path;
    NSWindow *owner=_window;
    NSAlert *progress=[NSAlert new];progress.messageText=Tr(@"Backup");
    [progress addButtonWithTitle:Tr(read?@"Import":@"Export")].enabled=NO;
    [progress beginSheetModalForWindow:owner completionHandler:nil];
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0),^{
        void *handle=dlopen(lib.fileSystemRepresentation,RTLD_NOW|RTLD_LOCAL|RTLD_FIRST);
        int (*run)(const char *,uint32_t,int32_t *,size_t)=handle?dlsym(handle,"rt_transfer"):NULL;
        BOOL ok=run && run(path.fileSystemRepresentation,op,values.mutableBytes,keys.count);
        if(handle)dlclose(handle);
        dispatch_async(dispatch_get_main_queue(),^{
            [owner endSheet:progress.window];
            if(ok && op==3) {
                const int32_t *v=values.bytes;
                for(NSUInteger i=0;i<keys.count;i++)if(i!=1)[Prefs() setInteger:v[i] forKey:keys[i]];
                if(v[1]<0)[Prefs() removeObjectForKey:@"Accent"];
                else {
                    NSColor *color=[NSColor colorWithSRGBRed:((v[1]>>16)&255)/255.0 green:((v[1]>>8)&255)/255.0 blue:(v[1]&255)/255.0 alpha:1];
                    NSData *data=[NSKeyedArchiver archivedDataWithRootObject:color requiringSecureCoding:YES error:nil];
                    if(data)[Prefs() setObject:data forKey:@"Accent"];
                }
                [self notify];[self draw];
            }
            NSAlert *result=[NSAlert new];result.messageText=Tr(@"Backup");
            result.informativeText=Tr(ok?(read?@"Import complete.":@"Export complete."):@"Transfer failed. Check the file, folder and installed version, then try again.");
            [result beginSheetModalForWindow:owner completionHandler:nil];
        });
    });
}
- (void)automatic:(RTButton *)sender {
    // This is a machine-wide setting. Only fixed file names are used.
    NSString *command=!sender.chosen?
        @"do shell script \"/bin/rm -f '/Library/Application Support/Rustype/PauseUpdates'\" with administrator privileges":
        @"do shell script \"/usr/bin/touch '/Library/Application Support/Rustype/PauseUpdates'\" with administrator privileges";
    NSAppleScript *script=[[NSAppleScript alloc] initWithSource:command];
    [script executeAndReturnError:nil];
    [self draw];
}
- (void)updates {
    RTBox(_body,NSMakeRect(0,79,546,172),RTSurface(),11,BorderInk());
    NSString *symbol=_failure?@"exclamationmark.triangle":_success?@"checkmark":
        _expected?@"arrow.down":@"arrow.triangle.2.circlepath";
    NSColor *color=_failure?NSColor.systemOrangeColor:_success?NSColor.systemGreenColor:ActionInk();
    RTBox(_body,NSMakeRect(20,101,42,42),[color colorWithAlphaComponent:0.11],21,nil);
    NSImageView *icon=[NSImageView imageViewWithImage:[NSImage imageWithSystemSymbolName:symbol accessibilityDescription:nil]];
    icon.frame=NSMakeRect(32,113,18,18);icon.imageScaling=NSImageScaleProportionallyUpOrDown;
    icon.contentTintColor=color;[_body addSubview:icon];
    RTLabel(_body,@"Rustype Chinese Pinyin",NSMakeRect(76,99,448,25),18,YES,RTInk());
    RTLabel(_body,@"macOS",NSMakeRect(76,125,448,18),13,NO,RTDetail());
    RTLabel(_body,_status?:@"Ready to check for updates.",NSMakeRect(20,153,510,43),13,NO,RTInk());
    RTLabel(_body,[NSString stringWithFormat:@"%@    %@",Tr(@"Installed version"),Version()],NSMakeRect(20,207,236,21),13,NO,RTDetail());
    if(_busy && _expected) {
        _progress=[[NSProgressIndicator alloc] initWithFrame:NSMakeRect(247,208,272,16)];
        _progress.indeterminate=NO;_progress.minValue=0;_progress.maxValue=_length;
        _progress.doubleValue=_download.countOfBytesReceived;[_body addSubview:_progress];
    }else MakeButton(_body,self,_expected?@"Install update":_failure?@"Retry":@"Check for updates",@selector(update:),NSMakeRect(332,195,195,38),RTPrimary).enabled=!_busy;
    [self toggle:@"Automatic updates" key:@"Automatic" hint:@"Check every 15 minutes and install signed releases." y:267];
    if(!_busy && [self inputProcesses].count) {
        RTCard(_body,343,72,@"Reload input method",@"Typing updates apply automatically after a pause.",505);
        MakeButton(_body,self,@"Reload input method",@selector(reloadInput:),NSMakeRect(347,348,182,29),RTLink);
    }
    RTLabel(_body,@"Updates are verified before the macOS installer opens.",NSMakeRect(6,435,520,44),13,NO,RTDetail());
}
- (NSArray<NSRunningApplication *> *)inputProcesses {
    NSMutableArray *apps=[NSMutableArray array];
    for(NSRunningApplication *app in [NSRunningApplication runningApplicationsWithBundleIdentifier:@"io.github.poopsterbate.inputmethod.Rustype"]){
        if(!app.terminated && [app.executableURL.path isEqual:@"/Library/Input Methods/Rustype.app/Contents/MacOS/Rustype"])
            [apps addObject:app];
    }
    return apps;
}
// Only needed when migrating the pre-1.2.3 server, or for an incompatible
// host change. Never stop an active input source or terminate the editor.
- (void)reloadInput:(id)sender {
    TISInputSourceRef current=TISCopyCurrentKeyboardInputSource();
    NSString *identifier=current?(__bridge NSString *)TISGetInputSourceProperty(current,kTISPropertyInputSourceID):nil;
    NSString *bundle=current?(__bridge NSString *)TISGetInputSourceProperty(current,kTISPropertyBundleID):nil;
    BOOL safe=identifier.length && ![identifier hasPrefix:@"io.github.poopsterbate.inputmethod.Rustype"] &&
              ![bundle isEqual:@"io.github.poopsterbate.inputmethod.Rustype"];
    if(current)CFRelease(current);
    if(!safe){
        _status=@"Switch to a different keyboard first, then click Reload input method.";
    }else{
        BOOL ok=YES;
        for(NSRunningApplication *app in [self inputProcesses])if(![app terminate])ok=NO;
        _status=ok?@"Select Rustype again in the input menu to use the installed version.":@"Quit Rustype in Activity Monitor, then select it in the input menu.";
    }
    [self draw];
}
- (BOOL)capturePages {
    NSString *folder=NSProcessInfo.processInfo.environment[@"RUSTYPE_PREVIEWS"];
    if(!folder.length)return YES;
    for(NSNumber *theme in @[@1,@2]) {
        for(int page=0;page<10;page++){
            NSInteger lang=(page==0 && theme.intValue==1)?2:(page==1 || page==5?3:1);
            [Prefs() removeVolatileDomainForName:NSArgumentDomain];
            [Prefs() setVolatileDomain:@{@"Theme":theme,@"Language":@(lang),@"SwitchPopup":@YES,@"Scale":@100,@"TranslateOnPause":@YES,@"HoverMs":@700} forName:NSArgumentDomain];
            _quick=page>=4 && page<8;_tab=page==8?4:page==9?5:page%4;_setupStep=page%4;_selected=YES;
            _otherKeyboards=@{@"example":@"Pinyin – Simplified"};
            [self draw];[_window.contentView layoutSubtreeIfNeeded];
            NSBitmapImageRep *rep=[_root bitmapImageRepForCachingDisplayInRect:_root.bounds];
            if(!rep)return NO;
            [_root cacheDisplayInRect:_root.bounds toBitmapImageRep:rep];
            NSString *name=[NSString stringWithFormat:@"settings-%@-%d.png",theme,page];
            NSData *data=[rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
            if(![data writeToFile:[folder stringByAppendingPathComponent:name] atomically:YES])return NO;
        }
    }
    _otherKeyboards=nil;_quick=NO;_selected=NO;_setupStep=0;_tab=0;
    [Prefs() removeVolatileDomainForName:NSArgumentDomain];
    return YES;
}
- (BOOL)verifyPages {
    [self createWindow];
    if(!OtherPinyin(@"com.apple.inputmethod.SCIM.ITABC",@"Pinyin",@[]) ||
       OtherPinyin(RTInputID,@"Pinyin",@[@"zh-Hans"]) ||
       OtherPinyin(@"other",@"Wubi",@[@"zh-Hans"]) ||
       OtherPinyin(@"other",@"Pinyin",@[@"zh-Hant"]))return NO;
    if(SuggestionDelayMs()!=0 || TranslationDelayMs()!=700 || !TranslateOnPause())return NO;
    if(![self capturePages])return NO;
    for(_tab=0;_tab<6;_tab++) {
        [self draw];
        if(_root.subviews.count!=2 || !_scroll || !_body.subviews.count)return NO;
    }
    // Test the real controls with process-local defaults. Do not write to
    // the builder's preferences or send a system-wide change notification.
    _tab=1;
    for(NSNumber *language in @[@1,@2,@3]){
        for(NSNumber *ms in @[@0,@300,@650,@1000]){
            [Prefs() removeVolatileDomainForName:NSArgumentDomain];
            [Prefs() setVolatileDomain:@{RTDelayKey:ms,@"Language":language,@"IdleSeconds":@3} forName:NSArgumentDomain];
            if(!ms.integerValue) {
                [self reopenSetup:nil];
                for(int i=0;i<3;i++){
                    SEL target=i==2?@selector(done:):@selector(next:);
                    BOOL button=NO,option=NO;
                    for(NSView *child in _body.subviews) {
                        if([child isKindOfClass:NSButton.class] && ((NSButton *)child).action==target)button=YES;
                        if([child.identifier isEqual:@[@"Traditional",RTDelayKey,@"Translations"][i]])option=YES;
                    }
                    if(!button || !option)return NO;
                    if(i<2)[self next:nil];
                }
                [self previous:nil];if(_setupStep!=1)return NO;
                _otherKeyboards=@{@"example":@"Pinyin"};_setupStep=3;[self draw];
                BOOL list=NO;
                for(NSView *view in _body.subviews)if([view isKindOfClass:NSScrollView.class])list=YES;
                if(!list || !_practice)return NO;
                _otherKeyboards=nil;
                _quick=NO;_tab=3;[self draw];
                BOOL policy=NO,project=NO,licenses=NO,icon=NO;
                for(NSView *child in _body.subviews) {
                    if([child isKindOfClass:NSImageView.class] && [[(NSImageView *)child image] isValid])icon=YES;
                    if([child isKindOfClass:NSTextField.class]) {
                        NSTextField *field=(NSTextField *)child;
                        if([field.stringValue isEqual:Tr(@"Privacy policy")])policy=YES;
                        if(field.fittingSize.height>NSHeight(field.frame)+2)return NO;
                    }
                    if([child isKindOfClass:NSButton.class]){
                        SEL action=((NSButton *)child).action;
                        if(action==@selector(project:))project=YES;
                        if(action==@selector(licenses:))licenses=YES;
                    }
                }
                if(!icon || !policy || !project || !licenses)return NO;
                _tab=1;
            }
            [self draw];
            BOOL readout=NO;
            NSUInteger valid=0,hover=0;
            NSString *expected=[NSString stringWithFormat:@"%@ %@",ms,Tr(@"ms")];
            for(NSView *child in _body.subviews){
                if([child isKindOfClass:RTButton.class]){
                    RTButton *step=(RTButton *)child;
                    NSInteger sign=[step.title isEqual:@"+"]?1:-1;
                    if([step.identifier isEqual:@"HoverMs"] && step.value==700+100*sign)hover++;
                    if([step.identifier isEqual:RTDelayKey] && step.kind==RTStep && step.action==@selector(setOption:) &&
                       step.value==MAX(0,MIN(1000,ms.integerValue+50*sign)) && step.enabled==(step.value!=ms.integerValue))valid++;
                }
                if([child isKindOfClass:NSTextField.class] && [[(NSTextField *)child stringValue] isEqual:expected])
                    readout=YES;
            }
            if(valid!=2 || hover!=2 || !readout || [Prefs() integerForKey:@"IdleSeconds"]!=3)return NO;
        }
    }
    [Prefs() removeVolatileDomainForName:NSArgumentDomain];
    puts("English suggestion delay controls passed in all three built-in languages, including immediate and maximum.");
    _tab=2;_busy=YES;_expected=[NSData data];_length=100;[self draw];
    return _progress && !_progress.indeterminate;
}
- (void)resetColor:(id)sender {
    [Prefs() removeObjectForKey:@"Accent"];[self notify];[self draw];
}
- (void)done:(id)sender {
    _practice=nil;_otherKeyboards=nil;_removed=nil;
    [Prefs() setBool:YES forKey:@"Started"];_quick=NO;[self notify];[self draw];
}
- (void)keyboard:(id)sender {
    [NSWorkspace.sharedWorkspace openURL:[NSURL URLWithString:@"x-apple.systempreferences:com.apple.Keyboard-Settings.extension"]];
}
- (void)update:(id)sender {
    if(_busy)return;
    _busy=YES;_failure=NO;_success=NO;
    BOOL install=(_expected!=nil);
    _status=install?@"Downloading…":@"Checking for updates…";[self draw];
    NSURL *url=[NSURL URLWithString:[source stringByAppendingString:install?@"Rustype.pkg":@"RustypeMac.update"]];
    NSData *expected=_expected;
    NSUInteger size=_length;
    NSURLSessionDownloadTask *task=[NSURLSession.sharedSession downloadTaskWithURL:url completionHandler:^(NSURL *file,NSURLResponse *response,NSError *error){
        BOOL ok=!error && file && [(NSHTTPURLResponse *)response statusCode]==200 && [response.URL.scheme isEqual:@"https"];
        NSData *hash=nil;NSURL *local=nil;
        NSString *message=@"Unable to check for updates. Check your connection and try again.";
        NSUInteger total=0;
        if(ok && install){
            if(ValidPackage(file,expected,size)){
                NSURL *folder=[[NSURL fileURLWithPath:NSTemporaryDirectory()] URLByAppendingPathComponent:NSUUID.UUID.UUIDString];
                NSFileManager *fm=NSFileManager.defaultManager;
                if([fm createDirectoryAtURL:folder withIntermediateDirectories:YES attributes:@{NSFilePosixPermissions:@0700} error:nil]){
                    NSURL *target=[folder URLByAppendingPathComponent:@"Rustype.pkg"];
                    if([fm moveItemAtURL:file toURL:target error:nil]){local=target;message=@"Download verified. Follow the installer. Finish your word to switch engines.";}
                }
            }else message=@"The installer does not match its signed release.";
        }else if(ok){
            NSString *version=nil;
            NSData *manifest=[NSData dataWithContentsOfURL:file options:NSDataReadingMappedIfSafe error:nil];
            hash=SignedRelease(manifest,&version,&total);
            if(!hash)message=@"The publisher signature is invalid.";
            else if([version compare:Version() options:NSNumericSearch]!=NSOrderedDescending){message=@"You're up to date.";hash=nil;}
            else message=[Tr(@"Version {0} is available.") stringByReplacingOccurrencesOfString:@"{0}" withString:version];
        }
        dispatch_async(dispatch_get_main_queue(),^{
            [self->_progressTimer invalidate];self->_progressTimer=nil;self->_download=nil;
            self->_expected=hash;self->_length=total;self->_busy=NO;self->_status=message;
            self->_success=local!=nil || [message isEqual:@"You're up to date."];
            self->_failure=!self->_success && !hash;
            if(self->_tab==2)[self draw];
            if(local)[NSWorkspace.sharedWorkspace openURL:local];
        });
    }];
    if(install) {
        _download=task;
        __weak Settings *weakSelf=self;
        _progressTimer=[NSTimer scheduledTimerWithTimeInterval:0.2 repeats:YES block:^(NSTimer *timer){
            Settings *controller=weakSelf;
            if(!controller){[timer invalidate];return;}
            controller->_progress.doubleValue=controller->_download.countOfBytesReceived;
        }];
    }
    [task resume];
}
@end
int rt_settings(bool firstInstall,bool test){
    @autoreleasepool {
        if(firstInstall && [Prefs() boolForKey:@"Started"])return 0;
        if(test){
            if(![NSBundle.mainBundle pathForResource:@"ui" ofType:@"tsv"] || ![NSBundle.mainBundle pathForResource:@"publisher" ofType:@"der"])return 1;
            [NSApplication sharedApplication];
            if(![[Settings new] verifyPages])return 2;
            puts("Settings bundle resources passed. Quick setup, typing field, optional Pinyin list, all tabs and update progress passed.");return 0;
        }
        [NSApplication sharedApplication]; Settings *delegate=[Settings new];
        NSApp.delegate=delegate;
        NSMenu *menu=[NSMenu new];NSMenuItem *app=[menu addItemWithTitle:@"Rustype" action:NULL keyEquivalent:@""];
        app.submenu=[NSMenu new];[app.submenu addItemWithTitle:Tr(@"Close") action:@selector(terminate:) keyEquivalent:@"q"];
        NSApp.mainMenu=menu;[NSApp run];(void)delegate;
    }
    return 0;
}
