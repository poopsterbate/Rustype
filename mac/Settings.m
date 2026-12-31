#import "Common.h"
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

@interface UpdateCard : NSView
@end
@implementation UpdateCard
- (void)drawRect:(NSRect)rect {
    NSBezierPath *path=[NSBezierPath bezierPathWithRoundedRect:NSInsetRect(self.bounds,0.5,0.5) xRadius:12 yRadius:12];
    [NSColor.controlBackgroundColor setFill];[path fill];
    [NSColor.separatorColor setStroke];[path stroke];
}
- (void)viewDidChangeEffectiveAppearance {
    [super viewDidChangeEffectiveAppearance];self.needsDisplay=YES;
}
@end

@interface Settings : NSObject <NSApplicationDelegate>
- (BOOL)verifyPages;
@end
@implementation Settings {
    PickerWindow *_window;
    NSView *_body;
    NSSegmentedControl *_tabs;
    NSInteger _tab,_page,_language,_setupStep;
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
- (void)setOption:(NSControl *)sender {
    NSString *key=sender.identifier;
    if([sender isKindOfClass:NSSegmentedControl.class]){
        NSInteger index=((NSSegmentedControl *)sender).selectedSegment;
        if([key isEqual:@"Tab"]){_window.pick=nil;_tab=index;[self draw];return;}
        if([key isEqual:@"Translations"]) {
            if(!index)[Prefs() setInteger:0 forKey:@"HoverMs"];
            else {
                if(!TranslationDelayMs())[Prefs() setInteger:700 forKey:@"HoverMs"];
                [Prefs() setBool:index==2 forKey:@"TranslateOnPause"];
            }
        }else [Prefs() setInteger:index forKey:key];
    }else if([sender isKindOfClass:NSButton.class]){
        [Prefs() setBool:((NSButton *)sender).state==NSControlStateValueOn forKey:key];
        [self notify];return;
    }else if([sender isKindOfClass:NSColorWell.class]){
        NSData *data=[NSKeyedArchiver archivedDataWithRootObject:((NSColorWell *)sender).color requiringSecureCoding:YES error:nil];
        if(data)[Prefs() setObject:data forKey:@"Accent"];
        [self notify];return;
    }else [Prefs() setInteger:sender.integerValue forKey:key];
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
- (void)label:(NSString *)value y:(CGFloat)y width:(CGFloat)width size:(CGFloat)size bold:(BOOL)bold {
    NSTextField *label=[NSTextField wrappingLabelWithString:Tr(value)];
    label.font=bold?[NSFont boldSystemFontOfSize:size]:[NSFont systemFontOfSize:size];
    label.textColor=bold || size>=13?NSColor.labelColor:NSColor.secondaryLabelColor;
    label.frame=NSMakeRect(26,y-(size<13?32:4),width,size<13?52:26);
    [_body addSubview:label];
}
- (void)segments:(NSString *)title key:(NSString *)key values:(NSArray *)values y:(CGFloat)y {
    if(title)[self label:title y:y width:173 size:13 bold:NO];
    NSMutableArray *names=[NSMutableArray array];
    for(NSString *s in values)[names addObject:Tr(s)];
    NSSegmentedControl *bar=[NSSegmentedControl segmentedControlWithLabels:names trackingMode:NSSegmentSwitchTrackingSelectOne target:self action:@selector(setOption:)];
    bar.identifier=key;
    bar.selectedSegment=title?[Prefs() integerForKey:key]:_tab;
    if([key isEqual:@"Translations"])bar.selectedSegment=!TranslationDelayMs()?0:TranslateOnPause()?2:1;
    bar.frame=NSMakeRect(title?192:57,y-4,title?330:434,29);
    bar.segmentDistribution=NSSegmentDistributionFill;
    if(title)[_body addSubview:bar];
    else { _tabs=bar;[_window.contentView addSubview:bar]; }
}
- (void)button:(NSString *)title action:(SEL)action x:(CGFloat)x y:(CGFloat)y width:(CGFloat)width {
    NSButton *b=[NSButton buttonWithTitle:Tr(title) target:self action:action];
    b.frame=NSMakeRect(x,y,width,34);
    if(action==@selector(update:)){b.enabled=!_busy;b.keyEquivalent=@"\r";}
    [_body addSubview:b];
}
- (void)colors:(CGFloat)y {
    [self label:@"Accent color" y:y width:172 size:13 bold:NO];
    NSColorWell *well=[[NSColorWell alloc]initWithFrame:NSMakeRect(444,y-5,76,30)];
    well.color=Accent();well.identifier=@"Accent";well.target=self;well.action=@selector(setOption:);
    well.toolTip=Tr(@"Custom color");[_body addSubview:well];
    [self button:@"System" action:@selector(resetColor:) x:192 y:y-7 width:116];
    [self button:@"Blue" action:@selector(blue:) x:312 y:y-7 width:104];
}
- (void)blue:(id)sender {
    [Prefs() setObject:[NSKeyedArchiver archivedDataWithRootObject:[NSColor colorWithSRGBRed:0.08 green:0.46 blue:0.83 alpha:1] requiringSecureCoding:YES error:nil] forKey:@"Accent"];
    [self notify];[self draw];
}
- (void)toggle:(NSString *)title key:(NSString *)key y:(CGFloat)y {
    NSButton *button=[NSButton checkboxWithTitle:Tr(title) target:self action:@selector(setOption:)];
    button.frame=NSMakeRect(24,y,490,26);button.identifier=key;
    button.state=[Prefs() boolForKey:key]?NSControlStateValueOn:NSControlStateValueOff;
    [_body addSubview:button];
}
- (void)step:(NSString *)title key:(NSString *)key min:(NSInteger)min max:(NSInteger)max increment:(NSInteger)by y:(CGFloat)y {
    [self label:title y:y width:350 size:13 bold:NO];
    NSStepper *step=[[NSStepper alloc]initWithFrame:NSMakeRect(498,y-3,22,28)];
    step.minValue=min;step.maxValue=max;step.increment=by;step.valueWraps=NO;
    BOOL delay=[key isEqual:RTDelayKey];
    step.integerValue=delay?SuggestionDelayMs():[Prefs() integerForKey:key];step.identifier=key;
    [step setAccessibilityLabel:Tr(title)];
    if(delay)step.toolTip=Tr(@"Set to 0 ms for immediate suggestions.");
    step.target=self;step.action=@selector(setOption:);
    if([key isEqual:@"HoverMs"])step.toolTip=Tr(TranslateOnPause()?@"Pause on a word or hover over a suggestion.":@"Move the pointer over a suggestion and wait.");
    NSString *suffix=(delay || [key isEqual:@"HoverMs"])?Tr(@"ms"):min==0?Tr(@"sec"):@"%";
    NSTextField *value=[NSTextField labelWithString:(delay || step.integerValue)?[NSString stringWithFormat:@"%ld %@",(long)step.integerValue,suffix]:Tr(@"Off")];
    value.frame=NSMakeRect(395,y,94,20);value.alignment=NSTextAlignmentRight;
    [_body addSubview:step];[_body addSubview:value];
}
- (void)draw {
    _window.appearance=Theme();_window.title=Tr(_quick?@"Welcome to Rustype":@"Rustype Settings");
    NSInteger page=_quick?-1-_setupStep:_tab;
    BOOL changing=page!=_page;_page=page;
    [_body removeFromSuperview];_progress=nil;
    _body=[[NSView alloc]initWithFrame:NSMakeRect(0,0,548,_quick?470:396)];
    [_window.contentView addSubview:_body];
    if(_tabs && (_quick || _language!=Language())){[_tabs removeFromSuperview];_tabs=nil;}
    if(!_quick && !_tabs){
        _language=Language();
        [self segments:nil key:@"Tab" values:@[@"Appearance",@"Typing",@"Updates",@"About"] y:410];
    }
    _tabs.selectedSegment=_tab;
    if(_quick) {
        [self setup];
    }else if(_tab==0) {
        [self segments:@"Language" key:@"Language" values:@[@"System",@"English",@"简体中文",@"繁體中文"] y:350];
        [self segments:@"Theme" key:@"Theme" values:@[@"System",@"Light",@"Dark"] y:300];
        [self colors:247];
        [self step:@"Candidate size" key:@"Scale" min:80 max:180 increment:10 y:195];
        [self segments:@"Character spacing" key:@"Spacing" values:@[@"Compact",@"Regular",@"Wide"] y:144];
        NSTextField *sample=[NSTextField labelWithString:@""];
        sample.attributedStringValue=[[NSAttributedString alloc]initWithString:Output(@"你好   中国   世界")
            attributes:@{NSFontAttributeName:[NSFont systemFontOfSize:16*[Prefs() integerForKey:@"Scale"]/100.0],
                NSKernAttributeName:@([Prefs() integerForKey:@"Spacing"]*1.5), NSForegroundColorAttributeName:Accent()}];
        sample.frame=NSMakeRect(25,69,488,45);sample.alignment=NSTextAlignmentCenter;[_body addSubview:sample];
        [self button:@"Open Keyboard Settings" action:@selector(keyboard:) x:166 y:22 width:216];
    }else if(_tab==1) {
        [self segments:@"Chinese output" key:@"Traditional" values:@[@"简体  Simplified",@"繁體  Traditional"] y:356];
        [self typing:316];
        [self translations:56];
    }else if(_tab==2) {
        [self updates];
    }else [self about];
    if(changing && _window.visible && !NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion) {
        _body.wantsLayer=YES;
        CABasicAnimation *slide=[CABasicAnimation animationWithKeyPath:@"transform.translation.y"];
        slide.fromValue=@(-6);slide.toValue=@0;slide.duration=0.135;
        slide.timingFunction=[CAMediaTimingFunction functionWithName:kCAMediaTimingFunctionEaseOut];
        [_body.layer addAnimation:slide forKey:@"RustypePage"];
    }
}
- (void)typing:(CGFloat)y {
    [self label:@"Switch Chinese / English" y:y width:240 size:13 bold:NO];
    [self button:_window.pick?@"Press a key…":([Prefs() stringForKey:@"SwitchLabel"]?:@"Caps Lock") action:@selector(chooseKey:) x:269 y:y-7 width:158];
    [self button:_window.pick?@"Cancel":@"Reset" action:@selector(defaultKey:) x:433 y:y-7 width:90];
    CGFloat gap=_quick?54:36;
    if(!_quick)[self toggle:@"Show language on switch" key:@"SwitchPopup" y:(y-=gap)];
    [self toggle:@"Automatic English" key:@"AutoEnglish" y:(y-=gap)];
    if(!_quick)[self step:@"Return to Pinyin after a pause" key:@"IdleSeconds" min:0 max:60 increment:1 y:(y-=gap)];
    [self toggle:@"English suggestions" key:@"Completions" y:(y-=gap)];
    [self step:@"English suggestion delay" key:RTDelayKey min:0 max:RTMaxDelay increment:RTDelayStep y:(y-=gap)];
    [self toggle:@"Emoji suggestions" key:@"Emoji" y:y-gap];
}
- (void)translations:(CGFloat)y {
    [self segments:@"Translations" key:@"Translations" values:@[@"Off",@"Hover only",@"On pause"] y:y];
    if(TranslationDelayMs())[self step:@"Translation delay" key:@"HoverMs" min:100 max:2000 increment:100 y:y-(_quick?52:37)];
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
    NSScrollView *scroll=[[NSScrollView alloc] initWithFrame:NSMakeRect(24,100,500,236)];
    scroll.hasVerticalScroller=YES;scroll.drawsBackground=NO;
    CGFloat y=MAX(236,_otherKeyboards.count*48);
    NSView *rows=[[NSView alloc] initWithFrame:NSMakeRect(0,0,470,y)];
    for(NSString *key in [_otherKeyboards.allKeys sortedArrayUsingSelector:@selector(compare:)]){
        y-=48;
        BOOL removed=[_removed containsObject:key];
        NSTextField *name=[NSTextField labelWithString:_otherKeyboards[key]];
        name.frame=NSMakeRect(2,y+12,318,24);
        if(removed)name.textColor=NSColor.secondaryLabelColor;
        [rows addSubview:name];
        NSButton *button=[NSButton buttonWithTitle:Tr(removed?@"Add back":@"Remove") target:self action:@selector(changeKeyboard:)];
        button.frame=NSMakeRect(325,y+7,140,34);button.identifier=key;
        [rows addSubview:button];
    }
    scroll.documentView=rows;
    [rows scrollPoint:NSMakePoint(0,NSHeight(rows.frame))];
    [_body addSubview:scroll];
    [self label:@"You can add keyboards back in Keyboard Settings." y:82 width:492 size:12 bold:NO];
}
- (void)setup {
    NSArray *titles=@[@"Welcome to Rustype",@"Typing",@"Translations",@"Other Pinyin keyboards"];
    NSArray *hints=@[_selected?@"Rustype is active. Try typing below.":@"Choose your theme and Chinese output. You can change these later in Rustype Settings.",
        @"Space ends automatic English and returns to Pinyin.",@"Look up words offline before pressing Space.",
        @"Want to use only Rustype? Removing other keyboards is optional."];
    NSInteger steps=_otherKeyboards.count?4:3;
    [self label:titles[_setupStep] y:405 width:410 size:21 bold:YES];
    NSTextField *progress=[NSTextField labelWithString:[NSString stringWithFormat:@"%ld / %ld",(long)_setupStep+1,(long)steps]];
    progress.frame=NSMakeRect(446,405,72,22);progress.alignment=NSTextAlignmentRight;
    progress.textColor=NSColor.secondaryLabelColor;[_body addSubview:progress];
    [self label:hints[_setupStep] y:362 width:492 size:12 bold:NO];
    if(!_setupStep){
        [self segments:@"Language" key:@"Language" values:@[@"System",@"English",@"简体中文",@"繁體中文"] y:310];
        [self segments:@"Theme" key:@"Theme" values:@[@"System",@"Light",@"Dark"] y:258];
        [self segments:@"Chinese output" key:@"Traditional" values:@[@"简体  Simplified",@"繁體  Traditional"] y:206];
        [self colors:154];
        if(!_practice)_practice=[NSTextField textFieldWithString:@""];
        _practice.placeholderString=Tr(@"Try nihao + Space → 你好");
        _practice.frame=NSMakeRect(26,102,492,30);
        [_body addSubview:_practice];
        if(!_selected)[self label:@"Add Rustype in Keyboard → Text Input → Edit → +. Look under Chinese, Simplified. If it is missing, log out and back in." y:82 width:490 size:12 bold:NO];
    }else if(_setupStep==1){
        [self typing:310];
    }else if(_setupStep==3){
        [self otherKeyboards];
    }else{
        [self translations:310];
        if(TranslationDelayMs()){
            [self label:@"nihao     →     你好    nǐ hǎo    ·    hello / hi" y:194 width:490 size:16 bold:YES];
            [self label:Output(TranslateOnPause()?@"number     →     数字    ·    shù zì":@"numbe → number     →     数字    ·    shù zì") y:150 width:490 size:16 bold:YES];
            [self label:TranslateOnPause()?@"Pause on the highlighted word or a complete English word. Only dictionary matches appear.":@"Hover over a Chinese or English suggestion. Only dictionary matches appear." y:105 width:490 size:12 bold:NO];
        }else [self label:@"You can turn translations back on in Typing." y:242 width:490 size:12 bold:NO];
    }
    [self button:@"Open Keyboard Settings" action:@selector(keyboard:) x:20 y:18 width:212];
    if(_setupStep)[self button:@"Back" action:@selector(previous:) x:278 y:18 width:116];
    if(_setupStep+1<steps)[self button:@"Next" action:@selector(next:) x:407 y:18 width:116];
    else [self button:@"Done" action:@selector(done:) x:407 y:18 width:116];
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
    // Fetching NSApp.applicationIconImage can wait indefinitely for the
    // system icon service. Use only the bundled small image in this view.
    NSString *path=[NSBundle.mainBundle pathForResource:@"About" ofType:@"png"];
    NSImage *mark=path?[[NSImage alloc] initWithContentsOfFile:path]:nil;
    NSImageView *logo=[NSImageView new];logo.image=mark;
    logo.imageScaling=NSImageScaleProportionallyUpOrDown;
    logo.frame=NSMakeRect(26,332,46,46);[_body addSubview:logo];
    NSTextField *name=[NSTextField labelWithString:[NSString stringWithFormat:@"%@   v%@",Tr(@"Rustype Chinese Pinyin"),Version()]];
    name.frame=NSMakeRect(86,355,434,24);name.font=[NSFont boldSystemFontOfSize:17];[_body addSubview:name];
    NSTextField *credit=[NSTextField labelWithString:@"Made with Love by V-技术"];
    credit.frame=NSMakeRect(86,331,434,20);credit.textColor=NSColor.secondaryLabelColor;[_body addSubview:credit];
    [self label:@"Privacy policy" y:292 width:496 size:16 bold:YES];
    [self label:@"Typing and translation" y:263 width:496 size:13 bold:YES];
    [self label:@"Suggestions and translations run on this device. Rustype skips fields marked as protected. It sends no typing data or usage analytics." y:236 width:496 size:12 bold:NO];
    [self label:@"Local learning" y:194 width:496 size:13 bold:YES];
    [self label:@"To rank suggestions, Rustype saves confirmed Chinese choices, their Pinyin and usage on this device. Uninstalling keeps this history." y:167 width:496 size:12 bold:NO];
    NSTextField *file=[NSTextField labelWithString:@"~/Library/Application Support/Rustype/choices.sqlite3"];
    file.frame=NSMakeRect(26,117,496,19);file.font=[NSFont systemFontOfSize:12];file.textColor=NSColor.secondaryLabelColor;[_body addSubview:file];
    [self label:@"Update checks" y:90 width:496 size:13 bold:YES];
    [self label:@"By default, Rustype checks GitHub every 15 minutes. Download servers can see your IP address. Turn off automatic checks in Updates." y:63 width:496 size:12 bold:NO];
    [self button:@"View on GitHub" action:@selector(project:) x:22 y:6 width:162];
    [self button:@"Data licenses" action:@selector(licenses:) x:187 y:6 width:162];
    [self button:@"Quick setup" action:@selector(reopenSetup:) x:352 y:6 width:168];
}
- (void)automatic:(NSButton *)sender {
    // This is a machine-wide setting. Only fixed file names are used.
    NSString *command=sender.state==NSControlStateValueOn?
        @"do shell script \"/bin/rm -f '/Library/Application Support/Rustype/PauseUpdates'\" with administrator privileges":
        @"do shell script \"/usr/bin/touch '/Library/Application Support/Rustype/PauseUpdates'\" with administrator privileges";
    NSAppleScript *script=[[NSAppleScript alloc] initWithSource:command];
    [script executeAndReturnError:nil];
    [self draw];
}
- (void)updates {
    NSButton *automatic=[NSButton checkboxWithTitle:Tr(@"Automatic updates every 15 minutes") target:self action:@selector(automatic:)];
    automatic.frame=NSMakeRect(24,20,495,26);
    automatic.state=[NSFileManager.defaultManager fileExistsAtPath:RT_PAUSE]?NSControlStateValueOff:NSControlStateValueOn;
    [_body addSubview:automatic];
    [_body addSubview:[[UpdateCard alloc] initWithFrame:NSMakeRect(24,155,500,210)]];
    NSString *symbol=_failure?@"exclamationmark.triangle.fill":_success?@"checkmark.circle.fill":
        _expected?@"arrow.down.circle.fill":@"arrow.triangle.2.circlepath.circle.fill";
    NSImageView *icon=[NSImageView imageViewWithImage:[NSImage imageWithSystemSymbolName:symbol accessibilityDescription:nil]];
    icon.frame=NSMakeRect(45,296,40,40);icon.imageScaling=NSImageScaleProportionallyUpOrDown;
    icon.contentTintColor=_failure?NSColor.systemOrangeColor:_success?NSColor.systemGreenColor:Accent();
    [_body addSubview:icon];
    NSTextField *title=[NSTextField labelWithString:Tr(@"Rustype Chinese Pinyin")];
    title.font=[NSFont boldSystemFontOfSize:19];title.frame=NSMakeRect(98,314,394,24);[_body addSubview:title];
    NSTextField *version=[NSTextField labelWithString:[NSString stringWithFormat:@"%@   %@   ·   macOS",Tr(@"Installed version"),Version()]];
    version.textColor=NSColor.secondaryLabelColor;version.frame=NSMakeRect(98,292,394,20);[_body addSubview:version];
    NSTextField *message=[NSTextField wrappingLabelWithString:Tr(_status?:@"Ready to check for updates.")];
    message.frame=NSMakeRect(46,219,454,49);message.font=[NSFont systemFontOfSize:14];[_body addSubview:message];
    if(_busy && _expected) {
        _progress=[[NSProgressIndicator alloc] initWithFrame:NSMakeRect(46,180,454,16)];
        _progress.indeterminate=NO;_progress.minValue=0;_progress.maxValue=_length;
        _progress.doubleValue=_download.countOfBytesReceived;
        [_body addSubview:_progress];
    }else [self button:_expected?@"Install update":_failure?@"Retry":@"Check for updates" action:@selector(update:) x:310 y:173 width:194];
    [self label:@"Compatible updates apply between words. No sign-out needed." y:116 width:495 size:12 bold:NO];
    if(!_busy && [self inputProcesses].count)
        [self button:@"Reload input method" action:@selector(reloadInput:) x:310 y:62 width:194];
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
- (BOOL)verifyPages {
    [self createWindow];
    if(!OtherPinyin(@"com.apple.inputmethod.SCIM.ITABC",@"Pinyin",@[]) ||
       OtherPinyin(RTInputID,@"Pinyin",@[@"zh-Hans"]) ||
       OtherPinyin(@"other",@"Wubi",@[@"zh-Hans"]) ||
       OtherPinyin(@"other",@"Pinyin",@[@"zh-Hant"]))return NO;
    if(SuggestionDelayMs()!=0 || TranslationDelayMs()!=700 || !TranslateOnPause())return NO;
    for(_tab=0;_tab<4;_tab++) {
        [self draw];
        if(!_tabs || _tabs.selectedSegment!=_tab || !_body.subviews.count)return NO;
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
            BOOL valid=NO,readout=NO,hover=NO;
            NSString *expected=[NSString stringWithFormat:@"%@ %@",ms,Tr(@"ms")];
            for(NSView *child in _body.subviews){
                if([child isKindOfClass:NSStepper.class] && [child.identifier isEqual:@"HoverMs"]) {
                    NSStepper *step=(NSStepper *)child;
                    hover=step.minValue==100 && step.maxValue==2000 && step.increment==100 && step.integerValue==700;
                }
                if([child isKindOfClass:NSStepper.class] && [child.identifier isEqual:RTDelayKey]){
                    NSStepper *step=(NSStepper *)child;
                    valid=step.minValue==0 && step.maxValue==1000 && step.increment==50 &&
                        step.integerValue==ms.integerValue && !step.valueWraps && step.action==@selector(setOption:);
                }
                if([child isKindOfClass:NSTextField.class] && [[(NSTextField *)child stringValue] isEqual:expected])
                    readout=YES;
            }
            if(!valid || !hover || !readout || [Prefs() integerForKey:@"IdleSeconds"]!=3)return NO;
        }
    }
    [Prefs() removeVolatileDomainForName:NSArgumentDomain];
    puts("English suggestion delay controls passed in all three languages, including immediate and maximum.");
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
int main(int argc,const char **argv){
    @autoreleasepool {
        if(argc==2 && !strcmp(argv[1],"--first-install") && [Prefs() boolForKey:@"Started"])return 0;
        if(argc==2 && !strcmp(argv[1],"--test")){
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
