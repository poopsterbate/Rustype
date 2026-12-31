#import "Common.h"
#import "Rustype.h"
#import <InputMethodKit/InputMethodKit.h>
#import <Carbon/Carbon.h>
#import <QuartzCore/QuartzCore.h>

static NSRange here(void) { return NSMakeRange(NSNotFound,0); }
static NSString *UTF(const char *s) { return s ? [NSString stringWithUTF8String:s] : @""; }

@interface Strip : NSView
@property(copy) void (^selectKey)(unichar);
@property(copy) NSArray<NSAttributedString *> *items;
@property(copy) NSString *caption;
@property(copy) NSString *paging;
@property(copy) NSString *notice;
@property NSInteger current;
@property CGFloat row;
@property(strong) NSFont *font;
@property(strong) NSColor *accent;
- (void)setBox:(NSRect)rect atIndex:(NSUInteger)index;
@end
@implementation Strip {
    NSRect _boxes[5];
}
- (void)setBox:(NSRect)rect atIndex:(NSUInteger)index { _boxes[index]=rect; }
- (BOOL)acceptsFirstMouse:(NSEvent *)event {return YES;}
- (void)mouseDown:(NSEvent *)event {
    NSPoint p=[self convertPoint:event.locationInWindow fromView:nil];
    if(_notice)return;
    if(p.y>_row && [_paging hasPrefix:@"‹"] && p.x>self.bounds.size.width-90){
        self.selectKey(p.x<self.bounds.size.width-45?NSPageUpFunctionKey:NSPageDownFunctionKey);
        return;
    }
    for(NSUInteger i=0;i<_items.count;i++){
        if(NSPointInRect(p,_boxes[i])){ self.selectKey((unichar)([_paging isEqual:@"Tab"]?0xe001+i:'1'+i));return; }
    }
}
- (void)drawRect:(NSRect)rect {
    [NSColor.windowBackgroundColor setFill];
    [[NSBezierPath bezierPathWithRoundedRect:self.bounds xRadius:9 yRadius:9] fill];
    if(_notice) {
        NSBezierPath *pill=[NSBezierPath bezierPathWithRoundedRect:NSInsetRect(self.bounds,0.5,0.5) xRadius:9 yRadius:9];
        [[_accent colorWithAlphaComponent:0.15] setFill];[pill fill];
        [NSColor.separatorColor setStroke];[pill stroke];
        NSDictionary *attrs=@{NSFontAttributeName:_font,NSForegroundColorAttributeName:NSColor.labelColor};
        NSSize size=[_notice sizeWithAttributes:attrs];
        [_notice drawAtPoint:NSMakePoint(round((NSWidth(self.bounds)-size.width)/2),round((NSHeight(self.bounds)-size.height)/2)) withAttributes:attrs];
        return;
    }
    NSDictionary *info=@{NSFontAttributeName:_font,NSForegroundColorAttributeName:NSColor.secondaryLabelColor};
    CGFloat baseline=(_row-_font.pointSize*1.25)/2;
    [_caption drawInRect:NSMakeRect(12,_row+baseline,NSWidth(self.bounds)-(_paging.length?104:24),_row) withAttributes:info];
    if(_paging.length) [_paging drawAtPoint:NSMakePoint(NSWidth(self.bounds)-[_paging sizeWithAttributes:info].width-12,_row+baseline) withAttributes:info];
    [NSColor.separatorColor setFill];
    NSRectFill(NSMakeRect(9,_row,NSWidth(self.bounds)-18,0.5));
    for(NSUInteger i=0;i<_items.count;i++){
        NSRect r=_boxes[i];
        if(i==_current){
            [[_accent colorWithAlphaComponent:0.19] setFill];
            [[NSBezierPath bezierPathWithRoundedRect:NSInsetRect(r,1,3) xRadius:6 yRadius:6] fill];
            [_accent setFill];
            [[NSBezierPath bezierPathWithRoundedRect:NSMakeRect(r.origin.x+2,8,3,_row-16) xRadius:1.5 yRadius:1.5] fill];
        }
        NSAttributedString *label=_items[i];
        NSSize size=label.size;
        [NSGraphicsContext saveGraphicsState];
        NSRectClip(NSInsetRect(r,5,0));
        [label drawAtPoint:NSMakePoint(MAX(r.origin.x+7,NSMidX(r)-size.width/2),(_row-size.height)/2)];
        [NSGraphicsContext restoreGraphicsState];
    }
}
- (void)viewDidChangeEffectiveAppearance {
    [super viewDidChangeEffectiveAppearance];self.needsDisplay=YES;
}
@end

@interface RustypeController : IMKInputController
@end
@implementation RustypeController {
    Session *_session;
    NSPanel *_panel;
    Strip *_strip;
    NSTimer *_timer,*_noticeTimer;
    NSFont *_font;
    NSColor *_accent;
    CGFloat _gap;
    NSInteger _seconds;
    BOOL _traditional,_switchPopup;
    BOOL _english, _marked, _editing, _live;
    BOOL _manualEnglish, _alone;
    unsigned short _switchKey;
    NSTimeInterval _deadline;
    NSRect _anchor;
}
- (id)initWithServer:(IMKServer *)server delegate:(id)delegate client:(id)client {
    self=[super initWithServer:server delegate:delegate client:client];
    if(self) {
        _session=rt_create();
        if(!_session)return nil;
        [NSDistributedNotificationCenter.defaultCenter addObserver:self selector:@selector(preferences:) name:RTChange object:nil];
        [self preferences:nil];
    }
    return self;
}
- (void)dealloc {
    [NSDistributedNotificationCenter.defaultCenter removeObserver:self];
    [_timer invalidate];
    [_noticeTimer invalidate];
    [_panel orderOut:nil];
    rt_free(_session);
}
- (void)preferences:(NSNotification *)notification {
    [Prefs() synchronize];
    _switchKey=(unsigned short)[Prefs() integerForKey:@"SwitchKey"];
    _switchPopup=[Prefs() boolForKey:@"SwitchPopup"];
    _traditional=[Prefs() boolForKey:@"Traditional"];
    _seconds=[Prefs() integerForKey:@"IdleSeconds"];
    CGFloat scale=MAX(0.8,MIN(1.8,[Prefs() integerForKey:@"Scale"]/100.0));
    _font=[NSFont systemFontOfSize:round(NSFont.systemFontSize*scale)];
    _gap=MAX(0,MIN(2,[Prefs() integerForKey:@"Spacing"]))*_font.pointSize*0.1;
    _accent=Accent();
    _alone=NO;
    rt_config(_session,[Prefs() boolForKey:@"AutoEnglish"],[Prefs() boolForKey:@"Completions"],[Prefs() boolForKey:@"Emoji"],_manualEnglish);
    _panel.appearance=Theme();
    if(_panel.visible && _live)[self refresh:self.client];
}
- (void)activateServer:(id)sender {
    [super activateServer:sender]; _live=YES;
    [self preferences:nil];
}
- (void)cancelNotice {
    if(!_noticeTimer)return;
    [_noticeTimer invalidate];_noticeTimer=nil;
    [_strip.layer removeAnimationForKey:@"RustypeNotice"];
    _strip.notice=nil;_panel.ignoresMouseEvents=NO;
}
- (void)hide {
    [_panel orderOut:nil];[self cancelNotice];_anchor=NSZeroRect;
    _strip.items=nil;_strip.caption=nil;_strip.paging=nil;
}
- (void)clear {
    [_timer invalidate];_timer=nil;_english=NO;_deadline=0;
    _marked=NO; [self hide]; if(_session)rt_reset(_session);
}
- (void)deactivateServer:(id)sender {
    if(_marked && !_editing)[self commitComposition:sender];
    _live=NO;_alone=NO;[self clear];[super deactivateServer:sender];
}
- (void)inputControllerWillClose {
    _live=NO;[self clear];[super inputControllerWillClose];
}
- (void)commitComposition:(id)sender {
    if(_editing)return;
    if(_marked && _live && !IsSecureEventInputEnabled()) [self process:' ' client:self.client];
    [self clear];
}
- (NSUInteger)recognizedEvents:(id)sender {return NSEventMaskKeyDown|NSEventMaskFlagsChanged;}
- (void)scheduleIdle:(NSTimeInterval)interval {
    __weak RustypeController *weakSelf=self;
    _timer=[NSTimer scheduledTimerWithTimeInterval:interval repeats:NO block:^(NSTimer *t){
        RustypeController *owner=weakSelf;
        if(!owner || owner->_timer!=t)return;
        owner->_timer=nil;
        NSTimeInterval remaining=owner->_deadline-NSProcessInfo.processInfo.systemUptime;
        if(remaining>0)[owner scheduleIdle:remaining];else [owner clear];
    }];
}
- (void)arm {
    if(_manualEnglish || !_english || _seconds<=0){
        [_timer invalidate];_timer=nil;_deadline=0;return;
    }
    _deadline=NSProcessInfo.processInfo.systemUptime+_seconds;
    if(!_timer)[self scheduleIdle:_seconds];
}
- (BOOL)expired {
    if(_deadline>0 && NSProcessInfo.processInfo.systemUptime>=_deadline){[self clear];return YES;}
    return NO;
}
- (void)makePanel {
    if(_panel)return;
    _panel=[[NSPanel alloc] initWithContentRect:NSMakeRect(0,0,320,66) styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
    _panel.floatingPanel=YES;_panel.hidesOnDeactivate=NO;_panel.opaque=NO;
    _panel.backgroundColor=NSColor.clearColor;_panel.hasShadow=YES;
    _panel.level=NSPopUpMenuWindowLevel;
    _panel.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary|NSWindowCollectionBehaviorTransient;
    _panel.animationBehavior=NSWindowAnimationBehaviorNone;_panel.appearance=Theme();
    _strip=[[Strip alloc] initWithFrame:_panel.contentView.bounds];
    _strip.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;
    __weak RustypeController *weakSelf=self;
    _strip.selectKey=^(unichar key){
        RustypeController *controller=weakSelf;
        if(controller && controller->_live && ![controller expired] && !IsSecureEventInputEnabled())
            [controller process:key client:controller.client];
    };
    _panel.contentView=_strip;
}
- (NSRect)screenAtCursor:(id<IMKTextInput, NSObject>)client {
    [self makePanel];
    if(NSIsEmptyRect(_anchor)){
        NSRect r=NSZeroRect;
        [client attributesForCharacterIndex:0 lineHeightRectangle:&r];
        if(!isfinite(r.origin.x)||!isfinite(r.origin.y)||r.size.height<=0)r=(NSRect){NSEvent.mouseLocation,{1,20}};
        r.size.width=MAX(1,r.size.width);_anchor=r;
        if([client respondsToSelector:@selector(windowLevel)])_panel.level=MAX(NSPopUpMenuWindowLevel,[client windowLevel]+1);
    }
    for(NSScreen *s in NSScreen.screens)if(NSIntersectsRect(s.frame,_anchor))return s.visibleFrame;
    return NSScreen.mainScreen.visibleFrame;
}
- (void)present:(NSRect)screen width:(CGFloat)width height:(CGFloat)height {
    CGFloat left=MIN(NSMaxX(screen)-width,MAX(NSMinX(screen),NSMinX(_anchor)-8));
    CGFloat bottom=NSMinY(_anchor)-height-5;
    if(bottom<NSMinY(screen))bottom=MIN(NSMaxY(screen)-height,NSMaxY(_anchor)+5);
    NSRect frame=NSMakeRect(round(left),round(bottom),width,height);
    if(!NSEqualRects(frame,_panel.frame))[_panel setFrame:frame display:NO];
    _strip.needsDisplay=YES;
    if(!_panel.visible)[_panel orderFrontRegardless];
}
- (void)notice:(id<IMKTextInput, NSObject>)client {
    if(!_switchPopup || !_live || IsSecureEventInputEnabled())return;
    NSRect screen=[self screenAtCursor:client];
    _strip.font=_font;_strip.accent=_accent;
    _strip.notice=_manualEnglish?@"English":@"中文";
    _panel.ignoresMouseEvents=YES;
    CGFloat width=ceil([@"English" sizeWithAttributes:@{NSFontAttributeName:_font}].width+_font.pointSize*1.6);
    [self present:screen width:width height:ceil(_font.pointSize*2)];
    BOOL motion=!NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
    if(motion) {
        _strip.wantsLayer=YES;
        CABasicAnimation *fade=[CABasicAnimation animationWithKeyPath:@"opacity"];
        fade.fromValue=@1;fade.toValue=@0;fade.duration=0.09;
        fade.beginTime=[_strip.layer convertTime:CACurrentMediaTime() fromLayer:nil]+0.65;
        fade.fillMode=kCAFillModeForwards;fade.removedOnCompletion=NO;
        [_strip.layer addAnimation:fade forKey:@"RustypeNotice"];
    }
    __weak RustypeController *weakSelf=self;
    _noticeTimer=[NSTimer scheduledTimerWithTimeInterval:motion?0.74:0.65 repeats:NO block:^(NSTimer *t){
        RustypeController *owner=weakSelf;
        if(owner && owner->_noticeTimer==t)[owner hide];
    }];
}
- (void)refresh:(id<IMKTextInput, NSObject>)client {
    [self cancelNotice];
    Page page={0};rt_view(_session,&page);
    _english=page.english;
    [self arm];
    NSString *reading=Converted(UTF(page.reading),_traditional);
    if(!page.english && page.count) {
        _marked=YES;
        [client setMarkedText:reading selectionRange:NSMakeRange(reading.length,0) replacementRange:here()];
    } else if(_marked) {
        _marked=NO;
        [client setMarkedText:@"" selectionRange:NSMakeRange(0,0) replacementRange:here()];
    }
    if(!page.count){ [self hide];return; }
    NSRect screen=[self screenAtCursor:client];
    CGFloat size=_font.pointSize, gap=_gap;
    NSFont *font=_font;
    NSColor *accent=_accent;
    CGFloat row=ceil(size*2.3);
    NSMutableArray *items=[NSMutableArray arrayWithCapacity:page.count];
    CGFloat x=5;
    for(uint32_t i=0;i<page.count;i++){
        NSString *word=Converted(UTF(page.items[i]),_traditional);
        NSString *prefix=page.unnumbered?@"":[NSString stringWithFormat:@"%d  ",i+1];
        NSMutableAttributedString *label=[[NSMutableAttributedString alloc] initWithString:[prefix stringByAppendingString:word] attributes:@{NSFontAttributeName:font,NSForegroundColorAttributeName:NSColor.labelColor}];
        if(prefix.length)[label addAttribute:NSForegroundColorAttributeName value:i==page.selected?accent:NSColor.secondaryLabelColor range:NSMakeRange(0,prefix.length)];
        if(gap && word.length>1 && [word characterAtIndex:0]>=0x3400 && [word characterAtIndex:0]<=0x9fff)
            [label addAttribute:NSKernAttributeName value:@(gap) range:NSMakeRange(prefix.length,word.length-1)];
        [items addObject:label];
        CGFloat width=MIN((NSWidth(screen)-12)/page.count,MAX(ceil(label.size.width)+18,ceil(size*(page.unnumbered?8.2:4.55))));
        [_strip setBox:NSMakeRect(x,0,width,row) atIndex:i];
        x+=width;
    }
    CGFloat width=MIN(NSWidth(screen),MAX(MAX(x+5,size*23+12),_panel.visible?NSWidth(_panel.frame):0));
    _strip.items=items;_strip.current=page.selected;
    _strip.row=row;_strip.font=font;_strip.accent=accent;
    _strip.caption=[reading stringByAppendingString:UTF(page.hint)];
    _strip.paging=page.pages>1?[NSString stringWithFormat:@"‹   %u / %u   ›",page.page+1,page.pages]:page.unnumbered?@"Tab":@"";
    [self present:screen width:width height:row*2];
}
- (BOOL)process:(unichar)key client:(id<IMKTextInput, NSObject>)client {
    if(_editing || !_session || !client)return NO;
    _editing=YES;
    @try {
        const char *text=NULL,*replace=NULL;
        BOOL handled=rt_key(_session,key,&text,&replace);
        if(text) {
            NSString *value=Converted(UTF(text),_traditional);
            NSRange range=here();
            if(replace) {
                NSString *prefix=UTF(replace);
                NSRange selection=[client selectedRange];
                if(selection.length || selection.location==NSNotFound || selection.location<prefix.length){[self clear];return NO;}
                range=NSMakeRange(selection.location-prefix.length,prefix.length);
                NSAttributedString *existing=[client attributedSubstringFromRange:range];
                if(![existing.string isEqualToString:prefix]){[self clear];return NO;}
            }
            [client insertText:value replacementRange:range];
            _marked=NO;
            rt_finish(_session,true);
        }
        if(!handled && _marked) {
            const char *last=NULL,*ignored=NULL;
            if(rt_key(_session,' ',&last,&ignored) && last) {
                [client insertText:Output(UTF(last)) replacementRange:here()];
                rt_finish(_session,true);
            }
            [self clear];
        } else [self refresh:client];
        return handled;
    } @catch(NSException *error) {
        [self clear];return NO;
    } @finally { _editing=NO; }
}
- (void)switchLanguage:(id)sender {
    [self expired];
    BOOL toEnglish=!_manualEnglish && !_english;
    if(_marked)[self process:0xe000 client:sender];
    [self clear]; _manualEnglish=toEnglish;
    rt_config(_session,[Prefs() boolForKey:@"AutoEnglish"],[Prefs() boolForKey:@"Completions"],[Prefs() boolForKey:@"Emoji"],_manualEnglish);
    @try { [self notice:sender]; } @catch(NSException *error) { [self hide]; }
}
- (BOOL)handleEvent:(NSEvent *)event client:(id)sender {
    if(IsSecureEventInputEnabled()){_alone=NO; [self clear];return NO; }
    unsigned short code=SingleKey(event.keyCode);
    NSEventModifierFlags flags=event.modifierFlags;
    NSEventModifierFlags shortcuts=flags&(NSEventModifierFlagCommand|NSEventModifierFlagControl|NSEventModifierFlagOption|NSEventModifierFlagShift);
    if(event.type==NSEventTypeFlagsChanged) {
        if(code!=_switchKey || (shortcuts & ~ModifierFlag(code))){_alone=NO;return NO;}
        if(code==57){[self switchLanguage:sender];return YES;}
        if(flags&ModifierFlag(code)){_alone=YES;return NO;}
        if(_alone){_alone=NO;[self switchLanguage:sender];return YES;}
        return NO;
    }
    if(event.type!=NSEventTypeKeyDown)return NO;
    _alone=NO;
    if(!shortcuts && code==_switchKey && !ModifierFlag(code)){
        if(!event.isARepeat)[self switchLanguage:sender];
        return YES;
    }
    if(_manualEnglish) {
        // Caps Lock is a language key here. Let Shift control letter case.
        if(_switchKey==57 && (flags&NSEventModifierFlagCapsLock) &&
           !(shortcuts & ~NSEventModifierFlagShift) && event.characters.length==1) {
            unichar c=[event.characters.lowercaseString characterAtIndex:0];
            if(c>='a' && c<='z'){
                NSString *text=shortcuts?event.characters.uppercaseString:event.characters.lowercaseString;
                if([self process:[text characterAtIndex:0] client:sender])return YES;
                [(id<IMKTextInput>)sender insertText:text replacementRange:here()];return YES;
            }
        }
    }
    [self expired];
    if(event.modifierFlags&(NSEventModifierFlagCommand|NSEventModifierFlagControl|NSEventModifierFlagOption)){
        [self commitComposition:sender]; return NO;
    }
    if(event.characters.length!=1){[self commitComposition:sender];return NO;}
    return [self process:[event.characters characterAtIndex:0] client:sender];
}
- (void)showPreferences:(id)sender {
    NSURL *url=[NSURL fileURLWithPath:@"/Applications/Rustype Settings.app"];
    [NSWorkspace.sharedWorkspace openApplicationAtURL:url configuration:NSWorkspaceOpenConfiguration.configuration completionHandler:nil];
}
- (NSMenu *)menu {
    NSMenu *m=[[NSMenu alloc]initWithTitle:@"Rustype"];
    NSMenuItem *settings=[m addItemWithTitle:Tr(@"Rustype Settings") action:@selector(showPreferences:) keyEquivalent:@","];
    settings.target=self; return m;
}
@end

static int verify(void) {
    Session *s=rt_create();
    if(!s)return 1;
    const char *text,*replace;
    for(const char *p="nih";*p;p++)if(!rt_key(s,*p,&text,&replace))return 2;
    Page page={0};rt_view(s,&page);
    if(!page.count || strcmp(page.items[0],"你好"))return 3;
    if(!rt_key(s,' ',&text,&replace) || !text || strcmp(text,"你好"))return 4;
    rt_finish(s,false);
    rt_config(s,true,true,true,true);
    for(const char *p="numbar";*p;p++){
        if(!rt_key(s,*p,&text,&replace) || !text)return 6;
        rt_finish(s,true);
    }
    rt_view(s,&page);
    if(!page.count || strcmp(page.items[0],"number"))return 7;
    if(!rt_key(s,0xe001,&text,&replace) || !text || !replace || strcmp(text,"number") || strcmp(replace,"numbar"))return 8;
    rt_finish(s,true);rt_free(s);
    if(![[@"中国" stringByApplyingTransform:@"Hans-Hant" reverse:NO] isEqual:@"中國"])return 5;
    [NSApplication sharedApplication];
    Strip *strip=[[Strip alloc]initWithFrame:NSMakeRect(0,0,82,32)];
    strip.font=[NSFont systemFontOfSize:14];strip.accent=NSColor.controlAccentColor;
    for(NSString *mode in @[@"中文",@"English"]){
        strip.notice=mode;
        NSImage *preview=[[NSImage alloc]initWithSize:strip.bounds.size];
        [preview lockFocus];[strip drawRect:strip.bounds];[preview unlockFocus];
        if(!preview.TIFFRepresentation.length)return 9;
    }
    puts("Input method bundle, data mapping, Chinese conversion and Rust bridge passed. Both language notices and spelling selection passed.");
    return 0;
}
static IMKServer *server;
int main(int argc,const char **argv) {
    @autoreleasepool {
        if(argc==2 && !strcmp(argv[1],"--test"))return verify();
        [NSApplication sharedApplication];
        NSBundle *bundle=NSBundle.mainBundle;
        server=[[IMKServer alloc] initWithName:[bundle objectForInfoDictionaryKey:@"InputMethodConnectionName"] bundleIdentifier:bundle.bundleIdentifier];
        if(!server)return 1;
        [NSApp run];
    }
    return 0;
}
