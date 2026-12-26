// 아이콘 원본 그림으로 안드로이드 아이콘 자원 만들기 — 그림은 그대로(자르고·줄이고·바탕은 같은 그림을 흐리게만)
import Foundation
import CoreGraphics
import ImageIO
import Vision
import CoreImage
import UniformTypeIdentifiers

let path = CommandLine.arguments[1]
let out = CommandLine.arguments[2]
let src = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil)!
let img = CGImageSourceCreateImageAtIndex(src, 0, nil)!
let W = img.width, H = img.height
let cs = CGColorSpace(name: CGColorSpace.sRGB)!
var rgba = [UInt8](repeating: 0, count: W * H * 4)
do {
    let c = CGContext(data: &rgba, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    c.draw(img, in: CGRect(x: 0, y: 0, width: W, height: H))
}
// 잰 값(measure): 둥근 네모 L58 R1197 T53 B1205, 반지름 약 259
let L = 58.0, R = 1197.0, T = 53.0, B = 1205.0, RAD = 255.0
let cx = (L + R) / 2, cy = (T + B) / 2, side = R - L

// 1) 루키 윤곽(Vision) → 가장 큰 덩어리만
let req = VNGenerateForegroundInstanceMaskRequest()
let hnd = VNImageRequestHandler(cgImage: img, options: [:])
try hnd.perform([req])
let res = req.results!.first!
let pb = try res.generateScaledMaskForImage(forInstances: res.allInstances, from: hnd)
CVPixelBufferLockBaseAddress(pb, .readOnly)
let bpr = CVPixelBufferGetBytesPerRow(pb)
let base = CVPixelBufferGetBaseAddress(pb)!
var soft = [Float](repeating: 0, count: W * H)
for y in 0..<H { let rowp = base.advanced(by: y * bpr).assumingMemoryBound(to: Float.self); for x in 0..<W { soft[y * W + x] = rowp[x] } }
CVPixelBufferUnlockBaseAddress(pb, .readOnly)
var lab = [Int32](repeating: 0, count: W * H)
var best = 0, bestN = 0, cur: Int32 = 0
var stack = [Int]()
for i in 0..<(W * H) where soft[i] > 0.5 && lab[i] == 0 {
    cur += 1; var n = 0; stack.append(i); lab[i] = cur
    while let j = stack.popLast() {
        n += 1; let x = j % W, y = j / W
        for (dx, dy) in [(1,0),(-1,0),(0,1),(0,-1)] {
            let nx = x + dx, ny = y + dy
            if nx < 0 || ny < 0 || nx >= W || ny >= H { continue }
            let k = ny * W + nx
            if lab[k] == 0 && soft[k] > 0.5 { lab[k] = cur; stack.append(k) }
        }
    }
    if n > bestN { bestN = n; best = Int(cur) }
}
// 가는 다리(별 조각·꼬리 빛)를 끊으려고: 깎기(e) → 가장 큰 덩어리 → 다시 불리기(e) ∩ 원래 가면
let E = 14
func erodeOrDilate(_ m: [Bool], erode: Bool) -> [Bool] {
    var a = m, b = m
    for y in 0..<H { for x in 0..<W { var v = erode; for dx in -E...E { let nx = x + dx; let s = (nx >= 0 && nx < W) ? m[y * W + nx] : false; if erode { v = v && s } else { v = v || s } }; a[y * W + x] = v } }
    for y in 0..<H { for x in 0..<W { var v = erode; for dy in -E...E { let ny = y + dy; let s = (ny >= 0 && ny < H) ? a[ny * W + x] : false; if erode { v = v && s } else { v = v || s } }; b[y * W + x] = v } }
    return b
}
let bin = (0..<(W * H)).map { lab[$0] == Int32(best) }
let er = erodeOrDilate(bin, erode: true)
var lab2 = [Int32](repeating: 0, count: W * H); var best2: Int32 = 0; var bestN2 = 0; var cur2: Int32 = 0
for i in 0..<(W * H) where er[i] && lab2[i] == 0 {
    cur2 += 1; var n = 0; stack.append(i); lab2[i] = cur2
    while let j = stack.popLast() {
        n += 1; let x = j % W, y = j / W
        for (dx, dy) in [(1,0),(-1,0),(0,1),(0,-1)] { let nx = x + dx, ny = y + dy; if nx < 0 || ny < 0 || nx >= W || ny >= H { continue }; let k = ny * W + nx; if er[k] && lab2[k] == 0 { lab2[k] = cur2; stack.append(k) } }
    }
    if n > bestN2 { bestN2 = n; best2 = cur2 }
}
let core = erodeOrDilate((0..<(W * H)).map { lab2[$0] == best2 }, erode: false)
var mark = [Float](repeating: 0, count: W * H)
var far = 0.0, by0 = H, by1 = 0, bx0 = W, bx1 = 0, farX = 0, farY = 0
for y in 0..<H { for x in 0..<W {
    let i = y * W + x
    // 루키가 아닌 조각(Vision 이 붙여 온 오른쪽 위 빛·왼쪽 꼬리 빛줄기)은 자리로 뺌 — 이 그림 한 장에만 맞춘 값(debug_core.png 로 확인)
    let notMark = (x >= 962 && y <= 285) || (x < 470 && y >= 660 && y <= 800)
    if core[i] && soft[i] > 0.02 && !notMark {
        mark[i] = soft[i]
        if soft[i] > 0.5 { let dd = hypot(Double(x) - cx, Double(y) - cy); if dd > far { far = dd; farX = x; farY = y }; by0 = min(by0, y); by1 = max(by1, y); bx0 = min(bx0, x); bx1 = max(bx1, x) }
    }
} }
do {
    var dbg = [UInt8](repeating: 0, count: W * H * 4)
    for i in 0..<(W * H) { let a = mark[i] > 0.5; dbg[i*4] = a ? 255 : rgba[i*4] / 3; dbg[i*4+1] = a ? 40 : rgba[i*4+1] / 3; dbg[i*4+2] = a ? 40 : rgba[i*4+2] / 3; dbg[i*4+3] = 255 }
    let dc = CGContext(data: &dbg, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let u = URL(fileURLWithPath: "\(out)/debug_core.png"); let d = CGImageDestinationCreateWithURL(u as CFURL, UTType.png.identifier as CFString, 1, nil)!; CGImageDestinationAddImage(d, dc.makeImage()!, nil); CGImageDestinationFinalize(d)
}
print("가장 먼 점 (\(farX),\(farY)) · 루키 덩어리 칸 \(bestN) · 상자 x \(bx0)-\(bx1) y \(by0)-\(by1) · 둥근네모 가운데에서 가장 먼 점 \(Int(far))px")

// 둥근 네모 가면(안쪽으로 inset, 가장자리 feather px 로 부드럽게)
func rrMask(inset: Double, feather: Double) -> [Float] {
    var m = [Float](repeating: 0, count: W * H)
    let l = L + inset, r = R - inset, t = T + inset, b = B - inset, rad = max(RAD - inset, 1)
    for y in 0..<H { for x in 0..<W {
        let px = Double(x) + 0.5, py = Double(y) + 0.5
        let qx = max(l + rad - px, 0, px - (r - rad)), qy = max(t + rad - py, 0, py - (b - rad))
        // 둥근 네모 안쪽까지의 부호 거리(안 = 음수)
        let inner = min(max(l + rad - px, px - (r - rad)), 0) + min(max(t + rad - py, py - (b - rad)), 0)
        let d = hypot(qx, qy) - rad + (qx == 0 && qy == 0 ? inner : 0)
        let a = feather <= 0 ? (d <= -0.5 ? 1 : d >= 0.5 ? 0 : 0.5 - d) : min(max((-d) / feather, 0), 1)
        m[y * W + x] = Float(a)
    } }
    return m
}

func save(_ cg: CGImage, _ name: String) {
    let url = URL(fileURLWithPath: "\(out)/\(name)")
    let d = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(d, cg, nil); CGImageDestinationFinalize(d)
}
// 원본 색 + 가면 → 알파 그림
func withAlpha(_ m: [Float]) -> CGImage {
    var px = [UInt8](repeating: 0, count: W * H * 4)
    for i in 0..<(W * H) {
        let a = m[i]; if a <= 0 { continue }
        // rgba 는 불투명 원본(알파 255) — 새 알파로 미리 곱함
        px[i*4] = UInt8(Float(rgba[i*4]) * a); px[i*4+1] = UInt8(Float(rgba[i*4+1]) * a); px[i*4+2] = UInt8(Float(rgba[i*4+2]) * a); px[i*4+3] = UInt8(255 * a)
    }
    let c = CGContext(data: &px, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    return c.makeImage()!
}
func canvas(_ n: Int, _ draw: (CGContext) -> Void) -> CGImage {
    let c = CGContext(data: nil, width: n, height: n, bitsPerComponent: 8, bytesPerRow: n * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    c.interpolationQuality = .high
    draw(c)
    return c.makeImage()!
}
// 그림 좌표(위가 0) → CG 좌표(아래가 0)로 그리기: 원본 그림 한 장을 dst 사각에
func drawImg(_ c: CGContext, _ im: CGImage, srcCenterX: Double, srcCenterY: Double, scale: Double, n: Int) {
    // 그림의 (srcCenterX, srcCenterY) 가 캔버스 가운데에 오게, 배율 scale
    let w = Double(W) * scale, h = Double(H) * scale
    let x = Double(n) / 2 - srcCenterX * scale
    let yTop = Double(n) / 2 - srcCenterY * scale
    c.draw(im, in: CGRect(x: x, y: Double(n) - yTop - h, width: w, height: h))
}

// 2) 예전 방식 아이콘(mipmap): 둥근 네모 + 위로 튀어나온 루키(더듬이). 바깥 검정은 투명
var legacyM = rrMask(inset: 3, feather: 0)
for i in 0..<(W * H) { legacyM[i] = max(legacyM[i], mark[i]) }
let legacy = withAlpha(legacyM)
let top = Double(min(by0, Int(T)))
// 정사각: 둥근 네모와 루키가 다 들어가는 가장 작은 정사각(가운데 맞춤)
let half = max(side / 2, cy - top) + 4
for (dir, n) in [("mdpi", 48), ("hdpi", 72), ("xhdpi", 96), ("xxhdpi", 144), ("xxxhdpi", 192)] {
    let k = Double(n) / (half * 2)
    save(canvas(n) { c in drawImg(c, legacy, srcCenterX: cx, srcCenterY: cy, scale: k, n: n) }, "legacy_\(dir).png")
}
save(canvas(512) { c in drawImg(c, legacy, srcCenterX: cx, srcCenterY: cy, scale: 512 / (half * 2), n: 512) }, "legacy_512.png")

// 3) 적응형 아이콘(108dp = 432px). 안전 영역 지름 66dp = 264px → 반지름 132px 안에 루키
let N = 432
let safeR = 132.0 * 0.98
let k = safeR / far
print("전경 배율 \(String(format: "%.4f", k)) · 둥근 네모 한 변 \(Int(side * k))px / 보이는 곳 288px")
// 전경: 둥근 네모 안쪽(빛 테두리 빼고) 부드러운 가장자리 + 루키
var fgM = rrMask(inset: 52, feather: 56)
for i in 0..<(W * H) { fgM[i] = max(fgM[i], mark[i]) }
let fgArt = withAlpha(fgM)
save(canvas(N) { c in drawImg(c, fgArt, srcCenterX: cx, srcCenterY: cy, scale: k, n: N) }, "ic_launcher_fg.png")
// 바탕: 방향(각도)마다 그림 가장자리 띠(빛 테두리 안쪽 60~110px)의 바탕색을 재서, 그 방향 바깥을 그 색으로 채움(그림을 새로 그리지 않음 — 이음매 없이 이어지게)
func sd(_ px: Double, _ py: Double) -> Double {
    let qx = max(L + RAD - px, 0, px - (R - RAD)), qy = max(T + RAD - py, 0, py - (B - RAD))
    let inner = min(max(L + RAD - px, px - (R - RAD)), 0) + min(max(T + RAD - py, py - (B - RAD)), 0)
    return hypot(qx, qy) - RAD + (qx == 0 && qy == 0 ? inner : 0)
}
var ring = [(Double, Double, Double)](repeating: (0, 0, 0), count: 360)
for deg in 0..<360 {
    var r = 0.0, g = 0.0, bl = 0.0, n = 0.0
    for sub in stride(from: -2.0, through: 2.0, by: 0.5) {
        let th = (Double(deg) + sub) * .pi / 180, dx = cos(th), dy = sin(th)
        var rho = 0.0
        while rho < 1000 {
            let px = cx + dx * rho, py = cy + dy * rho
            let d = sd(px, py)
            if d > -60 { break }
            if d >= -110 {
                let x = Int(px), y = Int(py); let i = (y * W + x) * 4
                let l = (Int(rgba[i]) * 3 + Int(rgba[i+1]) * 6 + Int(rgba[i+2])) / 10
                if l <= 140 { r += Double(rgba[i]); g += Double(rgba[i+1]); bl += Double(rgba[i+2]); n += 1 }
            }
            rho += 1
        }
    }
    ring[deg] = n > 0 ? (r / n, g / n, bl / n) : (-1, -1, -1)
}
// 빈 방향은 이웃으로 채우고, 각도로 부드럽게(±12°)
for deg in 0..<360 where ring[deg].0 < 0 { var k = 1; while ring[(deg + k) % 360].0 < 0 && k < 180 { k += 1 }; ring[deg] = ring[(deg + k) % 360] }
var smooth = ring
for deg in 0..<360 { var r = 0.0, g = 0.0, bl = 0.0; for k in -12...12 { let c = ring[(deg + k + 360) % 360]; r += c.0; g += c.1; bl += c.2 }; smooth[deg] = (r / 25, g / 25, bl / 25) }
var bgPx = [UInt8](repeating: 255, count: N * N * 4)
for y in 0..<N { for x in 0..<N {
    // 캔버스 → 그림 좌표 방향
    var deg = Int((atan2(Double(y) - Double(N) / 2, Double(x) - Double(N) / 2) * 180 / .pi).rounded())
    deg = (deg + 360) % 360
    let c = smooth[deg]; let i = (y * N + x) * 4
    bgPx[i] = UInt8(c.0); bgPx[i+1] = UInt8(c.1); bgPx[i+2] = UInt8(c.2)
} }
let bgC = CGContext(data: &bgPx, width: N, height: N, bitsPerComponent: 8, bytesPerRow: N * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
// 가운데 모임 점이 날카롭지 않게 살짝 흐림
let bgCI = CIImage(cgImage: bgC.makeImage()!).clampedToExtent().applyingGaussianBlur(sigma: 6).cropped(to: CGRect(x: 0, y: 0, width: N, height: N))
save(CIContext().createCGImage(bgCI, from: CGRect(x: 0, y: 0, width: N, height: N))!, "ic_launcher_bg.png")
// 미리 보기: 동그라미·둥근 네모(삼성) 가면을 씌운 모습 + 안전 영역 선
func preview(_ shape: String) -> CGImage {
    let fg = CGImageSourceCreateImageAtIndex(CGImageSourceCreateWithURL(URL(fileURLWithPath: "\(out)/ic_launcher_fg.png") as CFURL, nil)!, 0, nil)!
    let bg = CGImageSourceCreateImageAtIndex(CGImageSourceCreateWithURL(URL(fileURLWithPath: "\(out)/ic_launcher_bg.png") as CFURL, nil)!, 0, nil)!
    return canvas(N) { c in
        c.setFillColor(CGColor(red: 1, green: 1, blue: 1, alpha: 1)); c.fill(CGRect(x: 0, y: 0, width: N, height: N))
        let v = CGRect(x: 72, y: 72, width: 288, height: 288)
        let p = shape == "circle" ? CGPath(ellipseIn: v, transform: nil) : CGPath(roundedRect: v, cornerWidth: 288 * 0.3, cornerHeight: 288 * 0.3, transform: nil)
        c.saveGState(); c.addPath(p); c.clip()
        c.draw(bg, in: CGRect(x: 0, y: 0, width: N, height: N)); c.draw(fg, in: CGRect(x: 0, y: 0, width: N, height: N))
        c.restoreGState()
        c.setStrokeColor(CGColor(red: 1, green: 0, blue: 0, alpha: 0.8)); c.setLineWidth(1)
        c.strokeEllipse(in: CGRect(x: 216 - 132, y: 216 - 132, width: 264, height: 264))
    }
}
save(preview("circle"), "preview_circle.png")
save(preview("squircle"), "preview_squircle.png")

// 4) 알림 작은 아이콘(24dp, 흰 실루엣 — 알파만 씀): 96px(xxxhdpi), 둘레 2dp(8px) 비움
let lw = Double(bx1 - bx0 + 1), lh = Double(by1 - by0 + 1)
let ks = 80.0 / max(lw, lh)
var white = [UInt8](repeating: 0, count: W * H * 4)
for i in 0..<(W * H) where mark[i] > 0 {
    let l = Double(Int(rgba[i*4]) * 3 + Int(rgba[i*4+1]) * 6 + Int(rgba[i*4+2])) / 10
    let keep = min(max((l - 70) / 50, 0), 1) // 검은 안경테·눈·입은 비움
    let a = UInt8(255 * Double(min(max(mark[i], 0), 1)) * keep); white[i*4] = a; white[i*4+1] = a; white[i*4+2] = a; white[i*4+3] = a
}
let wc = CGContext(data: &white, width: W, height: H, bitsPerComponent: 8, bytesPerRow: W * 4, space: cs, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
let wimg = wc.makeImage()!
save(canvas(96) { c in drawImg(c, wimg, srcCenterX: Double(bx0) + lw / 2, srcCenterY: Double(by0) + lh / 2, scale: ks, n: 96) }, "ic_note.png")
print("끝")
