package kr.co.vaccorp.mypet

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapRegionDecoder
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.Rect
import android.graphics.RectF
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.os.SystemClock
import android.util.LruCache
import android.view.View
import android.view.ViewGroup
import java.io.File
import java.util.concurrent.Executors
import kotlin.math.roundToInt

/**
 * 움직이는 펫 모습(0.4.4):
 * 첫 화면·펫 더하기 격자 칸과 큰 모습 시트가 같이 씀. 홈 배경(Sprites)과 따로 풀어 둠 — 그쪽 정리가 이 화면 그림을 놓지 않게.
 */

/** 동작 그림 한 장(칸 격자)의 자리. w·h 가 0 이면 그림 크기 ÷ 칸 수. k = 쉬기 대비 그림 높이(같은 배율 묶음) */
data class Strip(val frames: Int, val cols: Int, val rows: Int, val w: Int, val h: Int, val fps: Float, val loop: Boolean, val k: Float = 1f) {
    companion object {
        fun of(m: Motion) = Strip(m.frames, m.cols, (m.frames + m.cols - 1) / m.cols, m.w, m.h, m.fps, m.loop, m.k)
    }
}

/** 보일 크기로 풀어 둔 동작 하나: 칸 상자 fw×fh 안 (dx,dy) 자리에 투명 가장자리를 자른 그림. u* = 모든 칸의 그려진 자리를 합친 것 */
class Clip(
    val bmps: Array<Bitmap>, val dx: IntArray, val dy: IntArray, val fw: Int, val fh: Int, val step: Int, val s: Strip,
    val ux0: Int, val uy0: Int, val ux1: Int, val uy1: Int,
) {
    val kb: Int get() = (bmps.sumOf { it.allocationByteCount.toLong() } / 1024).toInt().coerceAtLeast(1)
    val ms: Long get() = (s.frames * 1000f / s.fps).toLong().coerceAtLeast(1)

    fun index(t: Long): Int {
        val raw = (t * s.fps / 1000f).toInt()
        val f = if (s.loop) raw % s.frames else raw.coerceAtMost(s.frames - 1)
        return (f / step).coerceIn(0, bmps.size - 1)
    }
}

object Clips {
    /** 풀어 둔 것 48MB 까지 기억(넘으면 오래 안 본 것부터 놓음 — 그리는 칸이 쥐고 있으면 그 칸이 놓을 때 사라짐) */
    private val cache = object : LruCache<String, Clip>(48 * 1024) {
        override fun sizeOf(k: String, v: Clip) = v.kb
    }
    private val waiting = HashMap<String, MutableList<(Clip?) -> Unit>>()
    private val main = Handler(Looper.getMainLooper())
    private val pool = Executors.newFixedThreadPool(2) { r -> Thread({ Process.setThreadPriority(Process.THREAD_PRIORITY_BACKGROUND); r.run() }, "pet-anim") }
    /** 묶음이 바뀔 때마다 올림 — 키에 들어가 예전 그림을 다시 쓰지 않게 */
    private val gen = HashMap<String, Int>()

    fun gen(id: String) = gen[id] ?: 0

    /** 이 묶음 그림을 다시 풀게(공식 펫 새 판으로 바뀜 등) — 메인 스레드 */
    fun drop(packId: String) {
        gen[packId] = gen(packId) + 1
    }

    /** 지금 떠 있는 앱 화면 수(첫 화면·펫 더하기) */
    private var screens = 0

    /** 앱 화면 onStart(true)·onStop(false): 마지막 화면을 떠나면 풀어 둔 것을 비움 — 홈 배경이 같은 프로세스라 앱을 닫아도 남아 있었음 */
    fun screen(on: Boolean) {
        screens = (screens + if (on) 1 else -1).coerceAtLeast(0)
        if (screens > 0) return
        val all = cache.snapshot().values
        cache.evictAll()
        all.forEach { c -> c.bmps.forEach { it.recycle() } }
    }

    /** 있으면 바로, 없으면 뒤에서 열고(open — 뒤 스레드, 그림 파일) 풀어 done(메인). 같은 키는 한 번만 풂 */
    fun load(key: String, strip: Strip, px: Int, most: Int, open: () -> File?, done: (Clip?) -> Unit) {
        cache.get(key)?.let { done(it); return }
        waiting[key]?.let { it.add(done); return }
        waiting[key] = mutableListOf(done)
        pool.execute {
            val c = try { open()?.let { decode(it, strip, px, most) } } catch (t: Throwable) { null }
            main.post {
                if (c != null && screens > 0) cache.put(key, c) // 떠난 뒤에 다 풀린 것은 기억하지 않음
                waiting.remove(key)?.forEach { it(c) }
            }
        }
    }

    /**
     * 줄마다 필요한 만큼만 풀고(BitmapRegionDecoder·inSampleSize) 칸마다 px 높이로 그려 투명 가장자리를 자름.
     * 칸이 most 넘으면 건너뛰며 풂(격자 칸은 40 — 공식 펫 쉬기 80칸이면 2칸마다, 초당 8장. 큰 모습은 96)
     */
    fun decode(file: File, s: Strip, px: Int, most: Int): Clip? {
        val dec = BitmapRegionDecoder.newInstance(file.path)
        try {
            val w = if (s.w > 0) s.w else dec.width / s.cols
            val h = if (s.h > 0) s.h else dec.height / s.rows
            if (w < 1 || h < 1 || s.frames < 1) return null
            val fh = (minOf(px, h) * s.k).roundToInt().coerceIn(8, 2048)
            val fw = (w * fh / h.toFloat()).roundToInt().coerceAtLeast(4)
            var sample = 1
            while (h / (sample * 2) >= fh) sample *= 2
            val step = (s.frames + most - 1) / most
            val wanted = (0 until s.frames step step).toList()
            val out = arrayOfNulls<Bitmap>(wanted.size)
            val dx = IntArray(wanted.size)
            val dy = IntArray(wanted.size)
            var ux0 = fw; var uy0 = fh; var ux1 = -1; var uy1 = -1
            val scratch = Bitmap.createBitmap(fw, fh, Bitmap.Config.ARGB_8888)
            val cv = Canvas(scratch)
            val paint = Paint(Paint.FILTER_BITMAP_FLAG)
            val px32 = IntArray(fw * fh)
            val opts = BitmapFactory.Options().apply { inSampleSize = sample; inPreferredConfig = Bitmap.Config.ARGB_8888 }
            var row: Bitmap? = null
            var rowAt = -1
            try {
                for ((slot, i) in wanted.withIndex()) {
                    if (Thread.currentThread().isInterrupted) return null
                    val r = i / s.cols
                    if (r != rowAt) {
                        row?.recycle()
                        row = dec.decodeRegion(Rect(0, r * h, minOf(dec.width, w * s.cols), minOf(dec.height, (r + 1) * h)), opts)
                        rowAt = r
                    }
                    val src = row ?: return null
                    val c = i % s.cols
                    cv.drawColor(0, PorterDuff.Mode.CLEAR)
                    cv.drawBitmap(src, Rect(c * w / sample, 0, minOf(src.width, (c + 1) * w / sample), src.height), Rect(0, 0, fw, fh), paint)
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
                    dx[slot] = x0; dy[slot] = y0
                    ux0 = minOf(ux0, x0); uy0 = minOf(uy0, y0); ux1 = maxOf(ux1, x1); uy1 = maxOf(uy1, y1)
                }
            } finally {
                row?.recycle()
                scratch.recycle()
            }
            if (ux1 < 0) return null
            @Suppress("UNCHECKED_CAST")
            return Clip(out as Array<Bitmap>, dx, dy, fw, fh, step, s, ux0, uy0, ux1, uy1)
        } finally {
            dec.recycle()
        }
    }

    /** 폰에 넣은 묶음의 동작 하나 */
    fun part(p: Pack, art: String): AnimView.Part? {
        val m = p.motions[art] ?: return null
        return AnimView.Part("p|${p.id}|${gen(p.id)}|$art", Strip.of(m)) { p.file(m).takeIf { it.isFile } }
    }

    /** 큰 모습에서 차례로 틀 동작(쉬기 먼저, 있는 것만) */
    val SHOW = listOf("idle", "hello", "cheer", "walk", "dance", "love", "jump", "think", "shy", "sleep")

    fun parts(p: Pack, many: Boolean): List<AnimView.Part> =
        (if (many) SHOW else listOf("idle")).mapNotNull { a -> if (a in p.motions) part(p, a) else null }
}

/**
 * 움직이는 펫 한 마리. parts 를 차례로 틈(하나면 되풀이) — 첫 동작(쉬기)의 그려진 자리를 칸에 맞추고, 다른 동작은 같은 배율로 칸 상자 바닥을 맞춤
 * (모든 동작에서 펫 크기가 같게). 창에서 떨어지면(목록 칸이 화면 밖으로) 그림을 놓음.
 */
class AnimView(c: Context) : View(c) {
    class Part(val key: String, val strip: Strip, val open: () -> File?)

    private var parts: List<Part> = emptyList()
    private val clips = HashMap<String, Clip>()
    private var at = 0
    private var t0 = 0L
    private var asked = -1
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.ANTI_ALIAS_FLAG)
    private val dst = RectF()
    private val vis = Rect()
    /** 칸 아래 여백(이름 글자와 붙지 않게) 몫 */
    var bottomPad = 0.04f
    /** 한 동작에서 풀 칸 수 위(격자 40 · 큰 모습 96) · 그림 높이 배율(풀 높이 = 보이는 높이 × big) */
    var most = 40
    var big = 1f
    /** 높이 = 폭(격자 칸) */
    var square = false
    /** 화면 밖으로 스크롤되면 그림을 놓고, 들어오면 다시 풂 */
    private val scrolled = android.view.ViewTreeObserver.OnScrollChangedListener { seen() }
    private var shownNow = false

    private fun seen() {
        // 창이 안 보이면(다른 앱으로 감 — 큰 모습 시트 창은 isShown 이 그대로) 그림을 놓음
        val v = isShown && windowVisibility == VISIBLE && getGlobalVisibleRect(vis)
        if (v == shownNow) return
        shownNow = v
        if (v) { asked = -1; request(); invalidate() } else { clips.clear(); asked = -1 }
    }

    override fun onMeasure(ws: Int, hs: Int) {
        if (!square) return super.onMeasure(ws, hs)
        val w = MeasureSpec.getSize(ws)
        setMeasuredDimension(w, w)
    }

    fun show(list: List<Part>) {
        if (list.map { it.key } == parts.map { it.key }) return
        parts = list
        clips.clear()
        at = 0
        t0 = SystemClock.uptimeMillis()
        asked = -1
        request()
        invalidate()
    }

    /** 뒤에서 더 받은 동작을 끝에 붙임(갤러리 큰 모습) */
    fun add(more: List<Part>) {
        val have = parts.map { it.key }.toSet()
        val add = more.filter { it.key !in have }
        if (add.isEmpty()) return
        parts = parts + add
        asked = -1
        request()
    }

    private fun px(): Int = (height * big).roundToInt()

    private fun request() {
        if (!isAttachedToWindow || width == 0 || height == 0 || parts.isEmpty() || !shownNow) return
        val px = px()
        if (asked == px) return
        asked = px
        for (p in parts) {
            if (p.key in clips) continue
            Clips.load("${p.key}|$px|$most", p.strip, px, most, p.open) { c ->
                if (c != null && asked == px && parts.any { it.key == p.key }) { clips[p.key] = c; invalidate() }
            }
        }
    }

    override fun onSizeChanged(w: Int, h: Int, ow: Int, oh: Int) {
        super.onSizeChanged(w, h, ow, oh)
        clips.clear(); asked = -1
        post { shownNow = false; seen() }
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        viewTreeObserver.addOnScrollChangedListener(scrolled)
        asked = -1
        post { shownNow = false; seen() }
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        viewTreeObserver.removeOnScrollChangedListener(scrolled)
        clips.clear()
        asked = -1
        shownNow = false
    }

    override fun onVisibilityAggregated(v: Boolean) {
        super.onVisibilityAggregated(v)
        post { seen() }
    }

    override fun onDraw(cv: Canvas) {
        val base = parts.firstOrNull()?.let { clips[it.key] } ?: return
        val now = SystemClock.uptimeMillis()
        var cur = parts.getOrNull(at)?.let { clips[it.key] } ?: base.also { at = 0 }
        if (parts.size > 1) {
            // 되풀이 동작은 2.4초 넘게(한 바퀴 단위로), 한 번 동작은 한 번 — 끝나면 다음 받아 둔 동작
            val len = if (cur.s.loop) cur.ms * ((2400 + cur.ms - 1) / cur.ms) else cur.ms + 300
            if (now - t0 >= len) {
                var n = at
                for (i in 1..parts.size) {
                    n = (at + i) % parts.size
                    if (parts[n].key in clips) break
                }
                at = n; t0 = now
                cur = clips[parts[at].key] ?: base
            }
        }
        // 쉬기의 그려진 자리를 칸 안에 맞춤(가운데·바닥)
        val uw = (base.ux1 - base.ux0 + 1).toFloat()
        val uh = (base.uy1 - base.uy0 + 1).toFloat()
        val padB = height * bottomPad
        val s = minOf(width * 0.94f / uw, (height - padB) * 0.96f / uh)
        val ox = width / 2f - (base.ux0 + uw / 2f) * s
        val baseBottom = height - padB - (base.uy1 + 1) * s + base.fh * s // 쉬기 칸 상자 바닥(화면 좌표)
        val bx = ox + (base.fw - cur.fw) / 2f * s
        val by = baseBottom - cur.fh * s
        val i = cur.index(now - t0)
        val b = cur.bmps[i]
        if (b.isRecycled) { clips.clear(); asked = -1; request(); return } // 화면을 떠날 때 비운 그림 → 다시 받음
        dst.set(bx + cur.dx[i] * s, by + cur.dy[i] * s, bx + (cur.dx[i] + b.width) * s, by + (cur.dy[i] + b.height) * s)
        cv.drawBitmap(b, null, dst, paint)
        if (shownNow) postInvalidateDelayed((1000f / cur.s.fps * cur.step).toLong().coerceIn(16, 250))
    }
}

/** 칸을 폭에 맞춰 나란히 놓는 격자(폴드 접힘·펼침에서 칸 수가 저절로 맞음). 칸 폭 minDp 이상, 사이 gapDp */
class Grid(c: Context, private val minDp: Int = 96, private val gapDp: Int = 10) : ViewGroup(c) {
    private val min = Ui.dp(c, minDp)
    private val gap = Ui.dp(c, gapDp)
    var cols = 1
        private set

    override fun onMeasure(ws: Int, hs: Int) {
        val w = MeasureSpec.getSize(ws)
        cols = ((w + gap) / (min + gap)).coerceAtLeast(2)
        val cw = (w - gap * (cols - 1)) / cols
        var y = 0
        var i = 0
        while (i < childCount) {
            var rh = 0
            for (j in i until minOf(i + cols, childCount)) {
                val ch = getChildAt(j)
                ch.measure(MeasureSpec.makeMeasureSpec(cw, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(0, MeasureSpec.UNSPECIFIED))
                rh = maxOf(rh, ch.measuredHeight)
            }
            y += rh + if (i + cols < childCount) gap else 0
            i += cols
        }
        setMeasuredDimension(w, y)
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val cw = (width - gap * (cols - 1)) / cols
        var y = 0
        var i = 0
        while (i < childCount) {
            var rh = 0
            for (j in i until minOf(i + cols, childCount)) rh = maxOf(rh, getChildAt(j).measuredHeight)
            for (j in i until minOf(i + cols, childCount)) {
                val x = (j - i) * (cw + gap)
                getChildAt(j).layout(x, y, x + cw, y + getChildAt(j).measuredHeight)
            }
            y += rh + gap
            i += cols
        }
    }
}
