#import "Common.h"
#import "Live.h"
#import <InputMethodKit/InputMethodKit.h>
#import <Carbon/Carbon.h>
#import <QuartzCore/QuartzCore.h>

static NSRange here(void) { return NSMakeRange(NSNotFound,0); }
static NSString *UTF(const char *s) { return s ? [NSString stringWithUTF8String:s] : @""; }

// AppKit screen coordinates increase upwards. Leave the space below
// the insertion point for candidates and quiet English definitions.
static NSRect popupFrame(NSRect screen,NSRect anchor,CGFloat width,CGFloat height,BOOL language) {
    const CGFloat gap=5;
    CGFloat above=NSMaxY(anchor)+gap,below=NSMinY(anchor)-height-gap;
    CGFloat left=NSMinX(anchor)-8,bottom=below;
    if(language) {
        bottom=above;
        if(above+height>NSMaxY(screen)) {
            left=NSMaxX(anchor)+gap+width<=NSMaxX(screen)?NSMaxX(anchor)+gap:NSMinX(anchor)-gap-width;
            bottom=NSMidY(anchor)-height/2;
        }
    } else if(below<NSMinY(screen))bottom=above;
    left=MAX(NSMinX(screen),MIN(NSMaxX(screen)-width,left));
    bottom=MAX(NSMinY(screen),MIN(NSMaxY(screen)-height,bottom));
    return NSMakeRect(round(left),round(bottom),width,height);
}

@interface Strip : NSView
@property(copy) void (^selectKey)(unichar);
@property(copy) NSArray<NSAttributedString *> *items;
@property(copy) NSString *caption;
@property(copy) NSString *paging;
@property(copy) NSString *notice;
@property(copy) NSArray<NSString *> *(^translation)(NSUInteger);
@property(copy,nonatomic) NSArray<NSString *> *meanings;
- (BOOL)turnMeaningAt:(NSPoint)point;
- (NSString *)meaning;
@property NSTimeInterval hoverTime;
@property BOOL automatic;
- (void)followSelection:(NSTimeInterval)elapsed;
- (void)cancelHover;
@property NSInteger current;
@property CGFloat row;
@property(strong) NSFont *font;
@property(strong) NSColor *accent;
- (void)setBox:(NSRect)rect atIndex:(NSUInteger)index;
@end
@implementation Strip {
    NSRect _boxes[5];
    NSTrackingArea *_tracking;
    NSTimer *_hover;
    NSUInteger _hoverSlot;
    NSUInteger _sense;
}
- (void)updateTrackingAreas {
    [super updateTrackingAreas];
    if(_tracking)[self removeTrackingArea:_tracking];
    _tracking=[[NSTrackingArea alloc] initWithRect:NSZeroRect
        options:NSTrackingInVisibleRect|NSTrackingActiveAlways|NSTrackingMouseMoved|NSTrackingMouseEnteredAndExited
        owner:self userInfo:nil];
    [self addTrackingArea:_tracking];
}
- (void)cancelHover {
    [_hover invalidate];_hover=nil;_hoverSlot=NSNotFound;
    if(_meanings)self.meanings=nil;
}
- (NSUInteger)slot:(NSPoint)point {
    for(NSUInteger i=0;i<_items.count;i++)if(NSPointInRect(point,_boxes[i]))return i;
    return NSNotFound;
}
- (void)followSelection:(NSTimeInterval)elapsed {
    [self scheduleSlot:_automatic?_current:NSNotFound elapsed:elapsed mouse:NO];
}
- (void)mouseExited:(NSEvent *)event {[self followSelection:0];}
- (void)mouseEntered:(NSEvent *)event {[self mouseMoved:event];}
- (void)mouseMoved:(NSEvent *)event {
    NSPoint point=[self convertPoint:event.locationInWindow fromView:nil];
    if(_notice || (_meanings.count && point.y>=_row))return;
    NSUInteger i=[self slot:point];
    if(i==NSNotFound || (_automatic && i==_current)){[self followSelection:0];return;}
    [self scheduleSlot:i elapsed:0 mouse:YES];
}
- (void)scheduleSlot:(NSUInteger)i elapsed:(NSTimeInterval)elapsed mouse:(BOOL)mouse {
    if(_notice || !_hoverTime || !_translation || i==_hoverSlot)return;
    [self cancelHover];
    if(i>=_items.count)return;
    _hoverSlot=i;
    __weak Strip *weak=self;
    _hover=[NSTimer scheduledTimerWithTimeInterval:MAX(0.001,_hoverTime-elapsed) repeats:NO block:^(NSTimer *timer){
        Strip *s=weak;
        if(!s || s->_hover!=timer || !s.window.visible || s->_hoverSlot!=i)return;
        s->_hover=nil;
        if(mouse && [s slot:[s convertPoint:s.window.mouseLocationOutsideOfEventStream fromView:nil]]!=i){
            [s followSelection:0];return;
        }
        s.meanings=s.translation(i);
    }];
}
- (void)setMeanings:(NSArray<NSString *> *)pages {
    _meanings=[pages copy];_sense=0;self.needsDisplay=YES;
}
- (NSString *)meaning {return _meanings.count?_meanings[_sense]:nil;}
- (BOOL)turnMeaningAt:(NSPoint)point {
    if(!_meanings.count || (!_notice && point.y<_row))return NO;
    CGFloat edge=NSWidth(self.bounds)-point.x;
    if(_meanings.count>1 && ((edge>=4 && edge<29) || (edge>=57 && edge<82))){
        _sense=(_sense+(edge<29?1:_meanings.count-1))%_meanings.count;
        self.needsDisplay=YES;
    }
    return YES;
}
- (void)drawMeaningAt:(CGFloat)y {
    NSMutableParagraphStyle *line=[NSMutableParagraphStyle new];
    line.lineBreakMode=NSLineBreakByTruncatingTail;
    CGFloat w=NSWidth(self.bounds),width=w-(_meanings.count>1?96:24);
    NSDictionary *info=@{NSFontAttributeName:_font,NSParagraphStyleAttributeName:line,NSForegroundColorAttributeName:NSColor.labelColor};
    NSString *value=self.meaning;
    if([value sizeWithAttributes:info].width>width)value=[value stringByReplacingOccurrencesOfString:@"   ·   " withString:@" · "];
    [value drawInRect:NSMakeRect(12,y,MAX(0,width),ceil(_font.pointSize*1.5)) withAttributes:info];
    if(_meanings.count<2)return;
    NSDictionary *marker=@{NSFontAttributeName:[NSFont systemFontOfSize:12],NSForegroundColorAttributeName:NSColor.secondaryLabelColor};
    NSString *count=[NSString stringWithFormat:@"%lu/%lu",(unsigned long)_sense+1,(unsigned long)_meanings.count];
    CGFloat mid=y+_font.pointSize*0.65;
    [count drawAtPoint:NSMakePoint(round(w-43-[count sizeWithAttributes:marker].width/2),round(mid-7)) withAttributes:marker];
    [_accent setStroke];
    for(int d=-1;d<=1;d+=2){
        CGFloat x=w-43+27*d;
        NSBezierPath *arrow=[NSBezierPath bezierPath];
        arrow.lineWidth=1.5;
        [arrow moveToPoint:NSMakePoint(x-2*d,mid+4)];
        [arrow lineToPoint:NSMakePoint(x+2*d,mid)];
        [arrow lineToPoint:NSMakePoint(x-2*d,mid-4)];
        [arrow stroke];
    }
}
- (void)setBox:(NSRect)rect atIndex:(NSUInteger)index { _boxes[index]=rect; }
- (BOOL)acceptsFirstMouse:(NSEvent *)event {return YES;}
- (void)mouseDown:(NSEvent *)event {
    NSPoint p=[self convertPoint:event.locationInWindow fromView:nil];
    if([self turnMeaningAt:p] || _notice)return;
    if(p.y>_row && [_paging hasPrefix:@"‹"] && p.x>self.bounds.size.width-90){
        self.selectKey(p.x<self.bounds.size.width-45?NSPageUpFunctionKey:NSPageDownFunctionKey);
        return;
    }
    for(NSUInteger i=0;i<_items.count;i++){
        if(NSPointInRect(p,_boxes[i])){ self.selectKey((unichar)([_paging isEqual:@"Tab"]?0xe001+i:'1'+i));return; }
    }
}
- (void)drawRect:(NSRect)rect {
    [NSGraphicsContext saveGraphicsState];
    NSRectFillUsingOperation(self.bounds,NSCompositingOperationClear);
    [NSGraphicsContext restoreGraphicsState];
    if(_notice) {
        CGFloat radius=NSHeight(self.bounds)/2;
        NSBezierPath *pill=[NSBezierPath bezierPathWithRoundedRect:self.bounds xRadius:radius yRadius:radius];
        [[[NSColor.windowBackgroundColor blendedColorWithFraction:0.14 ofColor:_accent] colorWithAlphaComponent:1] setFill];
        [pill fill];
        if(_meanings.count>1){[self drawMeaningAt:round(radius-_font.pointSize*0.65)];return;}
        NSDictionary *attrs=@{NSFontAttributeName:_font,NSForegroundColorAttributeName:NSColor.labelColor};
        NSSize size=[_notice sizeWithAttributes:attrs];
        [_notice drawAtPoint:NSMakePoint(round((NSWidth(self.bounds)-size.width)/2),round((NSHeight(self.bounds)-size.height)/2)) withAttributes:attrs];
        return;
    }
    [NSColor.windowBackgroundColor setFill];
    [[NSBezierPath bezierPathWithRoundedRect:self.bounds xRadius:9 yRadius:9] fill];
    NSMutableParagraphStyle *line=[NSMutableParagraphStyle new];
    line.lineBreakMode=NSLineBreakByTruncatingTail;
    NSDictionary *info=@{NSFontAttributeName:_font,NSParagraphStyleAttributeName:line,NSForegroundColorAttributeName:NSColor.secondaryLabelColor};
    CGFloat baseline=(_row-_font.pointSize*1.25)/2;
    if(_meanings.count)[self drawMeaningAt:_row+baseline];
    // AppKit lays out the first line from the top of this unflipped rect.
    else [_caption drawInRect:NSMakeRect(12,_row,NSWidth(self.bounds)-(_paging.length?104:24),_row-baseline) withAttributes:info];
    if(!_meanings.count && _paging.length) [_paging drawAtPoint:NSMakePoint(NSWidth(self.bounds)-[_paging sizeWithAttributes:info].width-12,_row+baseline) withAttributes:info];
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
    RTInput *_session;
    NSPanel *_panel;
    Strip *_strip;
    NSTimer *_timer,*_noticeTimer,*_suggestionTimer;
    NSFont *_font;
    NSColor *_accent;
    CGFloat _gap;
    NSInteger _seconds;
    BOOL _traditional,_switchPopup,_definitionPending;
    NSTimeInterval _translationDelay;
    BOOL _english, _marked, _editing, _live;
    BOOL _manualEnglish, _alone;
    unsigned short _switchKey;
    NSTimeInterval _deadline;
    NSTimeInterval _suggestionDelay, _lastSuggestionKey;
    NSRect _anchor;
}
- (id)initWithServer:(IMKServer *)server delegate:(id)delegate client:(id)client {
    self=[super initWithServer:server delegate:delegate client:client];
    if(self) {
        _session=[RTInput new];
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
    [_strip cancelHover];[_panel orderOut:nil];
    [_suggestionTimer invalidate];
}
- (void)preferences:(NSNotification *)notification {
    [Prefs() synchronize];
    _switchKey=(unsigned short)[Prefs() integerForKey:@"SwitchKey"];
    _switchPopup=[Prefs() boolForKey:@"SwitchPopup"];
    _traditional=[Prefs() boolForKey:@"Traditional"];
    _seconds=[Prefs() integerForKey:@"IdleSeconds"];
    _suggestionDelay=SuggestionDelayMs()/1000.0;
    _translationDelay=TranslationDelayMs()/1000.0;
    _session.translateWords=TranslateOnPause();
    if(_suggestionTimer) {
        NSTimeInterval left=_lastSuggestionKey+(_definitionPending?_translationDelay:_suggestionDelay)-NSProcessInfo.processInfo.systemUptime;
        _suggestionTimer.fireDate=[NSDate dateWithTimeIntervalSinceNow:MAX(0,left)];
    }
    CGFloat scale=MAX(0.8,MIN(1.8,[Prefs() integerForKey:@"Scale"]/100.0));
    _font=[NSFont systemFontOfSize:round(NSFont.systemFontSize*scale)];
    _gap=MAX(0,MIN(2,[Prefs() integerForKey:@"Spacing"]))*_font.pointSize*0.1;
    _accent=Accent();
    _alone=NO;
    [_session configure:[Prefs() boolForKey:@"AutoEnglish"] completions:[Prefs() boolForKey:@"Completions"] emoji:[Prefs() boolForKey:@"Emoji"] manual:_manualEnglish];
    _panel.appearance=Theme();
    if(_panel.visible && _live)[self refresh:self.client];
}
- (void)activateServer:(id)sender {
    [super activateServer:sender]; _live=YES;
    [self preferences:nil];
}
- (void)cancelNotice {
    if(!_noticeTimer && !_strip.notice)return;
    [_noticeTimer invalidate];_noticeTimer=nil;
    [_strip.layer removeAnimationForKey:@"RustypeNotice"];
    _strip.meanings=nil;_strip.notice=nil;_panel.ignoresMouseEvents=NO;_panel.hasShadow=YES;
}
- (void)hide {
    [_suggestionTimer invalidate];_suggestionTimer=nil;
    [_strip cancelHover];[_panel orderOut:nil];[self cancelNotice];_anchor=NSZeroRect;
    _strip.items=nil;_strip.caption=nil;_strip.paging=nil;
}
- (void)clear {
    [_timer invalidate];_timer=nil;_english=NO;_deadline=0;
    _marked=NO; [self hide]; [_session reset];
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
    _panel.acceptsMouseMovedEvents=YES;
    _panel.floatingPanel=YES;_panel.hidesOnDeactivate=NO;_panel.opaque=NO;
    _panel.backgroundColor=NSColor.clearColor;_panel.hasShadow=YES;
    _panel.level=NSPopUpMenuWindowLevel;
    _panel.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|NSWindowCollectionBehaviorFullScreenAuxiliary|NSWindowCollectionBehaviorTransient;
    _panel.animationBehavior=NSWindowAnimationBehaviorNone;_panel.appearance=Theme();
    _strip=[[Strip alloc] initWithFrame:_panel.contentView.bounds];
    _strip.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;
    __weak RustypeController *weakSelf=self;
    _strip.translation=^NSArray<NSString *> *(NSUInteger i) {
        RustypeController *c=weakSelf;
        if(!c || !c->_live || c->_editing || IsSecureEventInputEnabled())return nil;
        NSArray *pages=[c->_session meanings:i];
        if(!c->_traditional || !pages.count)return pages;
        NSMutableArray *converted=[NSMutableArray arrayWithCapacity:pages.count];
        for(NSString *page in pages)[converted addObject:Converted(page,YES)];
        return converted;
    };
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
- (void)present:(NSRect)screen width:(CGFloat)width height:(CGFloat)height language:(BOOL)language {
    NSRect frame=popupFrame(screen,_anchor,width,height,language);
    if(!NSEqualRects(frame,_panel.frame))[_panel setFrame:frame display:NO];
    _strip.needsDisplay=YES;
    if(!_panel.visible)[_panel orderFrontRegardless];
}
- (void)notice:(id<IMKTextInput, NSObject>)client {
    if(!_switchPopup || !_live || IsSecureEventInputEnabled())return;
    NSRect screen=[self screenAtCursor:client];
    _strip.font=_font;_strip.accent=_accent;
    [_strip cancelHover];
    _strip.notice=_manualEnglish?@"English":@"中文";
    _panel.ignoresMouseEvents=YES;_panel.hasShadow=NO;
    CGFloat width=ceil([_strip.notice sizeWithAttributes:@{NSFontAttributeName:_font}].width+_font.pointSize*1.6);
    [self present:screen width:width height:ceil(_font.pointSize*2) language:YES];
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
    [_suggestionTimer invalidate];_suggestionTimer=nil;
    Page page={0};[_session view:&page];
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
    _definitionPending=!page.count && page.english && _session.translateWords;
    if(!page.count && !_definitionPending){ [self hide];return; }
    if(_definitionPending || (_suggestionDelay>0 && (page.english || page.unnumbered))) {
        // English is already inserted or marked. Only defer the panel.
        [self hide];
        __weak RustypeController *weakSelf=self;
        _lastSuggestionKey=NSProcessInfo.processInfo.systemUptime;
        _suggestionTimer=[NSTimer scheduledTimerWithTimeInterval:(_definitionPending?_translationDelay:_suggestionDelay) repeats:NO block:^(NSTimer *timer){
            RustypeController *owner=weakSelf;
            if(!owner || owner->_suggestionTimer!=timer)return;
            owner->_suggestionTimer=nil;
            if(!owner->_live || owner->_editing || IsSecureEventInputEnabled() || [owner expired])return;
            @try {
                if(owner->_definitionPending){
                    if(!owner->_session.translateWords)return;
                    NSArray *pages=[owner->_session meanings:0];
                    if(!pages.count)return;
                    NSRect screen=[owner screenAtCursor:owner.client];
                    NSMutableArray *entries=[NSMutableArray arrayWithCapacity:pages.count];
                    CGFloat width=0;
                    for(NSString *page in pages){
                        NSString *text=Converted(page,owner->_traditional);
                        [entries addObject:text];
                        width=MAX(width,[text sizeWithAttributes:@{NSFontAttributeName:owner->_font}].width);
                    }
                    owner->_strip.notice=entries.firstObject;owner->_strip.meanings=entries;
                    owner->_strip.font=owner->_font;owner->_strip.accent=owner->_accent;
                    owner->_panel.ignoresMouseEvents=entries.count==1;owner->_panel.hasShadow=NO;
                    width=ceil(width+(entries.count>1?102:owner->_font.pointSize*1.6));
                    [owner present:screen width:MIN(width,NSWidth(screen)) height:ceil(owner->_font.pointSize*2) language:NO];
                    return;
                }
                Page latest={0};[owner->_session view:&latest];
                if(latest.count && (latest.english || latest.unnumbered))
                    [owner showPage:latest client:owner.client];
            } @catch(NSException *error){[owner hide];}
        }];
        return;
    }
    [self showPage:page client:client];
}
- (void)showPage:(Page)page client:(id<IMKTextInput, NSObject>)client {
    NSString *reading=Converted(UTF(page.reading),_traditional);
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
    [_strip cancelHover];
    _strip.hoverTime=_translationDelay;_strip.automatic=_session.translateWords;
    _strip.items=items;_strip.current=page.selected;
    _strip.row=row;_strip.font=font;_strip.accent=accent;
    _strip.caption=[reading stringByAppendingString:UTF(page.hint)];
    width=MIN(NSWidth(screen),MAX(width,ceil([_strip.caption sizeWithAttributes:@{NSFontAttributeName:font}].width)+(page.pages>1?114:72)));
    _strip.paging=page.pages>1?[NSString stringWithFormat:@"‹   %u / %u   ›",page.page+1,page.pages]:page.unnumbered?@"Tab":@"";
    [self present:screen width:width height:row*2 language:NO];
    [_strip followSelection:(page.english || page.unnumbered)?_suggestionDelay:0];
}
- (BOOL)process:(unichar)key client:(id<IMKTextInput, NSObject>)client {
    if(_editing || !_session || !client)return NO;
    _editing=YES;[_session beginEdit];
    @try {
        const char *text=NULL,*replace=NULL;
        BOOL handled=[_session key:key text:&text replace:&replace];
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
            [_session finish:YES];
        }
        if(!handled && _marked) {
            const char *last=NULL,*ignored=NULL;
            if([_session key:' ' text:&last replace:&ignored] && last) {
                [client insertText:Output(UTF(last)) replacementRange:here()];
                [_session finish:YES];
            }
            [self clear];
        } else [self refresh:client];
        return handled;
    } @catch(NSException *error) {
        [self clear];return NO;
    } @finally { _editing=NO;[_session endEdit]; }
}
- (void)switchLanguage:(id)sender {
    [self expired];
    BOOL toEnglish=!_manualEnglish && !_english;
    if(_marked)[self process:0xe000 client:sender];
    [self clear]; _manualEnglish=toEnglish;
    [_session configure:[Prefs() boolForKey:@"AutoEnglish"] completions:[Prefs() boolForKey:@"Completions"] emoji:[Prefs() boolForKey:@"Emoji"] manual:_manualEnglish];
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
    NSRect screen=NSMakeRect(-1440,-100,1440,900);
    NSRect caret=NSMakeRect(-500,400,1,24);
    if(NSMinY(popupFrame(screen,caret,80,30,YES))<=NSMaxY(caret))return 34;
    if(NSMaxY(popupFrame(screen,caret,80,30,NO))>=NSMinY(caret))return 35;
    NSRect low=NSMakeRect(-500,-100,1,24);
    if(NSMinY(popupFrame(screen,low,360,60,NO))<=NSMaxY(low))return 36;
    for(int x=-1440;x<0;x+=1439){
        NSRect top=NSMakeRect(x,776,1,24);
        NSRect notice=popupFrame(screen,top,80,30,YES);
        if(!NSContainsRect(screen,notice) || NSIntersectsRect(notice,top) ||
           NSMaxY(notice)!=NSMaxY(screen))return 37;
    }
    puts("Language notice above caret, side fallback and candidate placement passed.");
    RTInput *s=[RTInput new];
    if(!s)return 1;
    const char *text,*replace;
    for(const char *p="nih";*p;p++)if(![s key:*p text:&text replace:&replace])return 2;
    Page page={0};[s view:&page];
    if(!page.count || strcmp(page.items[0],"你好"))return 3;
    if(![UTF(page.hint) containsString:@"nǐ hǎo"] || ![[s translation:0] containsString:@"hello"])return 29;
    if(![s key:' ' text:&text replace:&replace] || !text || strcmp(text,"你好"))return 4;
    [s finish:NO];
    [s configure:YES completions:YES emoji:YES manual:YES];
    for(const char *p="icon";*p;p++){
        if(![s key:*p text:&text replace:&replace] || !text)return 22;
        [s finish:YES];
    }
    [s view:&page];
    if(!page.english || page.count)return 23;
    if(![[s translation:0] isEqual:@"图标   ·   tú biāo"] || [s translation:1])return 30;
    [s reset];
    for(const char *p="numbar";*p;p++){
        if(![s key:*p text:&text replace:&replace] || !text)return 6;
        [s finish:YES];
    }
    [s view:&page];
    if(!page.count || strcmp(page.items[0],"number"))return 7;
    if(![[s translation:0] isEqual:@"数字   ·   shù zì"] || [s translation:5])return 28;
    if(![s key:0xe001 text:&text replace:&replace] || !text || !replace || strcmp(text,"number") || strcmp(replace,"numbar"))return 8;
    [s finish:YES];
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
    // The keyboard timer must run without mouse events, and a new word
    // must cancel a pending lookup. Keep the test panel off screen.
    NSPanel *panel=[[NSPanel alloc] initWithContentRect:NSMakeRect(-3000,-3000,260,60)
        styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel backing:NSBackingStoreBuffered defer:NO];
    panel.hidesOnDeactivate=NO;panel.ignoresMouseEvents=YES;panel.alphaValue=0;
    strip.notice=nil;strip.row=30;strip.caption=@"nihao";strip.paging=@"";
    strip.items=@[[[NSAttributedString alloc]initWithString:@"你好"]];
    [strip setBox:NSMakeRect(0,0,90,30) atIndex:0];
    strip.current=0;strip.automatic=YES;strip.hoverTime=0.025;
    [s reset];[s configure:YES completions:YES emoji:YES manual:NO];
    for(const char *p="nihao";*p;p++)if(![s key:*p text:&text replace:&replace])return 31;
    __block NSInteger lookups=0;
    strip.translation=^NSArray<NSString *> *(NSUInteger i){lookups++;return [s meanings:i];};
    panel.contentView=strip;[panel orderFrontRegardless];
    [strip cancelHover];[strip followSelection:0];[strip cancelHover];
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.08]];
    if(lookups)return 32;
    [strip followSelection:0];
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.2]];
    if(lookups!=1 || ![[s translation:0] containsString:@"hello"])return 33;
    [strip cancelHover];
    // Disable the bank emoji here to exercise a definition with no candidates.
    [s reset];[s configure:YES completions:YES emoji:NO manual:YES];
    for(const char *p="bank";*p;p++){
        if(![s key:*p text:&text replace:&replace] || !text)return 38;
        [s finish:YES];
    }
    strip.meanings=[s meanings:0];strip.notice=strip.meaning;
    if(strip.meanings.count!=2 || ![strip.meaning containsString:@"银行"])return 39;
    if(![strip turnMeaningAt:NSMakePoint(NSWidth(strip.bounds)-16,15)] || ![strip.meaning containsString:@"河岸"])return 40;
    [strip turnMeaningAt:NSMakePoint(NSWidth(strip.bounds)-70,15)];
    if(![strip.meaning containsString:@"银行"])return 41;
    [s view:&page];if(!page.english || page.count)return 42;
    puts("Meaning buttons cycled without committing or suggesting text.");
    [strip cancelHover];[panel orderOut:nil];
    puts("Input method bundle, data mapping, Chinese conversion and Rust bridge passed. Both language notices and spelling selection passed.");
    puts("Automatic translation, canceled lookup and complete English word passed.");
    return 0;
}
// Used only by the disposable macOS runner. Keep two unfinished sessions
// and one idle controller open while Installer replaces this app on disk.
static int verifyUpdate(void) {
    RTInput *cn=[RTInput new],*en=[RTInput new],*idle=[RTInput new];
    if(!cn || !en || !idle)return 11;
    [en configure:YES completions:YES emoji:YES manual:YES];
    NSString *old=cn.version;
    const char *text,*replace;
    for(const char *p="nih";*p;p++)if(![cn key:*p text:&text replace:&replace] || text)return 12;
    for(const char *p="numb";*p;p++){
        if(![en key:*p text:&text replace:&replace] || !text)return 13;
        [en finish:YES];
    }
    puts("WAITING for package");fflush(stdout);
    NSDate *end=[NSDate dateWithTimeIntervalSinceNow:55];
    while([idle.version isEqual:old] && end.timeIntervalSinceNow>0)
        [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.04]];
    if([idle.version isEqual:old] || ![cn.version isEqual:old] || ![en.version isEqual:old])return 14;
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.35]];
    [cn beginEdit];
    if(![cn key:' ' text:&text replace:&replace] || !text || strcmp(text,"你好"))return 15;
    [cn finish:YES];[cn endEdit];
    if(![cn.version isEqual:idle.version] || ![en.version isEqual:old])return 16;
    [en beginEdit];
    for(const char *p="ar";*p;p++){
        if(![en key:*p text:&text replace:&replace] || !text)return 17;
        [en finish:YES];
    }
    if(![en key:'\t' text:&text replace:&replace] || !text || !replace ||
       strcmp(text,"number") || strcmp(replace,"numbar"))return 18;
    [en finish:YES];[en endEdit];
    if(![en.version isEqual:idle.version] || ![en key:'n' text:&text replace:&replace] || !text || strcmp(text,"n"))return 19;
    [en finish:YES];
    for(const char *p="sjb";*p;p++)if(![cn key:*p text:&text replace:&replace] || text)return 20;
    if(![cn key:' ' text:&text replace:&replace] || !text || strcmp(text,"神经病"))return 21;
    [cn finish:YES];
    printf("Live engine %s -> %s passed in PID %d, including Pinyin, spelling and manual English.\n",
           old.UTF8String,idle.version.UTF8String,NSProcessInfo.processInfo.processIdentifier);
    return 0;
}
static IMKServer *server;
int main(int argc,const char **argv) {
    @autoreleasepool {
        BOOL test=argc==2 && !strcmp(argv[1],"--test");
        if(![RTInput startWatching:!test])return 10;
        if(test)return verify();
        if(argc==2 && !strcmp(argv[1],"--test-update"))return verifyUpdate();
        [NSApplication sharedApplication];
        NSBundle *bundle=NSBundle.mainBundle;
        server=[[IMKServer alloc] initWithName:[bundle objectForInfoDictionaryKey:@"InputMethodConnectionName"] bundleIdentifier:bundle.bundleIdentifier];
        if(!server)return 1;
        [NSApp run];
    }
    return 0;
}
