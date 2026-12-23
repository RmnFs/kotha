// Generates every Kotha logo and icon file from two drawings: the app icon
// (`public/brand/app-icon.svg`) and the ক mark defined below, which has the same
// shapes as `src/components/icons/KothaMark.tsx`.
//
// Run from the repository root on macOS, after `bun install`:
//   swift scripts/generate-kotha-assets.swift

import AppKit
import CoreText

let root = URL(fileURLWithPath: FileManager.default.currentDirectoryPath)
let brand = root.appendingPathComponent("public/brand")
let icons = root.appendingPathComponent("src-tauri/icons")
let resources = root.appendingPathComponent("src-tauri/resources")
let font = root.appendingPathComponent("src/assets/fonts/AnekBangla.ttf")

// MARK: The mark

/// What sits to the right of the letter.
enum Badge {
    case wave, dots, exclamation

    func svg(_ color: String) -> String {
        switch self {
        case .wave:
            return "<path d=\"M50 45C63 36 78 43 76.5 57C75.8 62 73 65 69 67\"/>".stroked(color)
        case .dots:
            return [61.0, 69.8, 78.6].map {
                "<circle cx=\"\($0)\" cy=\"58\" r=\"3.4\" fill=\"\(color)\"/>"
            }.joined()
        case .exclamation:
            return "<path d=\"M69 43V58\"/>".stroked(color)
                + "<circle cx=\"69\" cy=\"74\" r=\"5.4\" fill=\"\(color)\"/>"
        }
    }
}

extension String {
    func stroked(_ color: String, fill: String = "none") -> String {
        "<g fill=\"\(fill)\" stroke=\"\(color)\" stroke-width=\"9\" stroke-linecap=\"round\" "
            + "stroke-linejoin=\"round\">\(self)</g>"
    }
}

func markShapes(body: String, badge: Badge, badgeColor: String) -> String {
    badge.svg(badgeColor)
        + "<path d=\"M23 27H77\"/><path d=\"M50 27V76\"/>".stroked(body)
        + "<path d=\"M50 40L26 57L50 76Z\"/>".stroked(body, fill: body)
}

func mark(_ body: String, _ badge: Badge, _ badgeColor: String) -> String {
    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"17 17 66 66\" width=\"66\" height=\"66\">"
        + markShapes(body: body, badge: badge, badgeColor: badgeColor) + "</svg>"
}

/// The mark on the app icon's green tile, for Linux panels, where the
/// background can be any color. No margin, since panels add their own.
func tile(_ badge: Badge, _ badgeColor: String) -> String {
    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\" width=\"100\" height=\"100\">"
        + "<rect width=\"100\" height=\"100\" rx=\"23\" fill=\"#0A4A38\"/>"
        + markShapes(body: "#FFFFFF", badge: badge, badgeColor: badgeColor) + "</svg>"
}

// MARK: Drawing

func canvas(_ width: Int, _ height: Int, _ draw: () -> Void) -> Data {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    NSGraphicsContext.current!.imageInterpolation = .high
    draw()
    NSGraphicsContext.restoreGraphicsState()
    return bitmap.representation(using: .png, properties: [:])!
}

func image(_ svg: String) -> NSImage {
    guard let image = NSImage(data: Data(svg.utf8)) else { fatalError("Could not read SVG") }
    return image
}

func png(_ svg: String, _ size: Int) -> Data {
    canvas(size, size) { image(svg).draw(in: NSRect(x: 0, y: 0, width: size, height: size)) }
}

func write(_ data: Data, _ folder: URL, _ name: String) {
    try! data.write(to: folder.appendingPathComponent(name))
    print("wrote \(folder.lastPathComponent)/\(name)")
}

func wordmark(markSVG: String, text: NSColor) -> Data {
    let descriptors =
        CTFontManagerCreateFontDescriptorsFromURL(font as CFURL) as! [CTFontDescriptor]
    let weight = 0x7767_6874  // 'wght'
    let bold = CTFontDescriptorCreateCopyWithAttributes(
        descriptors[0], [kCTFontVariationAttribute: [weight: 700]] as CFDictionary)
    let title = NSAttributedString(
        string: "Kotha",
        attributes: [.font: CTFontCreateWithFontDescriptor(bold, 204, nil), .foregroundColor: text])
    let width = 288 + 60 + Int(title.size().width.rounded(.up))
    return canvas(width, 288) {
        image(markSVG).draw(in: NSRect(x: 0, y: 0, width: 288, height: 288))
        // Letter height centred on the mark, not the line box.
        let capHeight = CTFontCreateWithFontDescriptor(bold, 204, nil).capHeight
        let baseline = (288 - capHeight) / 2
        let line = CTLineCreateWithAttributedString(title)
        let context = NSGraphicsContext.current!.cgContext
        context.textPosition = CGPoint(x: 348, y: baseline)
        CTLineDraw(line, context)
    }
}

extension CTFont { var capHeight: CGFloat { CTFontGetCapHeight(self) } }

// MARK: Files

let green = "#0B6B4C"
let redOnLight = "#D42F3C"
let redOnDark = "#FF5A4F"

write(png(mark(green, .wave, redOnLight), 512), brand, "kotha-symbol.png")
write(
    wordmark(
        markSVG: mark(green, .wave, redOnLight),
        text: NSColor(red: 0x10 / 255, green: 0x2A / 255, blue: 0x22 / 255, alpha: 1)),
    brand, "kotha-wordmark.png")
write(
    wordmark(markSVG: mark("#FFFFFF", .wave, redOnDark), text: .white),
    brand, "kotha-wordmark-dark.png")

// Menu bar and Windows tray. The `_dark` files are dark artwork for light bars.
// macOS recolors every state except recording, whose wave is red.
for (suffix, body, red) in [("", "#FFFFFF", redOnDark), ("_dark", "#000000", redOnLight)] {
    write(png(mark(body, .wave, body), 64), resources, "tray_idle\(suffix).png")
    write(png(mark(body, .wave, red), 64), resources, "tray_recording\(suffix).png")
    write(png(mark(body, .dots, body), 64), resources, "tray_transcribing\(suffix).png")
    write(png(mark(body, .exclamation, body), 64), resources, "tray_idle_warning\(suffix).png")
}

// Linux panels
write(png(tile(.wave, "#FFFFFF"), 64), resources, "kotha.png")
write(png(tile(.wave, redOnDark), 64), resources, "recording.png")
write(png(tile(.dots, "#FFFFFF"), 64), resources, "transcribing.png")

// App icons: Tauri makes every size from the 1024 px master.
let appIcon = try! String(contentsOf: brand.appendingPathComponent("app-icon.svg"), encoding: .utf8)
write(png(appIcon, 1024), icons, "kotha-icon-master.png")
let scratch = FileManager.default.temporaryDirectory.appendingPathComponent("kotha-icons")
let tauri = Process()
tauri.executableURL = URL(fileURLWithPath: "/usr/bin/env")
tauri.arguments = [
    "bunx", "tauri", "icon", icons.appendingPathComponent("kotha-icon-master.png").path,
    "-o", scratch.path,
]
try! tauri.run()
tauri.waitUntilExit()
guard tauri.terminationStatus == 0 else { fatalError("tauri icon failed") }
// Keep only the sizes already in the project (no mobile icons).
for name in try! FileManager.default.contentsOfDirectory(atPath: icons.path)
where name != "kotha-icon-master.png" {
    write(try! Data(contentsOf: scratch.appendingPathComponent(name)), icons, name)
}
try? FileManager.default.removeItem(at: scratch)
