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
static NSInteger PackMode(NSString *code) {
    return 4+([code characterAtIndex:0]-'a')*26+[code characterAtIndex:1]-'a';
}
static NSDictionary *PackStrings;
static NSDictionary<NSString *,NSString *> *Packs(void) {
    static NSDictionary *packs;
    static NSInteger revision;
    NSInteger current=[Prefs() integerForKey:@"PackGeneration"];
    if(!packs || current!=revision) {
        NSMutableDictionary *list=[NSMutableDictionary dictionary],*tables=[NSMutableDictionary dictionary];
        NSString *folder=[NSHomeDirectory() stringByAppendingPathComponent:@"Library/Application Support/Rustype/Languages"];
        NSFileManager *fs=NSFileManager.defaultManager;
        for(NSString *file in [fs contentsOfDirectoryAtPath:folder error:nil]) {
            if(list.count>=32)break;
            if([file rangeOfString:@"^[a-z]{2}\\.rtlang$" options:NSRegularExpressionSearch].location==NSNotFound)continue;
            NSString *path=[folder stringByAppendingPathComponent:file],*code=file.stringByDeletingPathExtension;
            NSDictionary *attrs=[fs attributesOfItemAtPath:path error:nil];
            if(![attrs.fileType isEqual:NSFileTypeRegular]||attrs.fileSize>2097152)continue;
            NSString *data=[NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
            NSArray *lines=[data componentsSeparatedByString:@"\n"];
            NSArray *header=[lines.firstObject componentsSeparatedByString:@"\t"];
            if(header.count!=3||![header[0] isEqual:@"Rustype language 1"]||![header[1] isEqual:code])continue;
            list[[@"Pack." stringByAppendingString:code]]=header[2];
            NSMutableDictionary *table=[NSMutableDictionary dictionary];
            for(NSString *line in lines)if([line hasPrefix:@"U\t"]){
                NSArray *c=[line componentsSeparatedByString:@"\t"];
                if(c.count==3)table[c[1]]=c[2];
            }
            tables[@(PackMode(code))]=table;
        }
        packs=[list copy];PackStrings=[tables copy];revision=current;
    }
    return packs;
}
static NSInteger Language(void) {
    NSInteger choice = [Prefs() integerForKey:@"Language"];
    if (choice>=1 && choice<=3) return choice;
    NSString *preferred=NSLocale.preferredLanguages.firstObject.lowercaseString;
    Packs();
    if(choice>=4&&PackStrings[@(choice)])return choice;
    NSString *code=[preferred componentsSeparatedByString:@"-"].firstObject;
    if(code.length==2&&Packs()[[@"Pack." stringByAppendingString:code]])return PackMode(code);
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
    if(lang>=4)return PackStrings[@(lang)][key] ?: key;
    if(!strings){
        NSString *path=[NSBundle.mainBundle pathForResource:@"ui" ofType:@"tsv"];
        NSString *table=[NSString stringWithContentsOfFile:path encoding:NSUTF8StringEncoding error:nil];
        NSMutableDictionary *dict=[NSMutableDictionary dictionary];
        for(NSString *row in [table componentsSeparatedByString:@"\n"]){
            NSArray *cols=[row componentsSeparatedByString:@"\t"];
            if(cols.count==3) dict[cols[0]]=cols;
        }
        strings=[dict copy];
    }
    return [strings[key] objectAtIndex:lang-1] ?: key;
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
