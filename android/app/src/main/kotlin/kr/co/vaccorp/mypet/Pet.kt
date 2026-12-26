package kr.co.vaccorp.mypet

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.RectF
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import android.view.Gravity
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowManager
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.random.Random

/** 펫 한 마리를 그리는 뷰(창 하나에 뷰 하나). 웹뷰 없이 캔버스에 풀어 둔 칸 그림을 바로 그림 */
@SuppressLint("ViewConstructor")
class PetView(c: Context, private val pet: Pet) : View(c) {
    var frames: Frames? = null
    var idx = 0
    var ox = 0f
    var oy = 0f
    var flip = false
    var tiltDeg = 0f
    /** 두 손가락 크기 미리 보기: 배율 · 기준점(발 가운데, 창 안 점) · 숫자 글과 그 위 끝(창 안 y) */
    var zoom = 1f
    var pvx = 0f
    var pvy = 0f
    var label: String? = null
    var labelTop = 0f
    /** 머리 옆에 떠오르는 감정 기호(Emote — 뷰 점으로 이미 셈함). 비면 안 그림 */
    var emotes: List<Emote.Mark> = emptyList()
    private val art = EmoteArt()
    /** 다시 그려 달라고 했는데 아직 안 그린 때(uptime ms, 0 = 없음) — 창이 그리기를 멈췄는지 봄(PetService 지킴이) */
    var askedAt = 0L

    /** 다시 그리기를 부탁함 */
    fun ask(now: Long) {
        if (askedAt == 0L) askedAt = now
        invalidate()
    }

    private val labelPaint by lazy {
        Paint(Paint.ANTI_ALIAS_FLAG).apply { textSize = Ui.dp(context, 14).toFloat(); color = context.getColor(R.color.ink); textAlign = Paint.Align.CENTER; isFakeBoldText = true }
    }
    private val labelBg by lazy { Paint(Paint.ANTI_ALIAS_FLAG).apply { color = context.getColor(R.color.bg) } }
    private val labelLine by lazy { Paint(Paint.ANTI_ALIAS_FLAG).apply { color = context.getColor(R.color.line); style = Paint.Style.STROKE; strokeWidth = 1f } }
    private val labelBox = RectF()

    override fun onDraw(cv: Canvas) {
        askedAt = 0L
        val f = frames ?: return
        val b = f.bmps.getOrNull(idx) ?: return
        if (b.isRecycled) return
        val rot = abs(tiltDeg) > 0.5f
        val z = zoom != 1f
        if (flip || rot || z) {
            cv.save()
            if (z) cv.scale(zoom, zoom, pvx, pvy)
            if (rot) cv.rotate(tiltDeg, ox + f.fw / 2f, oy + f.fh / 2f)
            if (flip) cv.scale(-1f, 1f, ox + f.fw / 2f, 0f)
            cv.drawBitmap(b, ox + f.dx[idx], oy + f.dy[idx], null)
            cv.restore()
        } else cv.drawBitmap(b, ox + f.dx[idx], oy + f.dy[idx], null)
        if (emotes.isNotEmpty()) art.draw(cv, emotes)
        val t = label ?: return
        val w = labelPaint.measureText(t) + Ui.dp(context, 20)
        val h = Ui.dp(context, LABEL_DP).toFloat()
        labelBox.set(pvx - w / 2f, labelTop, pvx + w / 2f, labelTop + h)
        cv.drawRoundRect(labelBox, h / 2f, h / 2f, labelBg)
        labelBox.inset(0.5f, 0.5f)
        cv.drawRoundRect(labelBox, h / 2f, h / 2f, labelLine)
        cv.drawText(t, pvx, labelBox.centerY() - (labelPaint.descent() + labelPaint.ascent()) / 2f, labelPaint)
    }

    companion object {
        /** 크기 숫자 글 높이(dp) */
        const val LABEL_DP = 28
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean = pet.touch(e)
}

/** 화면 위 펫 한 마리: 설정·그림 묶음·움직임·창 */
class Pet(private val svc: PetService, var conf: PetConf, val pack: Pack, val body: Int) {
    val brain = Brain(
        Random.Default,
        strict = { pack.strict(it) },
        secs = { pack.motions[it]?.secs ?: 1f },
        loops = { pack.motions[it]?.loop ?: true },
        solo = { pack.motions.keys.filter { Motions.extraWhen(it) == "solo" }.randomOrNull() },
    )
    val view = PetView(svc.windowContext, this)
    /** 머리 옆 감정 기호(기분이 바뀔 때 한 번 · 잠은 되풀이) */
    private val emo = Emote.State()
    /** 폰의 '애니메이션 없음' 설정이면 기호가 안 떠오르고 제자리에서 나타났다 사라짐 */
    private var reduced = false
    private fun reducedMotion() = try { Settings.Global.getFloat(svc.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f } catch (e: Exception) { false }
    /** 창 크기: 모든 동작이 들어가는 상자. fl = 창 안에서 발이 닿는 줄 */
    private val bw: Int
    private val bh: Int
    private val fl: Int
    /** 몸 반 너비(걷는 끝 자리) */
    val half: Float = body * 0.35f
    val lp: WindowManager.LayoutParams
    var cur: Frames? = null
        private set
    private var art = ""
    private var artAt = 0L
    var last = 0L
    var shown = false
    /** 시험·진단: 새로 그린 칸 수(화면을 켠 뒤 칸이 넘어가는지 숫자로 봄) */
    var drawn = 0L
        private set
    /** 지금 그리는 그림 이름 */
    fun artNow() = art
    /** 그린 그림의 발 줄(화면 y) — 시험이 바닥과 견줌 */
    fun footY(): Int { val f = view.frames ?: return lp.y + fl; return (lp.y + view.oy + f.fh * (1 - f.m.foot)).roundToInt() }
    /** 창 가장자리 여유·손가락으로 누를 최소 크기 */
    private val pad = Ui.dp(svc, 2)
    private val minTouch = Ui.dp(svc, 40)

    init {
        var w = 1f; var above = 1f; var below = 0f
        for (m in pack.motions.values) {
            val dh = body * m.k
            w = max(w, m.w * dh / m.h)
            above = max(above, dh * (1 - m.foot))
            below = max(below, dh * m.foot)
        }
        bw = w.roundToInt() + 2
        fl = above.roundToInt() + 1
        bh = fl + below.roundToInt() + 1
        lp = WindowManager.LayoutParams(
            bw, bh,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            // WATCH_OUTSIDE_TOUCH: 펫 밖(홈 화면 아이콘 등)을 누르면 알림만 받음(자리는 0,0 — 다른 앱 것이라). 앱이 열릴 수 있어
            // 그때부터 홈 화면인지 촘촘히 봄(PetService.outside) — 손가락은 아래 런처로 그대로 감
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS or
                WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or WindowManager.LayoutParams.FLAG_WATCH_OUTSIDE_TOUCH,
            // 하드웨어 가속을 켜지 않음: 작은 그림 한 장 옮겨 그리기라 GL 문맥(창마다 그래픽 메모리)이 더 듦
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            fitInsetsTypes = 0
            layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            title = "pet-${conf.id}"
            windowAnimations = 0
        }
    }

    /** 말풍선 자리: 그림 가운데 x · 그림 위 끝 y(화면 점) */
    fun centerX() = lp.x + lp.width / 2
    fun headY() = lp.y + pad

    /**
     * 지금 동작의 칸들이 실제로 그려지는 상자(칸 안 자리, 뒤집기 따름).
     * 창을 이 상자에만 맞춰, 펫 몸 밖의 투명한 곳은 손가락이 아래 앱(홈 화면 아이콘 등)으로 지나가게 함.
     * 안드로이드는 다른 앱(런처)의 아이콘 자리를 알려 주지 않아, 아이콘을 보고 비켜 가지는 못함.
     */
    private var boxOf: Frames? = null
    private var boxFlip = false
    private var boxDeg = 0f
    private var ux0 = 0; private var uy0 = 0; private var ux1 = 1; private var uy1 = 1
    private var bx0 = 0; private var by0 = 0; private var bx1 = 1; private var by1 = 1

    private fun fitBox(f: Frames, flip: Boolean, deg: Float) {
        val sameBase = f === boxOf && flip == boxFlip
        if (sameBase && abs(deg - boxDeg) <= 0.5f) return
        if (!sameBase) {
            boxOf = f; boxFlip = flip
            var x0 = Int.MAX_VALUE; var y0 = Int.MAX_VALUE; var x1 = Int.MIN_VALUE; var y1 = Int.MIN_VALUE
            for (i in f.bmps.indices) {
                val b = f.bmps[i]
                if (b.isRecycled) continue
                val l = if (flip) f.fw - f.dx[i] - b.width else f.dx[i]
                x0 = min(x0, l); x1 = max(x1, l + b.width)
                y0 = min(y0, f.dy[i]); y1 = max(y1, f.dy[i] + b.height)
            }
            if (x0 >= x1 || y0 >= y1) { x0 = 0; y0 = 0; x1 = f.fw; y1 = f.fh }
            ux0 = x0; uy0 = y0; ux1 = x1; uy1 = y1
        }
        boxDeg = deg
        var x0 = ux0; var y0 = uy0; var x1 = ux1; var y1 = uy1
        if (abs(deg) > 0.5f) {
            val cx = f.fw / 2f; val cy = f.fh / 2f
            val r = Math.toRadians(deg.toDouble())
            val cs = cos(r).toFloat(); val sn = sin(r).toFloat()
            var rx0 = Float.POSITIVE_INFINITY; var ry0 = Float.POSITIVE_INFINITY
            var rx1 = Float.NEGATIVE_INFINITY; var ry1 = Float.NEGATIVE_INFINITY
            for (px in intArrayOf(ux0, ux1)) for (py in intArrayOf(uy0, uy1)) {
                val dx = px - cx; val dy = py - cy
                val nx = cx + dx * cs - dy * sn
                val ny = cy + dx * sn + dy * cs
                rx0 = min(rx0, nx); rx1 = max(rx1, nx)
                ry0 = min(ry0, ny); ry1 = max(ry1, ny)
            }
            x0 = floor(rx0).toInt(); y0 = floor(ry0).toInt()
            x1 = ceil(rx1).toInt(); y1 = ceil(ry1).toInt()
            val gw = (minTouch - (x1 - x0)).coerceAtLeast(0); x0 -= gw / 2; x1 += gw - gw / 2
            val gh = (minTouch - (y1 - y0)).coerceAtLeast(0); y0 -= gh / 2; y1 += gh - gh / 2
        } else {
            // 작은 펫도 손가락으로 집히게 최소 크기만큼 넓힘(가운데 기준)
            val gw = (minTouch - (x1 - x0)).coerceAtLeast(0); x0 -= gw / 2; x1 += gw - gw / 2
            val gh = (minTouch - (y1 - y0)).coerceAtLeast(0); y0 -= gh; // 위로만(발 줄은 그대로)
        }
        bx0 = x0 - pad; by0 = y0 - pad; bx1 = x1 + pad; by1 = y1 + pad
    }

    /** 한 걸음 나아가고 그림·창 자리를 맞춤 → 다음에 깨울 때까지(ms) */
    fun step(now: Long, room: Room, gx: Float = 0f, gy: Float = 1f, tiltOn: Boolean = false, sensitivity: Float = 1f): Long {
        val dt = if (last == 0L) 0f else (now - last) / 1000f
        last = now
        // 끄는 중·두 손가락으로 크기 바꾸는 중엔 제자리
        if (brain.act != Act.DRAG && pinchTo == 0) brain.step(dt, room, half, body.toFloat(), gx, gy, tiltOn, sensitivity)
        render(now, room)
        val f = cur ?: return 100
        val own = (1000f / f.m.fps * f.step).toLong().coerceIn(33L, 500L)
        return when {
            brain.act == Act.FALL || brain.act == Act.SOAR || brain.tiltAnimating -> 33L
            else -> emo.gapMs(now)?.let { min(it, own) } ?: own
        }
    }

    fun render(now: Long, room: Room) {
        val a = pack.art(brain.motion())
        if (a != art) { art = a; artAt = now }
        val got = Sprites.get(pack, a, body, now) { svc.kick() }
        if (got != null) cur = got
        else if (cur == null) cur = Sprites.get(pack, "idle", body, now) { svc.kick() }
        val f = cur ?: return
        val i = f.index(now - artAt)
        // 끄는 중엔 손가락 자리 그대로(벽 쪽 그림·뒤집기만) — 벽에 붙이는 건 놓은 뒤
        val wall = if (brain.act != Act.DRAG && f.art == a && (a == "climb" || a == "cling" || brain.act == Act.CLING || brain.act == Act.CLIMB)) brain.wall else 0
        // 가는 쪽으로 뒤집기: 묶음이 이 그림을 앞모습(front)으로 적었으면 안 뒤집음(펫 스킬 날기가 옆모습이 되며 생긴 규칙)
        val flip = if (brain.act == Act.DRAG && brain.wall != 0) brain.wall < 0 else if (wall != 0) wall < 0 else Motions.flips(brain.face, f.art, pack.motions[f.art]?.view.orEmpty())
        val x: Int
        val left: Float
        when {
            wall > 0 -> { x = room.w.roundToInt() - bw; left = (bw - f.fw).toFloat() }
            wall < 0 -> { x = room.left.roundToInt(); left = 0f }
            else -> { x = (brain.x - bw / 2f).roundToInt(); left = brain.x - f.fw / 2f - x }
        }
        val y = (brain.y - fl).roundToInt()
        val top = fl - f.fh * (1 - f.m.foot)
        // 칸의 왼쪽 위(화면 점) → 그림이 실제로 그려지는 상자만 창으로
        val fx = x + left
        val fy = y + top
        val deg = if (abs(brain.tiltDeg) > 0.5f) brain.tiltDeg else 0f
        fitBox(f, flip, deg)
        // 머리 옆 감정 기호: 기분(논리 동작)이 바뀌면 띄우고, 떠 있는 동안은 창 상자를 머리 위·옆으로 넓힘(상자 밖은 안 그려지니)
        val dirE = if (flip) -1 else 1
        val fs = Emote.size(body.toFloat(), Ui.dp(svc, 14).toFloat(), Ui.dp(svc, 24).toFloat())
        if (pinchTo == 0 && emo.update(brain.motion(), now) && emo.kindNow() != null) reduced = reducedMotion()
        val emoOn = pinchTo == 0 && emo.active(now)
        val hx = f.fw / 2f + dirE * (body * 0.3f + fs * 0.4f)
        val ht = uy0 - fs * 0.6f
        var qx0 = bx0; var qy0 = by0; var qx1 = bx1; var qy1 = by1
        if (emoOn) {
            qx0 = min(qx0, floor(hx - Emote.reach(fs)).toInt() - pad); qx1 = max(qx1, ceil(hx + Emote.reach(fs)).toInt() + pad)
            qy0 = min(qy0, floor(ht - Emote.headroom(fs)).toInt() - pad); qy1 = max(qy1, ceil(ht + fs * 2f).toInt() + pad)
        }
        val rawWx = floor(fx).toInt() + qx0
        val rawWy = floor(fy).toInt() + qy0
        val ww = qx1 - qx0
        val wh = qy1 - qy0
        if (pinchTo > 0) { renderPinch(now, f, i, flip, deg, fx, fy, rawWx, rawWy, ww, wh); return }
        val ox = fx - rawWx
        val oy = fy - rawWy
        val marks = if (emoOn) emo.draw(now, ox + hx, oy + ht, dirE, fs, reduced) else emptyList()
        val wx = if (deg != 0f) rawWx.coerceIn(room.left.toInt(), (room.w.toInt() - ww).coerceAtLeast(room.left.toInt())) else rawWx
        val wy = if (deg != 0f) {
            val minWy = room.top.toInt()
            if (abs(deg) > 35f) rawWy.coerceIn(minWy, (room.floor.toInt() - wh).coerceAtLeast(minWy))
            else rawWy.coerceAtLeast(minWy)
        } else rawWy
        if (view.zoom != 1f || view.label != null) { view.zoom = 1f; view.label = null; view.frames = null }
        val emoChanged = marks.isNotEmpty() || view.emotes.isNotEmpty()
        if (emoChanged || f !== view.frames || i != view.idx || flip != view.flip || ox != view.ox || oy != view.oy || abs(deg - view.tiltDeg) > 0.25f) {
            view.frames = f; view.idx = i; view.flip = flip; view.ox = ox; view.oy = oy; view.tiltDeg = deg; view.emotes = marks
            view.ask(now)
            drawn++
        }
        place(wx, wy, ww, wh)
    }

    private fun place(wx: Int, wy: Int, ww: Int, wh: Int) {
        if (wx != lp.x || wy != lp.y || ww != lp.width || wh != lp.height) {
            lp.x = wx; lp.y = wy; lp.width = ww; lp.height = wh
            if (shown) svc.move(this)
        }
    }

    /**
     * 두 손가락으로 크기를 바꾸는 동안: 지금 그림을 발 가운데 기준으로 (고른 크기 ÷ 지금 크기)배 키우거나 줄여 보이고,
     * 머리 위에 숫자(예: 120%)를 띄움. 창은 그만큼 넓힘. 손을 떼면 그 크기로 저장하고 펫 창을 새로 만듦
     */
    private fun renderPinch(now: Long, f: Frames, i: Int, flip: Boolean, deg: Float, fx: Float, fy: Float, bx: Int, by: Int, bw0: Int, bh0: Int) {
        val k = pinchTo / PetConf.clampSize(conf.size).toFloat()
        val px = fx + f.fw / 2f
        val py = fy + f.fh * (1 - f.m.foot)
        val l = px + (bx - px) * k
        val r = px + (bx + bw0 - px) * k
        val t = py + (by - py) * k
        val b = py + (by + bh0 - py) * k
        val lh = Ui.dp(svc, PetView.LABEL_DP)
        val lw = Ui.dp(svc, 72)
        val gap = Ui.dp(svc, 4)
        val top = t - lh - gap
        val wx = floor(min(l, px - lw / 2f)).toInt()
        val wy = floor(top).toInt()
        val ww = ceil(max(r, px + lw / 2f)).toInt() - wx
        val wh = ceil(b).toInt() - wy
        view.frames = f; view.idx = i; view.flip = flip; view.tiltDeg = deg; view.emotes = emptyList()
        view.ox = fx - wx; view.oy = fy - wy
        view.zoom = k; view.pvx = px - wx; view.pvy = py - wy
        view.label = "${pinchTo}%"; view.labelTop = top - wy
        view.ask(now)
        drawn++
        place(wx, wy, ww, wh)
    }

    /** 그리기를 부탁한 뒤 아직 못 그린 시간(ms) — 창이 그리기를 멈춘 것을 지킴이가 봄 */
    fun drawWaitMs(now: Long): Long = view.askedAt.let { if (it == 0L) 0L else now - it }

    // ---- 손가락: 끌기 · 누름 · 길게 누름

    private var offX = 0f
    private var offY = 0f
    private var downX = 0f
    private var downY = 0f
    private var dragging = false
    private var longDone = false
    /** 놓는 순간 손가락 빠르기(던지기) — 창이 손가락을 따라 움직이니 화면 점(raw)으로 잼 */
    private var vt: VelocityTracker? = null
    private val maxFling = ViewConfiguration.get(svc).scaledMaximumFlingVelocity.toFloat()
    /** 두 손가락 크기: 시작 크기(%) · 지금 고른 크기(%, 0 = 안 하는 중) · 시작 손가락 사이 */
    private var pinchFrom = 0
    var pinchTo = 0
        private set
    /**
     * 시작 사이 — 두 번째 손가락이 닿은 이벤트가 아니라 그 뒤 첫 움직임에서 잼(0 = 아직).
     * 닿은 이벤트의 두 번째 손가락 자리가 어긋나는 기기가 있음: API 33 에뮬레이터에서 실제 200px 인데 1994px 로 와서
     * 벌려도 가장 작은 50% 로 줄었음(CI 49008929895 · 로컬 API 33). 첫 움직임은 한 화면 칸 안이라 사람 손으로는 차이가 없음
     */
    private var pinchD0 = 0f
    private val slop = ViewConfiguration.get(svc).scaledTouchSlop
    private val longPress = Runnable { if (!dragging && !rubbing) { longDone = true; svc.menu(this) } }
    /** 문지르기(누른 채 펫 위를 좌우로 몇 번) — 끌기와 가름 */
    private val rub = Rub()
    private var rubbing = false
    /** 손가락이 펫을 누르고 있음(DOWN 뒤 UP·CANCEL 전) */
    private var pressing = false
    /** 이번 손가락은 끝난 것으로 침 — 다음 누름(DOWN) 전까지 오는 손가락 이벤트는 버림 */
    private var dropped = false

    /**
     * 손 뗌을 못 받는 때(화면 꺼짐·펫 창 치움·화면 크기 바뀜): 놓은 것으로 침 → 떨어지거나 벽에 매달림.
     * 끄는 중에 화면이 꺼지면 시스템이 펫 창에 손 뗌(UP·CANCEL)을 보내지 않아, 펫이 '들린 그림'으로
     * 공중·벽 가장자리에 굳어 다시 만질 때까지 안 움직이던 것
     */
    fun letGo(room: Room): Boolean {
        if (!pressing && !dragging && brain.act != Act.DRAG && pinchTo == 0) return false
        view.removeCallbacks(longPress)
        pressing = false
        dropped = true
        pinchTo = 0
        vt?.recycle(); vt = null
        if (dragging || brain.act == Act.DRAG) {
            dragging = false
            brain.release(room, half, body.toFloat())
        }
        return true
    }

    private fun track(e: MotionEvent) {
        val t = vt ?: return
        val m = MotionEvent.obtain(e)
        m.offsetLocation(e.rawX - e.x, e.rawY - e.y)
        t.addMovement(m)
        m.recycle()
    }

    /** 두 손가락 사이(창 안 좌표 — 창이 옮겨져도 두 손가락이 같이 밀려 사이는 그대로) */
    private fun spread(e: MotionEvent) = hypot(e.getX(0) - e.getX(1), e.getY(0) - e.getY(1))
    /** 지금 손가락 사이(기록용) */
    private var pinchD1 = 0f

    fun touch(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_OUTSIDE) { svc.outside(); return false }
        if (e.actionMasked == MotionEvent.ACTION_DOWN) dropped = false else if (dropped) return true
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                // 펫이 보이고 눌렸으면 화면은 켜져 있음 → 멈춰 있었으면 바로 다시 돎(잠금 상태 값을 믿지 않음)
                svc.wake("손가락")
                pressing = true
                downX = e.rawX; downY = e.rawY
                offX = e.rawX - brain.x; offY = e.rawY - brain.y
                dragging = false; longDone = false; rubbing = false
                rub.start(e.rawX)
                vt?.recycle(); vt = VelocityTracker.obtain(); track(e)
                view.postDelayed(longPress, ViewConfiguration.getLongPressTimeout().toLong())
            }
            // 두 번째 손가락: 펫 창은 손가락을 나누지 않아(FLAG_SPLIT_TOUCH 없음) 펫 밖에 닿아도 이 창으로 옴 → 벌리고 오므려 크기
            MotionEvent.ACTION_POINTER_DOWN -> {
                Log.d(PetService.TAG, "두 번째 손가락(${e.pointerCount}개, 길게 누름 ${longDone}, 끄는 중 $dragging)")
                if (e.pointerCount == 2 && !longDone && pinchTo == 0) startPinch(e)
            }
            MotionEvent.ACTION_MOVE -> {
                if (pinchTo > 0) { if (e.pointerCount >= 2) movePinch(e); return true }
                track(e)
                if (!dragging && !longDone) {
                    val dx = e.rawX - downX
                    val dy = e.rawY - downY
                    // 손가락이 움직이기 시작하면 길게 누르기(메뉴)는 접음
                    if (hypot(dx, dy) > slop) view.removeCallbacks(longPress)
                    // 문지르기: 좌우로 왔다 갔다(세 번 꺾음) → 좋아함·부끄럼(그 자리에서, 끌지 않음)
                    if (rub.move(e.rawX, slop / 2f)) { rubbing = true; svc.rubbed(this) }
                    // 끌기: 위아래로 움직이거나 옆으로 몸 반 넘게 한쪽으로 — 문지르는 작은 좌우 움직임은 끌기가 아님
                    if (Rub.drags(dx, dy, slop.toFloat(), body * 0.6f, rubbing)) {
                        dragging = true
                        view.removeCallbacks(longPress)
                        brain.grab()
                    }
                }
                if (dragging) {
                    brain.dragTo(e.rawX - offX, e.rawY - offY, svc.room, half, body.toFloat())
                    render(SystemClock.uptimeMillis(), svc.room)
                }
            }
            // 크기 바꾸던 손가락 하나를 뗌 → 그 크기로 정하고 남은 손가락은 버림(다시 누를 때까지)
            MotionEvent.ACTION_POINTER_UP -> if (pinchTo > 0) { endPinch(); dropped = true }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                pressing = false
                view.removeCallbacks(longPress)
                if (pinchTo > 0) endPinch()
                else if (dragging) {
                    dragging = false
                    var tvx = 0f
                    var tvy = 0f
                    if (e.actionMasked == MotionEvent.ACTION_UP) vt?.let { track(e); it.computeCurrentVelocity(1000, maxFling); tvx = it.xVelocity; tvy = it.yVelocity }
                    brain.release(svc.room, half, body.toFloat(), tvx, tvy)
                    if (brain.thrown) Log.i(PetService.TAG, "던짐 ${tvx.roundToInt()},${tvy.roundToInt()}px/초")
                    svc.kick()
                } else if (!longDone && !rubbing && e.actionMasked == MotionEvent.ACTION_UP && hypot(e.rawX - downX, e.rawY - downY) <= slop * 2) svc.tap(this)
                vt?.recycle(); vt = null
            }
        }
        return true
    }

    private fun startPinch(e: MotionEvent) {
        view.removeCallbacks(longPress)
        pinchD0 = 0f
        pinchD1 = 0f
        pinchFrom = PetConf.clampSize(conf.size)
        pinchTo = pinchFrom
        // 공중(떨어짐·벽)이면 그 자리에 잡아 둠 — 땅 위면 제자리에서 그대로(step 을 건너뜀)
        if (!dragging && !brain.onGround) brain.grab()
        render(SystemClock.uptimeMillis(), svc.room)
    }

    private fun movePinch(e: MotionEvent) {
        pinchD1 = spread(e)
        if (pinchD0 <= 0f) { pinchD0 = pinchD1.coerceAtLeast(1f); return }
        val want = PetConf.clampSize(((pinchFrom * pinchD1 / pinchD0) / PINCH_STEP).roundToInt() * PINCH_STEP)
        if (want != pinchTo) { pinchTo = want; render(SystemClock.uptimeMillis(), svc.room) }
    }

    private fun endPinch() {
        val to = pinchTo
        Log.d(PetService.TAG, "두 손가락 사이 ${pinchD0.roundToInt()} → ${pinchD1.roundToInt()}px")
        pinchTo = 0
        pressing = false
        vt?.recycle(); vt = null
        if (dragging || brain.act == Act.DRAG) { dragging = false; brain.release(svc.room, half, body.toFloat()) }
        render(SystemClock.uptimeMillis(), svc.room)
        if (to != pinchFrom) svc.pinchSize(this, to) else svc.kick()
    }

    companion object {
        /** 두 손가락 크기는 5% 씩 */
        const val PINCH_STEP = 5
    }
}
