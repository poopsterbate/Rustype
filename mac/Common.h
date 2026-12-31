#import <Cocoa/Cocoa.h>

static NSString *const RTDomain = @"io.github.poopsterbate.Rustype";
static NSString *const RTChange = @"io.github.poopsterbate.Rustype.PreferencesChanged";
static NSString *const RTDelayKey = @"SuggestionDelayMs";
enum { RTDefaultDelay = 0, RTMaxDelay = 1000, RTDelayStep = 50 };
static NSUserDefaults *Prefs(void) {
    static NSUserDefaults *p;
    if (!p) {
        p=[[NSUserDefaults alloc] initWithSuiteName:RTDomain];
        [p registerDefaults:@{@"TranslateOnPause":@YES,@"HoverMs":@700,@"Scale":@100,@"Spacing":@1,@"IdleSeconds":@3,RTDelayKey:@(RTDefaultDelay),
          @"AutoEnglish":@YES,@"Completions":@YES,@"Emoji":@YES,@"SwitchKey":@57,@"SwitchPopup":@YES}];
    }
    return p;
}
static NSInteger TranslationDelayMs(void) {
    return MAX(0,MIN(2000,[Prefs() integerForKey:@"HoverMs"]));
}
static BOOL TranslateOnPause(void) {
    return [Prefs() boolForKey:@"TranslateOnPause"] && TranslationDelayMs()>0;
}
static NSInteger SuggestionDelayMs(void) {
    NSInteger value=[Prefs() integerForKey:RTDelayKey];
    return MAX(0,MIN(RTMaxDelay,value));
}
static unsigned short SingleKey(unsigned short code) {
    switch(code) {case 60:return 56;case 61:return 58;case 62:return 59;case 54:return 55;default:return code;}
}
static NSEventModifierFlags ModifierFlag(unsigned short code) {
    switch(SingleKey(code)) {
        case 56:return NSEventModifierFlagShift;
        case 57:return NSEventModifierFlagCapsLock;
        case 58:return NSEventModifierFlagOption;
        case 59:return NSEventModifierFlagControl;
        case 55:return NSEventModifierFlagCommand;
        case 63:return NSEventModifierFlagFunction;
        default:return 0;
    }
}
static NSInteger Language(void) {
    NSInteger choice = [Prefs() integerForKey:@"Language"];
    if (choice>=1 && choice<=4) return choice;
    NSString *preferred=NSLocale.preferredLanguages.firstObject.lowercaseString;
    if ([preferred isEqual:@"tr"] || [preferred hasPrefix:@"tr-"])return 4;
    if ([preferred hasPrefix:@"yue"]) return 3;
    if (![preferred hasPrefix:@"zh"]) return 1;
    if ([preferred containsString:@"hans"]) return 2;
    return [preferred containsString:@"hant"] || [preferred containsString:@"-hk"] ||
           [preferred containsString:@"-mo"] || [preferred containsString:@"-tw"] ? 3 : 2;
}
static NSString *Tr(NSString *key) {
    static NSDictionary *strings;
    NSInteger lang=Language();
    if(lang==1)return key;
    if(!strings){
        NSString *path=[NSBundle.mainBundle pathForResource:@"ui" ofType:@"tsv"];
        NSString *table=[NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
        NSMutableDictionary *dict=[NSMutableDictionary dictionary];
        for(NSString *row in [table componentsSeparatedByString:@"\n"]){
            NSArray *cols=[row componentsSeparatedByString:@"\t"];
            if(cols.count==4) dict[cols[0]]=cols;
        }
        strings=[dict copy];
    }
    return [strings[key] objectAtIndex:lang-1] ?: key;
}
static NSDictionary<NSString *,NSString *> *Packs(void) {
    static NSDictionary *packs;
    if(!packs) {
        NSMutableDictionary *list=[NSMutableDictionary dictionary];
        NSString *path=[NSBundle.mainBundle pathForResource:@"languages" ofType:@"tsv"];
        NSString *table=[NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
        for(NSString *row in [table componentsSeparatedByCharactersInSet:NSCharacterSet.newlineCharacterSet]) {
            NSArray<NSString *> *pair=[row componentsSeparatedByString:@"\t"];
            if(pair.count!=2 || pair[0].length!=2)continue;
            list[[@"Pack." stringByAppendingString:pair[0]]]=pair[1];
        }
        packs=[list copy];
    }
    return packs;
}
static NSArray<NSString *> *PackKeys(void) {
    return [Packs().allKeys sortedArrayUsingSelector:@selector(compare:)];
}
static BOOL HasPack(void) {
    for(NSString *key in Packs())if([Prefs() boolForKey:key])return YES;
    return NO;
}
static NSString *PackName(void) {
    NSString *extra=nil;
    for(NSString *key in Packs())if([Prefs() boolForKey:key]){
        if(extra)return @"ABC";
        extra=Packs()[key];
    }
    return extra?[@"English + " stringByAppendingString:extra]:@"English";
}
static NSAppearance *Theme(void) {
    NSInteger style=[Prefs() integerForKey:@"Theme"];
    if(style==0)return nil;
    return [NSAppearance appearanceNamed:style==2?NSAppearanceNameDarkAqua:NSAppearanceNameAqua];
}
static NSColor *Accent(void) {
    NSData *data=[Prefs() dataForKey:@"Accent"];
    NSColor *c=data?[NSKeyedUnarchiver unarchivedObjectOfClass:NSColor.class fromData:data error:nil]:nil;
    return c ?: NSColor.controlAccentColor;
}
static NSString *Converted(NSString *word,BOOL traditional) {
    if(!traditional || [word canBeConvertedToEncoding:NSASCIIStringEncoding]) return word;
    return [word stringByApplyingTransform:@"Hans-Hant" reverse:NO] ?: word;
}
static NSString *Output(NSString *word) {
    return Converted(word,[Prefs() boolForKey:@"Traditional"]);
}
static NSString *Version(void) {
    return [NSBundle.mainBundle objectForInfoDictionaryKey:@"CFBundleShortVersionString"];
}
