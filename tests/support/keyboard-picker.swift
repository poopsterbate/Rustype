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
func window()->AXUIElement {
    for _ in 0..<24 {
        if let w=(value(app,"AXWindows") as? [AXUIElement])?.first {return w}
        Thread.sleep(forTimeInterval:0.5)
    }
    fatalError("No Settings window")
}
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
settings.activate(options:[.activateAllWindows])
Thread.sleep(forTimeInterval:1)
var list = report("initial")
if let b = list.first(where:{role($0)=="AXButton" && label($0).hasPrefix("Edit")}) {press(b);list=report("edit")}
if let b = list.first(where:{role($0)=="AXButton" && (label($0).lowercased().contains("add") || label($0).hasPrefix("+"))}) {
    press(b);list=report("add")
}
if let sheet=list.last(where:{role($0)=="AXSheet"}),let field=scan(sheet).first(where:{role($0)=="AXTextField"}) {
    var p:AXUIElement?=scan(sheet).first(where:{label($0).contains("Chinese, Simplified")})
    if let child=p {
        let parent=value(child,"AXParent") as! AXUIElement
        let row=value(parent,"AXParent") as! AXUIElement
        print("Chinese selected",role(parent),role(row),AXUIElementSetAttributeValue(row,"AXSelected" as CFString,kCFBooleanTrue).rawValue)
        Thread.sleep(forTimeInterval:0.6)
        print("Chinese options",scan(sheet).filter{role($0)=="AXStaticText" && !label($0).hasPrefix("_NS:9|")}.map{label($0)}.prefix(16))
    }
    _=AXUIElementSetAttributeValue(field,"AXFocused" as CFString,kCFBooleanTrue)
    for query in ["Rustype"] {
    print("Search", AXUIElementSetAttributeValue(field,"AXValue" as CFString, query as CFString).rawValue)
    Thread.sleep(forTimeInterval:1.5)
    list=report("search")
    print("Search results",scan(sheet).filter{role($0)=="AXStaticText"}.map{label($0)}.prefix(15))
}
    }
guard let sheet=list.last(where:{role($0)=="AXSheet"}) else {fatalError("no Add sheet")}
let elements=scan(sheet)
let names=elements.filter{role($0)=="AXStaticText" && label($0).hasPrefix("_NS:30|")}
fflush(stdout)
guard names.count==1,label(names[0]).contains("Rustype") else {fatalError("Rustype missing from actual search results")}
let cell=value(names[0],"AXParent") as! AXUIElement
let row=value(cell,"AXParent") as! AXUIElement
if role(row)=="AXRow" { _=AXUIElementSetAttributeValue(row,"AXSelected" as CFString,kCFBooleanTrue) }
Thread.sleep(forTimeInterval:0.6)
guard let add=elements.first(where:{role($0)=="AXButton" && label($0).hasPrefix("Add")}) else { fatalError("No native Add") }
press(add)
_ = report("afterAdd")
