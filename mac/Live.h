#import <Foundation/Foundation.h>
#import "Rustype.h"

// Stable boundary between the IMK server and each version of the typing UI.
// All methods are main-thread only. The delegate borrows its session.
@class RTInput, NSEvent, NSMenu;
@protocol RTTypingV1 <NSObject>
+ (int)verify:(RTInput *)session;
- (instancetype)initWithSession:(RTInput *)session owner:(id)owner active:(BOOL)active manual:(BOOL)manual;
- (BOOL)canReload;
- (BOOL)isActive;
- (void)activateServer:(id)sender;
- (void)deactivateServer:(id)sender;
- (void)inputControllerWillClose;
- (void)commitComposition:(id)sender;
- (NSUInteger)recognizedEvents:(id)sender;
- (BOOL)handleEvent:(NSEvent *)event client:(id)sender;
- (void)showPreferences:(id)sender;
- (NSMenu *)menu;
@end

// The IMK controller owns this handle. Only the main thread may call it.
// The loader never reads text, contacts a server, or changes input sources.
@interface RTInput : NSObject
+ (BOOL)startWatching:(BOOL)watch;
+ (int)verifyTyping;
@property(readonly,strong) id<RTTypingV1> typing;
- (BOOL)attachTo:(id)owner;
- (id<RTTypingV1>)typingForEvent;
@property(readonly) NSString *version;
@property BOOL translateWords;
- (void)configure:(BOOL)automatic completions:(BOOL)words emoji:(BOOL)emoji manual:(BOOL)manual;
- (void)reset;
- (BOOL)key:(uint32_t)key text:(const char **)text replace:(const char **)replace;
- (void)finish:(BOOL)ok;
- (void)view:(Page *)page;
- (NSString *)translation:(NSUInteger)slot;
- (NSArray<NSString *> *)meanings:(NSUInteger)slot;
- (void)beginEdit;
- (void)endEdit;
@end
