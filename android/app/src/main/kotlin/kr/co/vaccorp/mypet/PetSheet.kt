package kr.co.vaccorp.mypet

import android.app.Activity
import android.app.Dialog
import android.content.res.ColorStateList
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

/**
 * 펫 격자 칸과 큰 모습 시트(0.4.4).
 * 칸 = 움직이는 모습 + 작은 이름(단추·숫자 없음). 누르면 아래에서 올라오는 시트.
 */
object PetUi {
    /** 격자 칸 하나: 움직이는 모습(정사각) + 이름 한 줄. 1px 테두리 칸, 누르면 on */
    fun cell(a: Activity, name: String, parts: List<AnimView.Part>, on: () -> Unit) = Ui.col(a).apply {
        val pad = Ui.dp(a, 6)
        setPadding(pad, pad, pad, Ui.dp(a, 8))
        gravity = Gravity.CENTER_HORIZONTAL
        isClickable = true
        isFocusable = true
        contentDescription = name
        val shape = GradientDrawable().apply {
            cornerRadius = Ui.dp(a, 14).toFloat()
            setColor(a.getColor(R.color.panel)); setStroke(1, a.getColor(R.color.line))
        }
        background = RippleDrawable(ColorStateList.valueOf(a.getColor(R.color.accentSoft)), shape, null)
        addView(AnimView(a).apply { square = true; show(parts) }, Ui.lp())
        addView(Ui.text(a, name, 12.5f, R.color.ink2, bold = true).apply {
            gravity = Gravity.CENTER
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }, Ui.lp(top = Ui.dp(a, 2)))
        setOnClickListener { on() }
    }

    /** 시트 안 내용: 큰 모습 아래 이름·한 줄, 그 아래 단추 자리(acts) */
    class Sheet(val dialog: Dialog, val anim: AnimView, val sub: TextView, val acts: LinearLayout)

    /**
     * 큰 모습 시트: 움직이는 큰 모습(동작을 돌아가며) + 이름 + 한 줄 + 단추 자리. 화면 아래에 붙고, 넓은 화면(펼친 폴드)에선 가운데 560dp.
     * 바깥을 누르거나 뒤로 가면 닫힘
     */
    fun sheet(a: Activity, name: String, sub: String, parts: List<AnimView.Part>): Sheet {
        val d = Dialog(a)
        val pad = Ui.dp(a, 20)
        val body = Ui.col(a).apply {
            setPadding(pad, Ui.dp(a, 10), pad, pad)
            background = GradientDrawable().apply {
                val r = Ui.dp(a, 20).toFloat()
                cornerRadii = floatArrayOf(r, r, r, r, 0f, 0f, 0f, 0f)
                setColor(a.getColor(R.color.bg))
            }
        }
        // 손잡이
        body.addView(android.view.View(a).apply {
            background = GradientDrawable().apply { cornerRadius = Ui.dp(a, 3).toFloat(); setColor(a.getColor(R.color.line2)) }
        }, LinearLayout.LayoutParams(Ui.dp(a, 40), Ui.dp(a, 4)).apply { gravity = Gravity.CENTER_HORIZONTAL })
        val dm = a.resources.displayMetrics
        val bigH = minOf(Ui.dp(a, 320), (dm.heightPixels * 0.42f).toInt())
        val anim = AnimView(a).apply { most = 96; big = 1.15f; bottomPad = 0.02f; show(parts) }
        body.addView(anim, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, bigH).apply { topMargin = Ui.dp(a, 8) })
        body.addView(Ui.text(a, name, 22f, bold = true).apply { gravity = Gravity.CENTER }, Ui.lp(top = Ui.dp(a, 8)))
        val subV = Ui.phrase(Ui.text(a, sub, 13f, R.color.sub).apply { gravity = Gravity.CENTER })
        if (sub.isEmpty()) subV.visibility = android.view.View.GONE
        body.addView(subV, Ui.lp(top = Ui.dp(a, 4)))
        val acts = Ui.col(a)
        body.addView(acts, Ui.lp(top = Ui.dp(a, 16)))
        d.setContentView(ScrollView(a).apply { addView(body); isFillViewport = false })
        d.window?.apply {
            setBackgroundDrawable(ColorDrawable(0))
            setGravity(Gravity.BOTTOM)
            val w = if (Ui.wide(a)) minOf(Ui.dp(a, 560), dm.widthPixels) else WindowManager.LayoutParams.MATCH_PARENT
            setLayout(w, WindowManager.LayoutParams.WRAP_CONTENT)
            setDimAmount(0.45f)
        }
        d.setCanceledOnTouchOutside(true)
        d.show()
        return Sheet(d, anim, subV, acts)
    }

    /** 크기 한 줄: 크기 … [−] 120% [+] (누를 자리 48dp 정사각, panel + 1px line2) */
    fun sizeRow(a: Activity, size: Int, change: (Int) -> Unit): LinearLayout {
        val r = Ui.row(a, 10)
        r.addView(Ui.text(a, tr("크기", "Size"), 15f, bold = true), Ui.lp(0, weight = 1f))
        val v = Ui.text(a, "$size%", 15f, bold = true).apply { gravity = Gravity.CENTER; minWidth = Ui.dp(a, 56) }
        var cur = size
        val minus = iconBtn(a, Ui.Icon.MINUS, tr("작게", "Smaller"))
        val plus = iconBtn(a, Ui.Icon.PLUS, tr("크게", "Bigger"))
        fun paint() {
            v.text = "$cur%"
            minus.isEnabled = cur > PetConf.SIZE_MIN; minus.alpha = if (minus.isEnabled) 1f else 0.4f
            plus.isEnabled = cur < PetConf.SIZE_MAX; plus.alpha = if (plus.isEnabled) 1f else 0.4f
        }
        minus.setOnClickListener { cur = PetConf.clampSize(cur - PetConf.SIZE_STEP); paint(); change(cur) }
        plus.setOnClickListener { cur = PetConf.clampSize(cur + PetConf.SIZE_STEP); paint(); change(cur) }
        r.addView(minus, LinearLayout.LayoutParams(Ui.dp(a, 48), Ui.dp(a, 48)))
        r.addView(v)
        r.addView(plus, LinearLayout.LayoutParams(Ui.dp(a, 48), Ui.dp(a, 48)))
        paint()
        return r
    }

    private fun iconBtn(a: Activity, icon: Ui.Icon, what: String) = android.widget.ImageView(a).apply {
        setImageDrawable(Ui.icon(a, icon, R.color.ink2, 18))
        scaleType = android.widget.ImageView.ScaleType.CENTER
        val shape = GradientDrawable().apply {
            cornerRadius = Ui.dp(a, 11).toFloat()
            setColor(a.getColor(R.color.panel)); setStroke(1, a.getColor(R.color.line2))
        }
        background = RippleDrawable(ColorStateList.valueOf(a.getColor(R.color.accentSoft)), shape, null)
        contentDescription = what
        isClickable = true
    }
}
