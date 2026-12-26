package kr.co.vaccorp.mypet

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import kotlin.math.roundToInt

/**
 * 배경 블록 그림 — 유리 상자(0.4.10).
 * 속은 거의 비침(아주 옅은 흰빛) + 왼쪽 위 반사 줄 하나 + 1px 옅은 흰·회색 테두리 하나, 모서리는 아주 조금 둥글게 — 배경 사진 위에서 거슬리지 않게.
 * 크기마다 한 번만 그려 두고(Bitmap) 장면마다 붙이기만 함. 다시 생길 때 톡(아래 가운데에서 커짐), 부서질 때 옅은 유리 조각 여섯이 흩어지며 사라짐(0.65초).
 */
class BlockArt {
    private var size = 0
    private var bmp: Bitmap? = null
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG).apply { alpha = ALPHA }
    private val chip = Paint(Paint.ANTI_ALIAS_FLAG)
    private val chipLine = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = 1f }

    fun draw(cv: Canvas, f: Blocks, now: Long) {
        for (b in f.list) {
            val si = b.s.roundToInt()
            if (si <= 2) continue
            if (si != size) build(si)
            val bmp = bmp ?: continue
            val l = b.l.roundToInt().toFloat()
            val t = b.top.roundToInt().toFloat()
            if (b.alive) {
                val e = now - b.bornAt
                if (b.bornAt > 0L && e in 0 until Blocks.POP_MS) {
                    // 톡: 0.4 → 1.08 → 1 로 커지며 나타남(아래 가운데 기준)
                    val p = e / Blocks.POP_MS.toFloat()
                    val k = if (p < 0.7f) 0.4f + 0.68f * (p / 0.7f) else 1.08f - 0.08f * ((p - 0.7f) / 0.3f)
                    paint.alpha = (ALPHA * (p / 0.4f).coerceAtMost(1f)).roundToInt()
                    cv.save()
                    cv.scale(k, k, l + si / 2f, t + si)
                    cv.drawBitmap(bmp, l, t, paint)
                    cv.restore()
                    paint.alpha = ALPHA
                } else cv.drawBitmap(bmp, l, t, paint)
            } else {
                val e = now - b.brokeAt
                if (e in 0 until Blocks.BREAK_MS) chips(cv, b, e / 1000f)
            }
        }
    }

    /** 유리 조각 여섯(3×2, 세모): 블록 자리에서 위·옆으로 튀어 오르며 돌고 흐려짐 — 같은 셈표(그때그때 무작위 아님) */
    private fun chips(cv: Canvas, b: Block, t: Float) {
        val s = b.s
        val g = s * 16f
        val a = (1f - t * 1000f / Blocks.BREAK_MS).coerceIn(0f, 1f)
        chip.color = GLASS_FILL; chip.alpha = (Color.alpha(GLASS_FILL) * a).roundToInt()
        chipLine.color = GLASS_LINE; chipLine.alpha = (Color.alpha(GLASS_LINE) * a).roundToInt()
        val cs = s * 0.3f
        for (k in 0 until 6) {
            val col = k % 3
            val row = k / 3
            val x0 = b.l + s * (0.18f + 0.32f * col)
            val y0 = b.top + s * (0.3f + 0.4f * row)
            val vx = (col - 1) * s * 2.4f + VX[k] * s
            val vy = -s * (3.2f + VY[k]) + row * s * 0.8f
            val x = x0 + vx * t
            val y = y0 + vy * t + 0.5f * g * t * t
            cv.save()
            cv.rotate(ROT[k] * t, x, y)
            tri.reset()
            tri.moveTo(x - cs / 2f, y + cs * 0.4f)
            tri.lineTo(x + cs * (0.1f + 0.08f * col), y - cs / 2f)
            tri.lineTo(x + cs / 2f, y + cs * (0.2f + 0.15f * row))
            tri.close()
            cv.drawPath(tri, chip)
            cv.drawPath(tri, chipLine)
            cv.restore()
        }
    }

    private val tri = Path()

    private val r = RectF()

    private fun build(si: Int) {
        bmp?.recycle()
        size = si
        val out = Bitmap.createBitmap(si, si, Bitmap.Config.ARGB_8888)
        val cv = Canvas(out)
        val box = RectF(0.5f, 0.5f, si - 0.5f, si - 0.5f)
        val rad = (si * 0.08f).coerceAtLeast(1f)
        cv.drawRoundRect(box, rad, rad, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = GLASS_FILL })
        // 반사 줄 하나: 왼쪽 위 모서리 가까이 비스듬히
        val shine = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = GLASS_SHINE; style = Paint.Style.STROKE; strokeWidth = (si * 0.035f).coerceAtLeast(1f); strokeCap = Paint.Cap.ROUND
        }
        cv.drawLine(si * 0.16f, si * 0.46f, si * 0.46f, si * 0.16f, shine)
        cv.drawRoundRect(box, rad, rad, Paint(Paint.ANTI_ALIAS_FLAG).apply { color = GLASS_LINE; style = Paint.Style.STROKE; strokeWidth = 1f })
        bmp = out
    }

    fun release() {
        bmp?.recycle(); bmp = null
        size = 0
    }

    companion object {
        /** 투명도는 그림에 담음(붙일 땐 그대로) */
        const val ALPHA = 255
        /** 속: 아주 옅은 흰빛(약 10%) · 반사 줄: 반쯤 흰 · 테두리: 옅은 흰·회색 1px */
        private const val GLASS_FILL = 0x1AFFFFFF
        private const val GLASS_SHINE = 0x8CFFFFFF.toInt()
        private const val GLASS_LINE = 0xB4D2D8E0.toInt()
        private val VX = floatArrayOf(-0.6f, 0.3f, 0.7f, -0.9f, -0.2f, 1.0f)
        private val VY = floatArrayOf(0.8f, 1.4f, 0.5f, 0.2f, 0.9f, 0.4f)
        private val ROT = floatArrayOf(-320f, 260f, 400f, -220f, 300f, -380f)
    }
}
