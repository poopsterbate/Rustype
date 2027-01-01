import AppKit
import ApplicationServices
import Carbon
guard ProcessInfo.processInfo.environment["RUNNER_ENVIRONMENT"] == "github-hosted",AXIsProcessTrusted(),let settings=NSRunningApplication.runningApplications(withBundleIdentifier:"com.apple.systempreferences").first else {fatalError("No accessibility or settings")}
let app=AXUIElementCreateApplication(settings.processIdentifier)
func value(_ o:AXUIElement,_ key:String)->AnyObject?{
    var v: CFTypeRef?
    AXUIElementCopyAttributeValue(o,key as CFString,&v)
    return v
}
func str(_ o:AXUIElement,_ key:String)->String { value(o,key) as? String ?? "" }
func kids(_ o:AXUIElement)->[AXUIElement]{value(o,"AXChildren") as? [AXUIElement] ?? []}
func role(_ o:AXUIElement)->String {str(o,"AXRole")}
func label(_ o:AXUIElement)->String {
    ["AXTitle","AXDescription","AXIdentifier","AXValue","AXHelp"].map{str(o,$0)}.filter{!$0.isEmpty}.joined(separator:"|")
}
func scan(_ o:AXUIElement,_ depth:Int=0) -> [AXUIElement] {
    if depth>26 {return []}
    return [o]+kids(o).flatMap{scan($0,depth+1)}
}
func window()->AXUIElement { (value(app,"AXWindows") as! [AXUIElement])[0] }
func report(_ phase:String) -> [AXUIElement] {
    let list=scan(window())
    print("Panel",phase,list.count)
    for el in list where ["AXButton","AXTextField","AXSheet"].contains(role(el)) || label(el).lowercased().contains("rustype") || label(el).contains("Chinese") || label(el).contains("Input Sources") {
        print("UI",role(el),label(el).prefix(130))
    }
    return list
}
func press(_ e:AXUIElement){
    print("Press",label(e), AXUIElementPerformAction(e,"AXPress" as CFString).rawValue)
    Thread.sleep(forTimeInterval:1.5)
}
var list = report("initial")
if let b = list.first(where:{role($0)=="AXButton" && label($0).hasPrefix("Edit")}) {press(b);list=report("edit")}
if let b = list.first(where:{role($0)=="AXButton" && (label($0).lowercased().contains("add") || label($0).hasPrefix("+"))}) {
    press(b);list=report("add")
}
if let field = list.first(where:{role($0)=="AXTextField" && str($0,"AXSubrole")=="AXSearchField" && (label($0).contains("Search") || label($0).isEmpty)}), list.filter({role($0)=="AXSheet"}).count >= 2 {
    print("Search", AXUIElementSetAttributeValue(field,"AXValue" as CFString, "Rustype" as CFString).rawValue)
    Thread.sleep(forTimeInterval:1.5)
    list=report("search")
}
