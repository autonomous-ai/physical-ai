// Draws the desks of point.py from above: `swift desk.swift FOLDER < desks.json`, a list of lists of [thing, across], across from 0 (left) to 1.
import AppKit
let folder = CommandLine.arguments[1]
let desks = try! JSONSerialization.jsonObject(with: FileHandle.standardInput.readDataToEndOfFile()) as! [[[Any]]]
func fill(_ r: Double, _ g: Double, _ b: Double) { NSColor(calibratedRed: r, green: g, blue: b, alpha: 1).setFill() }
func box(_ x: Double, _ y: Double, _ w: Double, _ h: Double, _ round: Double = 0) { NSBezierPath(roundedRect: NSRect(x: x, y: y, width: w, height: h), xRadius: round, yRadius: round).fill() }
for (n, things) in desks.enumerated() {
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1280, pixelsHigh: 960, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    fill(0.72, 0.56, 0.40); box(0, 0, 1280, 960)
    fill(0.68, 0.52, 0.36); for y in stride(from: 40.0, to: 960, by: 120) { box(0, y, 1280, 5) }
    for thing in things {
        let name = thing[0] as! String, x = (thing[1] as! NSNumber).doubleValue * 1280
        NSGraphicsContext.saveGraphicsState()
        let move = NSAffineTransform(); move.translateX(by: x, yBy: 480 + Double((n * 37) % 90) - 45); move.rotate(byDegrees: Double((n * 23) % 24) - 12); move.concat()
        switch name {
        case "book":
            fill(0.55, 0.12, 0.14); box(-130, -170, 260, 340, 8); fill(0.95, 0.93, 0.86); box(118, -160, 14, 320)
            ("STORIES" as NSString).draw(at: NSPoint(x: -88, y: 60), withAttributes: [.font: NSFont.boldSystemFont(ofSize: 40), .foregroundColor: NSColor(calibratedRed: 0.95, green: 0.85, blue: 0.5, alpha: 1)])
        case "mug":
            fill(0.16, 0.38, 0.62); NSBezierPath(ovalIn: NSRect(x: -95, y: -95, width: 190, height: 190)).fill(); box(85, -26, 74, 52, 24)
            fill(0.24, 0.13, 0.07); NSBezierPath(ovalIn: NSRect(x: -76, y: -76, width: 152, height: 152)).fill()
        case "keyboard":
            fill(0.20, 0.21, 0.23); box(-190, -80, 380, 160, 14); fill(0.86, 0.86, 0.88)
            for row in 0..<4 { for key in 0..<12 { box(-180 + Double(key) * 30, -70 + Double(row) * 36, 25, 30, 4) } }
        case "pencil":
            fill(0.95, 0.76, 0.14); box(-150, -11, 270, 22); fill(0.90, 0.72, 0.52); let tip = NSBezierPath(); tip.move(to: NSPoint(x: 120, y: -11)); tip.line(to: NSPoint(x: 160, y: 0)); tip.line(to: NSPoint(x: 120, y: 11)); tip.fill(); fill(0.85, 0.45, 0.5); box(-172, -11, 24, 22, 5)
        default: fatalError(name)
        }
        NSGraphicsContext.restoreGraphicsState()
    }
    try! bitmap.representation(using: .jpeg, properties: [.compressionFactor: 0.8])!.write(to: URL(fileURLWithPath: "\(folder)/\(n).jpg"))
}
