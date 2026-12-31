// Settings is a user process. Installer and launchd never select an input source.
static NSString *const RTInputID=@"io.github.poopsterbate.inputmethod.Rustype";
static id SourceProperty(TISInputSourceRef item,CFStringRef key) {
    return item?(__bridge id)TISGetInputSourceProperty(item,key):nil;
}
static NSArray *KeyboardSources(NSString *identifier,BOOL includeDisabled) {
    NSMutableDictionary *filter=[@{(__bridge id)kTISPropertyInputSourceCategory:(__bridge id)kTISCategoryKeyboardInputSource} mutableCopy];
    if(identifier)filter[(__bridge id)kTISPropertyInputSourceID]=identifier;
    return CFBridgingRelease(TISCreateInputSourceList((__bridge CFDictionaryRef)filter,includeDisabled));
}
static BOOL RustypeSelected(void) {
    TISInputSourceRef current=TISCopyCurrentKeyboardInputSource();
    BOOL active=[SourceProperty(current,kTISPropertyInputSourceID) isEqual:RTInputID] &&
        [SourceProperty(current,kTISPropertyBundleID) isEqual:RTInputID];
    if(current)CFRelease(current);
    return active;
}
static BOOL SelectRustype(void) {
    if(RustypeSelected())return YES;
    if(!KeyboardSources(RTInputID,YES).count) {
        NSURL *path=[NSURL fileURLWithPath:@"/Library/Input Methods/Rustype.app" isDirectory:YES];
        if(![[NSBundle bundleWithURL:path].bundleIdentifier isEqual:RTInputID])return NO;
        TISRegisterInputSource((__bridge CFURLRef)path);
    }
    for(id value in KeyboardSources(RTInputID,YES)){
        TISInputSourceRef item=(__bridge TISInputSourceRef)value;
        if(![SourceProperty(item,kTISPropertyBundleID) isEqual:RTInputID])continue;
        if(![SourceProperty(item,kTISPropertyInputSourceIsEnabled) boolValue] && TISEnableInputSource(item)!=noErr)continue;
        if(TISSelectInputSource(item)==noErr)return RustypeSelected();
    }
    return NO;
}
static BOOL OtherPinyin(NSString *identifier,NSString *name,NSArray *languages) {
    if(!identifier.length || [identifier hasPrefix:RTInputID] || !name.length)return NO;
    if([identifier isEqual:@"com.apple.inputmethod.SCIM.ITABC"])return YES;
    if(![languages containsObject:@"zh-Hans"] && ![languages containsObject:@"zh-CN"] &&
        ![identifier hasPrefix:@"com.apple.inputmethod.SCIM."])return NO;
    return [name containsString:@"拼音"] || [name.lowercaseString containsString:@"pinyin"] ||
           [name.lowercaseString containsString:@"pin yin"];
}
static BOOL CanOffer(TISInputSourceRef item) {
    return [SourceProperty(item,kTISPropertyInputSourceIsSelectCapable) boolValue] &&
           [SourceProperty(item,kTISPropertyInputSourceIsEnableCapable) boolValue] &&
           OtherPinyin(SourceProperty(item,kTISPropertyInputSourceID),SourceProperty(item,kTISPropertyLocalizedName),
                       SourceProperty(item,kTISPropertyInputSourceLanguages));
}
static NSDictionary *OtherKeyboards(void) {
    NSMutableDictionary *names=[NSMutableDictionary dictionary];
    for(id value in KeyboardSources(nil,NO)){
        TISInputSourceRef item=(__bridge TISInputSourceRef)value;
        if(CanOffer(item))names[SourceProperty(item,kTISPropertyInputSourceID)]=SourceProperty(item,kTISPropertyLocalizedName);
    }
    return names;
}
static BOOL ChangeKeyboard(NSString *identifier,BOOL restore){
    if(!restore && !RustypeSelected())return NO;
    for(id value in KeyboardSources(identifier,YES)){
        TISInputSourceRef item=(__bridge TISInputSourceRef)value;
        if(!CanOffer(item))continue;
        if([SourceProperty(item,kTISPropertyInputSourceIsEnabled) boolValue]==restore)return YES;
        OSStatus result=restore?TISEnableInputSource(item):TISDisableInputSource(item);
        return result==noErr;
    }
    return NO;
}
