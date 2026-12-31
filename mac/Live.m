#import "Live.h"
#import <CoreServices/CoreServices.h>
#import <Security/Security.h>
#include <dlfcn.h>
#include <sys/stat.h>

static dispatch_queue_t worker;
static NSString *bundlePath;
static NSString *loaded;
static NSString *const installed = @"/Library/Input Methods/Rustype.app";
static NSString *const changed = @"RustypeEngineReady";

// NSBundle caches Info.plist, including when Installer has replaced the
// whole app. Read the on-disk version only at launch and after file events.
static NSString *diskVersion(void) {
    NSString *path=[bundlePath stringByAppendingPathComponent:@"Contents/Info.plist"];
    NSDictionary *info=[NSDictionary dictionaryWithContentsOfFile:path];
    NSString *v=info[@"CFBundleShortVersionString"];
    if(![info[@"CFBundleIdentifier"] isEqual:@"io.github.poopsterbate.inputmethod.Rustype"] ||
       ![v isKindOfClass:NSString.class] || v.length>32 ||
       [v rangeOfString:@"^[0-9]+\\.[0-9]+\\.[0-9]+$" options:NSRegularExpressionSearch].location!=0)return nil;
    return v;
}

static BOOL protectedPath(NSString *path) {
    // A local unsigned build may smoke-test its own bundle but never watches
    // for replacements. Production only follows the fixed system installation.
    if(![bundlePath isEqual:installed])return YES;
    for(NSString *p=path;p.length>1;p=p.stringByDeletingLastPathComponent){
        struct stat st;
        if(lstat(p.fileSystemRepresentation,&st) || st.st_uid!=0 ||
           S_ISLNK(st.st_mode) || (st.st_mode&S_IWOTH) ||
           ((st.st_mode&S_IWGRP) && st.st_gid!=0 && st.st_gid!=80))return NO;
    }
    return YES;
}

static BOOL validBundle(void) {
    NSURL *url=[NSURL fileURLWithPath:bundlePath isDirectory:YES];
    SecStaticCodeRef code=NULL;
    if(SecStaticCodeCreateWithPath((__bridge CFURLRef)url,kSecCSDefaultFlags,&code)!=errSecSuccess)return NO;
    OSStatus status=SecStaticCodeCheckValidity(code,kSecCSStrictValidate|kSecCSCheckNestedCode,NULL);
    CFRelease(code);
    return status==errSecSuccess;
}

// The image and both Objective-C class names are keyed by the typing
// sources. An engine-only update reuses the same classes. Never unload
// registered AppKit classes or keep old view/controller instances alive.
static Class typingClass(void) {
    NSString *plist=[bundlePath stringByAppendingPathComponent:@"Contents/Info.plist"];
    NSString *key=[NSDictionary dictionaryWithContentsOfFile:plist][@"RustypeTypingVersion"];
    if(![key isKindOfClass:NSString.class] || key.length!=24 ||
       [key rangeOfString:@"^[a-f0-9]{24}$" options:NSRegularExpressionSearch].location!=0)return Nil;
    NSString *name=[@"RTBehavior_" stringByAppendingString:key];
    Class cls=NSClassFromString(name);
    if(!cls){
        NSString *path=[bundlePath stringByAppendingFormat:@"/Contents/Frameworks/RustypeTyping-%@.dylib",key];
        if(!protectedPath(path) || !dlopen(path.fileSystemRepresentation,RTLD_NOW|RTLD_LOCAL|RTLD_FIRST))return Nil;
        cls=NSClassFromString(name);
    }
    return [cls conformsToProtocol:@protocol(RTTypingV1)]?cls:Nil;
}

@interface RTModule : NSObject {
@public
    const RTApi *api;
    const char *(*translation)(Session *,uint32_t);
    const char *(*meanings)(Session *,uint32_t);
    void (*translateWords)(Session *,bool);
    NSString *version;
    Class behavior;
}
- (instancetype)initVersion:(NSString *)v update:(BOOL)update;
@end

@implementation RTModule {
    void *_library, *_map;
}
- (instancetype)initVersion:(NSString *)v update:(BOOL)update {
    if(!(self=[super init]) || !v)return nil;
    NSString *binary=[bundlePath stringByAppendingFormat:@"/Contents/Frameworks/RustypeEngine-%@.dylib",v];
    NSString *data=[bundlePath stringByAppendingPathComponent:@"Contents/Resources/Rustype.dat"];
    if(!protectedPath(binary) || !protectedPath(data) || (update && !validBundle()))return nil;
    _library=dlopen(binary.fileSystemRepresentation,RTLD_NOW|RTLD_LOCAL|RTLD_FIRST);
    if(!_library)return nil;
    const RTApi *(*entry)(void)=dlsym(_library,"RustypeEngineV1");
    api=entry?entry():NULL;
    translation=dlsym(_library,"rt_translation");
    meanings=dlsym(_library,"rt_meanings");
    translateWords=dlsym(_library,"rt_translate_words");
    if(!api || api->size!=sizeof(RTApi) || !api->version || strcmp(api->version,v.UTF8String) ||
       !api->map || !api->unmap || !api->create || !api->release || !api->idle || !api->learning ||
       !api->reset || !api->config || !api->key || !api->finish || !api->view)return nil;
    _map=api->map(data.fileSystemRepresentation);
    if(!_map || ![diskVersion() isEqual:v])return nil;
    behavior=typingClass();
    if(!behavior || ![diskVersion() isEqual:v])return nil;
    version=v;
    return self;
}
- (void)dealloc {
    if(_map)api->unmap(_map);
    if(_library)dlclose(_library);
}
@end

@interface RTSession : NSObject {
@public
    RTModule *module;
    Session *session;
}
- (instancetype)initModule:(RTModule *)generation;
@end
@implementation RTSession
- (instancetype)initModule:(RTModule *)generation {
    if(!(self=[super init]) || !generation)return nil;
    module=generation;
    session=module->api->create();
    return session?self:nil;
}
- (void)dealloc {
    if(!session)return;
    // SQLite teardown and the last dlclose can be expensive. Retain the
    // corresponding module until its last session is released on the worker.
    RTModule *owner=module;
    Session *old=session;
    dispatch_async(worker,^{owner->api->release(old);});
}
@end

static RTModule *active; // main thread only
static unsigned sequence; // serial worker only

static void check(unsigned event,unsigned attempt) {
    if(sequence!=event)return;
    NSString *v=diskVersion();
    if(v && [v compare:loaded options:NSNumericSearch]!=NSOrderedDescending)return;
    RTModule *next=[[RTModule alloc]initVersion:v update:YES];
    RTSession *probe=next?[[RTSession alloc]initModule:next]:nil;
    if(!probe || !next->api->learning(probe->session)){
        // Installer may still be swapping bundle components. Bound all retries.
        if(attempt<4)dispatch_after(dispatch_time(DISPATCH_TIME_NOW,(250LL<<attempt)*NSEC_PER_MSEC),
                                  worker,^{check(event,attempt+1);});
        return;
    }
    loaded=v;
    dispatch_async(dispatch_get_main_queue(),^{
        active=next;
        [NSNotificationCenter.defaultCenter postNotificationName:changed object:next];
    });
}
static void filesChanged(ConstFSEventStreamRef stream,void *context,size_t count,void *paths,
                         const FSEventStreamEventFlags *flags,const FSEventStreamEventId *ids) {
    unsigned event=++sequence;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,180*NSEC_PER_MSEC),worker,^{check(event,0);});
}

@implementation RTInput {
    RTSession *_current,*_pending;
    __weak id _owner;
    NSTimer *_reload;
    BOOL _reloadPending;
    BOOL _automatic,_words,_emoji,_manual;
    NSUInteger _editing;
}
+ (BOOL)startWatching:(BOOL)watch {
    bundlePath=NSBundle.mainBundle.bundlePath;
    if(watch && ![bundlePath isEqual:installed])return NO;
    worker=dispatch_queue_create("io.github.poopsterbate.Rustype.engine",DISPATCH_QUEUE_SERIAL);
    loaded=diskVersion();
    active=[[RTModule alloc]initVersion:loaded update:NO];
    if(!active)return NO;
    if(watch){
        // Watch the parent because Installer can replace the app directory
        // itself. No recurring timer or file stat in the keystroke path.
        static FSEventStreamRef stream;
        NSArray *paths=@[bundlePath.stringByDeletingLastPathComponent];
        stream=FSEventStreamCreate(NULL,filesChanged,NULL,(__bridge CFArrayRef)paths,
                                    kFSEventStreamEventIdSinceNow,0.15,kFSEventStreamCreateFlagNone);
        if(stream){
            FSEventStreamSetDispatchQueue(stream,worker);
            if(!FSEventStreamStart(stream))NSLog(@"Rustype could not watch for engine updates");
        }
        dispatch_async(worker,^{check(sequence,0);});
    }
    return YES;
}
- (instancetype)init {
    if(!(self=[super init]))return nil;
    _current=[[RTSession alloc]initModule:active];
    if(!_current)return nil;
    _automatic=_words=_emoji=YES;
    [NSNotificationCenter.defaultCenter addObserver:self selector:@selector(prepare:) name:changed object:nil];
    return self;
}
- (NSString *)version {return _current->module->version;}
+ (int)verifyTyping {
    RTInput *s=[RTInput new];
    return s?[active->behavior verify:s]:1;
}
- (BOOL)attachTo:(id)owner {
    _owner=owner;
    _typing=[[_current->module->behavior alloc] initWithSession:self owner:owner active:NO manual:_manual];
    return _typing!=nil;
}
- (void)dealloc {[_reload invalidate];}
- (void)scheduleReload {
    if(!_reloadPending)return;
    if(_reload){
        _reload.fireDate=[NSDate dateWithTimeIntervalSinceNow:2.0];
        return;
    }
    __weak RTInput *weakSelf=self;
    _reload=[NSTimer scheduledTimerWithTimeInterval:2.0 repeats:NO block:^(NSTimer *timer){
        RTInput *s=weakSelf;
        if(!s || s->_reload!=timer)return;
        s->_reload=nil;
        // Never replace a delegate during an IMK edit, an unfinished
        // composition (including English), or a visible candidate/notice.
        // If busy, the next event or reset will rearm the one-shot timer.
        if(s->_editing || ![s.typing canReload] ||
           !s->_current->module->api->idle(s->_current->session))return;
        Class next=s->_current->module->behavior;
        id<RTTypingV1> replacement=[[next alloc] initWithSession:s owner:s->_owner
            active:[s.typing isActive] manual:s->_manual];
        if(replacement){
            s->_typing=replacement;
            s->_reloadPending=NO;
        }
    }];
}
- (id<RTTypingV1>)typingForEvent {
    if(_reloadPending)[self scheduleReload];
    return _typing;
}
- (void)prepare:(NSNotification *)event {
    RTModule *generation=event.object;
    __weak RTInput *weakSelf=self;
    dispatch_async(worker,^{
        RTSession *ready=[[RTSession alloc]initModule:generation];
        if(!ready || !generation->api->learning(ready->session))return;
        dispatch_async(dispatch_get_main_queue(),^{
            RTInput *slot=weakSelf;
            if(!slot || active!=generation)return;
            slot->_pending=ready;
            [slot adoptIfIdle];
        });
    });
}
- (void)adoptIfIdle {
    if(!_pending || _editing || !_current->module->api->idle(_current->session))return;
    if(_pending->module==active){
        _current=_pending;
        [self configure:_automatic completions:_words emoji:_emoji manual:_manual];
        _reloadPending=_typing && [_typing class]!=_current->module->behavior;
        if(_reloadPending)[self scheduleReload];
        else {[_reload invalidate];_reload=nil;}
    }
    _pending=nil;
}
- (void)beginEdit {++_editing;}
- (void)endEdit {
    --_editing;
    [self adoptIfIdle];
    // A selection made with the mouse need not generate a key event.
    if(_reloadPending && !_editing && !_reload)[self scheduleReload];
}
- (void)configure:(BOOL)automatic completions:(BOOL)words emoji:(BOOL)emoji manual:(BOOL)manual {
    _automatic=automatic;_words=words;_emoji=emoji;_manual=manual;
    _current->module->api->config(_current->session,automatic,words,emoji,manual);
    if(_current->module->translateWords)_current->module->translateWords(_current->session,_translateWords);
}
- (void)reset {
    _current->module->api->reset(_current->session);
    [self adoptIfIdle];
    if(_reloadPending)[self scheduleReload];
}
- (BOOL)key:(uint32_t)key text:(const char **)text replace:(const char **)replace {
    return _current->module->api->key(_current->session,key,text,replace);
}
- (void)finish:(BOOL)ok {_current->module->api->finish(_current->session,ok);}
- (NSString *)translation:(NSUInteger)slot {
    if(slot>=5 || !_current->module->translation)return nil;
    const char *result=_current->module->translation(_current->session,(uint32_t)slot);
    return result?[NSString stringWithUTF8String:result]:nil;
}
- (NSArray<NSString *> *)meanings:(NSUInteger)slot {
    if(slot>=5)return nil;
    if(!_current->module->meanings){
        NSString *first=[self translation:slot];
        return first?@[first]:nil;
    }
    const char *result=_current->module->meanings(_current->session,(uint32_t)slot);
    return result?[[NSString stringWithUTF8String:result] componentsSeparatedByString:@"\n"]:nil;
}
- (void)view:(Page *)page {_current->module->api->view(_current->session,page);}
@end
