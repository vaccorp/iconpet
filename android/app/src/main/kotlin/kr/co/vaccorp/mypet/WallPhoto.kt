package kr.co.vaccorp.mypet

import android.app.WallpaperColors
import android.app.WallpaperManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapRegionDecoder
import android.graphics.Canvas
import android.graphics.ImageDecoder
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.drawable.BitmapDrawable
import android.net.Uri
import android.util.Log
import java.io.File
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.roundToInt
import kotlin.math.sqrt

/**
 * 바탕 사진 자르기(바탕은 사람이 고른 자기 사진).
 * cx·cy = 화면 가운데에 올 사진 자리(사진 폭·높이에 대한 비율 0~1), zoom = 꽉 채운 크기에서 더 키운 배수(1~ZOOM_MAX).
 */
data class Crop(val cx: Float = 0.5f, val cy: Float = 0.5f, val zoom: Float = 1f)

/**
 * 펫이 다닐 자리(화면 폭·높이 비율 0~1: 왼·위·오른·아래 — 아래가 펫이 서는 줄).
 * 0.4.1 — 사람이 앱의 홈 화면 미리 보기 위에서 네모로 정함(접은·펼친 화면 따로)
 */
data class Area(val l: Float, val t: Float, val r: Float, val b: Float)

/** 다닐 자리 셈 — 안드로이드 부품 없음(단위 시험 WallTest) */
object AreaMath {
    /** 다닐 자리 네모에서 누른 곳이 잡는 것: 모서리 0~3(왼위·오른위·왼아래·오른아래) · 안 GRIP_MOVE · 그 밖 GRIP_NONE */
    const val GRIP_NONE = -1
    const val GRIP_MOVE = 4

    /** 가까운 모서리(tol 안)면 그 모서리, 네모 안이면 옮기기, 그 밖이면 아무것도 안 잡음(0.4.1 은 새 네모를 그렸음) */
    fun grip(l: Float, t: Float, r: Float, b: Float, x: Float, y: Float, tol: Float): Int {
        val corners = listOf(l to t, r to t, l to b, r to b)
        val near = corners.withIndex().minByOrNull { (_, c) -> kotlin.math.hypot(x - c.first, y - c.second) }!!
        return when {
            kotlin.math.hypot(x - near.value.first, y - near.value.second) <= tol -> near.index
            x in l..r && y in t..b -> GRIP_MOVE
            else -> GRIP_NONE
        }
    }

    /** 홈 맨 아래 앱 줄(독)의 흔한 높이 — 홈 앱이 알려 주지 않음(dp) */
    const val DOCK_DP = 104
    /**
     * 독 위 쪽 번호 점 줄(dp). 기본 바닥 = 점 바로 위 —
     * 점·독은 펫이 안 내려감
     */
    const val DOTS_DP = 28
    /** 가장 작은 자리(펫 몸의 몇 배) — 펫이 들어가 걸을 만큼 */
    const val MIN_W = 1.6f
    const val MIN_H = 1.3f

    /** 기본 바닥(화면 점): 내비게이션 줄 위 독·쪽 점을 비움 */
    fun defaultFloor(sh: Int, insB: Int, dp: Float): Float = sh - insB - (DOCK_DP + DOTS_DP) * dp

    /** 정한 자리(없으면 기본: 상태 줄 아래 ~ 쪽 점 위, 양옆 끝까지) → 펫 다닐 곳(화면 점). 화면 안으로 · 펫 몸이 들어가게 넓힘 */
    fun room(a: Area?, sw: Int, sh: Int, insL: Int, insT: Int, insR: Int, insB: Int, dp: Float, body: Float): Room {
        val w = sw.toFloat().coerceAtLeast(1f)
        val h = sh.toFloat().coerceAtLeast(1f)
        var l: Float; var t: Float; var r: Float; var b: Float
        if (a == null) { l = insL.toFloat(); t = insT.toFloat(); r = w - insR; b = defaultFloor(sh, insB, dp) }
        else { l = a.l * w; t = a.t * h; r = a.r * w; b = a.b * h }
        l = l.coerceIn(0f, w); r = r.coerceIn(0f, w); t = t.coerceIn(0f, h); b = b.coerceIn(0f, h)
        if (r < l) { val x = l; l = r; r = x }
        if (b < t) { val x = t; t = b; b = x }
        val mw = (body * MIN_W).coerceAtMost(w)
        val mh = (body * MIN_H).coerceAtMost(h)
        if (r - l < mw) { l = ((l + r) / 2f - mw / 2f).coerceIn(0f, w - mw); r = l + mw }
        if (b - t < mh) { t = (b - mh).coerceAtLeast(0f); b = t + mh }
        return Room(r, b, t, l)
    }

    /** 화면 점 네모 → 저장할 비율(뒤집힌 네모는 바로잡고 화면 안으로) */
    fun toArea(l: Float, t: Float, r: Float, b: Float, sw: Int, sh: Int): Area {
        val w = sw.toFloat().coerceAtLeast(1f)
        val h = sh.toFloat().coerceAtLeast(1f)
        return Area((minOf(l, r) / w).coerceIn(0f, 1f), (minOf(t, b) / h).coerceIn(0f, 1f), (maxOf(l, r) / w).coerceIn(0f, 1f), (maxOf(t, b) / h).coerceIn(0f, 1f))
    }
}

/** 자르기 셈 — 안드로이드 부품 없음(단위 시험 WallTest) */
object CropMath {
    const val ZOOM_MAX = 4f
    /** 홈 쪽을 넘기면 같이 흐르는 몫(화면 폭 대비) — 사람이 켰을 때만 */
    const val FLOW = 0.3f

    /** 화면 모양 갈래: n 좁은 세로(폰·폴드 겉) · w 넓은 세로(폴드 안) · l 가로 — 갈래마다 자르기를 따로 둠 */
    fun kind(w: Int, h: Int): String {
        if (w <= 0 || h <= 0) return "n"
        val r = w.toFloat() / h
        return when {
            r < 0.6f -> "n"
            r <= 1.2f -> "w"
            else -> "l"
        }
    }

    /** 사진(pw×ph)을 화면(sw×sh)에 꽉 채울 때 사진 점 하나가 화면 몇 점인지(zoom 포함) */
    fun scale(pw: Int, ph: Int, sw: Int, sh: Int, c: Crop): Float =
        max(sw / pw.toFloat(), sh / ph.toFloat()) * c.zoom.coerceIn(1f, ZOOM_MAX)

    /** 사진 밖으로 나가지 않게 가운데·배수를 맞춤 */
    fun clamp(pw: Int, ph: Int, sw: Int, sh: Int, c: Crop): Crop {
        if (pw <= 0 || ph <= 0 || sw <= 0 || sh <= 0) return Crop()
        val z = c.zoom.coerceIn(1f, ZOOM_MAX)
        val s = scale(pw, ph, sw, sh, c.copy(zoom = z))
        val hw = sw / s / 2f / pw
        val hh = sh / s / 2f / ph
        return Crop(c.cx.coerceIn(hw, (1f - hw).coerceAtLeast(hw)), c.cy.coerceIn(hh, (1f - hh).coerceAtLeast(hh)), z)
    }

    /**
     * 화면에 보일 사진 네모(사진 점 l,t,r,b).
     * flow = 넘기면 같이 흐름(사람이 켬) · page = 홈 쪽 자리(0 왼쪽 끝 … 1 오른쪽 끝, 홈 앱이 알려 준 값). 고른 네모가 page 0.5 일 때 보임
     */
    fun src(pw: Int, ph: Int, sw: Int, sh: Int, c0: Crop, page: Float = 0.5f, flow: Boolean = false): FloatArray {
        val c = clamp(pw, ph, sw, sh, c0)
        val s = scale(pw, ph, sw, sh, c)
        val vw = (sw / s).coerceAtMost(pw.toFloat())
        val vh = (sh / s).coerceAtMost(ph.toFloat())
        var l = (c.cx * pw - vw / 2f).coerceIn(0f, pw - vw)
        val t = (c.cy * ph - vh / 2f).coerceIn(0f, ph - vh)
        if (flow) {
            val (sl, sr) = strip(pw, l, vw)
            l = sl + (sr - sl - vw).coerceAtLeast(0f) * page.coerceIn(0f, 1f)
        }
        return floatArrayOf(l, t, l + vw, t + vh)
    }

    /** 넘김 띠(사진 점 가로): 고른 네모를 가운데 두고 양옆 vw·FLOW/2 씩 — 사진 안에서만(모자라면 있는 만큼) */
    fun strip(pw: Int, l: Float, vw: Float): Pair<Float, Float> {
        val want = vw * (1f + FLOW)
        var sl = l + vw / 2f - want / 2f
        var sr = sl + want
        if (sl < 0f) { sr -= sl; sl = 0f }
        if (sr > pw) { sl -= sr - pw; sr = pw.toFloat() }
        return sl.coerceAtLeast(0f) to sr
    }

    /** 미리 보기에서 손가락이 화면 점 dx,dy 만큼 끌음 → 사진이 손가락을 따라감 */
    fun pan(pw: Int, ph: Int, sw: Int, sh: Int, c: Crop, dx: Float, dy: Float): Crop {
        val s = scale(pw, ph, sw, sh, c)
        return clamp(pw, ph, sw, sh, c.copy(cx = c.cx - dx / s / pw, cy = c.cy - dy / s / ph))
    }

    /** 두 손가락으로 벌림·오므림(k 배) */
    fun zoom(pw: Int, ph: Int, sw: Int, sh: Int, c: Crop, k: Float): Crop =
        clamp(pw, ph, sw, sh, c.copy(zoom = (c.zoom * k).coerceIn(1f, ZOOM_MAX)))

    /** 두 색(0xAARRGGBB)이 비슷한지 — 읽은 배경이 지금 배경이 맞는지 시스템이 알려 주는 색과 견줌 */
    fun near(a: Int, b: Int, tol: Int = 40): Boolean {
        val dr = ((a shr 16) and 255) - ((b shr 16) and 255)
        val dg = ((a shr 8) and 255) - ((b shr 8) and 255)
        val db = (a and 255) - (b and 255)
        return sqrt((dr * dr + dg * dg + db * db).toFloat()) <= tol
    }

    /** 긴 변·점 수 한도 안으로(사진 저장 크기) */
    fun fit(w: Int, h: Int, maxSide: Int = 4096, maxPx: Int = 16_000_000): Pair<Int, Int> {
        var k = 1f
        if (max(w, h) > maxSide) k = maxSide / max(w, h).toFloat()
        if (w * k * h * k > maxPx) k = sqrt(maxPx / (w.toFloat() * h))
        return (w * k).roundToInt().coerceAtLeast(1) to (h * k).roundToInt().coerceAtLeast(1)
    }
}

/**
 * 바탕 사진 한 장(앱 안 파일)과 화면 갈래마다의 자르기·본 화면 크기.
 * 사진은 사람이 고름(시스템 사진 고르기 — 권한 없음). 지금 배경을 읽을 수 있으면 그것을 먼저 씀(못 읽으면 조용히 넘어감).
 */
object WallPhoto {
    private const val TAG = "mypet"

    private fun sp(c: Context) = c.getSharedPreferences("wall", Context.MODE_PRIVATE)

    /** 시스템 사진 고르기(권한 없음). 없는 폰은 파일 고르기 — 결과는 그 화면의 onActivityResult(req) 로 */
    fun pick(a: android.app.Activity, req: Int) {
        try {
            a.startActivityForResult(android.content.Intent(android.provider.MediaStore.ACTION_PICK_IMAGES).setType("image/*"), req)
        } catch (_: Exception) {
            try {
                a.startActivityForResult(android.content.Intent(android.content.Intent.ACTION_GET_CONTENT).setType("image/*").addCategory(android.content.Intent.CATEGORY_OPENABLE), req)
            } catch (_: Exception) {
                android.widget.Toast.makeText(a, tr("사진 고르는 화면을 열지 못했어요", "Couldn't open the photo picker"), android.widget.Toast.LENGTH_SHORT).show()
            }
        }
    }

    fun file(c: Context) = File(c.filesDir, "home_photo.jpg")
    fun has(c: Context) = file(c).let { it.isFile && it.length() > 0L }
    /** 사진이 바뀐 때(바뀌면 배경이 다시 풂) */
    fun at(c: Context): Long = if (has(c)) file(c).lastModified() else 0L

    /** 사진 크기(점) — 없으면 0,0 */
    fun size(c: Context): Pair<Int, Int> {
        if (!has(c)) return 0 to 0
        val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file(c).path, o)
        return o.outWidth.coerceAtLeast(0) to o.outHeight.coerceAtLeast(0)
    }

    fun crop(c: Context, kind: String): Crop {
        val p = sp(c)
        return Crop(p.getFloat("cx_$kind", 0.5f), p.getFloat("cy_$kind", 0.5f), p.getFloat("z_$kind", 1f))
    }

    fun setCrop(c: Context, kind: String, v: Crop) {
        sp(c).edit().putFloat("cx_$kind", v.cx).putFloat("cy_$kind", v.cy).putFloat("z_$kind", v.zoom).apply()
    }

    /** 다닐 자리에 블록 놓기(0.4.9, 기본 켜짐) — 펫이 블록에 오르고 부숨 */
    fun blocks(c: Context) = sp(c).getBoolean("blocks", true)
    fun setBlocks(c: Context, v: Boolean) = sp(c).edit().putBoolean("blocks", v).apply()

    /** 넘기면 같이 흐르기(사람이 켬 · 홈 앱이 넘김을 알려 줄 때만 보이는 칸) */
    fun flow(c: Context) = sp(c).getBoolean("flow", false)
    fun setFlow(c: Context, v: Boolean) = sp(c).edit().putBoolean("flow", v).apply()

    /** 배경이 본 홈 쪽 수(홈 앱이 알려 준 값, 1 = 한 쪽이거나 안 알려 줌) */
    fun pages(c: Context) = sp(c).getInt("pages", 1)
    fun setPages(c: Context, n: Int) { if (n != pages(c)) sp(c).edit().putInt("pages", n).apply() }

    /** 배경이 실제로 그려진 화면 크기(갈래마다 마지막 값) — 미리 보기가 그 모양으로 보임. 처음엔 폴드5 크기 */
    fun seen(c: Context, kind: String): Pair<Int, Int> {
        val v = sp(c).getString("size_$kind", null)?.split('x')?.mapNotNull { it.toIntOrNull() }
        if (v != null && v.size == 2 && v[0] > 0 && v[1] > 0) return v[0] to v[1]
        return when (kind) { "w" -> 1812 to 2176; "l" -> 2176 to 1812; else -> 904 to 2316 }
    }

    fun setSeen(c: Context, w: Int, h: Int) {
        if (w <= 0 || h <= 0) return
        val k = CropMath.kind(w, h)
        if (sp(c).getString("size_$k", null) != "${w}x$h") sp(c).edit().putString("size_$k", "${w}x$h").putBoolean("seen_$k", true).apply()
    }

    /** 펫이 다닐 자리(사람이 정한 것 — 없으면 null = 기본: 쪽 점 위) */
    fun area(c: Context, kind: String): Area? {
        val p = sp(c)
        if (!p.contains("al_$kind")) return null
        return Area(p.getFloat("al_$kind", 0f), p.getFloat("at_$kind", 0f), p.getFloat("ar_$kind", 1f), p.getFloat("ab_$kind", 1f))
    }

    fun setArea(c: Context, kind: String, a: Area?) {
        val e = sp(c).edit()
        if (a == null) e.remove("al_$kind").remove("at_$kind").remove("ar_$kind").remove("ab_$kind")
        else e.putFloat("al_$kind", a.l).putFloat("at_$kind", a.t).putFloat("ar_$kind", a.r).putFloat("ab_$kind", a.b)
        e.apply()
    }

    /** 배경이 본 상태 줄·내비게이션 줄 두께(왼·위·오른·아래 점) — 미리 보기의 기본 자리가 홈과 같게. 처음엔 흔한 값 */
    fun seenIns(c: Context, kind: String): IntArray {
        val v = sp(c).getString("ins_$kind", null)?.split(',')?.mapNotNull { it.toIntOrNull() }
        if (v != null && v.size == 4) return v.toIntArray()
        val d = c.resources.displayMetrics.density
        return intArrayOf(0, (28 * d).roundToInt(), 0, (24 * d).roundToInt())
    }

    fun setSeenIns(c: Context, kind: String, l: Int, t: Int, r: Int, b: Int) {
        val v = "$l,$t,$r,$b"
        if (sp(c).getString("ins_$kind", null) != v) sp(c).edit().putString("ins_$kind", v).apply()
    }

    /** 이 갈래 화면을 실제로 본 적이 있는지(폴드 겉·안 둘 다 보면 미리 보기에 갈래 고르기가 나옴) */
    fun saw(c: Context, kind: String) = sp(c).getBoolean("seen_$kind", false)

    /** 사람이 고른 사진(content 주소)을 앱 안에 줄여 저장 — 사진 방향(EXIF)은 ImageDecoder 가 바로잡음. 자르기는 처음대로 */
    fun import(c: Context, uri: Uri): Boolean = try {
        val src = ImageDecoder.createSource(c.contentResolver, uri)
        val bmp = ImageDecoder.decodeBitmap(src) { d, info, _ ->
            d.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            val (w, h) = CropMath.fit(info.size.width, info.size.height)
            if (w != info.size.width || h != info.size.height) d.setTargetSize(w, h)
        }
        save(c, bmp)
        bmp.recycle()
        true
    } catch (e: Throwable) {
        Log.w(TAG, "사진을 못 읽음: ${e.javaClass.simpleName} ${e.message}")
        false
    }

    private fun save(c: Context, bmp: Bitmap) {
        val f = file(c)
        val tmp = File(f.path + ".tmp")
        tmp.outputStream().use { bmp.compress(Bitmap.CompressFormat.JPEG, 92, it) }
        if (!tmp.renameTo(f)) { f.delete(); tmp.renameTo(f) }
        f.setLastModified(System.currentTimeMillis())
        // 새 사진 → 갈래마다 자르기를 처음대로
        val e = sp(c).edit()
        for (k in listOf("n", "w", "l")) e.remove("cx_$k").remove("cy_$k").remove("z_$k")
        e.apply()
        Log.i(TAG, "바탕 사진 저장 ${bmp.width}×${bmp.height}")
    }

    /**
     * 지금 홈 배경을 읽어 바탕 사진으로(묻지 않음). 못 읽으면 false — 안드로이드 14+ 는 특별 권한 없이 남의 배경을 안 보여 주거나
     * 기본 배경을 대신 줌 → 시스템이 알려 주는 지금 배경 색(권한 없이 읽힘)과 읽은 그림의 색이 다르면 버림(엉뚱한 사진을 쓰지 않게)
     */
    fun tryCurrent(c: Context): Boolean {
        val wm = WallpaperManager.getInstance(c)
        return try {
            if (wm.wallpaperInfo != null) { Log.i(TAG, "지금 배경이 움직이는 배경이라 못 읽음"); return false }
            val want = wm.getWallpaperColors(WallpaperManager.FLAG_SYSTEM)?.primaryColor?.toArgb()
            if (want == null) { Log.i(TAG, "지금 배경 색을 몰라 안 읽음"); return false }
            val bmp = readSystem(wm)
            if (bmp == null) { Log.i(TAG, "지금 배경을 못 읽음(권한)"); return false }
            val got = WallpaperColors.fromBitmap(bmp).primaryColor.toArgb()
            if (!CropMath.near(got, want)) {
                Log.i(TAG, "읽은 그림이 지금 배경과 달라 버림")
                bmp.recycle()
                return false
            }
            val (w, h) = CropMath.fit(bmp.width, bmp.height)
            val out = if (w != bmp.width || h != bmp.height) Bitmap.createScaledBitmap(bmp, w, h, true).also { bmp.recycle() } else bmp
            save(c, out)
            out.recycle()
            Log.i(TAG, "지금 배경을 바탕 사진으로 씀")
            true
        } catch (e: Throwable) {
            Log.i(TAG, "지금 배경을 못 읽음: ${e.javaClass.simpleName}")
            false
        }
    }

    private fun readSystem(wm: WallpaperManager): Bitmap? {
        try {
            wm.getWallpaperFile(WallpaperManager.FLAG_SYSTEM)?.use { pfd ->
                BitmapFactory.decodeFileDescriptor(pfd.fileDescriptor)?.let { return it }
            }
        } catch (_: Throwable) {}
        return try {
            (wm.getDrawable(WallpaperManager.FLAG_SYSTEM) as? BitmapDrawable)?.bitmap?.copy(Bitmap.Config.ARGB_8888, false)
        } catch (_: Throwable) {
            null
        }
    }

    /**
     * 사진의 r 네모(사진 점, 소수 그대로)를 w×h 로 풂(배경·되돌리기). 그 부분만 읽고, 2배 넘게 줄일 땐 미리 줄여 읽음.
     * 없거나 못 읽으면 null
     */
    fun decode(c: Context, r: FloatArray, w: Int, h: Int): Bitmap? {
        if (!has(c) || w <= 0 || h <= 0) return null
        var dec: BitmapRegionDecoder? = null
        return try {
            dec = BitmapRegionDecoder.newInstance(file(c).path)
            val box = Rect(r[0].toInt().coerceAtLeast(0), r[1].toInt().coerceAtLeast(0),
                ceil(r[2]).toInt().coerceAtMost(dec.width), ceil(r[3]).toInt().coerceAtMost(dec.height))
            if (box.width() <= 0 || box.height() <= 0) return null
            var s = 1
            while (box.width() / (s * 2) >= w && box.height() / (s * 2) >= h) s *= 2
            val part = dec.decodeRegion(box, BitmapFactory.Options().apply { inSampleSize = s; inPreferredConfig = Bitmap.Config.ARGB_8888 }) ?: return null
            val out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            val kx = part.width / box.width().toFloat()
            val ky = part.height / box.height().toFloat()
            val src = RectF((r[0] - box.left) * kx, (r[1] - box.top) * ky, (r[2] - box.left) * kx, (r[3] - box.top) * ky)
            val cv = Canvas(out)
            // 소수점 자리까지 그대로(미리 보기와 배경이 어긋나지 않게): 사진 네모 → 화면 전체로 옮겨 그림
            cv.scale(w / src.width(), h / src.height())
            cv.translate(-src.left, -src.top)
            cv.drawBitmap(part, 0f, 0f, Paint(Paint.FILTER_BITMAP_FLAG or Paint.DITHER_FLAG))
            part.recycle()
            out
        } catch (e: Throwable) {
            Log.w(TAG, "바탕 사진을 못 풂: ${e.message}")
            null
        } finally {
            dec?.recycle()
        }
    }

    /**
     * 원래 사진으로 되돌리기: 고른 사진·자르기 그대로 보통(움직이지 않는) 홈 배경으로 걸음.
     * 홈만(잠금 화면은 건드리지 않음). 우리 움직이는 배경은 그 자리에서 내려감
     */
    fun restoreStatic(c: Context): Boolean {
        if (!has(c)) return false
        val (sw, sh) = try {
            val b = c.getSystemService(android.view.WindowManager::class.java).maximumWindowMetrics.bounds
            b.width() to b.height()
        } catch (_: Throwable) {
            c.resources.displayMetrics.let { it.widthPixels to it.heightPixels }
        }
        val (pw, ph) = size(c)
        val r = CropMath.src(pw, ph, sw, sh, crop(c, CropMath.kind(sw, sh)))
        val bmp = decode(c, r, sw, sh) ?: return false
        return try {
            val wm = WallpaperManager.getInstance(c)
            // 잠금 화면은 건드리지 않음 — 다만 사람이 시스템 확인 창에서 '홈과 잠금 화면'을 골라 우리 배경이 잠금 화면에도 걸려 있으면
            // 또는 잠금 화면이 홈 배경을 같이 써 우리 배경이 비치면(잠금 화면엔 이 사진만 보였음) 같은 사진으로 바꿔 우리 배경이 어디에도 남지 않게
            val ours = PetWall.ourFlags(c)
            val lockOurs = ours and WallpaperManager.FLAG_LOCK != 0
            val which = WallpaperManager.FLAG_SYSTEM or (if (lockOurs) WallpaperManager.FLAG_LOCK else 0)
            wm.setBitmap(bmp, null, true, which)
            Log.i(TAG, "원래 사진을 보통 배경으로 걸음(${sw}×$sh, ${if (lockOurs) "홈·잠금 — 잠금에도 우리 배경이 걸려 있었음" else "홈만"})")
            true
        } catch (e: Throwable) {
            Log.w(TAG, "보통 배경으로 못 걸음: ${e.message}")
            false
        } finally {
            bmp.recycle()
        }
    }

    /** 0.2.5~0.2.6 에서 사람이 골라 둔 배경 사진(wall_bg.jpg)이 있고 새 사진이 없으면 그것을 씀 */
    fun adoptLegacy(c: Context) {
        val old = Store.wallBg(c)
        if (has(c) || !old.isFile || old.length() <= 0L) return
        if (old.renameTo(file(c))) Log.i(TAG, "이전 판에서 고른 배경 사진을 바탕 사진으로 씀")
    }

    /** 앱 화면 미리 보기용: 사진 전체를 그 크기에 맞춰 줄여 한 번 풂 */
    fun preview(c: Context, maxW: Int, maxH: Int): Bitmap? {
        if (!has(c)) return null
        return try {
            val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(file(c).path, o)
            var s = 1
            while (o.outWidth / (s * 2) >= maxW && o.outHeight / (s * 2) >= maxH) s *= 2
            BitmapFactory.decodeFile(file(c).path, BitmapFactory.Options().apply { inSampleSize = s })
        } catch (_: Throwable) {
            null
        }
    }
}
