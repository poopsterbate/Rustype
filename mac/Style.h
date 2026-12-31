// Small AppKit views shared by the setup wizard and the settings pages.
// Coordinates start at the top left, in points. Colors follow the window.
static BOOL RTNight(NSAppearance *a) {
    return [[a bestMatchFromAppearancesWithNames:@[NSAppearanceNameDarkAqua,NSAppearanceNameAqua]] isEqual:NSAppearanceNameDarkAqua];
}
static NSColor *RTRGB(unsigned value) {
    return [NSColor colorWithSRGBRed:((value>>16)&255)/255.0 green:((value>>8)&255)/255.0 blue:(value&255)/255.0 alpha:1];
}
static NSColor *PairColor(unsigned light,unsigned dark) {
    return [NSColor colorWithName:nil dynamicProvider:^NSColor *(NSAppearance *a){
        return RTRGB(RTNight(a)?dark:light);
    }];
}
static NSColor *RTPaper(void){return PairColor(0xf6f7f9,0x1b1d21);}
static NSColor *RTSurface(void){return PairColor(0xffffff,0x26292e);}
static NSColor *RTSide(void){return PairColor(0xeff2f6,0x202226);}
static NSColor *BorderInk(void){return PairColor(0xdee3ea,0x393c43);}
static NSColor *RTInk(void){return PairColor(0x192230,0xf5f6f8);}
static NSColor *RTDetail(void){return PairColor(0x5c6675,0xb0b8c2);}
static NSColor *ActionInk(void) {
    NSColor *accent=Accent();
    return [NSColor colorWithName:nil dynamicProvider:^NSColor *(NSAppearance *appearance){
        NSColor *color=[accent colorUsingColorSpace:NSColorSpace.sRGBColorSpace]?:RTRGB(0x1476d4);
        BOOL dark=RTNight(appearance);
        for(int i=0;i<12;i++){
            CGFloat level=0.213*color.redComponent+0.715*color.greenComponent+0.072*color.blueComponent;
            if(dark?level>=0.66:level<=0.38)break;
            color=[color blendedColorWithFraction:0.12 ofColor:RTRGB(dark?0xffffff:0)];
        }
        return color;
    }];
}
static void RTTile(NSRect frame,CGFloat radius,NSColor *fill,NSColor *border) {
    if(border)frame=NSInsetRect(frame,0.5,0.5);
    NSBezierPath *path=[NSBezierPath bezierPathWithRoundedRect:frame xRadius:radius yRadius:radius];
    if(fill){[fill setFill];[path fill];}
    if(border){[border setStroke];[path stroke];}
}
@interface RTCanvas : NSView
@property(strong) NSColor *fill;
@property(strong) NSColor *stroke;
@property CGFloat radius;
@end
@implementation RTCanvas
- (BOOL)isFlipped {return YES;}
- (void)drawRect:(NSRect)dirty {RTTile(self.bounds,_radius,_fill,_stroke);}
- (void)viewDidChangeEffectiveAppearance {[super viewDidChangeEffectiveAppearance];self.needsDisplay=YES;}
@end
static RTCanvas *RTBox(NSView *parent,NSRect r,NSColor *fill,CGFloat radius,NSColor *stroke) {
    RTCanvas *v=[[RTCanvas alloc]initWithFrame:r];
    v.fill=fill;v.radius=radius;v.stroke=stroke;
    [parent addSubview:v];return v;
}
static NSFont *RTFace(CGFloat size,BOOL bold) {
    return [NSFont systemFontOfSize:size weight:bold?NSFontWeightSemibold:NSFontWeightRegular];
}
static NSTextField *RTLabel(NSView *parent,NSString *key,NSRect r,CGFloat size,BOOL bold,NSColor *color) {
    NSTextField *label=[NSTextField wrappingLabelWithString:Tr(key)];
    label.frame=r;label.textColor=color;label.font=RTFace(size,bold);
    [parent addSubview:label];return label;
}
static void RTMark(NSView *parent,CGFloat x,CGFloat y,CGFloat size) {
    static NSImage *image;
    if(!image)image=[[NSImage alloc]initWithContentsOfFile:[NSBundle.mainBundle pathForResource:@"About" ofType:@"png"]];
    NSImageView *view=[NSImageView imageViewWithImage:image];
    view.frame=NSMakeRect(x,y,size,size);view.imageScaling=NSImageScaleProportionallyUpOrDown;
    [parent addSubview:view];
}
typedef NS_ENUM(NSInteger, RTButtonStyle) { RTPlain, RTLink, RTPrimary, RTSegment, RTNavigation, RTDot, RTSwitch, RTStep };
@interface RTButton : NSButton
@property RTButtonStyle kind;
@property BOOL chosen;
@property(copy) NSString *symbol;
@property(strong) NSColor *dotColor;
@property NSInteger value;
@end
@implementation RTButton
- (void)viewDidChangeEffectiveAppearance {[super viewDidChangeEffectiveAppearance];self.needsDisplay=YES;}
- (void)drawRect:(NSRect)dirty {
    NSRect b=self.bounds;CGFloat w=NSWidth(b),h=NSHeight(b);
    NSColor *accent=ActionInk(),*text=RTInk();
    if(_kind==RTDot){
        if(_chosen){[accent setStroke];NSBezierPath *ring=[NSBezierPath bezierPathWithOvalInRect:NSInsetRect(b,1,1)];ring.lineWidth=1.6;[ring stroke];}
        if(_dotColor)RTTile(NSInsetRect(b,4,4),h/2,_dotColor,nil);
    }else if(_kind==RTSwitch){
        RTTile(b,h/2,_chosen?accent:RTSide(),_chosen?nil:RTDetail());
        RTTile(NSMakeRect(_chosen?w-h+4:4,4,h-8,h-8),h/2,_chosen?PairColor(0xffffff,0x101921):RTDetail(),nil);
        return;
    }else if(_kind==RTNavigation){
        if(_chosen) {
            RTTile(b,7,[accent colorWithAlphaComponent:0.10],nil);
            RTTile(NSMakeRect(0,(h-18)/2,3,18),1.5,accent,nil);
        }
    }else if(_kind==RTPrimary){
        RTTile(b,6,accent,nil);text=PairColor(0xffffff,0x101921);
    }else if(_kind==RTSegment){
        if(_chosen){RTTile(b,5,RTSurface(),BorderInk());text=accent;}
    }else if(_kind==RTStep)RTTile(b,6,RTSide(),nil);
    else if(_kind==RTLink)text=accent;
    else RTTile(b,6,RTSurface(),BorderInk());
    if(self.highlighted)RTTile(b,6,[text colorWithAlphaComponent:0.09],nil);
    if(_symbol){
        NSImage *icon=[NSImage imageWithSystemSymbolName:_symbol accessibilityDescription:nil];
        NSRect rect=NSMakeRect(_kind==RTNavigation?14:(w-16)/2,(h-16)/2,16,16);
        [NSGraphicsContext saveGraphicsState];
        CGContextRef ctx=NSGraphicsContext.currentContext.CGContext;
        CGContextBeginTransparencyLayer(ctx,NULL);
        [icon drawInRect:rect fromRect:NSZeroRect operation:NSCompositingOperationSourceOver fraction:1 respectFlipped:YES hints:nil];
        [(_chosen?accent:RTDetail()) setFill];NSRectFillUsingOperation(rect,NSCompositingOperationSourceIn);
        CGContextEndTransparencyLayer(ctx);
        [NSGraphicsContext restoreGraphicsState];
    }
    if(_kind==RTDot)return;
    if(!self.enabled)text=[text colorWithAlphaComponent:0.38];
    CGFloat size=_kind==RTStep?18:_kind==RTPrimary?14:13;
    NSDictionary *attrs=@{NSFontAttributeName:RTFace(size,_kind==RTPrimary || _chosen),NSForegroundColorAttributeName:text};
    NSSize bounds=[self.title sizeWithAttributes:attrs];
    [self.title drawAtPoint:NSMakePoint(_kind==RTNavigation?43:round((w-bounds.width)/2),round((h-bounds.height)/2)) withAttributes:attrs];
}
@end
static RTButton *MakeButton(NSView *parent,id owner,NSString *title,SEL action,NSRect frame,RTButtonStyle kind) {
    RTButton *b=[[RTButton alloc]initWithFrame:frame];
    b.bordered=NO;b.title=Tr(title);b.target=owner;b.action=action;b.kind=kind;
    b.accessibilityLabel=b.title;
    [parent addSubview:b];return b;
}
static void RTCard(NSView *body,CGFloat y,CGFloat h,NSString *title,NSString *hint,CGFloat available) {
    CGFloat w=NSWidth(body.bounds);
    RTBox(body,NSMakeRect(0,y,w,h),RTSurface(),10,BorderInk());
    RTLabel(body,title,NSMakeRect(16,y+round((h-(hint?39:19))/2),available,20),14,YES,RTInk());
    if(hint)RTLabel(body,hint,NSMakeRect(16,y+round(h/2)+3,available,19),12,NO,RTDetail());
}
