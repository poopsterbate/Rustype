import AppKit
import Carbon

let app = NSApplication.shared
let phase = CommandLine.arguments[1]
let identifier = "io.github.poopsterbate.inputmethod.Rustype"
func property(_ source: TISInputSource, _ key: CFString) -> String {
    guard let p = TISGetInputSourceProperty(source, key) else { return "-" }
    return String(describing: Unmanaged<AnyObject>.fromOpaque(p).takeUnretainedValue())
}
func inspect(_ all: Bool) -> [TISInputSource] {
    let list = TISCreateInputSourceList(nil, all).takeRetainedValue() as! [TISInputSource]
    let matches = list.filter {
        property($0,kTISPropertyInputSourceID).lowercased().contains("rustype") ||
        property($0,kTISPropertyBundleID).lowercased().contains("rustype")
    }
    print("\(phase) all=\(all) total=\(list.count) Rustype=\(matches.count)")
    for source in matches {
        for key: CFString in [kTISPropertyInputSourceID,kTISPropertyBundleID,kTISPropertyInputSourceType,kTISPropertyInputSourceLanguages,kTISPropertyLocalizedName,kTISPropertyInputSourceIsEnableCapable,kTISPropertyInputSourceIsSelectCapable,kTISPropertyInputSourceIsEnabled,kTISPropertyInputSourceIsSelected] {
            print("  \(key) = \(property(source,key))")
        }
    }
    return matches
}
let file = URL(fileURLWithPath:ProcessInfo.processInfo.environment["RUNNER_TEMP"]!).appendingPathComponent("previous.json")
func available() -> Set<String> {
    let list = TISCreateInputSourceList(nil, false).takeRetainedValue() as! [TISInputSource]
    return Set(list.map {property($0,kTISPropertyInputSourceID)})
}
if phase == "before" {
    try JSONEncoder().encode(available()).write(to:file)
}
if phase == "add" || phase == "disable" {
    app.setActivationPolicy(.regular)
    app.finishLaunching()
    app.activate(ignoringOtherApps:true)
}
let token = DistributedNotificationCenter.default().addObserver(forName: nil, object: nil,queue:nil) { n in
    if n.name.rawValue.lowercased().range(of:"tis|input|keyboard|hitoolbox|tsm",options:.regularExpression) != nil {
        print("changed",n.name.rawValue, n.object ?? "-", n.userInfo?.keys.map { String(describing:$0) } ?? [])
    }
}
let before = inspect(true)
let enabled = inspect(false)
for id in ["com.apple.systempreferences","io.github.poopsterbate.Rustype.Settings",identifier] {
    print("\(id) running=\(NSRunningApplication.runningApplications(withBundleIdentifier:id).count)")
}
if ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" {
    if phase == "register" {
        let url = URL(fileURLWithPath:"/Library/Input Methods/Rustype.app",isDirectory:true)
        print("TISRegisterInputSource", TISRegisterInputSource(url as CFURL))
    }
    if phase == "enable" && enabled.isEmpty {
        for s in before where property(s,kTISPropertyBundleID) == identifier {
            print("TISEnableInputSource", TISEnableInputSource(s))
        }
    }
}
if phase == "fixture" && ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" {
    if let s = enabled.first(where: {property($0,kTISPropertyBundleID) == identifier}) {
        app.setActivationPolicy(.regular)
        let w = NSWindow(contentRect:NSRect(x:0,y:0,width:480,height:200),styleMask:[.titled],backing:.buffered,defer:false)
        let field = NSTextView(frame:w.contentView!.bounds)
        w.contentView = field
        func pump(_ seconds: Double) {
            let stop = Date(timeIntervalSinceNow:seconds)
            while Date() < stop {
                if let event = app.nextEvent(matching:.any,until:stop,inMode:.default,dequeue:true) {
                    app.sendEvent(event)
                }
                app.updateWindows()
            }
        }
        app.finishLaunching()
        app.activate(ignoringOtherApps:true)
        pump(0.8)
        w.makeKeyAndOrderFront(nil)
        w.makeFirstResponder(field)
        app.activate(ignoringOtherApps:true)
        pump(1)
        print("TISSelectInputSource", TISSelectInputSource(s))
        pump(3)
        print("active host count",NSRunningApplication.runningApplications(withBundleIdentifier:identifier).count)
        print("active context",field.inputContext?.selectedKeyboardInputSource ?? "-")
        print("active", app.isActive, "key", w.isKeyWindow, "field", w.firstResponder === field)
        print("secure input", IsSecureEventInputEnabled())
        for style in [2] {
        field.string = ""
        for (char,key) in zip("nihao ",[45,34,4,0,31,49]) {
            let event = NSEvent.keyEvent(with:.keyDown, location:.zero, modifierFlags:[], timestamp:ProcessInfo.processInfo.systemUptime, windowNumber:w.windowNumber, context:nil, characters:String(char),charactersIgnoringModifiers:String(char),isARepeat:false,keyCode:UInt16(key))!
            if style == 0 { app.sendEvent(event) }
            if style == 1 { print("context handled",field.inputContext!.handleEvent(event)) }
            if style == 2 {
                let cge = CGEvent(keyboardEventSource:nil,virtualKey:UInt16(key),keyDown:true)!
                let ev = NSEvent(cgEvent:cge)!
                app.sendEvent(ev)
            }
            pump(0.2)
        }
        pump(1)
        print("test field",field.string,"marked",field.hasMarkedText(),"key window",w.isKeyWindow)
        print("host after input", NSRunningApplication.runningApplications(withBundleIdentifier:identifier).count)
        if field.string == "你好" && !field.hasMarkedText() {
            try "ok".write(to:file.appendingPathExtension("typing"),atomically:true,encoding:.utf8)
            break
        }
        }
    }
}
if phase == "final" {
    let old = try JSONDecoder().decode(Set<String>.self,from:Data(contentsOf:file))
    print("preserved",old.isSubset(of:available()),"added",available().subtracting(old))
    guard old.isSubset(of:available()),enabled.count == 1 else { exit(1) }
}
if phase == "add" || phase == "disable" {
    precondition(ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted")
    let domain="com.apple.inputsources" as CFString
    let key="AppleEnabledThirdPartyInputSources" as CFString
    if phase == "add" {
        let url = URL(fileURLWithPath:"/Library/Input Methods/Rustype.app",isDirectory:true)
        print("TISRegisterInputSource", TISRegisterInputSource(url as CFURL))
        var entries=(CFPreferencesCopyAppValue(key,domain) as? [[String:Any]]) ?? []
        entries.append(["Bundle ID":identifier,"InputSourceKind":"Keyboard Input Method"])
        CFPreferencesSetAppValue(key,entries as CFArray,domain)
        print("success", CFPreferencesAppSynchronize(domain))
    } else {
        print("TISSelectInputSource ascii", TISSelectInputSource(TISCopyCurrentASCIICapableKeyboardLayoutInputSource().takeRetainedValue()))
        print("TISDisableInputSource", TISDisableInputSource(enabled.first!))
    }
        for i in 0..<22 {
        if i == 2 && phase == "add" {
            print("posting",kTISNotifyEnabledKeyboardInputSourcesChanged!)
            DistributedNotificationCenter.default().postNotificationName(Notification.Name(kTISNotifyEnabledKeyboardInputSourcesChanged as String), object:nil,userInfo:nil,deliverImmediately:true)
        }
        if i == 6 && phase == "add" {
            print("register again",TISRegisterInputSource(URL(fileURLWithPath:"/Library/Input Methods/Rustype.app",isDirectory:true) as CFURL))
        }
        print("poll",i,available().contains(identifier), property(TISCopyCurrentKeyboardInputSource().takeRetainedValue(), kTISPropertyInputSourceID))
                let stop = Date(timeIntervalSinceNow:0.25)
        while Date() < stop {
            if let event = app.nextEvent(matching:.any,until:stop,inMode:.default,dequeue:true) {
                app.sendEvent(event)
            }
            app.updateWindows()
        }
    }
}
if phase == "activate" && ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted" {
    if let s = enabled.first { print("TISSelectInputSource",TISSelectInputSource(s)) }
}
