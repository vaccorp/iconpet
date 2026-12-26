package kr.co.vaccorp.mypet

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.media.ToneGenerator
import android.os.Build
import android.os.VibrationAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.util.Log
import java.time.ZoneId

/**
 * 깨우기 알람: 가장 먼저 울릴 알람 하나만 AlarmManager.setAlarmClock 으로 맞춤(정확한 시각, 폰을 깨움).
 * 울리면 다음 것을 다시 맞춤. 몇 분마다 확인하는 타이머는 없음.
 */
object Wake {
    const val A_FIRE = "kr.co.vaccorp.mypet.ALARM"
    /** 울리는 중 알림을 밀어 지움(안드로이드 14 부터 계속 알림도 지워짐) → 다시 올림(펫을 눌러야 꺼지는 알람이라 알림이 길잡이) */
    const val A_NOTE_GONE = "kr.co.vaccorp.mypet.ALARM_NOTE_GONE"
    const val CH = "alarm"
    const val NOTE = 2
    const val CH_QUIET = "alarm_quiet"

    private fun firePi(c: Context, ids: String?) = PendingIntent.getBroadcast(
        c, 1, Intent(c, AlarmReceiver::class.java).setAction(A_FIRE).putExtra("ids", ids),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    /** 알람을 고치거나 울린 뒤·폰을 다시 켠 뒤·시각대가 바뀐 뒤 부름 */
    fun schedule(c: Context) {
        val am = c.getSystemService(AlarmManager::class.java)
        val n = Alarm.next(Store.alarms(c), System.currentTimeMillis(), ZoneId.systemDefault())
        if (n == null) {
            am.cancel(firePi(c, null))
            Log.i(PetService.TAG, "알람 없음")
            return
        }
        val show = PendingIntent.getActivity(c, 3, Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)
        try {
            am.setAlarmClock(AlarmManager.AlarmClockInfo(n.first, show), firePi(c, n.second.joinToString(",") { it.id }))
            Log.i(PetService.TAG, "알람 맞춤: ${n.second.joinToString { it.time() }} (${(n.first - System.currentTimeMillis()) / 1000}초 뒤)")
        } catch (e: SecurityException) {
            Log.w(PetService.TAG, "정확한 알람 권한 없음: ${e.message}")
        }
    }

    fun channel(c: Context) {
        c.getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CH, tr("깨우기 알람", "Wake-up alarm"), NotificationManager.IMPORTANCE_HIGH).apply {
                description = tr("펫을 정한 횟수만큼 눌러야 꺼지는 알람", "Alarm that stops after you tap the pet a set number of times")
                // 소리·진동은 앱이 알람 음량으로 직접(알림 소리로 울리면 한 번만 울림)
                setSound(null, null)
                enableVibration(false)
                setShowBadge(false)
                lockscreenVisibility = Notification.VISIBILITY_PUBLIC
            },
        )
        c.getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CH_QUIET, tr("깨우기 알람(화면이 떠 있을 때)", "Wake-up alarm (screen on)"), NotificationManager.IMPORTANCE_LOW).apply { setSound(null, null); enableVibration(false); setShowBadge(false) },
        )
    }

    /** 잠금 화면 위 전체 화면을 쓸 수 있는지(안드로이드 14 부터 사람이 끌 수 있음) */
    fun canFullScreen(c: Context): Boolean =
        Build.VERSION.SDK_INT < 34 || c.getSystemService(NotificationManager::class.java).canUseFullScreenIntent()

    fun notesOn(c: Context): Boolean = c.getSystemService(NotificationManager::class.java).areNotificationsEnabled()
}

/** 알람 시각이 됨 → 한 번만 알람은 끄고, 다음 것을 맞추고, 울림 */
class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        if (i.action == Wake.A_NOTE_GONE) { Ringer.renote(c.applicationContext); return }
        if (i.action != Wake.A_FIRE) return
        val ids = i.getStringExtra("ids")?.split(",")?.toSet() ?: emptySet()
        val list = Store.alarms(c)
        val due = list.filter { it.id in ids && it.on }
        if (due.any { it.days and 0x7F == 0 }) Store.saveAlarms(c, list.map { if (it.id in ids && it.days and 0x7F == 0) it.copy(on = false) else it })
        Wake.schedule(c)
        if (due.isEmpty()) return
        Ringer.start(c.applicationContext, due.joinToString(" · ") { it.name.ifBlank { tr("알람", "Alarm") } }, due.first().time(), due.maxOf { it.taps }.coerceAtLeast(1))
    }
}

/**
 * 울리는 중인 알람(프로세스에 하나). 알람 음량으로 되풀이 소리 + 진동 + 잠금 화면 위 전체 화면 알림(펫 화면).
 * 펫을 taps 번 눌러야 멈춤. 울림 상태는 메모리에만.
 */
object Ringer {
    @Volatile var ringing = false
        private set
    @Volatile var left = 0
        private set
    var name = ""
        private set
    var time = ""
        private set
    private var mp: MediaPlayer? = null
    private var tone: ToneGenerator? = null
    /**
     * 진동을 건 그 진동기: 안드로이드는 진동기 사본마다
     * 표(토큰)를 따로 들고, cancel() 은 같은 사본이 건 진동만 멈춤. 켤 때는 앱 문맥, 끌 때는 알람 화면(Activity) 문맥으로
     * 새 사본을 받아 cancel() 이 헛돌았음 → 건 사본을 들고 있다가 그것으로 멈춤
     */
    private var vib: Vibrator? = null

    fun start(c: Context, name: String, time: String, taps: Int) {
        if (ringing) { left = maxOf(left, taps); this.name = name; this.time = time; note(c); return }
        ringing = true
        left = taps
        this.name = name
        this.time = time
        Log.i(PetService.TAG, "알람 울림: $time · ${taps}번")
        sound(c)
        vibrate(c.applicationContext, true)
        Wake.channel(c)
        note(c)
        // 화면이 켜져 쓰는 중이면 전체 화면 알림이 위 띠로만 나옴 → 바로 펫 화면을 열어 봄(다른 앱 위 표시 권한이 있으면 열림)
        try { c.startActivity(ringIntent(c)) } catch (e: Exception) { Log.i(PetService.TAG, "펫 화면 바로 못 엶: ${e.message}") }
    }

    /** 한 번 누름 → 남은 횟수. 0 이면 멈춤 */
    fun tap(c: Context): Int {
        if (!ringing) return 0
        left -= 1
        if (left <= 0) stop(c) else note(c)
        return left
    }

    /** 울림이 이미 끝났는데(프로세스가 다시 뜸) 남은 알림 */
    fun clearNote(c: Context) = c.getSystemService(NotificationManager::class.java).cancel(Wake.NOTE)

    fun stop(c: Context) {
        if (!ringing) return
        ringing = false
        left = 0
        try { mp?.stop() } catch (_: Exception) {}
        mp?.release(); mp = null
        tone?.stopTone(); tone?.release(); tone = null
        vibrate(c.applicationContext, false)
        c.getSystemService(NotificationManager::class.java).cancel(Wake.NOTE)
        Log.i(PetService.TAG, "알람 끔")
    }

    private fun ringIntent(c: Context) = Intent(c, RingActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_USER_ACTION)

    /** 알람 화면이 보이는 중이면 조용한 알림(위 띠가 화면 글을 가리지 않게), 아니면 전체 화면 알림 */
    @Volatile private var shown = false

    fun shown(c: Context, v: Boolean) {
        shown = v
        if (ringing) note(c)
    }

    /** 알림을 지웠어도 울리는 중이면 다시 올림 */
    fun renote(c: Context) {
        if (!ringing) return
        Log.i(PetService.TAG, "알람 알림 지워짐 → 다시 올림")
        note(c)
    }

    private fun note(c: Context) {
        val pi = PendingIntent.getActivity(c, 5, ringIntent(c), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val gone = PendingIntent.getBroadcast(c, 6, Intent(c, AlarmReceiver::class.java).setAction(Wake.A_NOTE_GONE), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = Notification.Builder(c, if (shown) Wake.CH_QUIET else Wake.CH)
            .setSmallIcon(R.drawable.ic_note)
            .setContentTitle("$time ${name}")
            .setContentText(tr("펫을 ${left}번 누르면 꺼져요", "Tap the pet $left more times to turn it off"))
            .setCategory(Notification.CATEGORY_ALARM)
            .setOngoing(true)
            .setAutoCancel(false)
            .setOnlyAlertOnce(true)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setContentIntent(pi)
            .setDeleteIntent(gone)
            .apply { if (!shown) setFullScreenIntent(pi, true) }
            .build()
        try { c.getSystemService(NotificationManager::class.java).notify(Wake.NOTE, n) } catch (e: Exception) { Log.w(PetService.TAG, "알람 알림 못 띄움: ${e.message}") }
    }

    private fun sound(c: Context) {
        val attrs = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()
        val uri = RingtoneManager.getActualDefaultRingtoneUri(c, RingtoneManager.TYPE_ALARM)
            ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
        try {
            mp = MediaPlayer().apply {
                setAudioAttributes(attrs)
                // 울리는 동안만 CPU 를 깨워 둠(화면을 쓰는 중이라 펫 화면이 안 떠도 소리가 끊기지 않게) — 끄면 놓음
                setWakeMode(c, android.os.PowerManager.PARTIAL_WAKE_LOCK)
                setDataSource(c, uri)
                isLooping = true
                prepare()
                start()
            }
        } catch (e: Exception) {
            // 잠금을 풀기 전(폰을 막 다시 켬)엔 소리 파일을 못 읽을 수 있음 → 알람 음량 삐 소리
            mp?.release(); mp = null
            Log.i(PetService.TAG, "알람 소리 파일 못 씀(${e.message}) → 삐 소리")
            try { tone = ToneGenerator(AudioManager.STREAM_ALARM, 100).apply { startTone(ToneGenerator.TONE_SUP_RINGTONE) } } catch (_: Exception) {}
        }
    }

    private fun vibrate(c: Context, on: Boolean) {
        if (!on) {
            // 건 사본으로 멈춤(같은 표). 혹시 모를 앱 문맥 사본도 한 번 더
            vib?.cancel(); vib = null
            c.getSystemService(VibratorManager::class.java)?.defaultVibrator?.cancel()
            Log.i(PetService.TAG, "알람 진동 멈춤")
            return
        }
        val v = c.getSystemService(VibratorManager::class.java)?.defaultVibrator ?: return
        if (!v.hasVibrator()) return
        vib?.cancel()
        vib = v
        v.vibrate(VibrationEffect.createWaveform(longArrayOf(0, 800, 600), 0), VibrationAttributes.createForUsage(VibrationAttributes.USAGE_ALARM))
    }
}
