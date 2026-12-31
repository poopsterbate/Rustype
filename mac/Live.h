#import <Foundation/Foundation.h>
#import "Rustype.h"

// The IMK controller owns this handle. Only the main thread may call it.
// The loader never reads text, contacts a server, or changes input sources.
@interface RTInput : NSObject
+ (BOOL)startWatching:(BOOL)watch;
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
