// Draws the invented pages of page_check.py as somebody's work on paper: `swift pages.swift FOLDER < pages.json` (a list of lists of lines).
import AppKit
let folder = CommandLine.arguments[1]
let pages = try! JSONSerialization.jsonObject(with: FileHandle.standardInput.readDataToEndOfFile()) as! [[String]]
let hands = ["Bradley Hand", "Noteworthy", "Marker Felt"]
for (n, lines) in pages.enumerated() {
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: 1280, pixelsHigh: 960, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    NSColor(calibratedRed: 0.42, green: 0.34, blue: 0.27, alpha: 1).setFill(); NSRect(x: 0, y: 0, width: 1280, height: 960).fill()
    let turn = NSAffineTransform(); turn.translateX(by: 640, yBy: 480); turn.rotate(byDegrees: CGFloat([-4, 2, 5, -2][n % 4])); turn.translateX(by: -640, yBy: -480); turn.concat()
    NSColor(calibratedWhite: 0.93, alpha: 1).setFill(); NSRect(x: 150, y: 60, width: 980, height: 840).fill()
    let font = NSFont(name: hands[n % 3], size: 56) ?? NSFontManager.shared.font(withFamily: hands[n % 3], traits: [], weight: 5, size: 56) ?? NSFont.systemFont(ofSize: 56)
    for (at, whole) in lines.enumerated() {
        // "~" before a line: a hand's shadow lies over it, and it can't be read.
        let dark = whole.hasPrefix("~"), line = dark ? String(whole.dropFirst()) : whole
        defer { if dark { NSColor(calibratedWhite: 0.12, alpha: 1).setFill(); NSBezierPath(ovalIn: NSRect(x: 150, y: 740 - 105 * at, width: 960, height: 130)).fill() } }
        (line as NSString).draw(at: NSPoint(x: 210 + 9 * (at % 2), y: 770 - 105 * at), withAttributes: [.font: font, .foregroundColor: NSColor(calibratedRed: 0.1, green: 0.13, blue: 0.4, alpha: 1)])
    }
    try! bitmap.representation(using: .jpeg, properties: [.compressionFactor: 0.8])!.write(to: URL(fileURLWithPath: "\(folder)/\(n).jpg"))
}
