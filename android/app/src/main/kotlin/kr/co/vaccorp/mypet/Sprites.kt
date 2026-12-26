package kr.co.vaccorp.mypet

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapRegionDecoder
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.Rect
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.system.Os
import android.system.OsConstants
import java.util.concurrent.Executors
import kotlin.math.roundToInt

/**
 * 동작 그림을 보이는 크기로 한 번 풀어 둔 것. 칸마다 투명한 가장자리는 잘라 두고(bmp 는 칸 상자 안 dx,dy 자리)
 * 칸 상자 크기는 fw × fh. step = 몇 칸마다 하나만 풀었는지(쉬기 2·잠 4 — 그만큼 느리게 그림).
 */
class Frames(val art: String, val bmps: Array<Bitmap>, val dx: IntArray, val dy: IntArray, val fw: Int, val fh: Int, val step: Int, val m: Motion) {
    @Volatile var used = 0L
    val bytes: Long get() = bmps.sumOf { it.allocationByteCount.toLong() }

    /** 흐른 시간(ms) → 풀어 둔 칸 번호 */
    fun index(ms: Long): Int {
        val raw = (ms * m.fps / 1000f).toInt()
        val f = if (m.loop) raw % m.frames else raw.coerceAtMost(m.frames - 1)
        return (f / step).coerceIn(0, bmps.size - 1)
    }

    fun recycle() = bmps.forEach { it.recycle() }
}

/** 풀어 둔 그림 합계 상한 고르기 — 안드로이드 비트맵 없이 시험할 수 있게 따로 뺌 */
object SpritesBudget {
    /** 한 칸 — 키·바이트·마지막 쓴 때·지금 그리는지 */
    class Entry(val key: String, val bytes: Long, val used: Long, val inUse: Boolean)

    /** 합계가 상한을 넘으면 쓰는 중이 아닌 것을 오래된(used 작은) 것부터 놓을 키 목록. 상한 안이면 빈 목록 */
    fun pickDrops(entries: List<Entry>, maxBytes: Long): List<String> {
        var total = entries.sumOf { it.bytes }
        val out = ArrayList<String>()
        if (total <= maxBytes) return out
        for (e in entries.filter { !it.inUse }.sortedBy { it.used }) {
            if (total <= maxBytes) break
            out.add(e.key)
            total -= e.bytes
        }
        return out
    }

    /**
     * 한 동작을 풀 때 몇 칸마다 하나를 풀지: 다 푼 크기(칸 cell 바이트 × 칸 수)가 max 안이면 step 그대로, 넘으면 들어갈 만큼만 사이를 벌림.
     * 칸 하나도 안 들어가면 0(풀지 않음)
     */
    fun stepWithin(step: Int, frames: Int, cell: Long, max: Long): Int {
        if (cell > max) return 0
        val fit = max / cell
        return maxOf(step.toLong(), (frames + fit - 1) / fit).toInt()
    }

    /** 안 보이게 된 뒤 놓을 키: 지금 그리는 것(inUse)과 방금(activeMs 안에) 쓴 것 — 알람 화면·배경 미리 보기가 쓰는 중 — 만 남기고 다 */
    fun pickRest(entries: List<Entry>, now: Long, activeMs: Long): List<String> = entries.filter { !it.inUse && now - it.used > activeMs }.map { it.key }
}

/** 풀어 둔 동작 그림 모음 — 같은 펫 그림·같은 크기는 여러 마리가 함께 씀. 1분 넘게 안 쓴 것은 놓음 */
object Sprites {
    private val cache = HashMap<String, Frames>()
    private val loading = HashSet<String>()
    /**
     * 풀고 있는 그림을 ready() 로 기다리는 쪽 — get 은 처음 부른 쪽 알림만 기억해, 같은 캐릭터 펫 둘이 같은 크기 그림을 기다리면
     * 둘째 펫의 크기 바꿈(PetService.resize)이 영영 안 불렸음(회귀 시험: '모든 펫' 크게 → 3마리 가운데 2마리만 바뀜)
     */
    private val waiters = HashMap<String, MutableList<() -> Unit>>()
    /** 못 푼 그림(되풀이해 풀지 않음 — 묶음이 바뀌면 지움) */
    private val failed = HashSet<String>()
    /** 묶음이 바뀔 때마다 올림 — 바뀌기 전에 시작한 풀기 결과는 버림 */
    private val gen = HashMap<String, Int>()
    private var epoch = 0
    private val main = Handler(Looper.getMainLooper())
    private val worker = Executors.newSingleThreadExecutor { r -> Thread({ Process.setThreadPriority(Process.THREAD_PRIORITY_BACKGROUND); r.run() }, "pet-sprites") }

    const val KEEP_MS = 60_000L
    /** 풀어 둔 그림 합계 상한 — 24장/초 66칸 동작 하나가 약 18MB 라 여러 마리면 쌓여 라이브 배경 서비스가 메모리로 꺼질 수 있음 */
    const val MAX_BYTES = 64L * 1024 * 1024
    /** 동작 하나를 풀 때 쓸 수 있는 메모리(폰 램의 1/8) — 보통 펫은 닿지 않음. 넓고 낮은 칸을 크게 늘려 그리는 묶음이 폰 메모리를 다 쓰지 않게 */
    private val decodeMax by lazy { (Os.sysconf(OsConstants._SC_PHYS_PAGES) * Os.sysconf(OsConstants._SC_PAGESIZE) / 8).coerceAtLeast(MAX_BYTES) }
    /** 가장 최근에 쓴 것에서 이만큼(ms) 안에 쓴 것은 지금 그리는 것으로 보고 놓지 않음 */
    private const val ACTIVE_MS = 3_000L
    /** 마지막 trim 때 그리던 것 */
    private var lastInUse: Set<Frames> = emptySet()

    /** 상한을 넘으면 오래된 것부터 놓음 — 지금 그리는 것·방금 넣은 것(keep)은 빼고 */
    private fun enforce(inUse: Set<Frames>, keep: String?) {
        val latest = cache.values.maxOfOrNull { it.used } ?: return
        val entries = cache.map { (k, f) -> SpritesBudget.Entry(k, f.bytes, f.used, k == keep || f in inUse || latest - f.used <= ACTIVE_MS) }
        for (k in SpritesBudget.pickDrops(entries, MAX_BYTES)) cache.remove(k)?.recycle()
    }

    /**
     * 쉬기·잠은 초당 12장 안팎이 되게만 칸을 덜 풂(0.4.1 — 예전엔 쉬기 8장·잠 4장으로 줄여 16장 동작이 뚝뚝 끊기고 느려 보였음).
     * 16장 묶음은 모두 풂 · 24장이면 2칸마다(12장) · 30장이면 2칸마다(15장)
     */
    fun stepFor(art: String, m: Motion): Int = when (art) {
        "sleep", "idle" -> (m.fps / IDLE_FPS).toInt().coerceAtLeast(1)
        else -> 1
    }
    const val IDLE_FPS = 12f

    private fun key(p: Pack, art: String, px: Int) = "${p.id}|$art|$px"

    /** 있으면 바로, 없으면 뒤에서 풀고 다 되면 ready 를 부름(그동안은 null) */
    fun get(p: Pack, art: String, px: Int, now: Long, ready: () -> Unit): Frames? {
        val k = key(p, art, px)
        cache[k]?.let { it.used = now; return it }
        val m = p.motions[art] ?: return null
        if (k in failed) return null
        if (loading.add(k)) {
            val g = epoch * 100_000 + (gen[p.id] ?: 0)
            worker.execute {
                val f = try { decode(p, art, m, px) } catch (e: Throwable) { null }
                main.post {
                    loading.remove(k)
                    val more = waiters.remove(k)
                    when {
                        epoch * 100_000 + (gen[p.id] ?: 0) != g -> f?.recycle()
                        f == null -> { failed.add(k); ready() } // 못 풀어도 알림(기다리던 쪽이 멈추지 않게)
                        else -> { f.used = now; cache[k] = f; enforce(lastInUse, k); ready() }
                    }
                    // 기다리던 쪽은 늘 알림(버린 결과여도 — 다시 부르면 새로 풂)
                    more?.forEach { it() }
                }
            }
        }
        return null
    }

    /** 이 그림을 바로 쓸 수 있는지 — 없으면 뒤에서 풀고 다 되면(못 풀어도) ready. 동작이 없거나 못 푼 그림은 기다리지 않음 */
    fun ready(p: Pack, art: String, px: Int, now: Long, ready: () -> Unit): Boolean {
        val k = key(p, art, px)
        if (p.motions[art] == null || k in failed) return true
        // 이미 누가 풀고 있으면 그 끝을 같이 기다림(첫 부른 쪽만 알리던 것 — 위 waiters)
        if (k !in cache && k in loading) { waiters.getOrPut(k) { ArrayList() }.add(ready); return false }
        return get(p, art, px, now, ready) != null
    }

    /** 1분 넘게 안 쓴 것 놓기, 합계가 상한을 넘으면 오래된 것부터 더 놓기(지금 그리는 것은 빼고) */
    fun trim(now: Long, inUse: Set<Frames>) {
        lastInUse = inUse
        enforce(inUse, null)
        val it = cache.entries.iterator()
        while (it.hasNext()) {
            val e = it.next()
            if (e.value !in inUse && now - e.value.used > KEEP_MS) { e.value.recycle(); it.remove() }
        }
    }

    /**
     * 펫이 안 보이는 동안(다른 앱·화면 끔): 지금 그리는 동작만 남기고 놓음 — 다시 보일 때 첫 그림은 남은 것으로 바로.
     * 다른 화면(알람·배경 미리 보기)이 쓰는 그림은 used 가 새로워서 안 놓임
     */
    fun rest(now: Long, inUse: Set<Frames>) {
        lastInUse = inUse
        for (k in SpritesBudget.pickRest(cache.map { (k, f) -> SpritesBudget.Entry(k, f.bytes, f.used, f in inUse) }, now, ACTIVE_MS)) cache.remove(k)?.recycle()
    }

    /** 이 펫 그림을 쓰던 것 모두 놓기(묶음이 바뀜) — 지금 그리는 것도 놓으니 펫을 다시 만든 뒤에 부름 */
    fun drop(packId: String?) {
        if (packId == null) { epoch++; failed.clear() }
        else { gen[packId] = (gen[packId] ?: 0) + 1; failed.removeAll { it.startsWith("$packId|") } }
        loading.removeAll { packId == null || it.startsWith("$packId|") }
        val it = cache.entries.iterator()
        while (it.hasNext()) {
            val e = it.next()
            if (packId == null || e.key.startsWith("$packId|")) { e.value.recycle(); it.remove() }
        }
    }

    fun bytes(): Long = cache.values.sumOf { it.bytes }

    /**
     * 줄(row)마다 필요한 너비만 풀고(BitmapRegionDecoder, inSampleSize 로 미리 줄임) 칸마다 보이는 크기로 그려
     * 투명 가장자리를 자름. 원본 큰 그림을 통째로 들고 있지 않음.
     */
    private fun decode(p: Pack, art: String, m: Motion, px: Int): Frames? {
        val fh = (px * m.k).roundToInt().coerceAtLeast(8)
        val fw = (m.w * fh / m.h.toFloat()).roundToInt().coerceAtLeast(4)
        val step = SpritesBudget.stepWithin(stepFor(art, m), m.frames, fw.toLong() * fh * 4, decodeMax)
        if (step == 0) return null
        var sample = 1
        while (m.h / (sample * 2) >= fh) sample *= 2
        val dec = BitmapRegionDecoder.newInstance(p.file(m).path)
        val rows = (m.frames + m.cols - 1) / m.cols
        val wanted = (0 until m.frames step step).toList()
        val out = arrayOfNulls<Bitmap>(wanted.size)
        val dx = IntArray(wanted.size)
        val dy = IntArray(wanted.size)
        val scratch = Bitmap.createBitmap(fw, fh, Bitmap.Config.ARGB_8888)
        val cv = Canvas(scratch)
        val paint = Paint(Paint.FILTER_BITMAP_FLAG)
        val px32 = IntArray(fw * fh)
        val opts = BitmapFactory.Options().apply { inSampleSize = sample; inPreferredConfig = Bitmap.Config.ARGB_8888; inMutable = true }
        var row: Bitmap? = null
        var rowAt = -1
        try {
            for ((slot, i) in wanted.withIndex()) {
                val r = i / m.cols
                if (r != rowAt) {
                    val rect = Rect(0, r * m.h, minOf(dec.width, m.w * m.cols), minOf(dec.height, (r + 1) * m.h))
                    val old = row
                    opts.inBitmap = old
                    row = try { dec.decodeRegion(rect, opts) } catch (e: IllegalArgumentException) { opts.inBitmap = null; old?.recycle(); dec.decodeRegion(rect, opts) }
                    rowAt = r
                }
                val src = row ?: return null
                val c = i % m.cols
                val s = Rect(c * m.w / sample, 0, minOf(src.width, (c + 1) * m.w / sample), src.height)
                cv.drawColor(0, PorterDuff.Mode.CLEAR)
                cv.drawBitmap(src, s, Rect(0, 0, fw, fh), paint)
                scratch.getPixels(px32, 0, fw, 0, 0, fw, fh)
                var x0 = fw; var y0 = fh; var x1 = -1; var y1 = -1
                for (y in 0 until fh) {
                    val o = y * fw
                    for (x in 0 until fw) {
                        if ((px32[o + x] ushr 24) > 8) {
                            if (x < x0) x0 = x
                            if (x > x1) x1 = x
                            if (y < y0) y0 = y
                            y1 = y
                        }
                    }
                }
                if (x1 < 0) { out[slot] = Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888); continue }
                out[slot] = Bitmap.createBitmap(scratch, x0, y0, x1 - x0 + 1, y1 - y0 + 1)
                dx[slot] = x0
                dy[slot] = y0
            }
        } finally {
            row?.recycle()
            scratch.recycle()
            dec.recycle()
        }
        @Suppress("UNCHECKED_CAST")
        return Frames(art, out as Array<Bitmap>, dx, dy, fw, fh, step, m)
    }
}
