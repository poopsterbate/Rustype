#import <InputMethodKit/InputMethodKit.h>
#import "Live.h"

// Keep IMK's client connection intact while replacing the typing delegate.
// IMK owns one controller per client. No input source changes are needed.
@interface RustypeController : IMKInputController
@end
@implementation RustypeController {
    RTInput *_session;
}
- (id)initWithServer:(IMKServer *)server delegate:(id)delegate client:(id)client {
    self=[super initWithServer:server delegate:delegate client:client];
    if(self){
        _session=[RTInput new];
        if(![_session attachTo:self])return nil;
    }
    return self;
}
- (void)activateServer:(id)sender {
    [super activateServer:sender];
    [_session.typing activateServer:sender];
}
- (void)deactivateServer:(id)sender {
    [_session.typing deactivateServer:sender];
    [super deactivateServer:sender];
}
- (void)inputControllerWillClose {
    [_session.typing inputControllerWillClose];
    [super inputControllerWillClose];
}
- (void)commitComposition:(id)sender {[_session.typing commitComposition:sender];}
- (NSUInteger)recognizedEvents:(id)sender {return [_session.typing recognizedEvents:sender];}
- (BOOL)handleEvent:(NSEvent *)event client:(id)sender {
    return [[_session typingForEvent] handleEvent:event client:sender];
}
- (void)showPreferences:(id)sender {[_session.typing showPreferences:sender];}
- (NSMenu *)menu {return [_session.typing menu];}
@end

// Used only by the disposable macOS runner. Keep two unfinished sessions
// and one idle controller open while Installer replaces this app on disk.
static int verifyUpdate(void) {
    RTInput *cn=[RTInput new],*en=[RTInput new],*idle=[RTInput new];
    if(![cn attachTo:nil] || ![en attachTo:nil] || ![idle attachTo:nil])return 11;
    [cn.typing activateServer:nil];
    [idle.typing activateServer:nil];
    Class original=[cn.typing class];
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
    // Pausing in an unfinished word must never be sufficient to reload it.
    while([idle.typing class]==original && end.timeIntervalSinceNow>0)
        [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.04]];
    if([idle.typing class]==original || ![idle.typing isActive] ||
       [cn.typing class]!=original || [en.typing class]!=original)return 43;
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
    if([en.typing class]!=original || [cn.typing class]!=original)return 44;
    [en reset];
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:1.4]];
    [cn typingForEvent]; // Even a key which doesn't insert text postpones reload.
    [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:1.0]];
    if([cn.typing class]!=original || [en.typing class]!=[idle.typing class])return 45;
    while([cn.typing class]==original && end.timeIntervalSinceNow>0)
        [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.04]];
    if([cn.typing class]!=[idle.typing class] || ![cn.typing isActive] || [en.typing isActive])return 46;
    if(![en key:'n' text:&text replace:&replace] || !text || strcmp(text,"n"))return 47;
    [en finish:YES];
    puts("Typing UI reloaded automatically after idle, preserving active and suspended input sessions.");
    printf("Live engine %s -> %s passed in PID %d, including Pinyin, spelling and manual English.\n",
           old.UTF8String,idle.version.UTF8String,NSProcessInfo.processInfo.processIdentifier);
    return 0;
}
static IMKServer *server;
int main(int argc,const char **argv) {
    @autoreleasepool {
        BOOL test=argc==2 && !strcmp(argv[1],"--test");
        if(![RTInput startWatching:!test])return 10;
        if(test)return [RTInput verifyTyping];
        if(argc==2 && !strcmp(argv[1],"--test-update"))return verifyUpdate();
        [NSApplication sharedApplication];
        NSBundle *bundle=NSBundle.mainBundle;
        server=[[IMKServer alloc] initWithName:[bundle objectForInfoDictionaryKey:@"InputMethodConnectionName"] bundleIdentifier:bundle.bundleIdentifier];
        if(!server)return 1;
        [NSApp run];
    }
    return 0;
}
