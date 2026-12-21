import CoreGraphics
import Foundation

let a = CommandLine.arguments
func n(_ i: Int) -> Double { Double(a[i])! }
func post(_ t: CGEventType, _ x: Double, _ y: Double) {
    CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: CGPoint(x: x, y: y), mouseButton: .left)?.post(tap: .cghidEventTap)
    usleep(60_000)
}
switch a[1] {
case "move": post(.mouseMoved, n(2), n(3))
case "click": post(.leftMouseDown, n(2), n(3)); post(.leftMouseUp, n(2), n(3))
case "drag":
    post(.leftMouseDown, n(2), n(3))
    for i in 1...10 { let k = Double(i) / 10; post(.leftMouseDragged, n(2) + (n(4) - n(2)) * k, n(3) + (n(5) - n(3)) * k) }
    post(.leftMouseUp, n(4), n(5))
default:
    for _ in 0..<Int(n(2)) {
        CGEvent(scrollWheelEvent2Source: nil, units: .line, wheelCount: 1, wheel1: 3, wheel2: 0, wheel3: 0)?.post(tap: .cghidEventTap)
        usleep(100_000)
    }
}
