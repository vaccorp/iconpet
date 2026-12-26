package kr.co.vaccorp.mypet

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.database.ContentObserver
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import android.widget.LinearLayout

/**
 * 삼성 설정 화면 위 안내 띠(0.4.8).
 * [바로 끄러 가기]를 누르면 설정 화면을 열고, 그 위에 지금 할 한 단계만 크게 보여 준다. 설정 값은 읽기만(ContentObserver) —
 * 꺼지는 순간 "다 됐어요 ✓" → 띠를 없애고 아이콘펫으로 돌아온다. 30초 넘게 변화가 없으면 띠는 작게 접힘.
 * 다른 앱 위 그리기 권한이 없으면 같은 글을 알림으로 보여 줌. 설정 값을 바꾸거나 화면을 대신 누르지 않는다.
 */
object SamsungGuide {
    /** 설정이 꺼지는 순간을 한 번만 알리는 지켜보기(읽기만 — 시험은 값 읽는 길을 바꿔 끼움) */
    class Watch(private val read: () -> List<String?>, private val onDone: () -> Unit) {
        var finished = false; private set
        fun check() {
            if (finished) return
            if (SamsungTip.turnedOff(read())) { finished = true; onDone() }
        }
    }

    const val COLLAPSE_MS = 30_000L
    const val DONE_MS = 2_000L
    private const val CH = "samsung_guide"
    private const val NOTE = 4707
    private const val ACT_CLOSE = "kr.co.vaccorp.mypet.GUIDE_CLOSE"

    private val ui by lazy { Handler(Looper.getMainLooper()) }
    private var app: Context? = null
    private var watch: Watch? = null
    private var observer: ContentObserver? = null
    private var band: View? = null
    private var step = SamsungTip.Step.HOME
    private var collapsed = false
    private var done = false
    private val collapseTask = Runnable { collapsed = true; android.util.Log.d(PetService.TAG, "설정 안내 접힘"); paint() }

    /** 단계별 큰 글(지금 해야 할 한 가지) */
    fun now(step: SamsungTip.Step): String = when (step) {
        SamsungTip.Step.HOME -> tr("① '유용한 기능'을 눌러요 ↓", "① Tap 'Advanced features' ↓")
        SamsungTip.Step.ADV -> tr("② '모션 및 제스처'를 눌러요 ↓", "② Tap 'Motions and gestures' ↓")
        SamsungTip.Step.MOTION -> tr("③ '두 번 눌러 화면 끄기'를 꺼요 ↓", "③ Turn off 'Double tap to turn off screen' ↓")
    }
    fun order(): String = tr("① 유용한 기능 → ② 모션 및 제스처 → ③ 두 번 눌러 화면 끄기", "① Advanced features → ② Motions and gestures → ③ Double tap to turn off screen")
    fun doneText(): String = tr("다 됐어요 ✓", "All done ✓")

    /** 설정 화면을 열고 안내 시작(앱 화면에서 [바로 끄러 가기]) */
    fun go(a: android.app.Activity) {
        val st = SamsungTip.open(a) ?: return
        start(a.applicationContext, st)
    }

    private fun start(c: Context, st: SamsungTip.Step) {
        stop()
        app = c; step = st; collapsed = false; done = false
        val w = Watch({ SamsungTip.current(c) }) { finish() }
        watch = w
        val o = object : ContentObserver(ui) { override fun onChange(selfChange: Boolean) { w.check() } }
        observer = o
        for (k in SamsungTip.KEYS) for (u in listOf(Settings.System.getUriFor(k), Settings.Secure.getUriFor(k), Settings.Global.getUriFor(k))) {
            try { c.contentResolver.registerContentObserver(u, false, o) } catch (e: Exception) { /* 못 지켜봄 */ }
        }
        try { c.startForegroundService(Intent(c, GuideService::class.java)) } catch (e: Exception) { /* 서비스 없이 */ }
        paint()
        ui.postDelayed(collapseTask, COLLAPSE_MS)
        ui.postDelayed(remind, 8_000L)
    }

    private fun finish() {
        done = true
        android.util.Log.d(PetService.TAG, "설정 안내 끝: 꺼짐")
        ui.removeCallbacks(collapseTask); ui.removeCallbacks(remind)
        paint()
        val c = app ?: return
        // 다른 앱 위 창이 보이는 동안은 뒤에서도 앱 화면을 앞으로 올릴 수 있음
        try { c.startActivity(Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)) } catch (e: Exception) { /* 알림으로 */ }
        ui.postDelayed({ stop() }, DONE_MS)
    }

    /** 띠(또는 알림)와 지켜보기를 모두 거둠 */
    fun stop() {
        ui.removeCallbacksAndMessages(null)
        val c = app
        observer?.let { try { c?.contentResolver?.unregisterContentObserver(it) } catch (e: Exception) { } }
        observer = null; watch = null
        band?.let { try { c?.getSystemService(WindowManager::class.java)?.removeView(it) } catch (e: Exception) { } }
        band = null
        try { c?.stopService(Intent(c, GuideService::class.java)) } catch (e: Exception) { }
        try { c?.getSystemService(NotificationManager::class.java)?.cancel(NOTE) } catch (e: Exception) { }
    }

    private fun paint() {
        val c = app ?: return
        if (Settings.canDrawOverlays(c)) paintBand(c)
        try { c.getSystemService(NotificationManager::class.java).notify(NOTE, buildNote(c)) } catch (e: Exception) { /* 알림 권한 없음 */ }
    }

    private fun paintBand(c: Context) {
        val wm = c.getSystemService(WindowManager::class.java)
        band?.let { try { wm.removeView(it) } catch (e: Exception) { } }
        val v = build(c)
        val lp = WindowManager.LayoutParams(
            WindowManager.LayoutParams.MATCH_PARENT, WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
            PixelFormat.TRANSLUCENT,
        ).apply { gravity = Gravity.TOP; y = Ui.dp(c, 40); horizontalMargin = 0.03f }
        try { wm.addView(v, lp); band = v } catch (e: Exception) { band = null; android.util.Log.w(PetService.TAG, "설정 안내 띠 못 띄움: $e") }
    }

    private fun build(c: Context): View {
        val ok = done
        val edge = if (ok) R.color.ok else R.color.warn
        val box = Ui.col(c).apply {
            val pad = Ui.dp(c, if (collapsed && !ok) 10 else 16)
            setPadding(pad, pad, pad, pad)
            background = GradientDrawable().apply {
                cornerRadius = Ui.dp(c, 16).toFloat()
                setColor(c.getColor(if (ok) R.color.accentSoft else R.color.warnSoft)); setStroke(Ui.dp(c, 2), c.getColor(edge))
            }
            elevation = Ui.dp(c, 8).toFloat()
        }
        when {
            ok -> box.addView(Ui.phrase(Ui.text(c, doneText(), 22f, R.color.ok, bold = true)).apply { gravity = Gravity.CENTER })
            collapsed -> {
                val r = Ui.row(c, 8)
                r.addView(Ui.phrase(Ui.text(c, now(step), 13.5f, R.color.ink, bold = true)), Ui.lp(0, weight = 1f))
                r.addView(Ui.text(c, tr("닫기", "Close"), 13f, R.color.sub, bold = true).apply {
                    setOnClickListener { stop() }; setPadding(Ui.dp(c, 8), Ui.dp(c, 6), Ui.dp(c, 8), Ui.dp(c, 6))
                })
                box.addView(r)
                box.setOnClickListener { collapsed = false; paint(); ui.postDelayed(collapseTask, COLLAPSE_MS); ui.postDelayed(remind, 8_000L) }
            }
            else -> {
                box.addView(Ui.phrase(Ui.text(c, now(step), 20f, R.color.ink, bold = true)))
                box.addView(Ui.phrase(Ui.text(c, order(), 12.5f, R.color.ink2)), Ui.lp(top = Ui.dp(c, 6)))
                val r = Ui.row(c, 8).apply { gravity = Gravity.END or Gravity.CENTER_VERTICAL }
                r.addView(Ui.button(c, tr("닫기", "Close")) { stop() }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT))
                box.addView(r, Ui.lp(top = Ui.dp(c, 8)))
            }
        }
        return box
    }

    /**
     * 알림(앞서 도는 서비스의 알림이기도 함): 안드로이드가 설정 앱 화면에서는 다른 앱 위 창(띠)을 숨겨(탭재킹 막기, 에뮬레이터로 확인)
     * 설정 화면 위에서도 보이는 길은 시스템 알림이라 같은 글을 화면 위로 떠오르는 알림(소리·진동 없음)으로도 보여 줌.
     * 안내가 도는 동안 서비스 알림으로 남아 있고, 눌러서 앱으로 돌아올 수 있음
     */
    fun buildNote(c: Context): Notification {
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CH, tr("설정 안내", "Settings guide"), NotificationManager.IMPORTANCE_HIGH).apply {
            setShowBadge(false); setSound(null, null); enableVibration(false)
        })
        val open = PendingIntent.getActivity(c, NOTE, Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        return Notification.Builder(c, CH).setSmallIcon(R.drawable.ic_note)
            .setContentTitle(if (done) doneText() else now(step))
            .apply { if (!done) setContentText(order()) }
            .addAction(Notification.Action.Builder(null, tr("닫기", "Close"),
                PendingIntent.getService(c, NOTE + 1, Intent(c, GuideService::class.java).setAction(ACT_CLOSE), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)).build())
            .setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
            .setOnlyAlertOnce(false).setAutoCancel(true).setContentIntent(open).setOngoing(!done).build()
    }

    /** 처음 몇 번은 알림이 다시 떠올라 눈에 띄게(접히기 전까지 8초마다) */
    private val remind = object : Runnable {
        override fun run() {
            if (collapsed || done) return
            paint()
            ui.postDelayed(this, 8_000L)
        }
    }

    /** 지켜보는 동안 프로세스를 붙들어 두는 서비스(앱 화면 안 보여도 꺼짐을 놓치지 않게) */
    class GuideService : android.app.Service() {
        override fun onBind(i: Intent?): android.os.IBinder? = null
        override fun onStartCommand(i: Intent?, f: Int, id: Int): Int {
            if (i?.action == ACT_CLOSE) { stop(); stopSelf(); return START_NOT_STICKY }
            val n = buildNote(this)
            if (android.os.Build.VERSION.SDK_INT >= 34) startForeground(NOTE, n, android.content.pm.ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
            else startForeground(NOTE, n)
            return START_NOT_STICKY
        }
    }
}
