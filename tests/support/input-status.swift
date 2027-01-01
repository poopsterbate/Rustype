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
        print("TISSelectInputSource", TISSelectInputSource(s))
    }
}
