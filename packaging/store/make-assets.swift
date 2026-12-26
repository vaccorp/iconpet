// MSIX 아이콘 자료(Assets/*.png)를 앱 아이콘(assets/app-icon/mac-1024.png)에서 만든다. 새로 그리지 않고 크기만 맞춤.
// 쓰는 법: swift packaging/store/make-assets.swift   → packaging/store/assets/ (저장소에 같이 둠 — 아이콘이 바뀔 때만 다시)
import Foundation
import CoreGraphics
import ImageIO
import UniformTypeIdentifiers

let root = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
let src = root.appendingPathComponent("assets/app-icon/mac-1024.png")
let out = root.appendingPathComponent("packaging/store/assets")
try? FileManager.default.createDirectory(at: out, withIntermediateDirectories: true)

guard let isrc = CGImageSourceCreateWithURL(src as CFURL, nil), let full = CGImageSourceCreateImageAtIndex(isrc, 0, nil) else { fatalError("아이콘을 못 읽음: \(src.path)") }
// 투명 여백을 잘라 그림만(둥근 네모 + 위 더듬이)
let w = full.width, h = full.height
let cs = CGColorSpaceCreateDeviceRGB()
var px = [UInt8](repeating: 0, count: w * h * 4)
let c0 = CGContext(data: &px, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
c0.draw(full, in: CGRect(x: 0, y: 0, width: w, height: h))
var x0 = w, y0 = h, x1 = 0, y1 = 0
for y in 0..<h { for x in 0..<w where px[(y * w + x) * 4 + 3] > 24 { x0 = min(x0, x); x1 = max(x1, x); y0 = min(y0, y); y1 = max(y1, y) } }
let side = max(x1 - x0 + 1, y1 - y0 + 1)
let cx = (x0 + x1) / 2, cy = (y0 + y1) / 2
let crop = full.cropping(to: CGRect(x: cx - side / 2, y: cy - side / 2, width: side, height: side))!

func png(_ name: String, _ cw: Int, _ ch: Int, fill: Double, to dir: URL? = nil) {
    let ctx = CGContext(data: nil, width: cw, height: ch, bitsPerComponent: 8, bytesPerRow: 0, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.interpolationQuality = .high
    let s = Double(min(cw, ch)) * fill
    ctx.draw(crop, in: CGRect(x: (Double(cw) - s) / 2, y: (Double(ch) - s) / 2, width: s, height: s))
    let url = (dir ?? out).appendingPathComponent(name)
    let d = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(d, ctx.makeImage()!, nil)
    guard CGImageDestinationFinalize(d) else { fatalError("쓰지 못함: \(name)") }
}

// 작은 것(앱 목록·작업 표시줄·스토어 로고)은 꽉 채우고, 시작 메뉴 칸은 여백을 둠
for sc in [100, 125, 150, 200] {
    let k = Double(sc) / 100
    func n(_ v: Int) -> Int { Int((Double(v) * k).rounded()) }
    png("Square44x44Logo.scale-\(sc).png", n(44), n(44), fill: 1.0)
    png("Square71x71Logo.scale-\(sc).png", n(71), n(71), fill: 0.9)
    png("Square150x150Logo.scale-\(sc).png", n(150), n(150), fill: 0.9)
    png("Wide310x150Logo.scale-\(sc).png", n(310), n(150), fill: 0.9)
    png("Square310x310Logo.scale-\(sc).png", n(310), n(310), fill: 0.9)
    png("StoreLogo.scale-\(sc).png", n(50), n(50), fill: 1.0)
}
for t in [16, 24, 32, 48, 256] {
    png("Square44x44Logo.targetsize-\(t).png", t, t, fill: 1.0)
    png("Square44x44Logo.targetsize-\(t)_altform-unplated.png", t, t, fill: 1.0)
}
// 매니페스트가 가리키는 기본 이름(크기별 파일이 없을 때의 대비)
png("Square44x44Logo.png", 44, 44, fill: 1.0)
png("Square150x150Logo.png", 150, 150, fill: 0.9)
png("Wide310x150Logo.png", 310, 150, fill: 0.9)
png("Square71x71Logo.png", 71, 71, fill: 0.9)
png("Square310x310Logo.png", 310, 310, fill: 0.9)
png("StoreLogo.png", 50, 50, fill: 1.0)
// 스토어 올리기 화면용 1:1 로고(파트너 센터 '스토어 로고' 칸 — 1080×1080 · 300×300) — 묶음에는 안 들어가고 listing/logo/ 에 둠
let logos = root.appendingPathComponent("packaging/store/listing/logo")
try? FileManager.default.createDirectory(at: logos, withIntermediateDirectories: true)
png("store-logo-1080.png", 1080, 1080, fill: 1.0, to: logos)
png("store-logo-300.png", 300, 300, fill: 1.0, to: logos)
print("만듦: \(out.path)")
