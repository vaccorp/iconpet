package kr.co.vaccorp.mypet

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.RectF
import android.view.MotionEvent
import android.view.View
import kotlin.math.hypot
import kotlin.math.roundToInt

/**
 * 다닐 자리 맞추기(0.4.1):
 * 그 화면 갈래(접은 화면·펼친 화면)의 실제 모양대로 홈 배경을 보이고, 그 위에 펫이 다닐 네모 — 모서리를 끌면 크기, 안을 끌면 자리.
 * 네모 밖을 누르거나 끌면 아무것도 바뀌지 않음(화면 넘기기로 감). 손을 떼도 저장하지 않고 고친 값만 들고 있다가 [저장](save)에서만 씀
 * (0.4.1 은 네모 밖을 끌면 새 네모를 그리고 손을 떼는 순간 저장해, 화면을 내리려고 미리 보기를 쓸기만 해도 자리가 바뀌었음).
 * 펫은 쉬는 모습으로 다닐 자리 바닥에 서 있게 그려 펫이 다닐 곳을 같이 보임. 사진 자리(자르기)는 여기서 바꾸지 않음.
 */
@SuppressLint("ViewConstructor")
class WallEditView(c: Context, kind0: String) : View(c) {
    var kind: String = kind0
        private set
    private var photo: Bitmap? = null
    private var pw = 0
    private var ph = 0
    private var crop = Crop()
    private var pets: List<Bitmap> = emptyList()
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.DITHER_FLAG)
    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = 1f; color = c.getColor(R.color.line2) }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = c.getColor(R.color.fill) }
    private val dim = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x66000000 }
    private val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = Ui.dp(c, 2).toFloat(); color = c.getColor(R.color.accent) }
    private val knob = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = c.getColor(R.color.accent) }
    private val knobRim = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = Ui.dp(c, 2).toFloat(); color = 0xFFFFFFFF.toInt() }
    /** 다닐 자리(null = 기본) · 끄는 중인 네모(미리 보기 점) · 무엇을 끄는지 */
    private var area: Area? = null
    private val drag = RectF()
    private var grip = NONE
    private var ax = 0f
    private var ay = 0f
    private var moved = false
    private val box = RectF()
    private val clip = Path()
    private val src = Rect()
    private val dst = RectF()
    /** 고쳤지만 아직 저장 안 한 자리: 갈래 → 자리(null = 기본). [저장] 전엔 홈 배경이 그대로 */
    private val edits = HashMap<String, Area?>()
    /** 자리를 고쳤을 때(저장 전) — [저장]·[처음 자리로] 단추를 켜고 끔 */
    var onChange: (() -> Unit)? = null

    /** 사진·펫을 다시 읽음(사진을 바꾼 뒤) — 고친 자리는 그대로 */
    fun load(petPacks: List<Pack>) {
        val (w, h) = WallPhoto.size(context)
        pw = w; ph = h
        photo = WallPhoto.preview(context, 1400, 1400)
        crop = WallPhoto.crop(context, kind)
        area = areaOf(kind)
        pets = petPacks.take(4).mapNotNull { Ui.thumb(it, Ui.dp(context, 64)) }
        contentDescription = tr("펫이 다닐 자리. 네모 모서리를 끌면 크기가, 안을 끌면 자리가 바뀌어요. 저장을 눌러야 홈 화면이 바뀌어요", "Pet roaming area. Drag a corner to resize, or drag inside to move. Tap Save to change the home screen")
        requestLayout()
        invalidate()
    }

    private fun areaOf(k: String): Area? = if (k in edits) edits[k] else WallPhoto.area(context, k)

    /** 지금 갈래의 자리(고친 값 먼저) — null 이면 기본 */
    fun current(): Area? = area

    /** 저장 안 한 고침이 있는지 */
    fun dirty(): Boolean = edits.any { (k, a) -> a != WallPhoto.area(context, k) }

    fun switchTo(k: String) {
        kind = k
        crop = WallPhoto.crop(context, k)
        area = areaOf(k)
        requestLayout()
        invalidate()
    }

    /** 기본 자리로(저장 전 — [저장]을 눌러야 바뀜) */
    fun reset() {
        area = null
        edits[kind] = null
        invalidate()
        onChange?.invoke()
    }

    /** 고친 자리를 모두 씀. 바뀐 게 있으면 true */
    fun save(): Boolean {
        var any = false
        for ((k, a) in edits) if (a != WallPhoto.area(context, k)) { WallPhoto.setArea(context, k, a); any = true }
        edits.clear()
        return any
    }

    override fun onMeasure(wSpec: Int, hSpec: Int) {
        val (sw, sh) = WallPhoto.seen(context, kind)
        val maxW = MeasureSpec.getSize(wSpec)
        // 그 화면 모양 그대로 — 높이는 화면 높이의 52% 까지(아래 [저장]·사진 줄이 스크롤 없이 보이게), 넘으면 너비를 줄임
        val capH = (resources.displayMetrics.heightPixels * 0.52f).roundToInt()
        var w = maxW
        var h = (w * sh / sw.toFloat()).roundToInt()
        if (h > capH) { h = capH; w = (h * sw / sh.toFloat()).roundToInt() }
        setMeasuredDimension(maxW, h)
        box.set(((maxW - w) / 2f).roundToInt().toFloat(), 0f, ((maxW - w) / 2f).roundToInt() + w.toFloat(), h.toFloat())
    }

    override fun onDraw(cv: Canvas) {
        val rad = Ui.dp(context, 16).toFloat()
        clip.reset()
        clip.addRoundRect(box, rad, rad, Path.Direction.CW)
        cv.save()
        cv.clipPath(clip)
        val b = photo
        val (sw, sh) = WallPhoto.seen(context, kind)
        if (b != null && pw > 0 && ph > 0) {
            val s = CropMath.src(pw, ph, sw, sh, crop)
            val k = b.width / pw.toFloat()
            src.set((s[0] * k).roundToInt(), (s[1] * k).roundToInt(), (s[2] * k).roundToInt(), (s[3] * k).roundToInt())
            cv.drawBitmap(b, src, box, paint)
        } else cv.drawRect(box, fill)
        // 펫: 화면 비율대로 줄여 다닐 자리 바닥에 고르게 세움(배경 엔진과 같은 셈 — AreaMath.room)
        val k = box.width() / sw
        val r = if (grip != NONE) RectF(drag).apply { sort() } else roomRect()
        // 자리 밖은 어둡게 · 네모 2dp 테두리 · 네 모서리 손잡이
        cv.drawRect(box.left, box.top, box.right, r.top, dim)
        cv.drawRect(box.left, r.bottom, box.right, box.bottom, dim)
        cv.drawRect(box.left, r.top, r.left, r.bottom, dim)
        cv.drawRect(r.right, r.top, box.right, r.bottom, dim)
        val body = Ui.dp(context, PetService.BODY_DP) * k
        pets.forEachIndexed { i, p ->
            val hh = body
            val ww = p.width * hh / p.height.coerceAtLeast(1)
            val cx = r.left + r.width() * (i + 1) / (pets.size + 1f)
            dst.set(cx - ww / 2f, r.bottom - hh, cx + ww / 2f, r.bottom)
            cv.drawBitmap(p, null, dst, paint)
        }
        cv.drawRect(r, edge)
        val kr = Ui.dp(context, 7).toFloat()
        for ((x, y) in listOf(r.left to r.top, r.right to r.top, r.left to r.bottom, r.right to r.bottom)) {
            // 화면 끝에 닿은 모서리도 손잡이가 다 보이게(틀 안쪽으로 반지름만큼)
            val kx = x.coerceIn(box.left + kr + 2f, box.right - kr - 2f)
            val ky = y.coerceIn(box.top + kr + 2f, box.bottom - kr - 2f)
            cv.drawCircle(kx, ky, kr, knob)
            cv.drawCircle(kx, ky, kr, knobRim)
        }
        cv.restore()
        // 1px 테두리 하나(반 점 안쪽)
        dst.set(box); dst.inset(0.5f, 0.5f)
        cv.drawRoundRect(dst, rad, rad, line)
    }

    /** 다닐 자리(미리 보기 점) — 배경 엔진과 같은 셈(덧대기는 배경이 본 값) */
    private fun roomRect(): RectF {
        val (sw, sh) = WallPhoto.seen(context, kind)
        val ins = WallPhoto.seenIns(context, kind)
        val d = resources.displayMetrics.density
        val rm = AreaMath.room(area, sw, sh, ins[0], ins[1], ins[2], ins[3], d, PetService.BODY_DP * d)
        val k = box.width() / sw
        return RectF(box.left + rm.left * k, box.top + rm.top * k, box.left + rm.w * k, box.top + rm.floor * k)
    }

    /**
     * 네모 끌기: 모서리(0 왼위·1 오른위·2 왼아래·3 오른아래) · 안(옮기기). 그 밖은 받지 않음(false — 화면 넘기기로 감).
     * 손을 떼면 고친 값으로만 들고 있음(저장은 [저장]). 시스템이 끌기를 가져가면(CANCEL) 끌던 것은 버림
     */
    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val x = e.x.coerceIn(box.left, box.right)
        val y = e.y.coerceIn(box.top, box.bottom)
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                drag.set(roomRect())
                grip = AreaMath.grip(drag.left, drag.top, drag.right, drag.bottom, e.x, e.y, Ui.dp(context, 28).toFloat())
                if (grip == NONE) return false
                parent?.requestDisallowInterceptTouchEvent(true)
                ax = x; ay = y
                moved = false
                invalidate()
            }
            MotionEvent.ACTION_MOVE -> {
                if (grip == NONE) return false
                if (!moved && hypot(x - ax, y - ay) < Ui.dp(context, 4)) return true
                moved = true
                when (grip) {
                    0 -> { drag.left = x; drag.top = y }
                    1 -> { drag.right = x; drag.top = y }
                    2 -> { drag.left = x; drag.bottom = y }
                    3 -> { drag.right = x; drag.bottom = y }
                    MOVE -> {
                        val dx = (x - ax).coerceIn(box.left - drag.left, box.right - drag.right)
                        val dy = (y - ay).coerceIn(box.top - drag.top, box.bottom - drag.bottom)
                        drag.offset(dx, dy)
                        ax += dx; ay += dy
                    }
                }
                invalidate()
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                parent?.requestDisallowInterceptTouchEvent(false)
                val was = grip
                grip = NONE
                if (e.actionMasked == MotionEvent.ACTION_UP && moved && was != NONE) {
                    val (sw, sh) = WallPhoto.seen(context, kind)
                    val k = sw / box.width().coerceAtLeast(1f)
                    area = AreaMath.toArea((drag.left - box.left) * k, (drag.top - box.top) * k, (drag.right - box.left) * k, (drag.bottom - box.top) * k, sw, sh)
                    edits[kind] = area
                    onChange?.invoke()
                }
                invalidate()
            }
        }
        return true
    }

    companion object {
        private const val NONE = AreaMath.GRIP_NONE
        private const val MOVE = AreaMath.GRIP_MOVE
    }
}
