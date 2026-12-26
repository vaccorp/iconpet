package kr.co.vaccorp.mypet

import android.Manifest
import android.app.Activity
import android.app.AlarmManager
import android.content.ContentUris
import android.content.Intent
import android.os.Bundle
import android.provider.CalendarContract
import android.widget.LinearLayout
import android.widget.ScrollView
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * 오늘: 폰 캘린더의 오늘 일정 · 폰의 다음 알람(시계 앱 포함) · 펫 알람.
 * 시계 앱 알람의 목록 보기·끄기는 안드로이드가 다른 앱에 열어 주지 않음 → 다음 알람 시각만, 못 하는 것은 화면에 그대로 씀.
 */
class TodayActivity : Activity() {
    private lateinit var body: LinearLayout
    private val zone: ZoneId get() = ZoneId.systemDefault()

    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        // 처음부터 옆 여백(아래 inset 콜백은 안 올 때도 있음 — 설정 화면과 같게)
        body = Ui.col(this).apply { setPadding(Ui.dp(context, 20), Ui.dp(context, 24), Ui.dp(context, 20), Ui.dp(context, 24)) }
        body.setOnApplyWindowInsetsListener { v, ins ->
            val b = ins.getInsets(android.view.WindowInsets.Type.systemBars())
            v.setPadding(Ui.dp(this, 20), b.top + Ui.dp(this, 16), Ui.dp(this, 20), b.bottom + Ui.dp(this, 24)); ins
        }
        setContentView(ScrollView(this).apply { addView(body); isFillViewport = true })
    }

    override fun onResume() {
        super.onResume()
        PetService.screen(true)
        todayEvs = null
        draw()
    }

    override fun onPause() {
        super.onPause()
        PetService.screen(false)
    }

    override fun onRequestPermissionsResult(code: Int, p: Array<out String>, r: IntArray) = draw()

    private fun section(to: LinearLayout, title: String) {
        to.addView(Ui.line(this), Ui.lp(h = 1, top = Ui.dp(this, 24)))
        to.addView(Ui.text(this, title, 13f, R.color.sub, bold = true), Ui.lp(top = Ui.dp(this, 16)))
    }

    /** 오늘 일정은 뒤 스레드에서 읽음(큰 캘린더에서 화면이 멈추지 않게) */
    @Volatile private var todayEvs: List<Ev>? = null
    private var loading = false

    private fun loadToday() {
        if (loading) return
        loading = true
        Thread { val e = Cal.today(this); runOnUiThread { loading = false; if (!isDestroyed) { todayEvs = e; draw() } } }.start()
    }

    private fun hm(ms: Long) = Instant.ofEpochMilli(ms).atZone(zone).let { "%02d:%02d".format(it.hour, it.minute) }

    private fun draw() {
        body.removeAllViews()
        body.addView(Ui.text(this, tr("오늘", "Today"), 22f, bold = true))
        body.addView(Ui.text(this, LocalDate.now(zone).format(DateTimeFormatter.ofPattern(tr("M월 d일 EEEE", "MMM d, EEEE"), if (I18n.ko) Locale.KOREAN else Locale.ENGLISH)), 13f, R.color.sub))
        val (l, r) = Ui.columns(this, body)

        // 오늘 일정
        section(l, tr("일정", "Events"))
        if (!Cal.allowed(this)) {
            l.addView(Ui.text(this, tr("캘린더 읽기를 켜면 폰 캘린더(삼성·구글)의 오늘 일정이 보여요.", "Turn on calendar access to see today's events from your phone calendar (Samsung, Google).")), Ui.lp(top = Ui.dp(this, 8)))
            l.addView(Ui.button(this, tr("캘린더 읽기 켜기", "Turn on calendar access"), main = true) { requestPermissions(arrayOf(Manifest.permission.READ_CALENDAR), 2) }, Ui.lp(top = Ui.dp(this, 12)))
        } else {
            val evs = todayEvs ?: run { loadToday(); emptyList() }
            if (todayEvs == null) l.addView(Ui.text(this, tr("읽는 중…", "Loading…"), color = R.color.sub), Ui.lp(top = Ui.dp(this, 8)))
            else if (evs.isEmpty()) l.addView(Ui.text(this, tr("오늘 일정이 없어요.", "No events today."), color = R.color.sub), Ui.lp(top = Ui.dp(this, 8)))
            for (e in evs) {
                val time = if (e.allDay) tr("하루 종일", "All day") else "${hm(e.begin)}–${hm(e.end)}"
                l.addView(Ui.item(this, e.title.ifBlank { tr("(제목 없음)", "(No title)") }, time) {
                    try { startActivity(Intent(Intent.ACTION_VIEW, ContentUris.withAppendedId(CalendarContract.Events.CONTENT_URI, e.id))) } catch (_: Exception) {}
                }, Ui.lp(top = Ui.dp(this, 4)))
            }
        }

        // 폰의 다음 알람
        section(r, tr("폰의 다음 알람", "Next alarm on your phone"))
        val next = getSystemService(AlarmManager::class.java).nextAlarmClock
        if (next == null) r.addView(Ui.text(this, tr("맞춰 둔 알람이 없어요.", "No alarm is set."), color = R.color.sub), Ui.lp(top = Ui.dp(this, 8)))
        else {
            val at = Instant.ofEpochMilli(next.triggerTime).atZone(zone)
            val day = when (at.toLocalDate()) {
                LocalDate.now(zone) -> tr("오늘", "Today")
                LocalDate.now(zone).plusDays(1) -> tr("내일", "Tomorrow")
                else -> at.format(DateTimeFormatter.ofPattern(tr("M월 d일 E", "MMM d, E"), if (I18n.ko) Locale.KOREAN else Locale.ENGLISH))
            }
            val who = if (next.showIntent?.creatorPackage == packageName) tr("아이콘펫 알람", "IconPet alarm") else tr("시계 앱 등 다른 앱", "Clock app or another app")
            r.addView(Ui.item(this, "$day ${hm(next.triggerTime)}", who), Ui.lp(top = Ui.dp(this, 4)))
        }
        r.addView(Ui.text(this, tr("시계 앱 알람의 목록을 보거나 끄는 건 안드로이드가 다른 앱에 열어 주지 않아 못 해요. 가장 가까운 알람 시각만 보여요.", "Android doesn't let other apps list or turn off clock-app alarms. Only the nearest alarm time is shown."), 13f, R.color.sub), Ui.lp(top = Ui.dp(this, 8)))

        // 펫 알람
        section(r, tr("펫 알람", "Pet alarms"))
        val alarms = Store.alarms(this)
        if (alarms.isEmpty()) r.addView(Ui.text(this, tr("아직 없어요.", "None yet."), color = R.color.sub), Ui.lp(top = Ui.dp(this, 8)))
        for (a in alarms) {
            r.addView(Ui.item(this, a.time(), tr("${a.name} · ${Alarm.daysLabel(a.days)} · ${a.taps}번 눌러 끄기", "${a.name} · ${Alarm.daysLabel(a.days)} · ${a.taps} taps to turn off") + if (a.on) "" else tr(" · 꺼짐", " · Off")) {
                startActivity(Intent(this, AlarmActivity::class.java).putExtra("id", a.id))
            }, Ui.lp(top = Ui.dp(this, 4)))
        }
        r.addView(Ui.button(this, tr("+ 알람 더하기", "+ Add alarm")) { startActivity(Intent(this, AlarmActivity::class.java)) }, Ui.lp(top = Ui.dp(this, 12)))
    }
}
