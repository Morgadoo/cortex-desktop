// The release smoke test's hands on macOS (V1.3), where WKWebView has no WebDriver: it finds the
// window's web elements in the accessibility tree by their CSS classes, which WebKit gives as
// AXDOMClassList, and reads, presses or focuses them.
//
//   swiftc -O ax.swift -o ax
//   ax count PID '.welcome'                    how many elements match
//   ax text  PID '.welcome'                    the text inside the last match
//   ax press PID '.welcome-top button'         presses the last match (or the button inside it)
//   ax focus PID '.composer-input'             gives the last match the keyboard focus
//   ax front PID ''                            brings the app to the front
//   ax dump  PID ''                            the whole tree, for a failed step's evidence
//
// A selector is a descendant chain of compound class selectors (`.a.b .c`); `button`, `textarea`
// and `webarea` match those roles. Exit status 0; 1 when nothing matched (and prints nothing); 2
// on a usage error.
// The process needs the Accessibility permission, which GitHub's macOS runners give to bash.

import ApplicationServices
import Foundation

let args = CommandLine.arguments
guard args.count >= 4, let pid = Int32(args[2]) else {
    FileHandle.standardError.write("usage: ax count|text|press|focus|front|dump PID SELECTOR\n".data(using: .utf8)!)
    exit(2)
}
let command = args[1]
let app = AXUIElementCreateApplication(pid)
AXUIElementSetMessagingTimeout(app, 10)

func value(_ e: AXUIElement, _ name: String) -> AnyObject? {
    var v: AnyObject?
    return AXUIElementCopyAttributeValue(e, name as CFString, &v) == .success ? v : nil
}

func string(_ e: AXUIElement, _ name: String) -> String {
    (value(e, name) as? String) ?? ""
}

func children(_ e: AXUIElement) -> [AXUIElement] {
    (value(e, kAXChildrenAttribute as String) as? [AXUIElement]) ?? []
}

func domClasses(_ e: AXUIElement) -> Set<String> {
    Set((value(e, "AXDOMClassList") as? [String]) ?? [])
}

/// One compound selector: classes the element must all have, and maybe a role.
struct Part {
    var classes: Set<String> = []
    var role: String?
    init(_ text: String) {
        if text == "button" { role = kAXButtonRole as String; return }
        if text == "textarea" { role = kAXTextAreaRole as String; return }
        if text == "webarea" { role = "AXWebArea"; return }
        classes = Set(text.split(separator: ".").map(String.init))
    }
    func matches(_ e: AXUIElement) -> Bool {
        if let role = role, string(e, kAXRoleAttribute as String) != role { return false }
        return classes.isSubset(of: domClasses(e))
    }
}

let parts = args[3].split(separator: " ").map { Part(String($0)) }

/// Every element matching the whole chain, in document order, matched right to left against its
/// ancestors as CSS does. `depth` keeps a huge tree from running away; the menu bar is skipped.
func find(_ e: AXUIElement, _ ancestors: [AXUIElement], _ out: inout [AXUIElement]) {
    if ancestors.count > 80 { return }
    if let last = parts.last, last.matches(e) {
        var want = parts.count - 2
        for a in ancestors.reversed() where want >= 0 {
            if parts[want].matches(a) { want -= 1 }
        }
        if want < 0 { out.append(e) }
    }
    let line = ancestors + [e]
    for c in children(e) where string(c, kAXRoleAttribute as String) != kAXMenuBarRole as String {
        find(c, line, &out)
    }
}

/// The text a person reads inside an element: static texts' values, in order.
func text(_ e: AXUIElement, _ depth: Int = 0) -> String {
    if depth > 80 { return "" }
    let role = string(e, kAXRoleAttribute as String)
    if role == kAXStaticTextRole as String {
        return string(e, kAXValueAttribute as String)
    }
    if role == kAXTextAreaRole as String || role == kAXTextFieldRole as String {
        return string(e, kAXValueAttribute as String)
    }
    let inner = children(e).map { text($0, depth + 1) }.filter { !$0.isEmpty }
    return inner.joined(separator: " ")
}

func dump(_ e: AXUIElement, _ depth: Int) {
    if depth > 80 { return }
    let role = string(e, kAXRoleAttribute as String)
    let cls = domClasses(e).sorted().joined(separator: ".")
    let label = [string(e, kAXTitleAttribute as String), string(e, kAXDescriptionAttribute as String)]
        .filter { !$0.isEmpty }.joined(separator: " | ")
    let val = (value(e, kAXValueAttribute as String) as? String).map { String($0.prefix(120)) } ?? ""
    var line = String(repeating: "  ", count: depth) + role
    if !cls.isEmpty { line += " .\(cls)" }
    if !label.isEmpty { line += " [\(label)]" }
    if !val.isEmpty { line += " = \(val)" }
    print(line)
    for c in children(e) { dump(c, depth + 1) }
}

if !AXIsProcessTrusted() {
    FileHandle.standardError.write("ax: this process may not use accessibility\n".data(using: .utf8)!)
    exit(2)
}

switch command {
case "front":
    AXUIElementSetAttributeValue(app, kAXFrontmostAttribute as CFString, kCFBooleanTrue)
    exit(0)
case "dump":
    dump(app, 0)
    exit(0)
default:
    break
}

var found: [AXUIElement] = []
find(app, [], &found)
switch command {
case "count":
    print(found.count)
case "text":
    guard let last = found.last else { exit(1) }
    print(text(last))
case "press":
    guard let last = found.last else { exit(1) }
    var target = last
    if string(last, kAXRoleAttribute as String) != kAXButtonRole as String {
        var buttons: [AXUIElement] = []
        func buttonsIn(_ e: AXUIElement, _ d: Int) {
            if d > 40 { return }
            if string(e, kAXRoleAttribute as String) == kAXButtonRole as String { buttons.append(e) }
            for c in children(e) { buttonsIn(c, d + 1) }
        }
        buttonsIn(last, 0)
        guard let b = buttons.first else { exit(1) }
        target = b
    }
    print(AXUIElementPerformAction(target, kAXPressAction as CFString) == .success ? "pressed" : "not pressed")
case "focus":
    guard let last = found.last else { exit(1) }
    // The text area itself, if the match is its wrapper.
    var target = last
    func areaIn(_ e: AXUIElement, _ d: Int) -> AXUIElement? {
        if d > 20 { return nil }
        let role = string(e, kAXRoleAttribute as String)
        if role == kAXTextAreaRole as String || role == kAXTextFieldRole as String { return e }
        for c in children(e) { if let a = areaIn(c, d + 1) { return a } }
        return nil
    }
    if let area = areaIn(last, 0) { target = area }
    let done = AXUIElementSetAttributeValue(target, kAXFocusedAttribute as CFString, kCFBooleanTrue)
    print(done == .success ? "focused" : "not focused")
default:
    FileHandle.standardError.write("ax: unknown command \(command)\n".data(using: .utf8)!)
    exit(2)
}
