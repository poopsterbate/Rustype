// launchd starts this one-shot worker. It accepts no user-supplied feed,
// command or package path and has no connection to the keyboard process.
#define RT_BACKGROUND 1
#import "Release.h"
#include <unistd.h>

static BOOL enabled(void) {
    NSFileManager *fs=NSFileManager.defaultManager;
    if([fs fileExistsAtPath:RT_PAUSE])return NO;
    NSDictionary *app=[NSDictionary dictionaryWithContentsOfFile:
        @"/Library/Input Methods/Rustype.app/Contents/Info.plist"];
    return [app[@"CFBundleShortVersionString"] isEqual:@RT_VERSION] &&
        [fs fileExistsAtPath:@"/Applications/Rustype Settings.app/Contents/MacOS/Rustype Settings"];
}
static NSURL *fetch(NSString *asset, NSString *directory, NSUInteger limit) {
    NSURL *url=[NSURL URLWithString:[source stringByAppendingString:asset]];
    NSURLSessionConfiguration *config=NSURLSessionConfiguration.ephemeralSessionConfiguration;
    config.timeoutIntervalForRequest=25;
    config.timeoutIntervalForResource=240;
    config.HTTPShouldSetCookies=NO;
    config.URLCredentialStorage=nil;
    NSURLSession *session=[NSURLSession sessionWithConfiguration:config];
    dispatch_semaphore_t done=dispatch_semaphore_create(0);
    __block NSURL *saved=nil;
    NSURLSessionDownloadTask *download=[session downloadTaskWithURL:url completionHandler:^(NSURL *file,NSURLResponse *response,NSError *err){
        NSNumber *length=nil;
        if(!err && [response isKindOfClass:NSHTTPURLResponse.class] &&
           [(NSHTTPURLResponse *)response statusCode]==200 && [response.URL.scheme isEqual:@"https"] &&
           [file getResourceValue:&length forKey:NSURLFileSizeKey error:nil] && length.unsignedIntegerValue<=limit){
            NSURL *out=[NSURL fileURLWithPath:[directory stringByAppendingPathComponent:asset]];
            if([NSFileManager.defaultManager moveItemAtURL:file toURL:out error:nil])saved=out;
        }
        dispatch_semaphore_signal(done);
    }];
    [download resume];
    while(dispatch_semaphore_wait(done,dispatch_time(DISPATCH_TIME_NOW,NSEC_PER_SEC))!=0){
        if(download.countOfBytesReceived>(int64_t)limit || download.countOfBytesExpectedToReceive>(int64_t)limit)
            [download cancel];
    }
    [session finishTasksAndInvalidate];
    return saved;
}
static int check(NSString *folder, BOOL checkOnly){
    NSString *next=nil;
    NSUInteger size=0;
    NSURL *metadata=fetch(@"RustypeMac.update",folder,1024);
    if(!metadata)return 1;
    NSData *hash=SignedRelease([NSData dataWithContentsOfURL:metadata],&next,&size);
    if(!hash)return 1;
    if(checkOnly || [next compare:@RT_VERSION options:NSNumericSearch]!=NSOrderedDescending)return 0;
    NSURL *package=fetch(@"Rustype.pkg",folder,size);
    if(!package || !ValidPackage(package,hash,size))return 1;
    if(!enabled())return 0;
    NSTask *install=[NSTask new];
    install.executableURL=[NSURL fileURLWithPath:@"/usr/sbin/installer"];
    install.arguments=@[@"-pkg",package.path,@"-target",@"/"];
    if(![install launchAndReturnError:nil])return 1;
    [install waitUntilExit];
    return install.terminationStatus;
}
int main(int argc,const char **argv){
    @autoreleasepool {
        if(geteuid()!=0 || !enabled())return 0;
        char tmp[]="/private/var/tmp/rustype.XXXXXX";
        if(!mkdtemp(tmp))return 1;
        NSString *path=[NSString stringWithUTF8String:tmp];
        int rc=check(path,argc>1);
        [NSFileManager.defaultManager removeItemAtPath:path error:nil];
        return rc;
    }
}
