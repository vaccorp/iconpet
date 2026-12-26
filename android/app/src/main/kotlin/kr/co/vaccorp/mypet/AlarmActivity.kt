package kr.co.vaccorp.mypet

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Bundle
import android.provider.Settings
import android.text.InputType
import android.view.Gravity
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.NumberPicker
import android.widget.ScrollView
import android.widget.Toast
import android.graphics.drawable.GradientDrawable
import java.time.ZoneId

/**
 * 깨우기 알람 한 화면: 시각 · 요일 · 이름 · 끄려면 누를 횟수(기본 10)를 한 번에. 기본값이 채워져 있어 [저장]만 눌러도 됨.
 * 잠금 화면 위로 울리는 데 빠진 권한이 있으면 [저장] 때 그 설정 화면만 바로 엶(안내 글 없음).
 */
class AlarmActivity : Activity() {
    companion object {
        const val REQ_RING = 77

        /**
         * 알람이 잠금 화면 위로 정확히 울리게 빠진 것만 바로 엶:
         * 알림 권한(물음 창 — 이미 거절했으면 알림 설정 화면) → 전체 화면 알림 → 정확한 알람. 아무것도 안 빠졌으면 false.
         * 홈 배경 방식이어도 알람은 시스템 알람(setAlarmClock)이라 펫 서비스 없이 정확히 울림
         */
        fun ensureRing(a: Activity): Boolean {
            val pkg = Uri.parse("package:${a.packageName}")
            val am = a.getSystemService(android.app.AlarmManager::class.java)
            return when {
                a.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED -> {
                    a.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_RING); true
                }
                !Wake.notesOn(a) -> { openNotes(a); true }
                !Wake.canFullScreen(a) -> open(a, Intent(Settings.ACTION_MANAGE_APP_USE_FULL_SCREEN_INTENT, pkg))
                !am.canScheduleExactAlarms() -> open(a, Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, pkg))
                else -> false
            }
        }

        /** 이 앱 알림 설정 화면 */
        fun openNotes(a: Activity) {
            open(a, Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, a.packageName))
        }

        private fun open(a: Activity, i: Intent): Boolean = try {
            a.startActivity(i); true
        } catch (_: Exception) {
            try { a.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${a.packageName}"))); true } catch (_: Exception) { false }
        }
    }

    private lateinit var body: LinearLayout
    private lateinit var bar: LinearLayout
    private var a = Alarm("", 7, 0)
    private var isNew = true

    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        val id = intent.getStringExtra("id")
        Store.alarms(this).firstOrNull { it.id == id }?.let { a = it; isNew = false }
        if (isNew) a = Alarm(Store.newAlarmId(), 7, 0, Alarm.WEEKDAYS)
        // 처음부터 옆 여백(아래 inset 콜백은 안 올 때도 있음 — 설정 화면과 같게)
        body = Ui.col(this).apply { setPadding(Ui.dp(context, 20), Ui.dp(context, 24), Ui.dp(context, 20), Ui.dp(context, 24)) }
        // [저장]·[지우기]는 스크롤 밖 맨 아래에 붙임 — 화면이 짧아도 늘 다 보임
        bar = Ui.col(this).apply { setPadding(Ui.dp(context, 20), 0, Ui.dp(context, 20), Ui.dp(context, 16)) }
        val root = Ui.col(this)
        root.addView(ScrollView(this).apply { addView(body); isFillViewport = true }, Ui.lp(h = 0, weight = 1f))
        root.addView(bar)
        root.setOnApplyWindowInsetsListener { _, ins ->
            val b = ins.getInsets(android.view.WindowInsets.Type.systemBars() or android.view.WindowInsets.Type.ime())
            body.setPadding(Ui.dp(this, 20), b.top + Ui.dp(this, 16), Ui.dp(this, 20), Ui.dp(this, 24))
            bar.setPadding(Ui.dp(this, 20), 0, Ui.dp(this, 20), b.bottom + Ui.dp(this, 16)); ins
        }
        setContentView(root)
    }

    override fun onResume() {
        super.onResume()
        PetService.screen(true)
        draw()
    }

    override fun onPause() {
        super.onPause()
        PetService.screen(false)
    }

    override fun onRequestPermissionsResult(code: Int, p: Array<out String>, r: IntArray) {
        // 알림 권한을 거절함 → 알림 설정 화면을 바로(이미 '다시 묻지 않음'이면 물음 창 없이 바로 거절로 옴)
        if (code == REQ_RING && r.firstOrNull() != PackageManager.PERMISSION_GRANTED) openNotes(this)
        finish()
    }

    private fun section(to: LinearLayout, title: String) {
        to.addView(Ui.line(this), Ui.lp(h = 1, top = Ui.dp(this, 24)))
        to.addView(Ui.text(this, title, 13f, R.color.sub, bold = true), Ui.lp(top = Ui.dp(this, 16)))
    }

    private fun draw() {
        body.removeAllViews()
        body.addView(Ui.text(this, if (isNew) tr("새 알람", "New alarm") else tr("알람 고치기", "Edit alarm"), 22f, bold = true))
        val (l, r) = Ui.columns(this, body)

        // 시각
        section(l, tr("시각", "Time"))
        val tr = Ui.row(this, 4).apply { gravity = Gravity.CENTER }
        val hp = picker(0, 23, a.hour) { a = a.copy(hour = it) }
        val mp = picker(0, 59, a.minute) { a = a.copy(minute = it) }
        tr.addView(hp, LinearLayout.LayoutParams(Ui.dp(this, 88), LinearLayout.LayoutParams.WRAP_CONTENT))
        tr.addView(Ui.text(this, ":", 28f, bold = true))
        tr.addView(mp, LinearLayout.LayoutParams(Ui.dp(this, 88), LinearLayout.LayoutParams.WRAP_CONTENT))
        l.addView(tr, Ui.lp(top = Ui.dp(this, 8)))

        // 요일
        section(l, tr("요일 · ${Alarm.daysLabel(a.days)}", "Days · ${Alarm.daysLabel(a.days)}"))
        val dr = Ui.row(this, 6)
        Alarm.NAMES.forEachIndexed { i, n ->
            dr.addView(Ui.chip(this, n, a.days and (1 shl i) != 0) { a = a.copy(days = a.days xor (1 shl i)); draw() }, Ui.lp(0, weight = 1f))
        }
        l.addView(dr, Ui.lp(top = Ui.dp(this, 12)))
        l.addView(Ui.text(this, tr("요일을 안 고르면 한 번만 울리고 꺼져요.", "If you pick no days, it rings once and turns off."), 13f, R.color.sub), Ui.lp(top = Ui.dp(this, 8)))

        // 이름 · 누를 횟수
        section(r, tr("이름", "Name"))
        val name = EditText(this).apply {
            setText(a.name)
            textSize = 16f
            isSingleLine = true
            inputType = InputType.TYPE_CLASS_TEXT
            setPadding(Ui.dp(this@AlarmActivity, 14), 0, Ui.dp(this@AlarmActivity, 14), 0)
            minHeight = Ui.dp(this@AlarmActivity, 48)
            background = GradientDrawable().apply { cornerRadius = Ui.dp(this@AlarmActivity, 10).toFloat(); setStroke(1, getColor(R.color.line)) }
            addTextChangedListener(object : android.text.TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a1: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a1: Int, b: Int, c: Int) {}
                override fun afterTextChanged(e: android.text.Editable?) { a = a.copy(name = e?.toString().orEmpty()) }
            })
        }
        r.addView(name, Ui.lp(top = Ui.dp(this, 12)))

        section(r, tr("끄려면 펫을 누를 횟수", "Taps on the pet to turn it off"))
        val cr = Ui.row(this, 12)
        val n = Ui.text(this, tr("${a.taps}번", "${a.taps} taps"), 22f, bold = true).apply { gravity = Gravity.CENTER }
        cr.addView(Ui.button(this, "−") { if (a.taps > 1) { a = a.copy(taps = a.taps - 1); n.text = tr("${a.taps}번", "${a.taps} taps") } }, LinearLayout.LayoutParams(Ui.dp(this, 64), Ui.dp(this, 48)))
        cr.addView(n, Ui.lp(0, weight = 1f))
        cr.addView(Ui.button(this, "+") { a = a.copy(taps = a.taps + 1); n.text = tr("${a.taps}번", "${a.taps} taps") }, LinearLayout.LayoutParams(Ui.dp(this, 64), Ui.dp(this, 48)))
        r.addView(cr, Ui.lp(top = Ui.dp(this, 12)))
        r.addView(Ui.text(this, tr("울리면 잠금 화면 위로 펫이 나와요. 펫을 이만큼 눌러야 꺼져요.", "When it rings, your pet appears over the lock screen. Tap it this many times to turn it off."), 13f, R.color.sub), Ui.lp(top = Ui.dp(this, 8)))

        // 저장 · 지우기
        bar.removeAllViews()
        bar.addView(Ui.line(this), Ui.lp(h = 1))
        val br = Ui.row(this)
        if (!isNew) br.addView(Ui.button(this, tr("지우기", "Delete"), danger = true) {
            Store.removeAlarm(this, a.id); Wake.schedule(this); finish()
        }, Ui.lp(0, weight = 1f))
        br.addView(Ui.button(this, tr("저장", "Save"), main = true) { save() }, Ui.lp(0, weight = 1f))
        bar.addView(br, Ui.lp(top = Ui.dp(this, 12)))
    }

    private fun picker(lo: Int, hi: Int, v: Int, set: (Int) -> Unit) = NumberPicker(this).apply {
        minValue = lo; maxValue = hi; value = v
        setFormatter { "%02d".format(it) }
        wrapSelectorWheel = true
        descendantFocusability = NumberPicker.FOCUS_BLOCK_DESCENDANTS
        setOnValueChangedListener { _, _, nv -> set(nv) }
    }

    private fun save() {
        a = a.copy(name = a.name.trim().ifEmpty { tr("깨우기", "Wake up") }, on = true)
        Store.putAlarm(this, a)
        Wake.schedule(this)
        val at = a.nextAt(System.currentTimeMillis(), ZoneId.systemDefault())
        if (at != null) {
            val m = (at - System.currentTimeMillis() + 59_999) / 60_000
            Toast.makeText(this, tr("${a.time()} 알람 · ${if (m >= 60) "${m / 60}시간 ${m % 60}분" else "${m}분"} 뒤 울려요", "Alarm ${a.time()} · rings in ${if (m >= 60) "${m / 60} h ${m % 60} min" else "$m min"}"), Toast.LENGTH_SHORT).show()
        }
        // 잠금 화면 위로 울리는 데 빠진 권한이 있으면 그 화면만 바로(물음 창이면 답을 받고 닫음)
        val asking = checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        val opened = ensureRing(this)
        if (!opened || !asking) finish()
    }
}
