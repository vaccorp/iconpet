package kr.co.vaccorp.mypet

import android.Manifest
import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.provider.CalendarContract
import android.util.Log
import java.time.LocalDate
import java.time.ZoneId

/**
 * 폰 캘린더(삼성·구글 — 폰에 이어진 모든 캘린더) 읽기. 다음 알릴 때 하나만 AlarmManager 로 맞춤(폰을 깨우지 않음 —
 * 화면이 꺼져 있으면 켜질 때 옴). 일정이 바뀐 것은 PetService 의 ContentObserver 가 알려 줌. 몇 분마다 다시 읽지 않음.
 */
object Cal {
    fun allowed(c: Context) = c.checkSelfPermission(Manifest.permission.READ_CALENDAR) == PackageManager.PERMISSION_GRANTED

    fun query(c: Context, from: Long, to: Long): List<Ev> {
        if (!allowed(c)) return emptyList()
        val uri = CalendarContract.Instances.CONTENT_URI.buildUpon().also {
            ContentUris.appendId(it, from)
            ContentUris.appendId(it, to)
        }.build()
        val cols = arrayOf(CalendarContract.Instances.EVENT_ID, CalendarContract.Instances.BEGIN, CalendarContract.Instances.END, CalendarContract.Instances.TITLE, CalendarContract.Instances.ALL_DAY)
        val out = ArrayList<Ev>()
        try {
            c.contentResolver.query(uri, cols, "${CalendarContract.Instances.VISIBLE}=1", null, "${CalendarContract.Instances.BEGIN} ASC")?.use { k ->
                while (k.moveToNext()) out.add(Ev(k.getLong(0), k.getLong(1), k.getLong(2), k.getString(3) ?: "", k.getInt(4) == 1))
            }
        } catch (e: Exception) {
            Log.w(PetService.TAG, "캘린더 못 읽음: ${e.message}")
        }
        return out
    }

    /** 오늘(이 폰 시각대) 일정 */
    fun today(c: Context): List<Ev> {
        val z = ZoneId.systemDefault()
        val d = LocalDate.now(z)
        return query(c, d.atStartOfDay(z).toInstant().toEpochMilli(), d.plusDays(1).atStartOfDay(z).toInstant().toEpochMilli())
    }

    private fun pi(c: Context) = PendingIntent.getBroadcast(c, 4, Intent(c, CalReceiver::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

    /** 다음 알릴 때를 맞춤(뒤 스레드에서) — 꺼져 있거나 권한이 없거나 펫이 꺼져 있으면 지움(위젯 방식은 펫을 끌 일이 없어 늘 켜 둠) */
    fun schedule(c: Context) {
        val am = c.getSystemService(AlarmManager::class.java)
        if (!Store.calOn(c) || !allowed(c) || !(PetService.running || !Store.overOn(c))) { am.cancel(pi(c)); return }
        val now = System.currentTimeMillis()
        val lead = Store.calLead(c) * 60_000L
        // 앞으로 8일(시작 전 알림이 그 안에 걸림). 그 뒤 일정은 그때 가까워져 일정이 바뀌거나 앱이 다시 켜질 때 잡힘
        val n = Agenda.nextAlert(query(c, now - 3_600_000, now + 8 * 86_400_000L), now, lead, Store.calDone(c))
        if (n == null) { am.cancel(pi(c)); return }
        try {
            am.setExact(AlarmManager.RTC, n.first, pi(c))
            Log.i(PetService.TAG, "일정 알림 맞춤: ${(n.first - now) / 1000}초 뒤")
        } catch (e: SecurityException) {
            am.set(AlarmManager.RTC, n.first, pi(c))
        }
    }

    /** 알릴 때가 됨 → 그때 일정들을 펫 말풍선으로(위젯 방식은 시스템 알림으로), 다음 것을 맞춤 */
    fun fire(c: Context) {
        if (!Store.calOn(c) || !allowed(c)) return
        val now = System.currentTimeMillis()
        val lead = Store.calLead(c) * 60_000L
        val due = Agenda.due(query(c, now - 86_400_000, now + lead + 86_400_000), now, lead, Store.calDone(c))
        val z = ZoneId.systemDefault()
        val svc = PetService.live
        val widget = !Store.overOn(c)
        val shown = ArrayList<Ev>()
        for (e in due) {
            val uri = ContentUris.withAppendedId(CalendarContract.Events.CONTENT_URI, e.id)
            if (svc == null && widget) {
                val tap = PendingIntent.getActivity(c, ("cal:" + e.key).hashCode(), Intent(Intent.ACTION_VIEW, uri).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
                if (PetWork.notifyAlert(c, tr("일정", "Event"), Agenda.say(e, z), tap, "cal:" + e.key)) shown.add(e)
            } else if (svc != null) {
                svc.say(tr("일정", "Event"), Agenda.say(e, z), { svc.openUri(uri) }, "cal")
                shown.add(e)
            }
        }
        // 실제로 알린 것만 적음 — 말풍선을 맡길 펫 서비스가 없거나 알림이 꺼져 있으면 적지 않음(켜지면 다시 맞춤)
        if (shown.isNotEmpty()) Store.addCalDone(c, shown.map { it.key }, now)
        schedule(c)
    }
}

class CalReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        val p = goAsync()
        Thread {
            try { Cal.fire(c.applicationContext) } finally { p.finish() }
        }.start()
    }
}
