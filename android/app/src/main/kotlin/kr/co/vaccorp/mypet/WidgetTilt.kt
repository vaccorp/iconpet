package kr.co.vaccorp.mypet

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.hardware.display.DisplayManager
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.util.Log
import android.view.Display
import android.view.Surface

/**
 * 위젯 방식의 기울기.
 *
 * 예전 '다른 앱 위' 방식은 상시 서비스(PetService)가 화면이 켜져 있는 동안 중력 센서(없으면 가속도 + 거르기)를 들어
 * 펫이 기울어진 쪽 끝으로 미끄러지고 몸을 돌렸다(위치·흔들기 센서는 처음부터 안 씀). 위젯 방식엔 상시 서비스가 없고,
 * 안드로이드 9부터 뒤에 있는 앱은 센서 값을 못 받는다 → 위젯에서 기울여도 아무 일이 없었다.
 *
 * 이제: 사람이 위젯 펫을 누른 그때(안드로이드가 뒤에서 서비스를 켜게 해 주는 때)부터 1분 동안만 짧게 듣는다.
 * 기울이면 칸 안 왼쪽·오른쪽 끝으로 걸어가고, 화면이 꺼지거나 1분이 지나면 저절로 끔(다시 누르면 1분 더).
 * 듣는 동안은 안드로이드 규칙상 알림이 하나 보인다(조용한 알림 · [끄기]).
 */
class WidgetTilt : Service() {
    companion object {
        private const val A_START = "start"
        private const val A_STOP = "stop"
        private const val CH = "widget_tilt"
        private const val NOTE = 7311
        /** 누른 뒤 듣는 시간 */
        const val LISTEN_MS = 60_000L
        /** 같은 쪽이 이만큼 이어져야 움직임(흔들림에 왔다 갔다 하지 않게) */
        private const val HOLD_MS = 400L

        /** 위젯 펫을 누른 때 부름. 안드로이드가 막으면(뒤에서 못 켬) 까닭만 남기고 넘어감 */
        fun start(c: Context) {
            try {
                c.startForegroundService(Intent(c, WidgetTilt::class.java).setAction(A_START))
            } catch (e: Exception) {
                Log.w(PetWork.TAG, "위젯 기울기 못 켬: ${e.javaClass.simpleName} ${e.message ?: ""}")
            }
        }

        fun stop(c: Context) {
            try { c.stopService(Intent(c, WidgetTilt::class.java)) } catch (_: Exception) {}
        }
    }

    private val h = Handler(Looper.getMainLooper())
    private var tilt: TiltSensor? = null
    private var lastDir = 0
    private var wantDir = 0
    private var stopped = false

    private val fire = Runnable {
        if (wantDir == lastDir) return@Runnable
        lastDir = wantDir
        if (lastDir == 0) return@Runnable
        val app = applicationContext
        val dir = lastDir
        PetWork.io.execute {
            try { PetWidget.slide(app, dir) } catch (e: Throwable) { Log.w(PetWork.TAG, "위젯 기울기 못 옮김: ${e.message}") }
        }
    }

    private val timeUp = Runnable { finish("1분 지남") }

    private val screen = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {
            if (i.action == Intent.ACTION_SCREEN_OFF) finish("화면 꺼짐")
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CH, tr("위젯 펫 기울기", "Widget pet tilt"), NotificationManager.IMPORTANCE_MIN).apply {
                setShowBadge(false)
                description = tr("위젯 펫을 누른 뒤 1분 동안 폰 기울기를 볼 때", "While the phone's tilt is read for 1 minute after tapping the widget pet")
            },
        )
        registerReceiver(screen, IntentFilter(Intent.ACTION_SCREEN_OFF), RECEIVER_NOT_EXPORTED)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        // 켠 뒤 몇 초 안에 알림을 붙여야 함(안드로이드 규칙) — 끄라는 부름이어도 먼저 붙이고 끔
        try {
            startForeground(NOTE, note(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } catch (e: Exception) {
            Log.w(PetWork.TAG, "위젯 기울기 못 켬(알림): ${e.javaClass.simpleName} ${e.message ?: ""}")
            stopSelf()
            return START_NOT_STICKY
        }
        if (intent?.action == A_STOP) { finish("끄기 누름"); return START_NOT_STICKY }
        if (!Store.widgetOn(this) || !Store.tiltOn(this)) { finish("위젯 방식 아님 또는 기울기 끔"); return START_NOT_STICKY }
        stopped = false
        val t = tilt ?: TiltSensor(this, h) { gx, gy ->
            val d = WidgetPlan.tiltDir(gx, gy)
            if (d != wantDir) {
                wantDir = d
                h.removeCallbacks(fire)
                h.postDelayed(fire, HOLD_MS)
            }
        }.also { tilt = it }
        if (!t.available()) { finish("기울기 센서 없음"); return START_NOT_STICKY }
        t.sensitivity = Store.tiltSense(this) / 100f
        t.rotation = getSystemService(DisplayManager::class.java)?.getDisplay(Display.DEFAULT_DISPLAY)?.rotation ?: Surface.ROTATION_0
        val was = t.active
        t.setActive(true)
        h.removeCallbacks(timeUp)
        h.postDelayed(timeUp, LISTEN_MS)
        Log.i(PetWork.TAG, "위젯 기울기 듣기 ${if (was) "1분 더" else "시작"}(민감도 ${Store.tiltSense(this)}%)")
        return START_NOT_STICKY
    }

    private fun finish(why: String) {
        if (stopped) return
        stopped = true
        h.removeCallbacks(fire)
        h.removeCallbacks(timeUp)
        tilt?.setActive(false)
        Log.i(PetWork.TAG, "위젯 기울기 끝: $why")
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    override fun onDestroy() {
        h.removeCallbacks(fire)
        h.removeCallbacks(timeUp)
        tilt?.setActive(false)
        try { unregisterReceiver(screen) } catch (_: Exception) {}
        super.onDestroy()
    }

    private fun note(): Notification {
        val off = PendingIntent.getService(
            this, 1, Intent(this, WidgetTilt::class.java).setAction(A_STOP),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return Notification.Builder(this, CH)
            .setSmallIcon(R.drawable.ic_note)
            .setContentTitle(tr("위젯 펫이 기울기를 보는 중", "Widget pet is reading tilt"))
            .setContentText(tr("1분 뒤 저절로 꺼져요 · 펫을 다시 누르면 1분 더", "Stops by itself in 1 minute · tap the pet again for 1 more minute"))
            .setOngoing(true)
            .setShowWhen(false)
            .addAction(Notification.Action.Builder(null, tr("끄기", "Turn off"), off).build())
            .build()
    }
}
