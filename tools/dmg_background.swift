// Render the Finder installation window at 1x and 2x using the settings palette.
import AppKit

let size = NSSize(width: 600, height: 320)
let image = NSImage(size: size)
let purple = NSColor(srgbRed: 0.396, green: 0.318, blue: 0.847, alpha: 1)
let ink = NSColor(srgbRed: 0.161, green: 0.149, blue: 0.239, alpha: 1)

func label(_ text: String, y: CGFloat, font: NSFont, color: NSColor) {
    let string = NSAttributedString(string: text, attributes: [.font: font, .foregroundColor: color])
    let bounds = string.size()
    string.draw(at: NSPoint(x: (size.width - bounds.width) / 2, y: size.height - y - bounds.height / 2))
}

func symbol(_ name: String, x: CGFloat, y: CGFloat, points: CGFloat, color: NSColor) {
    let config = NSImage.SymbolConfiguration(pointSize: points, weight: .semibold)
        .applying(.init(paletteColors: [color]))
    guard let icon = NSImage(systemSymbolName: name, accessibilityDescription: nil)?
        .withSymbolConfiguration(config) else { return }
    icon.draw(at: NSPoint(x: x - icon.size.width / 2, y: size.height - y - icon.size.height / 2),
              from: .zero, operation: .sourceOver, fraction: 1)
}

for scale in [1, 2] {
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: Int(size.width) * scale,
        pixelsHigh: Int(size.height) * scale, bitsPerSample: 8, samplesPerPixel: 4,
        hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    let context = NSGraphicsContext(bitmapImageRep: bitmap)!
    NSGraphicsContext.current = context
    context.cgContext.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    let pale = NSColor(srgbRed: 0.937, green: 0.925, blue: 1, alpha: 1)
    NSGradient(starting: .white, ending: pale)!.draw(in: NSRect(origin: .zero, size: size), angle: 90)
    label("安装爪爪跟班", y: 49, font: .systemFont(ofSize: 25, weight: .semibold), color: ink)
    label("将 Mewstep 拖到「应用程序」文件夹", y: 84,
          font: .systemFont(ofSize: 15), color: ink.withAlphaComponent(0.78))
    symbol("arrow.right", x: 300, y: 187, points: 36, color: purple)
    symbol("sparkle", x: 203, y: 47, points: 14, color: .systemOrange)
    symbol("sparkle", x: 397, y: 47, points: 14, color: purple)
    NSGraphicsContext.restoreGraphicsState()
    bitmap.size = size
    image.addRepresentation(bitmap)
}
try image.tiffRepresentation(using: .lzw, factor: 0)!.write(to: URL(fileURLWithPath: CommandLine.arguments[1]))
