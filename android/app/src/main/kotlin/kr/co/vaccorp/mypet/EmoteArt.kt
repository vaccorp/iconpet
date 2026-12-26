package kr.co.vaccorp.mypet

import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import kotlin.math.roundToInt

/**
 * 감정 기호 그리기(Emote 가 셈한 것을 캔버스에): 하트·반짝은 모양으로(글꼴에 없어도 됨), 나머지는 글자·그림 글자.
 * 흰 테두리로 어느 바탕에서나 보이게. 펫 창(PetView)과 홈 배경(PetWall)이 같이 씀 — 한 곳이 쓸 한 벌(그리는 도구를 안 새로 만듦)
 */
class EmoteArt {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER; isFakeBoldText = true }
    private val path = Path()

    fun draw(cv: Canvas, marks: List<Emote.Mark>) {
        for (m in marks) {
            val s = m.sizePx * m.scale
            val cx = m.x
            val cy = m.y + s / 2f
            val a = (m.alpha * 255f).roundToInt().coerceIn(0, 255)
            if (a == 0) continue
            val fill = when (m.kind) {
                Emote.Kind.HEART -> 0xFFFF4F86.toInt()
                Emote.Kind.ZZZ -> 0xFF6C7BD9.toInt()
                Emote.Kind.BANG -> 0xFFF2A10A.toInt()
                else -> 0xFFE8A317.toInt()
            }
            if (m.text == "♥" || m.text == "✦") {
                path.reset()
                if (m.text == "♥") {
                    val w = s; val h = s * 0.9f; val top = cy - h / 2f
                    path.moveTo(cx, top + h)
                    path.cubicTo(cx - w * 0.95f, top + h * 0.45f, cx - w * 0.45f, top - h * 0.1f, cx, top + h * 0.28f)
                    path.cubicTo(cx + w * 0.45f, top - h * 0.1f, cx + w * 0.95f, top + h * 0.45f, cx, top + h)
                } else {
                    val r = s / 2f; val q = r * 0.3f
                    path.moveTo(cx, cy - r); path.lineTo(cx + q, cy - q); path.lineTo(cx + r, cy); path.lineTo(cx + q, cy + q)
                    path.lineTo(cx, cy + r); path.lineTo(cx - q, cy + q); path.lineTo(cx - r, cy); path.lineTo(cx - q, cy - q)
                }
                path.close()
                outline(s, a); cv.drawPath(path, paint)
                paint.style = Paint.Style.FILL; paint.color = fill; paint.alpha = a
                cv.drawPath(path, paint)
                continue
            }
            paint.textSize = s
            paint.textSkewX = if (m.kind == Emote.Kind.ZZZ) -0.25f else 0f
            val base = cy - (paint.descent() + paint.ascent()) / 2f
            // 그림 글자(눈물·💢)는 색이 제 것이라 테두리·칠을 안 함
            val emoji = m.kind == Emote.Kind.TEAR || m.kind == Emote.Kind.ANGRY
            if (!emoji) { outline(s, a); cv.drawText(m.text, cx, base, paint) }
            paint.style = Paint.Style.FILL; paint.color = fill; paint.alpha = a
            cv.drawText(m.text, cx, base, paint)
        }
    }

    private fun outline(s: Float, a: Int) {
        paint.style = Paint.Style.STROKE; paint.strokeWidth = (s * 0.16f).coerceAtLeast(2f); paint.color = 0xFFFFFFFF.toInt(); paint.alpha = a
    }
}
