package kr.co.vaccorp.mypet

import android.app.Activity
import android.content.Intent
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.text.InputType
import android.text.SpannableString
import android.text.style.ForegroundColorSpan
import android.text.style.StyleSpan
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout

/**
 * 펫을 길게 눌렀을 때의 작은 메뉴: 크기 [−] [숫자 %] [+] · [이 펫만 | 모든 펫] · 할 일 두 칸씩
 * [앱 바꾸기][펫 고르기] · [숨기기][30분 숨기기] · [다닐 구역][오늘] (설정 화면에서 열면 [이 펫 빼기]도).
 * 짧은 단추는 두 칸씩 나란히(세로로 길게 쌓지 않게) — 모양은 데스크톱 펫 메뉴(.pm)와 같은 토큰
 */
class MenuActivity : Activity() {
    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        val id = intent.getStringExtra("pet") ?: return finish()
        val pet = Store.pets(this).firstOrNull { it.id == id } ?: return finish()
        val pack = PackIo.load(java.io.File(Store.packsRoot(this), pet.pack))
        val full = intent.getBooleanExtra("full", false)
        val box = Ui.col(this).apply {
            val p = Ui.dp(this@MenuActivity, 20)
            setPadding(p, p, p, Ui.dp(this@MenuActivity, 16))
            // 데스크톱 펫 메뉴 판(.pm)과 같은 서피스: panel 바탕 · 16dp 모서리 · 1px line2
            background = GradientDrawable().apply { cornerRadius = Ui.dp(this@MenuActivity, 16).toFloat(); setColor(getColor(R.color.panel)); setStroke(1, getColor(R.color.line2)) }
            // 메뉴를 열 때 크기 숫자 칸이 먼저 잡혀 자판이 뜨지 않게 — 숫자 칸은 눌렀을 때만
            isFocusableInTouchMode = true
        }
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN or WindowManager.LayoutParams.SOFT_INPUT_ADJUST_PAN)
        val head = Ui.row(this, 12)
        if (pack != null) head.addView(ImageView(this).apply { setImageBitmap(Ui.thumb(pack, Ui.dp(this@MenuActivity, 40))) }, LinearLayout.LayoutParams(Ui.dp(this, 40), Ui.dp(this, 40)))
        val t = Ui.col(this)
        // 머리: 얼굴 · 이름 · 종류(강조색 점) — 데스크톱 메뉴 머리와 같은 차례
        t.addView(Ui.text(this, pack?.name ?: tr("펫", "Pet"), 17f, bold = true))
        t.addView(Ui.text(this, "● " + (if (pet.mode == "app" && pet.app.isNotEmpty()) tr("누르면 ${pet.appLabel} 열기", "Tap to open ${pet.appLabel}") else if (Store.widgetOn(this)) tr("누르면 반응", "Reacts when tapped") else tr("놀기만", "Just plays")), 13f, R.color.sub).apply {
            val s = SpannableString(text)
            s.setSpan(ForegroundColorSpan(getColor(R.color.accent)), 0, 1, 0)
            text = s
        }, Ui.lp(top = Ui.dp(this, 2)))
        head.addView(t, Ui.lp(0, weight = 1f))
        box.addView(head)
        box.addView(Ui.line(this), Ui.lp(h = 1, top = Ui.dp(this, 14)))
        val gap = Ui.dp(this, 6)
        box.addView(sizeBox(id, pack?.name ?: tr("이 펫", "this pet"), pet.size), Ui.lp(top = Ui.dp(this, 12)))
        box.addView(Ui.line(this), Ui.lp(h = 1, top = Ui.dp(this, 12)))
        // 할 일: 왼쪽 아이콘 · 이름 (위험 항목은 빨간 톤) — 데스크톱 메뉴 단추와 같은 모양, 두 칸씩 나란히
        fun pair(a: View, b: View, top: Int) = box.addView(Ui.row(this, 6).apply {
            addView(a, Ui.lp(0, weight = 1f)); addView(b, Ui.lp(0, weight = 1f))
        }, Ui.lp(top = top))
        pair(Ui.menuRow(this, Ui.Icon.LINK, tr("앱 바꾸기", "Change app"), half = true) { open("app", id) },
            Ui.menuRow(this, Ui.Icon.SPARKLES, tr("펫 고르기", "Choose pet"), half = true) { open("pack", id) }, Ui.dp(this, 12))
        val hideBtn = Ui.menuRow(this, if (pet.hidden) Ui.Icon.EYE else Ui.Icon.EYE_OFF, if (pet.hidden) tr("이 펫 보이기", "Show this pet") else tr("이 펫 숨기기", "Hide this pet"), half = true) {
            Store.update(this, id) { it.copy(hidden = !it.hidden) }
            PetService.start(this, PetService.A_RELOAD)
            finish()
        }
        val todayBtn = Ui.menuRow(this, Ui.Icon.CALENDAR, tr("오늘", "Today"), half = true) {
            startActivity(Intent(this, TodayActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            finish()
        }.apply { contentDescription = tr("오늘 — 일정 · 다음 알람", "Today: events and next alarm") }
        if (Store.widgetOn(this)) {
            // 위젯 방식: 30분 숨기기·다닐 구역은 '다른 앱 위' 방식에만 있음
            pair(hideBtn, todayBtn, gap)
        } else {
            pair(hideBtn, Ui.menuRow(this, Ui.Icon.CLOCK, tr("30분 숨기기", "Hide for 30 min"), half = true) {
                // 방해될 때 바로 비키기 — 모든 펫, 30분 뒤 저절로
                PetService.start(this, PetService.A_HIDE)
                finish()
            }.apply { contentDescription = tr("모든 펫 30분 숨기기", "Hide all pets for 30 min") }, gap)
            pair(Ui.menuRow(this, Ui.Icon.ZONE, tr("다닐 구역", "Roaming zone"), half = true) {
                startActivity(Intent(this, ZoneActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                finish()
            }, todayBtn, gap)
        }
        // 빼기는 한 번 묻고(0.4.2 — PC 0.9.71 넣은 펫 지우기와 같은 결)
        if (full) box.addView(Ui.menuRow(this, Ui.Icon.TRASH, tr("이 펫 빼기", "Remove this pet"), danger = true) {
            Ui.confirmRemove(this, pack?.name ?: tr("이 펫", "this pet")) {
                Store.removePet(this, id)
                PetService.start(this, PetService.A_RELOAD)
                finish()
            }
        }, Ui.lp(top = gap))
        // 지금 판 · [업데이트 확인] — 새 판은 저절로 받지만 바로 하고 싶을 때
        box.addView(Ui.line(this), Ui.lp(h = 1, top = Ui.dp(this, 12)))
        box.addView(updateBox(), Ui.lp(top = Ui.dp(this, 10)))
        val w = Ui.dp(this, 320)
        setContentView(box, LinearLayout.LayoutParams(w, LinearLayout.LayoutParams.WRAP_CONTENT))
        window.setLayout(w, android.view.ViewGroup.LayoutParams.WRAP_CONTENT)
    }

    /** 메뉴를 닫을 때 넣다 만 크기 숫자도 저장 */
    private var commitSize: (() -> Unit)? = null
    private var upNote: android.widget.TextView? = null
    private var upBtn: android.widget.Button? = null
    private val upListen: (Updater.Note) -> Unit = { paintUpdate(it) }

    override fun onResume() {
        super.onResume()
        Updater.listener = upListen
        val n = Updater.note(this)
        paintUpdate(n)
        // [허용하기] → 설정에서 켜고 돌아옴 → 받아 둔 새 판이 있으면 바로 깖, 없으면 바로 한 번 확인
        if (askedAllow && Updater.allowed(this)) {
            if (n.state == Updater.State.NEED_ALLOW) Updater.installReady(this) else Updater.check(this, manual = true)
        }
        askedAllow = false
    }

    override fun onPause() {
        commitSize?.invoke()
        if (Updater.listener === upListen) Updater.listener = null
        super.onPause()
    }

    private var askedAllow = false

    /** 지금 판 · [업데이트 확인]. 아래 한 줄은 지금 상태(최신 판 · 받는 중 · 허용 필요 · 바뀌었어요) */
    private fun updateBox(): LinearLayout {
        val box = Ui.col(this)
        val r = Ui.row(this, 10)
        r.addView(Ui.text(this, tr("지금 판 ${Updater.me(this).first}", "Current version ${Updater.me(this).first}"), 14.5f, bold = true), Ui.lp(0, weight = 1f))
        if (Updater.enabled(this)) {
            val b = Ui.button(this, tr("업데이트 확인", "Check for update")) {
                when {
                    // 허용 전엔 새 판을 받아도 깔 수 없음 → 단추가 곧 설정 화면(그 앱의 '이 출처 허용')
                    !Updater.allowed(this) -> { askedAllow = true; Updater.openAllow(this) }
                    Updater.note(this).state == Updater.State.NEED_ALLOW -> Updater.installReady(this)
                    // 시스템이 확인을 물음 — 알림을 못 띄우는 폰에서도 여기서 확인 창
                    Updater.note(this).state == Updater.State.NEED_CONFIRM -> Updater.openConfirm(this)
                    else -> Updater.check(this, manual = true)
                }
            }
            // 높이는 Ui.button 기본(46dp) — 크기 [−][+] 단추와 같게, 손가락 닿는 넓이 48dp 가까이
            r.addView(b, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT))
            upBtn = b
        }
        box.addView(r)
        val n = Ui.phrase(Ui.text(this, "", 12.5f, R.color.sub))
        box.addView(n, Ui.lp(top = Ui.dp(this, 4)))
        upNote = n
        paintUpdate(Updater.note(this))
        return box
    }

    private fun paintUpdate(n: Updater.Note) {
        val busy = n.state == Updater.State.CHECKING || n.state == Updater.State.DOWNLOADING || n.state == Updater.State.INSTALLING
        // 되는 척 금지: '이 출처 허용'이 꺼져 있으면 새 판이 와도 저절로 못 깖 → 그 까닭을 그 자리에서 말하고 단추는 [허용하기]
        val allow = Updater.enabled(this) && !Updater.allowed(this) && !busy
        upNote?.apply {
            text = when {
                !allow || n.state == Updater.State.NEED_ALLOW -> n.text
                n.state == Updater.State.LATEST -> tr("최신 판이에요 · 새 판을 저절로 깔려면 '이 출처 허용'을 한 번만 켜 주세요", "You're up to date · turn on 'Allow from this source' once to install updates automatically")
                else -> tr("새 판을 저절로 깔려면 '이 출처 허용'을 한 번만 켜 주세요", "Turn on 'Allow from this source' once to install updates automatically")
            }
            setTextColor(getColor(when {
                allow -> R.color.warn
                n.state == Updater.State.NEED_ALLOW || n.state == Updater.State.NEED_CONFIRM || n.state == Updater.State.WAIT || n.state == Updater.State.ERROR -> R.color.warn
                n.state == Updater.State.UPDATED -> R.color.ok
                else -> R.color.sub
            }))
        }
        val b = upBtn ?: return
        b.isEnabled = !busy
        b.alpha = if (busy) 0.5f else 1f
        b.text = when {
            allow -> tr("허용하기", "Allow")
            n.state == Updater.State.NEED_ALLOW || n.state == Updater.State.NEED_CONFIRM -> tr("지금 바꾸기", "Update now")
            else -> tr("업데이트 확인", "Check for update")
        }
        b.contentDescription = when {
            allow -> tr("이 앱에서 설치 허용 — 설정 화면을 열어요", "Allow installs from this app. Opens settings")
            n.state == Updater.State.NEED_ALLOW || n.state == Updater.State.NEED_CONFIRM -> tr("새 판으로 지금 바꾸기", "Switch to the new version now")
            else -> tr("새 판이 있는지 지금 확인", "Check for a new version now")
        }
    }

    /**
     * 크기: [−] [120 %] [+] — 누를 때마다 저장하고 바로 보임(이 메뉴는 펫 창을 치우지 않음).
     * 가운데 숫자를 누르면 숫자를 넣음 — 범위 밖이면 가까운 끝으로.
     * 아래 [이 펫만 | 모든 펫] 으로 무엇을 바꾸는지 고르고, 그 아래 글로 보임.
     * 고른 쪽은 기억(데스크톱과 같게)
     */
    private fun sizeBox(id: String, name: String, start: Int): LinearLayout {
        var size = PetConf.clampSize(start)
        val sizes0 = Store.pets(this).map { PetConf.clampSize(it.size) }
        // 처음: 모든 펫 크기가 같으면 [모든 펫], 이 펫만 다르면 [이 펫만] — 한 번 고르면 그쪽을 기억
        var scope = Store.sizeScope(this) ?: if (sizes0.distinct().size <= 1) "all" else "one"
        val box = Ui.col(this)
        val r = Ui.row(this, 8)
        r.addView(Ui.text(this, tr("크기", "Size"), 15f, bold = true), Ui.lp(0, weight = 1f))
        val num = EditText(this).apply {
            setText("$size")
            textSize = 15f
            setTextColor(getColor(R.color.ink))
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_NUMBER
            imeOptions = EditorInfo.IME_ACTION_DONE
            gravity = Gravity.END or Gravity.CENTER_VERTICAL
            background = null
            setPadding(0, 0, 0, 0)
            minWidth = Ui.dp(this@MenuActivity, 32)
            setSelectAllOnFocus(true)
        }
        // 숫자 칸: 1px 테두리 상자 안에 [숫자 %] — 누르면 숫자를 넣을 수 있다는 걸 테두리로 보임
        val field = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
            setPadding(Ui.dp(this@MenuActivity, 8), 0, Ui.dp(this@MenuActivity, 8), 0)
            background = GradientDrawable().apply { cornerRadius = Ui.dp(this@MenuActivity, 10).toFloat(); setColor(getColor(R.color.panel)); setStroke(1, getColor(R.color.line2)) }
            addView(num, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.MATCH_PARENT))
            addView(Ui.text(this@MenuActivity, "%", 15f).apply { setPadding(Ui.dp(this@MenuActivity, 2), 0, 0, 0) })
            setOnClickListener { num.requestFocus(); getSystemService(InputMethodManager::class.java).showSoftInput(num, 0) }
        }
        val sq = LinearLayout.LayoutParams(Ui.dp(this, 48), Ui.dp(this, 48))
        lateinit var minus: android.widget.Button
        lateinit var plus: android.widget.Button
        val scopeRow = Ui.row(this, 6)
        val note = Ui.phrase(Ui.text(this, "", 13f, R.color.sub))

        /** 무엇을 바꾸는지 한 줄: 굵은 대상 + 지금 크기 */
        fun noteText(): CharSequence {
            val list = Store.pets(this)
            val (who, rest) = if (scope == "one") tr("${name}만", "Only $name") to tr(" 바꿔요 · 지금 ${size}%", " will change · now ${size}%")
            else {
                val ss = list.map { PetConf.clampSize(it.size) }
                val lo = ss.minOrNull() ?: size
                val hi = ss.maxOrNull() ?: size
                tr("모든 펫 ${list.size}마리", "All ${list.size} pets") to (tr(" 바꿔요 · ", " will change · ") + if (lo != hi) tr("지금 제각각(${lo}~${hi}%) · 누르면 모두 같은 크기", "now varied (${lo}-${hi}%) · tap to make all the same size") else tr("지금 모두 ${size}%", "now all ${size}%"))
            }
            return SpannableString(who + rest).apply {
                setSpan(StyleSpan(Typeface.BOLD), 0, who.length, 0)
                setSpan(ForegroundColorSpan(getColor(R.color.ink)), 0, who.length, 0)
            }
        }

        fun paint() {
            if (num.text.toString() != "$size") num.setText("$size")
            minus.isEnabled = size > PetConf.SIZE_MIN; minus.alpha = if (minus.isEnabled) 1f else 0.4f
            plus.isEnabled = size < PetConf.SIZE_MAX; plus.alpha = if (plus.isEnabled) 1f else 0.4f
            val what = if (scope == "one") tr("$name 크기", "$name size") else tr("모든 펫 크기", "All pets size")
            minus.contentDescription = tr("$what 작게", "$what smaller"); plus.contentDescription = tr("$what 크게", "$what larger"); num.contentDescription = tr("$what 숫자", "$what value")
            note.text = noteText()
        }

        /** 고른 범위를 칩으로 다시 그림(고른 칩 = 강조 바탕 + 강조 테두리) */
        fun drawScope() {
            scopeRow.removeAllViews()
            for ((k, label) in listOf("one" to tr("이 펫만", "This pet only"), "all" to tr("모든 펫", "All pets"))) {
                scopeRow.addView(Ui.chip(this, label, scope == k) {
                    if (scope != k) { scope = k; Store.setSizeScope(this, k); drawScope(); paint() }
                }.apply { contentDescription = if (k == "one") tr("${name}만 크기를 바꿔요", "Change size for $name only") else tr("모든 펫 크기를 한 번에 바꿔요", "Change size for all pets at once") }, Ui.lp(0, weight = 1f))
            }
        }

        fun set(v: Int) {
            val n = PetConf.clampSize(v)
            if (scope == "one") {
                if (n == size) return
                size = n
                Store.update(this, id) { it.copy(size = n) }
                PetService.start(this, PetService.A_SIZE, id)
            } else {
                // 모든 펫: 크기가 다른 펫을 모두 이 크기로(제각각이었으면 같은 숫자를 다시 넣어도 맞춰짐)
                size = n
                val list = Store.pets(this)
                val change = list.filter { PetConf.clampSize(it.size) != n }
                if (change.isNotEmpty()) {
                    Store.savePets(this, list.map { it.copy(size = n) })
                    change.forEach { PetService.start(this, PetService.A_SIZE, it.id) }
                }
            }
            paint()
        }
        fun commit() {
            val t = num.text.toString().trim()
            // 아주 큰 수(자리 넘침)도 가장 큰 크기로
            val v = t.toLongOrNull() ?: if (t.isNotEmpty() && t.all { it.isDigit() }) Long.MAX_VALUE else null
            if (v != null) set(v.coerceIn(PetConf.SIZE_MIN.toLong(), PetConf.SIZE_MAX.toLong()).toInt())
            paint() // 범위 밖이면 고친 값, 빈칸·잘못 넣음이면 원래 값
        }
        fun done() {
            commit()
            getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(num.windowToken, 0)
            num.clearFocus()
        }
        num.setOnEditorActionListener { _, action, _ -> if (action == EditorInfo.IME_ACTION_DONE) { done(); true } else false }
        num.setOnFocusChangeListener { _, has -> if (!has) commit() }
        commitSize = { if (num.hasFocus()) commit() }
        minus = Ui.button(this, "−") { set(size - PetConf.SIZE_STEP) }.apply { minWidth = 0; minimumWidth = 0; setPadding(0, 0, 0, 0) }
        plus = Ui.button(this, "+") { set(size + PetConf.SIZE_STEP) }.apply { minWidth = 0; minimumWidth = 0; setPadding(0, 0, 0, 0) }
        r.addView(minus, sq)
        r.addView(field, LinearLayout.LayoutParams(Ui.dp(this, 72), Ui.dp(this, 48)))
        r.addView(plus, sq)
        box.addView(r)
        box.addView(scopeRow, Ui.lp(top = Ui.dp(this, 8)))
        box.addView(note, Ui.lp(top = Ui.dp(this, 6)))
        drawScope()
        paint()
        return box
    }

    private fun open(mode: String, id: String) {
        // 펫 고르기는 움직이는 모습 격자(0.4.4 PetPickActivity) · 앱 고르기 등은 그대로 PickActivity
        startActivity(Intent(this, if (mode == "pack") PetPickActivity::class.java else PickActivity::class.java).putExtra("mode", mode).putExtra("pet", id))
        finish()
    }
}
