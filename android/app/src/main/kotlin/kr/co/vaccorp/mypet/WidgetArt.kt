package kr.co.vaccorp.mypet

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapRegionDecoder
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.util.Log
import java.io.File
import java.io.FileNotFoundException
import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * 위젯 펫 그림.
 *
 * 0.2.8 은 그림을 비트맵 그대로 런처에 보냈고, 런처가 받는 비트맵 한도 때문에 칸을 260점(여럿이면 180점)으로 줄여 그린 뒤
 * 런처가 칸 크기로 2~3배 늘려 뭉갰다(폴드 펼친 화면 2×2 칸 = 약 512×598점). 게다가 원본을 한 번 줄이고 또 줄이는 두 번 다시 그리기.
 *
 * 이제: 칸 실제 점 크기(가장 큰 화면 밀도)에서 데스크톱과 같은 원본 칸 그림(높이 256점)을 **한 번만** 그려 PNG 파일로 두고,
 * 런처는 이 앱의 ContentProvider 주소(setImageViewUri)로 읽는다 — 비트맵을 Binder 로 보내지 않으니 한도가 없다.
 * 원본보다 크게 그려야 하는 칸(폴드 펼친 화면 2×2 = 원본의 약 1.65배)은 런처의 쌍선형 늘리기에 맡기지 않고 앱이 쌍삼차(Catmull-Rom)로
 * 칸 크기 그대로 그린다(런처는 1:1로 보이기만). 원본에 없는 점은 만들 수 없지만 가장자리가 덜 뭉개짐. 칸 하나 점 수 한도(런처 메모리)만 지킴.
 * 모든 묶음(쉬기 차례·반응·걷기)은 한 펫 한 칸에서 같은 배율·같은 발 줄로 그려 동작이 바뀌어도 크기가 튀지 않는다(모션 지침).
 */
object WidgetArt {
    private const val DIR = "widget-art"
    const val AUTH_SUFFIX = ".art"
    /** 칸 하나 그림의 최대 점 수(런처가 프레임마다 풀어 들고 있음) */
    const val MAX_SLOT_PX = 600_000
    /** 반응 한 번에 쓰는 칸 수 · 걷기(옮겨 가기) 칸 수 */
    const val REACT_FRAMES = 10
    const val MOVE_FRAMES = 8
    private val NAME = Regex("^[a-z0-9_]{1,160}\\.png$")

    fun dir(c: Context) = File(c.cacheDir, DIR)
    fun uri(c: Context, name: String): Uri = Uri.parse("content://${c.packageName}$AUTH_SUFFIX/f/$name")

    /** 이 이름이 이 앱이 만든 위젯 그림 파일 이름 꼴인지(제공자가 다른 파일을 내주지 않게) */
    fun validName(n: String?): Boolean = n != null && NAME.matches(n)

    /** 그림 한 장의 알파 상자(원본 칸 점 기준) */
    private data class Box(val x0: Int, val y0: Int, val x1: Int, val y1: Int)

    /** 묶음마다 잰 상자(원본 점 — 크기와 무관하니 한 번 재면 계속 씀) */
    private val boxes = ConcurrentHashMap<String, Box>()

    /** 한 펫·한 칸의 공통 배치. cw·ch = 칸 점(밀도 반영), ow·oh = 그리는 그림 점(<= 칸), out = ow/cw */
    class Layout(
        val key: String,
        val cw: Int,
        val ch: Int,
        val ow: Int,
        val oh: Int,
        val out: Float,
        val bodyPx: Float,
        val pl: WidgetPlan.Placement,
        val maxShift: Float,
        val reacts: List<String>,
        /** 가장 키 큰 칸의 머리 위 끝(칸 점) — 말풍선은 늘 이 위에(칸마다 위아래로 흔들리지 않게) */
        val head: Float,
    ) {
        override fun toString() = "칸 ${cw}x${ch}px → 그림 ${ow}x${oh}px · 배치 ${"%.3f".format(pl.scale)}/${pl.centerX.roundToInt()}/${pl.footY.roundToInt()} · 옆 ${maxShift.roundToInt()}px"
    }

    /** 그릴 칸 한 장: 어떤 동작의 몇째 칸을, 가운데에서 얼마나(배치 전 점) 옮겨, 뒤집어서 */
    data class Frame(val art: String, val frame: Int, val offsetX: Float = 0f, val flip: Boolean = false)

    private fun salt(c: Context): String {
        val p = c.getSharedPreferences("pet", Context.MODE_PRIVATE)
        p.getString("artSalt", null)?.let { return it }
        val s = java.util.UUID.randomUUID().toString().replace("-", "")
        p.edit().putString("artSalt", s).apply()
        return s
    }

    private fun sha(s: String): String = MessageDigest.getInstance("SHA-256").digest(s.toByteArray())
        .joinToString("") { "%02x".format(it) }

    private fun decoder(pack: Pack, m: Motion, open: HashMap<String, BitmapRegionDecoder>): BitmapRegionDecoder =
        open.getOrPut(m.file) { BitmapRegionDecoder.newInstance(pack.file(m).path) }

    private fun cell(dec: BitmapRegionDecoder, m: Motion, frame: Int): Rect? {
        val col = frame % m.cols
        val row = frame / m.cols
        val r = Rect(col * m.w, row * m.h, min(dec.width, (col + 1) * m.w), min(dec.height, (row + 1) * m.h))
        return if (r.width() > 0 && r.height() > 0) r else null
    }

    /** 원본 칸 그림의 알파 상자를 잼(묶음·동작·칸마다 한 번) */
    private fun box(pack: Pack, art: String, frame: Int, open: HashMap<String, BitmapRegionDecoder>): Box? {
        val m = pack.motions[art] ?: return null
        val key = "${pack.id}:${pack.dir.lastModified()}:$art:$frame"
        boxes[key]?.let { return it }
        val dec = decoder(pack, m, open)
        val r = cell(dec, m, frame) ?: return null
        val bm = dec.decodeRegion(r, BitmapFactory.Options().apply { inPreferredConfig = Bitmap.Config.ARGB_8888 }) ?: return null
        val w = bm.width
        val h = bm.height
        val px = IntArray(w * h)
        bm.getPixels(px, 0, w, 0, 0, w, h)
        bm.recycle()
        var x0 = w; var y0 = h; var x1 = -1; var y1 = -1
        for (y in 0 until h) {
            val o = y * w
            for (x in 0 until w) {
                if ((px[o + x] ushr 24) > 8) {
                    if (x < x0) x0 = x
                    if (x > x1) x1 = x
                    if (y < y0) y0 = y
                    y1 = y
                }
            }
        }
        val b = if (x1 < 0) Box(0, 0, w - 1, h - 1) else Box(x0, y0, x1, y1)
        boxes[key] = b
        return b
    }

    /** 이 칸에서 원본 점 하나가 몇 점으로 그려지는지(배치 전) */
    private fun unit(m: Motion, bodyPx: Float): Float = bodyPx * m.k / m.h

    private fun span(pack: Pack, f: Frame, bodyPx: Float, open: HashMap<String, BitmapRegionDecoder>): WidgetPlan.RawSpan? {
        val m = pack.motions[f.art] ?: return null
        val b = box(pack, f.art, f.frame, open) ?: return null
        val u = unit(m, bodyPx)
        val ax = m.w / 2f
        val ay = m.h * (1f - m.foot)
        val l = (ax - b.x0) * u
        val r = (b.x1 + 1 - ax) * u
        return WidgetPlan.RawSpan(
            extL = (if (f.flip) r else l).coerceAtLeast(1f),
            extR = (if (f.flip) l else r).coerceAtLeast(1f),
            extUp = ((ay - b.y0) * u).coerceAtLeast(1f),
            extDown = ((b.y1 + 1 - ay) * u).coerceAtLeast(0f),
            offsetX = f.offsetX,
        )
    }

    /** 반응으로 쓸 그림 이름들(그 펫에 실제 있는 것·없으면 규격의 대신 쓰는 것) — 배치를 미리 잴 때 다 넣어 크기가 안 튐 */
    fun reactArts(pack: Pack): List<String> {
        val base = listOf("hello", "love", "shy", "surprised", "ouch", "angry").map { pack.art(it) }
        val extra = pack.motions.keys.filter { Motions.extraWhen(it) in setOf("poke", "pet", "hello") }
        return (base + extra).distinct()
    }

    /**
     * 한 펫·한 칸의 배치를 정함. 모든 묶음(쉬기·반응 전부·양쪽 걷기)의 칸을 넣어 재므로 무엇을 보여도 같은 배율·발 줄.
     * 0.4.0: 쉴 때는 한 장 정지 — 예전 쉬기 사이 보조 동작(옆으로 걸었다 오기)은 재지 않음.
     * 남은 예전 구역 설정(Store.zone)·다른 앱 위 방식 값은 여기 들어오지 않음 — 칸 크기·펫 크기(%)·그림만.
     */
    fun layout(c: Context, pack: Pack, cw: Int, ch: Int, sizePercent: Int): Layout {
        val open = HashMap<String, BitmapRegionDecoder>()
        try {
            val bodyPx = WidgetPlan.targetBodyPx(cw, ch, sizePercent)
            val reacts = reactArts(pack)
            val frames = ArrayList<Frame>()
            frames += WidgetPlan.pickSequence(pack.motions, null, false).map { Frame(it.art, it.frame) }
            for (a in reacts) pack.motions[a]?.let { m -> WidgetPlan.samples(m.frames, REACT_FRAMES).forEach { frames += Frame(a, it) } }
            val walk = pack.art("walk")
            pack.motions[walk]?.let { m ->
                WidgetPlan.samples(m.frames, MOVE_FRAMES).forEach { frames += Frame(walk, it); frames += Frame(walk, it, flip = true) }
            }
            val spans = frames.mapNotNull { span(pack, it, bodyPx, open) }
            val pl = WidgetPlan.fitPlacement(cw, ch, WidgetPlan.PAD_PX, spans)
            val head = pl.footY - (spans.maxOfOrNull { it.extUp } ?: 0f) * pl.scale
            // 옆으로 옮겨 갈 수 있는 거리(배치 뒤 점): 제자리 칸들의 가장 넓은 반폭으로
            val half = (spans.filter { it.offsetX == 0f }.maxOfOrNull { max(it.extL, it.extR) } ?: 0f) * pl.scale
            // (배치 가운데가 칸 가운데에서 비켜 있으면 좁은 쪽에 맞춤 — 양 끝 어디서도 안 잘림)
            val maxShift = min(pl.centerX - WidgetPlan.PAD_PX - half, cw - WidgetPlan.PAD_PX - half - pl.centerX).coerceAtLeast(0f)
            // 칸 크기 그대로 그림(원본보다 크게 그릴 땐 앱이 쌍삼차로 늘림) · 칸 하나 점 수 한도만
            val out = WidgetPlan.outScale(cw, ch, 1f, MAX_SLOT_PX)
            val ow = (cw * out).roundToInt().coerceAtLeast(16)
            val oh = (ch * out).roundToInt().coerceAtLeast(16)
            val key = sha("${salt(c)}|${pack.id}|${pack.dir.lastModified()}|$cw|$ch|$sizePercent|$ow|$oh|v4").take(20)
            return Layout(key, cw, ch, ow, oh, ow / cw.toFloat(), bodyPx, pl, maxShift, reacts, head)
        } finally {
            open.values.forEach { runCatching { it.recycle() } }
        }
    }

    /**
     * 묶음 하나의 칸 그림 파일 이름들(없으면 지금 그림). tag = 묶음 이름(파일 이름에 들어감), pos = 칸 안 자리(-1 왼쪽 끝 … 1 오른쪽 끝)이고
     * frames 의 offsetX 는 그 자리에서 더 옮기는 몫(배치 전 점).
     * say = 말풍선 글 — 칸 그림 안에 펫 머리 위로 같이 그림(펫이 걸어가면 같이 감, 칸 밖으로 안 나감).
     */
    fun files(c: Context, pack: Pack, lay: Layout, tag: String, frames: List<Frame>, pos: Float = 0f, say: String? = null): List<String> {
        val d = dir(c).apply { mkdirs() }
        val safeTag = tag.lowercase().replace(Regex("[^a-z0-9]"), "_").take(40) +
            (say?.let { "_s" + Integer.toHexString(it.hashCode()) } ?: "")
        val p = (pos * 100).roundToInt()
        val names = frames.indices.map { i -> "${lay.key}_${safeTag}_${if (p < 0) "m${-p}" else "$p"}_$i.png" }
        if (names.all { File(d, it).isFile }) return names
        val open = HashMap<String, BitmapRegionDecoder>()
        val paint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.DITHER_FLAG or Paint.ANTI_ALIAS_FLAG)
        val dst = RectF()
        val bubble = say?.let { WallBubble(c, lay.out, small = true).apply { show("w", it, 0L, Long.MAX_VALUE / 4, lay.ow) } }
        try {
            for ((i, f) in frames.withIndex()) {
                val file = File(d, names[i])
                if (file.isFile) continue
                val m = pack.motions[f.art] ?: continue
                val dec = decoder(pack, m, open)
                val r = cell(dec, m, f.frame) ?: continue
                // 그릴 크기(그림 점): 원본 칸 m.w×m.h → dw×dh
                val u = unit(m, lay.bodyPx) * lay.pl.scale * lay.out
                val dw = m.w * u
                val dh = m.h * u
                // 2배 넘게 줄일 때만 미리 줄여 읽음(그 밖은 원본에서 한 번에 걸러 그림 — 두 번 다시 그리지 않음)
                var sample = 1
                while (m.h / (sample * 2f) >= dh) sample *= 2
                val part = dec.decodeRegion(r, BitmapFactory.Options().apply {
                    inSampleSize = sample
                    inPreferredConfig = Bitmap.Config.ARGB_8888
                }) ?: continue
                val bmp = Bitmap.createBitmap(lay.ow, lay.oh, Bitmap.Config.ARGB_8888)
                val cv = Canvas(bmp)
                val cx = (lay.pl.centerX + pos * lay.maxShift + f.offsetX * lay.pl.scale) * lay.out
                val left = cx - dw / 2f
                val top = lay.pl.footY * lay.out - dh * (1f - m.foot)
                if (dw > part.width * 1.05f) {
                    // 원본보다 크게: 쌍삼차로 한 번에 늘린 그림을 점 자리에 맞춰 그대로 놓음(다시 거르지 않음)
                    val big = cubic(part, dw.roundToInt().coerceAtLeast(1), dh.roundToInt().coerceAtLeast(1))
                    val l = left.roundToInt().toFloat()
                    val t = top.roundToInt().toFloat()
                    if (f.flip) { cv.save(); cv.scale(-1f, 1f, l + big.width / 2f, 0f) }
                    cv.drawBitmap(big, l, t, null)
                    if (f.flip) cv.restore()
                    big.recycle()
                } else {
                    dst.set(left, top, left + dw, top + dh)
                    if (f.flip) {
                        cv.save(); cv.scale(-1f, 1f, cx, 0f); cv.drawBitmap(part, null, dst, paint); cv.restore()
                    } else cv.drawBitmap(part, null, dst, paint)
                }
                part.recycle()
                bubble?.drawAt(cv, cx, lay.head * lay.out, lay.pl.footY * lay.out, lay.ow.toFloat(), 0f, lay.oh.toFloat())
                val tmp = File(d, names[i] + ".tmp")
                tmp.outputStream().use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
                bmp.recycle()
                if (!tmp.renameTo(file)) tmp.delete()
            }
        } catch (e: Throwable) {
            Log.w(PetWork.TAG, "위젯 그림 못 그림(${pack.name} $tag): ${e.message}")
        } finally {
            open.values.forEach { runCatching { it.recycle() } }
        }
        return names.filter { File(d, it).isFile }
    }

    /**
     * 쌍삼차(Catmull-Rom) 늘리기 — 알파를 곱한 값으로 걸러 가장자리에 검은 테가 생기지 않고, 넘친 값은 잘라 냄.
     * 위젯 칸 그림 한 장(수십만 점) 기준 수십 ms.
     */
    fun cubic(src: Bitmap, w: Int, h: Int): Bitmap {
        val sw = src.width
        val sh = src.height
        val px = IntArray(sw * sh)
        src.getPixels(px, 0, sw, 0, 0, sw, sh)
        // 알파를 곱한 4면(0..1)
        val n = sw * sh
        val pa = FloatArray(n); val pr = FloatArray(n); val pg = FloatArray(n); val pb = FloatArray(n)
        for (i in 0 until n) {
            val c = px[i]
            val a = (c ushr 24) / 255f
            pa[i] = a; pr[i] = ((c shr 16) and 255) / 255f * a; pg[i] = ((c shr 8) and 255) / 255f * a; pb[i] = (c and 255) / 255f * a
        }
        fun taps(dst: Int, srcN: Int): Pair<IntArray, FloatArray> {
            val idx = IntArray(dst * 4)
            val wt = FloatArray(dst * 4)
            val k = srcN.toFloat() / dst
            for (o in 0 until dst) {
                val sx = (o + 0.5f) * k - 0.5f
                val i0 = kotlin.math.floor(sx).toInt()
                val t = sx - i0
                val t2 = t * t
                val t3 = t2 * t
                val ws = floatArrayOf(-0.5f * t3 + t2 - 0.5f * t, 1.5f * t3 - 2.5f * t2 + 1f, -1.5f * t3 + 2f * t2 + 0.5f * t, 0.5f * t3 - 0.5f * t2)
                for (j in 0 until 4) {
                    idx[o * 4 + j] = (i0 - 1 + j).coerceIn(0, srcN - 1)
                    wt[o * 4 + j] = ws[j]
                }
            }
            return idx to wt
        }
        // 가로
        val (xi, xw) = taps(w, sw)
        val m = w * sh
        val ha = FloatArray(m); val hr = FloatArray(m); val hg = FloatArray(m); val hb = FloatArray(m)
        for (y in 0 until sh) {
            val row = y * sw
            for (x in 0 until w) {
                var a = 0f; var r = 0f; var g = 0f; var b = 0f
                for (j in 0 until 4) {
                    val q = row + xi[x * 4 + j]
                    val k = xw[x * 4 + j]
                    a += pa[q] * k; r += pr[q] * k; g += pg[q] * k; b += pb[q] * k
                }
                val o = y * w + x
                ha[o] = a; hr[o] = r; hg[o] = g; hb[o] = b
            }
        }
        // 세로 + 되돌리기(알파 나누기)
        val (yi, yw) = taps(h, sh)
        val out = IntArray(w * h)
        for (y in 0 until h) {
            for (x in 0 until w) {
                var a = 0f; var r = 0f; var g = 0f; var b = 0f
                for (j in 0 until 4) {
                    val q = yi[y * 4 + j] * w + x
                    val k = yw[y * 4 + j]
                    a += ha[q] * k; r += hr[q] * k; g += hg[q] * k; b += hb[q] * k
                }
                a = a.coerceIn(0f, 1f)
                if (a < 1f / 255f) { out[y * w + x] = 0; continue }
                val rr = (r.coerceIn(0f, a) / a * 255f + 0.5f).toInt()
                val gg = (g.coerceIn(0f, a) / a * 255f + 0.5f).toInt()
                val bb = (b.coerceIn(0f, a) / a * 255f + 0.5f).toInt()
                out[y * w + x] = ((a * 255f + 0.5f).toInt() shl 24) or (rr shl 16) or (gg shl 8) or bb
            }
        }
        return Bitmap.createBitmap(out, w, h, Bitmap.Config.ARGB_8888)
    }

    @Volatile private var lastClean = 0L

    /** 지금 위젯들이 쓰는 배치 열쇠가 아닌 오래된 그림을 지움(10분에 한 번까지 · 런처가 아직 들고 있을 수 있어 10분 지난 것만) */
    fun clean(c: Context, keep: Set<String>) {
        val now = System.currentTimeMillis()
        if (now - lastClean < 10 * 60_000L) return
        lastClean = now
        val files = dir(c).listFiles() ?: return
        var n = 0
        for (f in files) {
            val k = f.name.substringBefore('_')
            if (k !in keep && now - f.lastModified() > 10 * 60_000L && f.delete()) n++
        }
        if (n > 0) Log.i(PetWork.TAG, "위젯 옛 그림 ${n}장 지움")
    }
}

/**
 * 런처가 위젯 그림을 읽어 가는 곳(읽기만). 런처마다 패키지가 달라 권한을 미리 줄 수 없어 내보내되,
 * 이 앱이 만든 위젯 그림 폴더 안의 파일만, 무작위 열쇠가 든 이름으로만(밖에서 짐작 못 함), 읽기로만 연다.
 */
class WidgetArtProvider : ContentProvider() {
    override fun onCreate(): Boolean = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        if (mode != "r") throw SecurityException("읽기만")
        val segs = uri.pathSegments
        val name = segs.getOrNull(1)
        if (segs.size != 2 || segs[0] != "f" || !WidgetArt.validName(name)) throw FileNotFoundException("없음")
        val c = context ?: throw FileNotFoundException("없음")
        val root = WidgetArt.dir(c).canonicalFile
        val f = File(root, name!!).canonicalFile
        if (f.parentFile != root || !f.isFile) throw FileNotFoundException("없음")
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun getType(uri: Uri): String = "image/png"
    override fun query(uri: Uri, p: Array<out String>?, s: String?, a: Array<out String>?, o: String?): Cursor? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, s: String?, a: Array<out String>?): Int = 0
    override fun update(uri: Uri, values: ContentValues?, s: String?, a: Array<out String>?): Int = 0
}
