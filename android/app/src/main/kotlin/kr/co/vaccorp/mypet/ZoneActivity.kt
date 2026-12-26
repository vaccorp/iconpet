package kr.co.vaccorp.mypet

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import android.widget.FrameLayout
import android.widget.LinearLayout
import kotlin.math.abs
import kotlin.math.hypot

/**
 * 펫이 다닐 구역 고르기: 바탕화면 위에
 * 지금 구역을 밝은 네모로 보임. 칸 다섯(아래·위·왼쪽·오른쪽·직접)을 누르거나 화면 그림의 위·아래·왼쪽·오른쪽을 누르면 그 띠,
 * 네모의 귀·안을 끌면 직접(크기·자리). 직접 값은 쓸 수 있는 화면(상태 줄·내비게이션 줄 안쪽)에 대한 비율(폴드를 접고 펴도 같은 자리).
 * 설정 화면·펫 길게 누르기·상시 알림 [구역]에서 엶.
 */
class ZoneActivity : Activity() {
    private lateinit var edit: ZoneEdit
    private lateinit var bar: LinearLayout
    private lateinit var chips: LinearLayout
    private lateinit var hint: android.widget.TextView

    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        window.setDecorFitsSystemWindows(false)
        val root = FrameLayout(this)
        val z = Store.zone(this)
        // 띠 두께는 서비스와 같게: 가장 큰 펫 몸 높이
        val body = Ui.dp(this, PetService.BODY_DP) * (Store.pets(this).maxOfOrNull { PetConf.clampSize(it.size) } ?: 100) / 100f
        edit = ZoneEdit(this, z, body, { placeBar() }) { paint() }
        root.addView(edit, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))

        val pad = Ui.dp(this, 16)
        bar = Ui.col(this).apply {
            setPadding(pad, pad, pad, pad)
            background = GradientDrawable().apply { cornerRadius = Ui.dp(this@ZoneActivity, 12).toFloat(); setColor(getColor(R.color.bg)); setStroke(1, getColor(R.color.line)) }
            addView(Ui.text(this@ZoneActivity, tr("펫이 다닐 구역", "Pet roaming zone"), 16f, bold = true))
            hint = Ui.text(this@ZoneActivity, "", 13f, R.color.sub)
            addView(hint, Ui.lp(top = Ui.dp(this@ZoneActivity, 4)))
            chips = Ui.row(this@ZoneActivity, 6)
            addView(chips, Ui.lp(top = Ui.dp(this@ZoneActivity, 12)))
            val r = Ui.row(this@ZoneActivity)
            r.addView(Ui.button(this@ZoneActivity, tr("취소", "Cancel")) { finish() }, Ui.lp(0, weight = 1f))
            r.addView(Ui.button(this@ZoneActivity, tr("저장", "Save"), main = true) { save() }, Ui.lp(0, weight = 1f))
            addView(r, Ui.lp(top = Ui.dp(this@ZoneActivity, 12)))
        }
        paint()
        root.addView(bar, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.WRAP_CONTENT))
        root.setOnApplyWindowInsetsListener { _, ins ->
            val b = ins.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            edit.usable(b.left, b.top, b.right, b.bottom)
            placeBar()
            ins
        }
        setContentView(root)
    }

    /** 알림 상자는 네모와 안 겹치는 쪽(위나 아래)에 */
    private fun placeBar() {
        val lp = bar.layoutParams as? FrameLayout.LayoutParams ?: return
        val m = Ui.dp(this, 16)
        val atBottom = edit.rectCenterY() < edit.height / 2f
        val ins = edit.insets
        lp.gravity = if (atBottom) Gravity.BOTTOM else Gravity.TOP
        lp.setMargins(m + ins[0], if (atBottom) 0 else m + ins[1], m + ins[2], if (atBottom) m + ins[3] else 0)
        bar.layoutParams = lp
    }

    /** 칸 다섯과 설명 글을 지금 고른 것에 맞춤 */
    private fun paint() {
        chips.removeAllViews()
        for ((k, label) in listOf(Zone.BOTTOM to tr("아래", "Bottom"), Zone.TOP to tr("위", "Top"), Zone.LEFT to tr("왼쪽", "Left"), Zone.RIGHT to tr("오른쪽", "Right"), Zone.CUSTOM to tr("직접", "Custom"))) {
            chips.addView(Ui.chip(this, label, edit.kind == k) { edit.pick(k) }, Ui.lp(0, weight = 1f))
        }
        hint.text = if (edit.kind == Zone.CUSTOM) tr("네 귀를 끌면 크기, 안을 끌면 자리가 바뀌어요.", "Drag the corners to resize, or drag inside to move.")
        else tr("화면의 위·아래·왼쪽·오른쪽을 눌러도 골라요. 네모를 끌면 직접 정해요.", "You can also tap top, bottom, left or right of the screen. Drag the box to set it yourself.")
    }

    private fun save() {
        Store.setZone(this, edit.zone())
        if (PetService.running) PetService.start(this, PetService.A_ZONE)
        finish()
    }

    override fun onResume() {
        super.onResume()
        PetService.screen(true)
    }

    override fun onPause() {
        super.onPause()
        PetService.screen(false)
    }
}

/**
 * 구역 그림: 바깥은 어둡게, 구역은 옅은 강조색 + 1px 선. 직접일 때만 네 귀 손잡이(누를 자리 48dp).
 * 아래·위·왼쪽·오른쪽은 서비스와 같은 띠(몸 높이 × TOP_BAND·SIDE_BAND)로 보임. 네모를 끌면 직접으로, 네모 밖을 누르면 그쪽 띠로.
 */
@SuppressLint("ViewConstructor")
class ZoneEdit(c: Context, start: Zone, private val body: Float, private val moved: () -> Unit, private val picked: () -> Unit) : View(c) {
    /** 지금 고른 구역 종류 */
    var kind = start.kind
        private set
    // 직접 네모(비율) — 다른 띠를 고른 동안에도 기억
    private var l = start.l
    private var t = start.t
    private var r = start.r
    private var b = start.b
    /** 쓸 수 있는 화면 안쪽 여백(왼·위·오른·아래) */
    val insets = intArrayOf(0, 0, 0, 0)
    private val dim = Paint().apply { color = 0x73000000 }
    private val fill = Paint().apply { color = (c.getColor(R.color.accent) and 0x00FFFFFF) or 0x33000000 }
    // 바탕화면이 어두워도 보이게 흰 1px 선(바깥은 어둡게 덮여 밝은 바탕화면에서도 갈림)
    private val line = Paint().apply { color = 0xFFFFFFFF.toInt(); style = Paint.Style.STROKE; strokeWidth = 1f }
    private val knob = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = c.getColor(R.color.bg) }
    private val knobLine = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = c.getColor(R.color.accent); style = Paint.Style.STROKE; strokeWidth = 1f }
    private val hit = Ui.dp(c, 24).toFloat()
    private val dot = Ui.dp(c, 8).toFloat()
    /** 가장 작은 크기(기본 크기 펫 몸 기준 — 서비스도 같은 값으로 늘림) */
    private val minW = Ui.dp(c, PetService.BODY_DP) * Zones.MIN_W
    private val minH = Ui.dp(c, PetService.BODY_DP) * Zones.MIN_H
    private var grab = 0 // 0 없음 · 1~4 귀(왼위·오른위·왼아래·오른아래) · 5 옮기기
    /** 누른 자리와 그때 네모 */
    private var downX = 0f
    private var downY = 0f
    private var l0 = 0f
    private var t0 = 0f
    private var r0 = 0f
    private var b0 = 0f

    init {
        isClickable = true
        contentDescription = tr("펫이 다닐 곳 네모", "Pet roaming box")
    }

    fun usable(left: Int, top: Int, right: Int, bottom: Int) {
        insets[0] = left; insets[1] = top; insets[2] = right; insets[3] = bottom
        invalidate()
    }

    private fun uw() = (width - insets[0] - insets[2]).toFloat().coerceAtLeast(1f)
    private fun uh() = (height - insets[1] - insets[3]).toFloat().coerceAtLeast(1f)
    /** 지금 구역 네모(화면 점) — 띠는 서비스의 Zones.room 과 같은 두께 */
    private fun box(): RectF {
        val x0 = insets[0].toFloat(); val y0 = insets[1].toFloat(); val x1 = x0 + uw(); val y1 = y0 + uh()
        return when (kind) {
            Zone.TOP -> RectF(x0, y0, x1, (y0 + body * Zones.TOP_BAND).coerceAtMost(y1))
            Zone.LEFT -> RectF(x0, y0, (x0 + body * Zones.SIDE_BAND).coerceAtMost(x1), y1)
            Zone.RIGHT -> RectF((x1 - body * Zones.SIDE_BAND).coerceAtLeast(x0), y0, x1, y1)
            Zone.CUSTOM -> RectF(x0 + l * uw(), y0 + t * uh(), x0 + r * uw(), y0 + b * uh())
            else -> RectF(x0, (y1 - body * Zones.TOP_BAND).coerceAtLeast(y0), x1, y1)
        }
    }

    fun rectCenterY() = box().centerY()

    /** 저장할 값: 직접이면 네모 비율, 아니면 종류만(직접 네모는 저장된 것 그대로) */
    fun zone() = Zone(kind, l, t, r, b)

    /** 칸을 누름 → 그 구역으로 */
    fun pick(k: String) {
        if (k == kind) return
        kind = k
        invalidate(); moved(); picked()
    }

    /** 띠를 끌기 시작 → 그 띠 자리 그대로 직접 네모로 바꿈(이어서 고치게) */
    private fun toCustom() {
        if (kind == Zone.CUSTOM) return
        val k = box()
        l = ((k.left - insets[0]) / uw()).coerceIn(0f, 1f); r = ((k.right - insets[0]) / uw()).coerceIn(0f, 1f)
        t = ((k.top - insets[1]) / uh()).coerceIn(0f, 1f); b = ((k.bottom - insets[1]) / uh()).coerceIn(0f, 1f)
        kind = Zone.CUSTOM
        picked()
    }

    /** 네모 밖을 누름 → 가장 가까운 변의 띠(Zones.sideAt) */
    private fun pickAt(x: Float, y: Float) = pick(Zones.sideAt((x - insets[0]) / uw(), (y - insets[1]) / uh()))

    override fun onSizeChanged(w: Int, h: Int, ow: Int, oh: Int) { moved() }

    override fun onDraw(cv: Canvas) {
        val k = box()
        cv.drawRect(0f, 0f, width.toFloat(), k.top, dim)
        cv.drawRect(0f, k.bottom, width.toFloat(), height.toFloat(), dim)
        cv.drawRect(0f, k.top, k.left, k.bottom, dim)
        cv.drawRect(k.right, k.top, width.toFloat(), k.bottom, dim)
        cv.drawRect(k, fill)
        cv.drawRect(k.left + 0.5f, k.top + 0.5f, k.right - 0.5f, k.bottom - 0.5f, line)
        if (kind != Zone.CUSTOM) return
        // 손잡이는 화면·내비게이션 줄에 잘리지 않게 안쪽으로(누를 자리는 귀 그대로)
        for ((x0, y0) in listOf(k.left to k.top, k.right to k.top, k.left to k.bottom, k.right to k.bottom)) {
            val x = x0.coerceIn(insets[0] + dot + 1f, width - insets[2] - dot - 1f)
            val y = y0.coerceIn(insets[1] + dot + 1f, height - insets[3] - dot - 1f)
            cv.drawCircle(x, y, dot, knob)
            cv.drawCircle(x, y, dot, knobLine)
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val k = box()
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                val corners = listOf(k.left to k.top, k.right to k.top, k.left to k.bottom, k.right to k.bottom)
                val near = corners.indices.minByOrNull { hypot(e.x - corners[it].first, e.y - corners[it].second) }!!
                grab = when {
                    hypot(e.x - corners[near].first, e.y - corners[near].second) <= hit * 1.5f -> near + 1
                    k.contains(e.x, e.y) -> 5
                    else -> 0
                }
                downX = e.x; downY = e.y
                started = false
            }
            MotionEvent.ACTION_MOVE -> if (grab != 0) drag(e)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                // 손 뗀 자리까지 넣음 — 마지막 움직임과 손 뗀 자리 사이가 빠져 귀가 손가락보다 덜 오던 것(CI 49008929895, 265px 끌었는데 225px)
                if (grab != 0 && e.actionMasked == MotionEvent.ACTION_UP) drag(e)
                val tap = e.actionMasked == MotionEvent.ACTION_UP && abs(e.x - downX) < hit && abs(e.y - downY) < hit
                if (tap && !started && !k.contains(e.x, e.y)) pickAt(e.x, e.y)
                if (grab == 0 && tap) performClick()
                grab = 0
            }
        }
        return true
    }

    /** 이번 누름에서 끌기를 시작했는지(띠 → 직접은 손가락이 조금 움직인 뒤에) */
    private var started = false

    /** 누른 자리에서 손가락이 간 만큼(조금씩 더하지 않음 — 끝에 막혀 잘린 만큼 어긋나지 않게) */
    private fun drag(e: MotionEvent) {
        if (!started) {
            if (abs(e.x - downX) < hit / 2 && abs(e.y - downY) < hit / 2) return
            started = true
            toCustom()
            l0 = l; t0 = t; r0 = r; b0 = b
        }
        val dx = (e.x - downX) / uw()
        val dy = (e.y - downY) / uh()
        val mw = (minW / uw()).coerceAtMost(1f)
        val mh = (minH / uh()).coerceAtMost(1f)
        when (grab) {
            5 -> {
                val w = r0 - l0; val h = b0 - t0
                l = (l0 + dx).coerceIn(0f, (1f - w).coerceAtLeast(0f)); r = l + w
                t = (t0 + dy).coerceIn(0f, (1f - h).coerceAtLeast(0f)); b = t + h
            }
            else -> {
                // 다른 화면 크기(세로↔가로·폴드)에서 저장한 좁은 네모도 범위가 뒤집히지 않게
                if (grab == 1 || grab == 3) l = (l0 + dx).coerceIn(0f, (r0 - mw).coerceAtLeast(0f)) else r = (r0 + dx).coerceIn((l0 + mw).coerceAtMost(1f), 1f)
                if (grab == 1 || grab == 2) t = (t0 + dy).coerceIn(0f, (b0 - mh).coerceAtLeast(0f)) else b = (b0 + dy).coerceIn((t0 + mh).coerceAtMost(1f), 1f)
            }
        }
        invalidate()
        moved()
    }

    override fun performClick(): Boolean { super.performClick(); return true }
}
