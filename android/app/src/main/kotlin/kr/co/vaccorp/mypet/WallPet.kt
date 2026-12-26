package kr.co.vaccorp.mypet

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.random.Random

/**
 * 홈 배경 위 펫 한 마리(0.4.0): 움직임(Brain) + 지금 그림. 창 없이 배경 캔버스에 바로 그림.
 * 덜덜거림 0: 칸 상자(fw×fh)를 정수 점에 놓고 칸마다 잘라 둔 자리(dx·dy)를 그대로 더함 —
 * 그림 크기·발끝 줄이 칸마다 같음(Sprites 가 칸 상자를 고정). 소수점 자리에 그리면 칸마다 반 점씩 흔들려 보였음
 */
class WallPet(var conf: PetConf, val pack: Pack, val body: Int, blocks: Blocks? = null) {
    val brain = Brain(
        Random.Default,
        strict = { pack.strict(it) },
        secs = { pack.motions[it]?.secs ?: 1f },
        loops = { pack.motions[it]?.loop ?: true },
        solo = { pack.motions.keys.filter { Motions.extraWhen(it) == "solo" }.randomOrNull() },
        attack = { pack.motions.keys.filter { Motions.extraWhen(it) == "attack" }.randomOrNull() },
    ).also { it.blocks = blocks }
    val half: Float = body * 0.35f
    /** 화면 크기를 받기 전에 세운 펫 — 크기를 알면 고르게 다시 세움 */
    var blind = false
    var cur: Frames? = null
        private set
    private var art = ""
    private var artAt = 0L
    private var last = 0L
    /** 지금 그린 그림 상자(화면 점) — 누름 확인(작은 펫은 손가락 크기만큼 넓힘) */
    val hit = RectF()
    /** 지금 동작 칸들을 모두 덮는 상자(화면 점) — 말풍선이 칸마다 오르내리지 않게 이것의 위 끝을 머리로 씀 */
    val span = RectF()
    /** 시험: 마지막으로 그린 그림 왼쪽 위·각도·칸 번호 */
    var drawnX = 0
        private set
    var drawnY = 0
        private set
    var drawnDeg = 0f
        private set
    var drawnIdx = 0
        private set
    /** 머리 위 감정 표시(누를 때 — TapMood) */
    var mark: String? = null
        private set
    private var markAt = 0L
    /** 머리 옆 감정 기호(Emote — 기분이 바뀔 때 · 잠은 되풀이). 누를 때 표시(mark)가 떠 있으면 겹치지 않게 그쪽이 먼저 */
    private val emo = Emote.State()
    private val emoArt = EmoteArt()
    private var emoDir = 1

    /** 한 걸음 → 다음에 깨울 때까지(ms). 움직이는 동안은 1초 30번(걸음이 끊겨 보이지 않게), 서 있으면 그 동작 빠르기 */
    fun step(now: Long, room: Room, gx: Float, gy: Float, tiltOn: Boolean, sense: Float, hold: Act?, ready: () -> Unit): Long {
        val dt = if (last == 0L) 0f else (now - last) / 1000f
        last = now
        brain.hold = hold
        if (brain.act != Act.DRAG) brain.step(dt, room, half, body.toFloat(), gx, gy, tiltOn, sense)
        pick(now, ready)
        val f = cur ?: return 100
        return when (brain.act) {
            Act.WALK, Act.FALL, Act.CLIMB, Act.DRAG, Act.SOAR -> 33L
            else -> if (brain.tiltAnimating) 33L else (1000f / f.m.fps * f.step).toLong().coerceIn(33L, 500L)
        }
    }

    /** 지금 동작 그림을 고름(없으면 뒤에서 풀고 그동안 쉬기 그림) — 다른 곳이 놓은(recycle) 그림은 버리고 다시 받음 */
    fun pick(now: Long, ready: () -> Unit) {
        emo.update(brain.motion(), now)
        val a = pack.art(brain.motion())
        if (a != art) { art = a; artAt = now }
        cur?.let { if (it.bmps.any { b -> b.isRecycled }) cur = null }
        val got = Sprites.get(pack, a, body, now, ready)
        if (got != null) cur = got
        else if (cur == null) cur = Sprites.get(pack, "idle", body, now, ready)
    }

    /** 이 펫이 지금 쓰는 그림 이름(시험) */
    fun artNow() = art

    fun draw(cv: Canvas, now: Long, room: Room, paint: Paint, minTouch: Int) {
        val f = cur ?: run { hit.setEmpty(); span.setEmpty(); return }
        val i = f.index(now - artAt)
        val b = f.bmps.getOrNull(i)
        if (b == null || b.isRecycled) { hit.setEmpty(); span.setEmpty(); return }
        val wall = if (brain.act != Act.DRAG && f.art == art && (art == "climb" || art == "cling" || brain.act == Act.CLING || brain.act == Act.CLIMB)) brain.wall else 0
        // 앞모습(front)으로 적힌 그림은 왼쪽으로 가도 안 뒤집음(Motions.flips)
        val flip = if (brain.act == Act.DRAG && brain.wall != 0) brain.wall < 0 else if (wall != 0) wall < 0 else Motions.flips(brain.face, f.art, pack.motions[f.art]?.view.orEmpty())
        emoDir = if (flip) -1 else 1
        // 칸 왼쪽 위(정수 점): 벽이면 벽에 붙이고(블록 옆면을 기어오르면 그 옆면 줄에), 아니면 발 가운데 = brain.x · 발 줄 = brain.y
        val wx = brain.wallX
        val left = when {
            wall != 0 && !wx.isNaN() -> if (wall > 0) wx.roundToInt() - f.fw else wx.roundToInt()
            wall > 0 -> room.w.roundToInt() - f.fw
            wall < 0 -> room.left.roundToInt()
            else -> (brain.x - f.fw / 2f).roundToInt()
        }
        val top = (brain.y - f.fh * (1 - f.m.foot)).roundToInt()
        val bx = left + (if (flip) f.fw - f.dx[i] - b.width else f.dx[i])
        val by = top + f.dy[i]
        val deg = if (abs(brain.tiltDeg) > 0.5f) brain.tiltDeg else 0f
        if (flip || deg != 0f) {
            cv.save()
            if (deg != 0f) cv.rotate(deg, left + f.fw / 2f, top + f.fh / 2f)
            if (flip) cv.scale(-1f, 1f, left + f.fw / 2f, 0f)
            cv.drawBitmap(b, (left + f.dx[i]).toFloat(), by.toFloat(), paint)
            cv.restore()
        } else cv.drawBitmap(b, bx.toFloat(), by.toFloat(), paint)
        // 떨림 재기용: 칸 상자 자리(발끝 기준 — 잘라 둔 그림 자리는 칸마다 달라 떨림이 아님)
        drawnX = left; drawnY = top; drawnDeg = deg; drawnIdx = i
        hit.set(bx.toFloat(), by.toFloat(), (bx + b.width).toFloat(), (by + b.height).toFloat())
        // 작은 펫도 손가락으로 누르기 쉽게(가운데 기준, 발 줄은 그대로). 기울어 있으면 사방으로
        val gw = (minTouch - hit.width()).coerceAtLeast(0f)
        val gh = (minTouch - hit.height()).coerceAtLeast(0f)
        hit.set(hit.left - gw / 2f, hit.top - gh, hit.right + gw / 2f, hit.bottom)
        if (deg != 0f) hit.inset(-f.fw * 0.15f, -f.fh * 0.15f)
        spanOf(f, flip, left, top)
    }

    /** 감정 기호가 떠 있으면 다음에 그릴 때까지의 위(ms), 없으면 null */
    fun emoteGap(now: Long): Long? = emo.gapMs(now)

    /** 머리 옆 위에 감정 기호(하트·Zzz·눈물·!·💢·음표). 크기는 펫 크기를 따름 */
    fun drawEmote(cv: Canvas, now: Long, minPx: Float, maxPx: Float, reduced: Boolean) {
        if (mark != null || span.isEmpty || !emo.active(now)) return
        val fs = Emote.size(body.toFloat(), minPx, maxPx)
        val marks = emo.draw(now, span.centerX() + emoDir * (body * 0.3f + fs * 0.4f), span.top - fs * 0.6f, emoDir, fs, reduced)
        if (marks.isNotEmpty()) emoArt.draw(cv, marks)
    }

    fun showMark(m: String, now: Long) { mark = m; markAt = now }

    /** 감정 표시가 남은 ms(0 = 없음) — 남아 있으면 떠오르게 자주 그림 */
    fun markLeft(now: Long): Long = if (mark == null) 0L else (TapMood.MARK_MS - (now - markAt)).coerceAtLeast(0L)

    /** 감정 표시: 머리 오른쪽 위에서 톡 커지며 나와 조금 떠오르다 사라짐(화면 밖으로 안 나감) */
    fun drawMark(cv: Canvas, now: Long, tp: Paint, sw: Int) {
        val m = mark ?: return
        val t = (now - markAt) / TapMood.MARK_MS.toFloat()
        if (t >= 1f) { mark = null; return }
        if (span.isEmpty) return
        val size = body * 0.32f
        tp.textSize = size
        tp.alpha = ((if (t < 0.1f) t / 0.1f else if (t > 0.7f) (1f - t) / 0.3f else 1f) * 255).roundToInt().coerceIn(0, 255)
        val pop = if (t < 0.15f) 0.6f + 0.4f * t / 0.15f else 1f
        val x = (span.right - span.width() * 0.15f).coerceIn(size * 0.6f, sw - size * 0.6f)
        val y = (span.top - body * 0.02f - t * body * 0.18f).coerceAtLeast(size)
        cv.save()
        cv.scale(pop, pop, x, y)
        cv.drawText(m, x, y, tp)
        cv.restore()
        tp.alpha = 255
    }

    private var spanFor: Frames? = null
    private var spanFlip = false
    private var sx0 = 0; private var sy0 = 0; private var sx1 = 0; private var sy1 = 0

    /** 이 동작 칸 모두를 덮는 상자(칸 상자 안 자리, 한 번 셈) → 화면 점 */
    private fun spanOf(f: Frames, flip: Boolean, left: Int, top: Int) {
        if (f !== spanFor || flip != spanFlip) {
            spanFor = f; spanFlip = flip
            var x0 = Int.MAX_VALUE; var y0 = Int.MAX_VALUE; var x1 = Int.MIN_VALUE; var y1 = Int.MIN_VALUE
            for (k in f.bmps.indices) {
                val b = f.bmps[k]
                if (b.isRecycled) continue
                val l = if (flip) f.fw - f.dx[k] - b.width else f.dx[k]
                x0 = minOf(x0, l); x1 = maxOf(x1, l + b.width)
                y0 = minOf(y0, f.dy[k]); y1 = maxOf(y1, f.dy[k] + b.height)
            }
            if (x0 >= x1 || y0 >= y1) { x0 = 0; y0 = 0; x1 = f.fw; y1 = f.fh }
            sx0 = x0; sy0 = y0; sx1 = x1; sy1 = y1
        }
        span.set((left + sx0).toFloat(), (top + sy0).toFloat(), (left + sx1).toFloat(), (top + sy1).toFloat())
    }
}

/**
 * 말풍선 자리 — 안드로이드 부품 없음(단위 시험 WallTest).
 * 펫 머리 위 가운데, 화면 밖으로 안 나감. 위에 자리가 없으면 발 아래로 뒤집음. 꼬리는 펫 머리 쪽(말풍선 모서리 안)
 */
object BubbleSpot {
    /** 돌려줌: [왼쪽, 위, 꼬리 x, 아래로 뒤집었으면 1 아니면 0] */
    fun place(
        headX: Float, headTop: Float, footY: Float,
        bw: Float, bh: Float,
        screenW: Float, top: Float, bottom: Float,
        edge: Float, gap: Float, tail: Float, radius: Float, tailHalf: Float,
    ): FloatArray {
        val maxL = (screenW - edge - bw).coerceAtLeast(edge)
        val l = (headX - bw / 2f).coerceIn(edge, maxL)
        var t = headTop - gap - tail - bh
        var below = 0f
        if (t < top + edge) {
            val under = footY + gap + tail
            if (under + bh <= bottom - edge) { t = under; below = 1f } else t = top + edge
        }
        val lo = l + radius + tailHalf
        val hi = (l + bw - radius - tailHalf).coerceAtLeast(lo)
        return floatArrayOf(l, t, headX.coerceIn(lo, hi), below)
    }
}

/**
 * 배경 캔버스에 그리는 말풍선 — 펫 말풍선(PetService)과 같은 토큰: panel 바탕 · 1px line2 · 15sp ink · 둥근 14dp.
 * 위젯(small)은 칸 그림 안에 같이 그림(13sp·작은 여백) — k = 그림 배율(위젯 그림이 칸보다 작게 그려질 때)
 */
class WallBubble(private val c: Context, private val k: Float = 1f, small: Boolean = false) {
    var text: String? = null
        private set
    var petId: String? = null
        private set
    private var until = 0L
    private var layout: StaticLayout? = null
    val box = RectF()
    private val inner = RectF()
    private val tp = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = (if (small) 13f else 15f) * c.resources.displayMetrics.scaledDensity * k
        color = c.getColor(R.color.ink)
        if (small) isFakeBoldText = true
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = c.getColor(R.color.panel); style = Paint.Style.FILL }
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = c.getColor(R.color.line2); style = Paint.Style.STROKE; strokeWidth = 1f }
    private val path = Path()
    private val outline = Path()
    private fun dp(v: Number) = (v.toFloat() * c.resources.displayMetrics.density * k).roundToInt().toFloat()
    private val padH = dp(if (small) 8 else 12)
    private val padV = dp(if (small) 4 else 8)
    private val radius = dp(if (small) 10 else 14)
    private val tail = dp(if (small) 5 else 6)
    private val edge = dp(if (small) 3 else 8)

    fun show(id: String, s: String, now: Long, ms: Long, screenW: Int) {
        text = s; petId = id; until = now + ms
        val maxW = (minOf(dp(240), screenW - edge * 2) - padH * 2).toInt().coerceAtLeast(dp(24).toInt())
        layout = StaticLayout.Builder.obtain(s, 0, s.length, tp, maxW)
            .setAlignment(Layout.Alignment.ALIGN_NORMAL).setMaxLines(2).setEllipsize(TextUtils.TruncateAt.END)
            .setIncludePad(false).build()
    }

    fun clear() { text = null; petId = null; layout = null; box.setEmpty() }

    /** 남은 시간(ms), 없으면 0 */
    fun left(now: Long) = if (text == null) 0L else (until - now).coerceAtLeast(0L)

    fun draw(cv: Canvas, p: WallPet?, now: Long, screenW: Int, top: Float, bottom: Float) {
        val l = layout
        if (l == null || p == null || p.span.isEmpty || now >= until) { clear(); return }
        drawAt(cv, p.span.centerX(), p.span.top, p.span.bottom, screenW.toFloat(), top, bottom)
    }

    /** 머리(headX, headTop)·발(footY) 위에 그림 — 위·아래 자리가 없으면 BubbleSpot 이 고름 */
    fun drawAt(cv: Canvas, headX: Float, headTop: Float, footY: Float, screenW: Float, top: Float, bottom: Float) {
        val l = layout ?: return
        var lw = 0f
        for (k in 0 until l.lineCount) lw = maxOf(lw, l.getLineWidth(k))
        val bw = lw + padH * 2
        val bh = l.height + padV * 2
        val tailHalf = tail
        val spot = BubbleSpot.place(headX, headTop, footY, bw, bh, screenW, top, bottom, edge, dp(2), tail, radius, tailHalf)
        // 정수 점에(글이 칸마다 번지지 않게)
        val bl = spot[0].roundToInt().toFloat(); val bt = spot[1].roundToInt().toFloat()
        val tx = spot[2].roundToInt().toFloat()
        val below = spot[3] > 0.5f
        box.set(bl, bt, bl + bw, bt + bh)
        // 반 점 안쪽에 그려 1px 선이 두 점으로 번지지 않게(둥근 상자와 꼬리를 합친 바깥선 하나)
        inner.set(box); inner.inset(0.5f, 0.5f)
        outline.reset()
        outline.addRoundRect(inner, radius, radius, Path.Direction.CW)
        path.reset()
        if (below) { path.moveTo(tx - tailHalf, inner.top + 1f); path.lineTo(tx, inner.top - tail); path.lineTo(tx + tailHalf, inner.top + 1f) }
        else { path.moveTo(tx - tailHalf, inner.bottom - 1f); path.lineTo(tx, inner.bottom + tail); path.lineTo(tx + tailHalf, inner.bottom - 1f) }
        path.close()
        outline.op(path, Path.Op.UNION)
        cv.drawPath(outline, fill)
        cv.drawPath(outline, line)
        cv.save()
        cv.translate(bl + padH, bt + padV)
        l.draw(cv)
        cv.restore()
    }
}

/**
 * 배경 그리기 박자 재기(시험 dump "fs", 0.4.1) — 안드로이드 부품 없음(단위 시험).
 * 장면 사이 간격(평균·최대·늦음 = 바란 간격보다 한 화면 박자(17ms) 넘게 늦음) · 그리기 시간 · 첫 펫 그림 칸이 바뀐 수(초당 장수)·건너뛴 칸
 */
class FrameStats {
    private var start = 0L
    private var lastAt = 0L
    private var asked = 0L
    var n = 0
        private set
    private var gapSum = 0L
    var gapMax = 0L
        private set
    var late = 0
        private set
    private var drawSum = 0.0
    var drawMax = 0.0
        private set
    var changes = 0
        private set
    var skips = 0
        private set
    private var lastArt = ""
    private var lastIdx = -1

    fun reset(now: Long) {
        start = now; lastAt = 0L; asked = 0L; n = 0; gapSum = 0L; gapMax = 0L; late = 0
        drawSum = 0.0; drawMax = 0.0; changes = 0; skips = 0; lastArt = ""; lastIdx = -1
    }

    /** 한 장면을 그림: now(ms) · 그리는 데 든 ms · 다음 장면까지 바란 ms · 첫 펫 그림 이름·칸·칸 수 */
    fun frame(now: Long, drawMs: Double, wait: Long, art: String, idx: Int, frames: Int) {
        if (start == 0L) start = now
        if (lastAt != 0L) {
            val gap = now - lastAt
            gapSum += gap
            if (gap > gapMax) gapMax = gap
            if (asked > 0 && gap > asked + 17) late++
        }
        lastAt = now
        asked = wait
        n++
        drawSum += drawMs
        if (drawMs > drawMax) drawMax = drawMs
        if (art == lastArt && idx != lastIdx && lastIdx >= 0) {
            changes++
            val d = if (frames > 0) ((idx - lastIdx) % frames + frames) % frames else 1
            if (d > 1) skips++
        } else if (art != lastArt) changes++
        lastArt = art; lastIdx = idx
    }

    /** 장면 사이 평균(ms) */
    fun gapAvg(): Double = if (n > 1) gapSum.toDouble() / (n - 1) else 0.0
    fun drawAvg(): Double = if (n > 0) drawSum / n else 0.0
    /** 초당 그린 장면 · 초당 그림 칸 바뀜 */
    fun fps(now: Long): Double = if (now > start && n > 1) (n - 1) * 1000.0 / (now - start) else 0.0
    fun artFps(now: Long): Double = if (now > start) changes * 1000.0 / (now - start) else 0.0

    fun line(now: Long): String = "장면 %d · 간격 평균 %.1fms 최대 %dms · 늦음 %d · 그리기 평균 %.2fms 최대 %.1fms · 초당 %.1f장면 · 그림 초당 %.1f칸 · 건너뜀 %d"
        .format(n, gapAvg(), gapMax, late, drawAvg(), drawMax, fps(now), artFps(now), skips)
}

/**
 * 누를 때 감정 표현(0.4.1) — 안드로이드 부품 없음(단위 시험).
 * 누를 때마다 다음 감정: 그 펫 묶음의 감정 동작·정지 그림(없으면 규격 표의 비슷한 동작 — Motions.FALLBACK)을 돌아가며 보이고
 * 머리 위에 작은 표시를 잠깐 띄움. 연달아 많이 누르면 귀찮아함(화남 표시·말·조금 비켜 감).
 * 두 번 누르기·길게 누르기는 안 씀(삼성 홈이 먼저 가져감: 빈 곳 두 번 = 화면 끄기, 길게 = 홈 편집)
 */
object TapMood {
    data class Mood(val motion: String, val mark: String)

    /** 돌아가는 차례 — 동작 이름(규격 표) · 머리 위 표시 */
    val ORDER = listOf(
        Mood("hello", "🎵"), Mood("love", "❤️"), Mood("surprised", "❗"), Mood("look", "❓"),
        Mood("cheer", "✨"), Mood("shy", "💦"), Mood("think", "💭"), Mood("sad", "💧"),
    )
    val ANNOYED = Mood("angry", "💢")
    val SAY_ANNOYED: List<String> get() = if (I18n.ko) listOf("그만 눌러요~", "귀찮아요!", "히잉, 저리 갈래요") else listOf("Stop tapping~", "You're annoying!", "Hmph, I'm leaving")

    /** 이 사이 안에 또 누르면 '연달아'(ms) · 연달아 이만큼 누르면 귀찮아함 */
    const val RUN_GAP_MS = 2_500L
    const val ANNOY_AT = 5
    /** 표시가 떠 있는 시간(ms) */
    const val MARK_MS = 1_300L

    /** next = 다음 감정 차례 · at = 마지막 누름 · run = 연달아 누른 수 */
    data class State(val next: Int = 0, val at: Long = 0L, val run: Int = 0)
    data class Out(val mood: Mood, val annoyed: Boolean, val state: State)

    fun tap(now: Long, s: State): Out {
        val run = if (s.at > 0L && now - s.at in 0 until RUN_GAP_MS) s.run + 1 else 1
        if (run >= ANNOY_AT) return Out(ANNOYED, true, State(s.next, now, 0))
        val m = ORDER[s.next.mod(ORDER.size)]
        return Out(m, false, State((s.next + 1).mod(ORDER.size), now, run))
    }
}
