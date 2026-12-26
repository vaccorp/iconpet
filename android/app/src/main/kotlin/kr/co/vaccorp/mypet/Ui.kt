package kr.co.vaccorp.mypet

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapRegionDecoder
import android.graphics.Canvas
import android.graphics.ColorFilter
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.LayerDrawable
import android.graphics.drawable.RippleDrawable
import android.graphics.drawable.StateListDrawable
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.Switch
import android.widget.TextView
import kotlin.math.roundToInt

/** 통합 디자인 시스템 조각(AndroidX 없이 코드로) — 데스크톱(pet.html·app.html)과 같은 토큰·아이콘·서피스 규칙 */
object Ui {
    enum class Icon {
        CLOSE, BACK, CHEVRON, PLUS, MINUS, SEARCH, CHECK,
        APP, EYE, EYE_OFF, SPARKLES, CALENDAR, TRASH, ALARM, BELL, LINK, POWER, CLOCK, ZONE
    }

    fun dp(c: Context, v: Number) = (v.toFloat() * c.resources.displayMetrics.density).roundToInt()
    fun col(c: Context, id: Int) = c.getColor(id)

    /** 24×24 기준 오픈소스 Lucide 선 아이콘(오프라인·외부 의존성 0) */
    fun icon(c: Context, kind: Icon, color: Int = R.color.ink2, sizeDp: Int = 18): Drawable = object : Drawable() {
        private val px = dp(c, sizeDp)
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = c.resources.displayMetrics.density * 1.85f
            strokeCap = Paint.Cap.ROUND
            strokeJoin = Paint.Join.ROUND
            this.color = col(c, color)
        }

        override fun getIntrinsicWidth() = px
        override fun getIntrinsicHeight() = px
        override fun setAlpha(a: Int) { paint.alpha = a }
        override fun setColorFilter(cf: ColorFilter?) { paint.colorFilter = cf }
        @Deprecated("Deprecated in Java")
        override fun getOpacity() = PixelFormat.TRANSLUCENT

        override fun draw(cv: Canvas) {
            val b = bounds
            if (b.isEmpty) return
            val s = minOf(b.width(), b.height()) / 24f
            cv.save()
            cv.translate(b.left + (b.width() - 24f * s) / 2f, b.top + (b.height() - 24f * s) / 2f)
            paint.strokeWidth = 1.85f * s
            val p = Path()
            when (kind) {
                Icon.CLOSE -> { p.moveTo(6f * s, 6f * s); p.lineTo(18f * s, 18f * s); p.moveTo(18f * s, 6f * s); p.lineTo(6f * s, 18f * s) }
                Icon.BACK -> { p.moveTo(15f * s, 18f * s); p.lineTo(9f * s, 12f * s); p.lineTo(15f * s, 6f * s) }
                Icon.CHEVRON -> { p.moveTo(9f * s, 6f * s); p.lineTo(15f * s, 12f * s); p.lineTo(9f * s, 18f * s) }
                Icon.PLUS -> { p.moveTo(12f * s, 5f * s); p.lineTo(12f * s, 19f * s); p.moveTo(5f * s, 12f * s); p.lineTo(19f * s, 12f * s) }
                Icon.MINUS -> { p.moveTo(5f * s, 12f * s); p.lineTo(19f * s, 12f * s) }
                Icon.CHECK -> { p.moveTo(5f * s, 12.5f * s); p.lineTo(9.5f * s, 17f * s); p.lineTo(19f * s, 7.5f * s) }
                Icon.SEARCH -> {
                    cv.drawCircle(11f * s, 11f * s, 6.5f * s, paint)
                    p.moveTo(16f * s, 16f * s); p.lineTo(20.5f * s, 20.5f * s)
                }
                Icon.APP -> {
                    cv.drawRoundRect(RectF(4f * s, 4f * s, 10.5f * s, 10.5f * s), 2f * s, 2f * s, paint)
                    cv.drawRoundRect(RectF(13.5f * s, 4f * s, 20f * s, 10.5f * s), 2f * s, 2f * s, paint)
                    cv.drawRoundRect(RectF(4f * s, 13.5f * s, 10.5f * s, 20f * s), 2f * s, 2f * s, paint)
                    cv.drawRoundRect(RectF(13.5f * s, 13.5f * s, 20f * s, 20f * s), 2f * s, 2f * s, paint)
                }
                Icon.EYE -> {
                    p.moveTo(2.5f * s, 12f * s)
                    p.quadTo(12f * s, 4.5f * s, 21.5f * s, 12f * s)
                    p.quadTo(12f * s, 19.5f * s, 2.5f * s, 12f * s)
                    cv.drawCircle(12f * s, 12f * s, 2.8f * s, paint)
                }
                Icon.EYE_OFF -> {
                    p.moveTo(3f * s, 3f * s); p.lineTo(21f * s, 21f * s)
                    p.moveTo(6.2f * s, 7.8f * s); p.quadTo(3.5f * s, 9.8f * s, 2.5f * s, 12f * s)
                    p.quadTo(7f * s, 18.5f * s, 15.3f * s, 17.2f * s)
                    p.moveTo(10.5f * s, 6.2f * s); p.quadTo(16.8f * s, 5.5f * s, 21.5f * s, 12f * s)
                }
                Icon.SPARKLES -> {
                    p.moveTo(12f * s, 3.5f * s); p.lineTo(13.8f * s, 8.8f * s); p.lineTo(19f * s, 10.5f * s)
                    p.lineTo(13.8f * s, 12.2f * s); p.lineTo(12f * s, 17.5f * s); p.lineTo(10.2f * s, 12.2f * s)
                    p.lineTo(5f * s, 10.5f * s); p.lineTo(10.2f * s, 8.8f * s); p.close()
                }
                Icon.CALENDAR -> {
                    cv.drawRoundRect(RectF(4f * s, 5.5f * s, 20f * s, 20f * s), 2.5f * s, 2.5f * s, paint)
                    p.moveTo(8f * s, 3.5f * s); p.lineTo(8f * s, 7f * s)
                    p.moveTo(16f * s, 3.5f * s); p.lineTo(16f * s, 7f * s)
                    p.moveTo(4f * s, 10f * s); p.lineTo(20f * s, 10f * s)
                }
                Icon.TRASH -> {
                    p.moveTo(4.5f * s, 7f * s); p.lineTo(19.5f * s, 7f * s)
                    p.moveTo(9f * s, 7f * s); p.lineTo(9f * s, 4.5f * s); p.lineTo(15f * s, 4.5f * s); p.lineTo(15f * s, 7f * s)
                    p.moveTo(6.5f * s, 7f * s); p.lineTo(7.5f * s, 19.5f * s); p.lineTo(16.5f * s, 19.5f * s); p.lineTo(17.5f * s, 7f * s)
                    p.moveTo(10.2f * s, 11f * s); p.lineTo(10.2f * s, 16f * s)
                    p.moveTo(13.8f * s, 11f * s); p.lineTo(13.8f * s, 16f * s)
                }
                Icon.ALARM -> {
                    cv.drawCircle(12f * s, 13f * s, 7.5f * s, paint)
                    p.moveTo(12f * s, 9f * s); p.lineTo(12f * s, 13f * s); p.lineTo(14.8f * s, 14.8f * s)
                    p.moveTo(5f * s, 4.5f * s); p.lineTo(2.8f * s, 6.8f * s)
                    p.moveTo(19f * s, 4.5f * s); p.lineTo(21.2f * s, 6.8f * s)
                }
                Icon.BELL -> {
                    p.moveTo(6f * s, 10f * s); p.quadTo(6f * s, 4.5f * s, 12f * s, 4.5f * s)
                    p.quadTo(18f * s, 4.5f * s, 18f * s, 10f * s)
                    p.lineTo(19.5f * s, 16.5f * s); p.lineTo(4.5f * s, 16.5f * s); p.close()
                    p.moveTo(10f * s, 19.5f * s); p.quadTo(12f * s, 21f * s, 14f * s, 19.5f * s)
                }
                Icon.LINK -> {
                    p.moveTo(14f * s, 4.5f * s); p.lineTo(19.5f * s, 4.5f * s); p.lineTo(19.5f * s, 10f * s)
                    p.moveTo(19.5f * s, 4.5f * s); p.lineTo(10.5f * s, 13.5f * s)
                    p.moveTo(18f * s, 14f * s); p.lineTo(18f * s, 19.5f * s); p.lineTo(4.5f * s, 19.5f * s)
                    p.lineTo(4.5f * s, 6f * s); p.lineTo(10f * s, 6f * s)
                }
                Icon.POWER -> {
                    p.moveTo(12f * s, 3.5f * s); p.lineTo(12f * s, 11.5f * s)
                    cv.drawArc(RectF(5f * s, 5.5f * s, 19f * s, 19.5f * s), -55f, 290f, false, paint)
                }
                // Lucide clock: 원 + 바늘(12시 → 4시 쪽) — [30분 숨기기]
                Icon.CLOCK -> {
                    cv.drawCircle(12f * s, 12f * s, 8.5f * s, paint)
                    p.moveTo(12f * s, 7.5f * s); p.lineTo(12f * s, 12f * s); p.lineTo(15f * s, 13.8f * s)
                }
                // Lucide scan: 네 모서리 꺾쇠 — [다닐 구역](화면 안 테두리)
                Icon.ZONE -> {
                    p.moveTo(4f * s, 8.5f * s); p.lineTo(4f * s, 4f * s); p.lineTo(8.5f * s, 4f * s)
                    p.moveTo(15.5f * s, 4f * s); p.lineTo(20f * s, 4f * s); p.lineTo(20f * s, 8.5f * s)
                    p.moveTo(20f * s, 15.5f * s); p.lineTo(20f * s, 20f * s); p.lineTo(15.5f * s, 20f * s)
                    p.moveTo(8.5f * s, 20f * s); p.lineTo(4f * s, 20f * s); p.lineTo(4f * s, 15.5f * s)
                }
            }
            if (!p.isEmpty) cv.drawPath(p, paint)
            cv.restore()
        }
    }

    fun iconView(c: Context, kind: Icon, color: Int = R.color.ink2, sizeDp: Int = 18) = ImageView(c).apply {
        setImageDrawable(icon(c, kind, color, sizeDp))
        scaleType = ImageView.ScaleType.CENTER
    }

    fun text(c: Context, s: CharSequence, sp: Float = 15f, color: Int = R.color.ink, bold: Boolean = false) = TextView(c).apply {
        text = s
        textSize = sp
        setTextColor(col(c, color))
        if (bold) typeface = Typeface.DEFAULT_BOLD
        setLineSpacing(0f, 1.18f)
    }

    /**
     * 한국어 글이 낱말 가운데("누/르면")에서 끊기지 않게 구절 단위로 줄바꿈(안드로이드 13+).
     * 구절 줄바꿈은 글 언어가 한국어·일본어일 때만 먹음 — 폰 언어가 영어여도 되게 글 언어를 한국어로 박음
     */
    fun <T : TextView> phrase(t: T): T = t.apply {
        textLocale = java.util.Locale.KOREAN
        lineBreakWordStyle = android.graphics.text.LineBreakConfig.LINE_BREAK_WORD_STYLE_PHRASE
    }

    /** 단추: main = 강조색 채움, danger = 위험(빨강), 아니면 panel + 1px line2 테두리. 누를 자리 46~48dp */
    fun button(
        c: Context,
        s: String,
        main: Boolean = false,
        danger: Boolean = false,
        leading: Icon? = null,
        on: () -> Unit,
    ) = Button(c, null, 0, 0).apply {
        text = s
        textSize = 14f
        typeface = Typeface.DEFAULT_BOLD
        isAllCaps = false
        stateListAnimator = null
        minHeight = dp(c, 46); minimumHeight = dp(c, 46)
        gravity = Gravity.CENTER
        setPadding(dp(c, 16), 0, dp(c, 16), 0)
        val txtColor = when {
            main -> R.color.accentInk
            danger -> R.color.bad
            else -> R.color.ink
        }
        setTextColor(col(c, txtColor))
        if (leading != null) {
            setCompoundDrawablesWithIntrinsicBounds(icon(c, leading, txtColor, 16), null, null, null)
            compoundDrawablePadding = dp(c, 6)
        }
        val shape = GradientDrawable().apply {
            cornerRadius = dp(c, 11).toFloat()
            when {
                main -> setColor(col(c, R.color.accent))
                danger -> { setColor(col(c, R.color.badSoft)); setStroke(1, col(c, R.color.bad)) }
                else -> { setColor(col(c, R.color.panel)); setStroke(1, col(c, R.color.line2)) }
            }
        }
        background = RippleDrawable(ColorStateList.valueOf(col(c, if (danger) R.color.badSoft else R.color.accentSoft)), shape, null)
        setOnClickListener { on() }
    }

    /**
     * 퀵 메뉴 한 줄 단추(왼쪽 아이콘 + 굵은 이름 + 오른쪽 ›, 위험 항목은 빨간 톤).
     * half = 두 칸 나란히 놓는 반 칸(› 없이, 안쪽 여백 10) — 짧은 항목을 세로로 길게 쌓지 않게
     */
    fun menuRow(c: Context, leading: Icon, title: String, danger: Boolean = false, half: Boolean = false, on: () -> Unit) = row(c, if (half) 8 else 10).apply {
        minimumHeight = dp(c, 46)
        setPadding(dp(c, if (half) 10 else 12), 0, dp(c, if (half) 10 else 12), 0)
        val tint = if (danger) R.color.bad else R.color.ink2
        addView(iconView(c, leading, tint, 18), LinearLayout.LayoutParams(dp(c, 22), dp(c, 22)))
        addView(text(c, title, 14.5f, if (danger) R.color.bad else R.color.ink, bold = true), lp(0, weight = 1f))
        if (!danger && !half) addView(iconView(c, Icon.CHEVRON, R.color.sub, 16), LinearLayout.LayoutParams(dp(c, 18), dp(c, 18)))
        val shape = GradientDrawable().apply {
            cornerRadius = dp(c, 11).toFloat()
            setColor(col(c, if (danger) R.color.badSoft else R.color.fill))
        }
        isClickable = true
        isFocusable = true
        background = RippleDrawable(ColorStateList.valueOf(col(c, if (danger) R.color.badSoft else R.color.accentSoft)), shape, null)
        setOnClickListener { on() }
    }

    fun line(c: Context) = View(c).apply {
        setBackgroundColor(col(c, R.color.line))
        layoutParams = LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 1)
    }

    fun row(c: Context, gap: Int = 8) = LinearLayout(c).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        showDividers = LinearLayout.SHOW_DIVIDER_MIDDLE
        dividerDrawable = GradientDrawable().apply { setSize(dp(c, gap), 1) }
    }

    fun col(c: Context) = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }

    fun lp(w: Int = LinearLayout.LayoutParams.MATCH_PARENT, h: Int = LinearLayout.LayoutParams.WRAP_CONTENT, weight: Float = 0f, top: Int = 0) =
        LinearLayout.LayoutParams(w, h, weight).apply { topMargin = top }

    /** 펼친 폴드·태블릿(폭 600dp 이상) → 두 단 */
    fun wide(c: Context) = c.resources.configuration.screenWidthDp >= 600

    /** 두 단(넓을 때) 또는 한 단: 왼쪽·오른쪽 기둥을 돌려줌(좁으면 둘 다 body) */
    fun columns(c: Context, body: LinearLayout): Pair<LinearLayout, LinearLayout> {
        if (!wide(c)) return body to body
        val r = LinearLayout(c).apply { orientation = LinearLayout.HORIZONTAL }
        val l = col(c); val rt = col(c)
        r.addView(l, lp(0, weight = 1f))
        r.addView(View(c), LinearLayout.LayoutParams(dp(c, 24), 1))
        r.addView(rt, lp(0, weight = 1f))
        body.addView(r)
        return l to rt
    }

    /** 설정 한 줄(60dp): 이름 15.5sp 굵게 · 부제 12.5sp · 끝에 스위치나 › 아이콘 */
    fun item(c: Context, title: String, sub: String, end: View? = null, subColor: Int = R.color.sub, on: (() -> Unit)? = null) = row(c, 12).apply {
        minimumHeight = dp(c, 60)
        setPadding(0, dp(c, 6), 0, dp(c, 6))
        val t = col(c)
        t.addView(text(c, title, 15.5f, bold = true))
        if (sub.isNotEmpty()) t.addView(text(c, sub, 12.5f, subColor), lp(top = dp(c, 2)))
        addView(t, lp(0, weight = 1f))
        if (end != null) addView(end) else if (on != null) addView(iconView(c, Icon.CHEVRON, R.color.sub, 18), LinearLayout.LayoutParams(dp(c, 20), dp(c, 20)))
        if (on != null) {
            isClickable = true
            val mask = GradientDrawable().apply { cornerRadius = dp(c, 10).toFloat(); setColor(0xFFFFFFFF.toInt()) }
            background = RippleDrawable(ColorStateList.valueOf(col(c, R.color.accentSoft)), null, mask)
            setOnClickListener { on() }
        }
    }

    /** 통합 알약 스위치(데스크톱 .switch 38×22 모양과 통일) */
    fun switch(c: Context, v: Boolean, change: (Boolean) -> Unit) = Switch(c).apply {
        showText = false
        splitTrack = false
        text = ""
        textOn = ""
        textOff = ""
        switchMinWidth = dp(c, 44)
        minimumWidth = dp(c, 44)
        minimumHeight = dp(c, 48)
        val trackOn = GradientDrawable().apply {
            cornerRadius = dp(c, 999).toFloat()
            setSize(dp(c, 44), dp(c, 26))
            setColor(col(c, R.color.accent))
        }
        val trackOff = GradientDrawable().apply {
            cornerRadius = dp(c, 999).toFloat()
            setSize(dp(c, 44), dp(c, 26))
            setColor(col(c, R.color.line2))
        }
        trackDrawable = StateListDrawable().apply {
            addState(intArrayOf(android.R.attr.state_checked), trackOn)
            addState(intArrayOf(), trackOff)
        }
        val knob = GradientDrawable().apply {
            shape = GradientDrawable.OVAL
            setSize(dp(c, 20), dp(c, 20))
            setColor(0xFFFFFFFF.toInt())
        }
        thumbDrawable = LayerDrawable(arrayOf(knob)).apply {
            val ins = dp(c, 3)
            setLayerInset(0, ins, ins, ins, ins)
        }
        isChecked = v
        setOnCheckedChangeListener { _, on -> change(on) }
    }

    /** 고르기 칩(요일·분): 고르면 강조 바탕 + 강조 테두리(데스크톱 .pchip·.dchip 과 통일). 누를 자리 44dp */
    fun chip(c: Context, s: String, sel: Boolean, on: () -> Unit) = Button(c, null, 0, 0).apply {
        text = s
        textSize = 13.5f
        typeface = Typeface.DEFAULT_BOLD
        isAllCaps = false
        stateListAnimator = null
        minHeight = dp(c, 44); minimumHeight = dp(c, 44); minWidth = 0; minimumWidth = 0
        gravity = Gravity.CENTER
        setPadding(dp(c, 4), 0, dp(c, 4), 0)
        chipSel(c, this, sel)
        setOnClickListener { on() }
    }

    /** 칩의 고름 모양만 바꿈(화면을 다시 그리지 않고) */
    fun chipSel(c: Context, b: Button, sel: Boolean) {
        b.setTextColor(col(c, if (sel) R.color.accent else R.color.ink2))
        val shape = GradientDrawable().apply {
            cornerRadius = dp(c, 10).toFloat()
            if (sel) {
                setColor(col(c, R.color.accentSoft))
                setStroke(dp(c, 1.5f).coerceAtLeast(2), col(c, R.color.accent))
            } else {
                setColor(col(c, R.color.panel))
                setStroke(1, col(c, R.color.line2))
            }
        }
        b.background = RippleDrawable(ColorStateList.valueOf(col(c, R.color.accentSoft)), shape, null)
        b.isSelected = sel
    }

    /** 받침 붙인 이름: 받침이 있으면 을, 없으면 를(한글이 아니면 를) — PC 0.9.71 확인 글과 같은 셈 */
    fun eulReul(name: String): String {
        val ch = name.trimEnd().lastOrNull() ?: return name
        val hangul = ch in '\uAC00'..'\uD7A3'
        return name + if (hangul && (ch - '\uAC00') % 28 != 0) "을" else "를"
    }

    /** 펫 지우기 확인 한 번(PC 0.9.71 넣은 펫 지우기와 같은 결: "○○를 지울까요?" · [그만두기] [지우기]) */
    fun confirmRemove(a: android.app.Activity, name: String, yes: () -> Unit) {
        android.app.AlertDialog.Builder(a)
            .setMessage(tr("${eulReul(name)} 지울까요?", "Remove $name?"))
            .setNegativeButton(tr("그만두기", "Cancel"), null)
            .setPositiveButton(tr("지우기", "Remove")) { _, _ -> yes() }
            .show()
    }

    /** 다른 앱이 보낸 펫을 넣기 전에 한 번(펫 지우기 확인과 같은 결). 다른 앱 창이 위를 가린 채 누른 [넣기]는 받지 않음 */
    fun confirmAdd(a: android.app.Activity, no: () -> Unit = {}, yes: () -> Unit): android.app.AlertDialog =
        android.app.AlertDialog.Builder(a)
            .setMessage(tr("다른 앱이 보낸 펫이에요. 넣을까요?", "Another app sent this pet. Add it?"))
            .setNegativeButton(tr("그만두기", "Cancel")) { _, _ -> no() }
            .setPositiveButton(tr("넣기", "Add")) { _, _ -> yes() }
            .setOnCancelListener { no() }
            .show().apply { getButton(android.app.AlertDialog.BUTTON_POSITIVE).filterTouchesWhenObscured = true }

    /** 펫 작은 그림: preview.png, 없으면 쉬기 첫 칸 — 보일 크기로 줄여 풂 */
    fun thumb(p: Pack, px: Int): Bitmap? = try {
        if (p.preview.isFile) {
            val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeFile(p.preview.path, o)
            var s = 1
            while (o.outHeight / (s * 2) >= px) s *= 2
            BitmapFactory.decodeFile(p.preview.path, BitmapFactory.Options().apply { inSampleSize = s })
        } else {
            val m = p.motions.getValue("idle")
            var s = 1
            while (m.h / (s * 2) >= px) s *= 2
            val d = BitmapRegionDecoder.newInstance(p.file(m).path)
            val f = m.still
            val r = Rect((f % m.cols) * m.w, (f / m.cols) * m.h, (f % m.cols + 1) * m.w, (f / m.cols + 1) * m.h)
            d.decodeRegion(r, BitmapFactory.Options().apply { inSampleSize = s }).also { d.recycle() }
        }
    } catch (e: Exception) {
        null
    }
}
