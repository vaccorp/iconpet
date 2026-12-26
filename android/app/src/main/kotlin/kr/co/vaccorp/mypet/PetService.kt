package kr.co.vaccorp.mypet

import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.ComponentCallbacks
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.hardware.display.DisplayManager
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.util.Log
import android.view.Display
import android.view.Surface
import android.view.WindowInsets
import android.view.WindowManager
import android.widget.Toast
import java.io.File
import java.util.concurrent.Executors
import kotlin.math.hypot
import kotlin.math.roundToInt

/**
 * 상시 서비스 하나(알림 하나). 펫 창을 띄우고 움직임을 돌림.
 * 화면이 꺼지거나 펫을 숨기면 타이머를 모두 멈춤(0 프레임). 위치·마이크·깨우기 잠금은 쓰지 않음.
 * 센서는 '기울기로 움직이기'를 켰고 펫이 보일 때만(가속도 하나).
 */
class PetService : Service() {
    companion object {
        const val TAG = "mypet"
        private const val CH = "pets"
        private const val NOTE = 1
        const val A_HIDE = "kr.co.vaccorp.mypet.HIDE"
        const val A_SHOW = "kr.co.vaccorp.mypet.SHOW"
        const val A_STOP = "kr.co.vaccorp.mypet.STOP"
        const val A_RELOAD = "kr.co.vaccorp.mypet.RELOAD"
        const val A_IMPORT = "kr.co.vaccorp.mypet.IMPORT"
        /** 재기(시험)용 — 내보내지 않은 서비스라 이 앱·시스템만 부름 */
        const val A_HOLD = "kr.co.vaccorp.mypet.HOLD"
        const val A_STATS = "kr.co.vaccorp.mypet.STATS"
        /** 펫 하나의 크기를 바꿈(extra "pet") — 그 펫 창만 새로 만듦 */
        const val A_SIZE = "kr.co.vaccorp.mypet.SIZE"
        /** 알리미 설정이 바뀜(일정 알림·앱 알림 켬/끔) */
        const val A_ALERTS = "kr.co.vaccorp.mypet.ALERTS"
        /** 기울기 움직임 설정이 바뀜 */
        const val A_TILT = "kr.co.vaccorp.mypet.TILT"
        /** 펫이 다닐 구역이 바뀜 */
        const val A_ZONE = "kr.co.vaccorp.mypet.ZONE"
        /** 앱에 따라 숨기기/보이기 설정이 바뀜 */
        const val A_APPS = "kr.co.vaccorp.mypet.APPS"
        /** 시험용: 알람 하나 맞추기·일정/앱 알림 켜기·말풍선 */
        const val A_TEST = "kr.co.vaccorp.mypet.TEST"
        /** 말풍선 보이는 시간 */
        const val SAY_MS = 8_000L

        /** 돌고 있는 서비스(알리미가 말풍선을 맡김) — 같은 프로세스 안에서만 */
        @Volatile var live: PetService? = null

        /** 아이콘펫 자기 화면(설정·오늘·새 알람·고르기)이 앞에 있는 수 — 화면 스레드에서만 바꿈 */
        private var screens = 0

        /** 자기 화면 onResume(true)·onPause(false): 앞에 있는 동안 다른 앱 위 펫을 치워 단추·글을 가리지 않게 */
        fun screen(on: Boolean) {
            screens = (screens + if (on) 1 else -1).coerceAtLeast(0)
            if (Log.isLoggable(TAG, Log.DEBUG)) Log.d(TAG, "앞 화면 ${if (on) "들어옴" else "나감"}(남은 ${screens})")
            live?.recover()
        }
        const val CHANGED = "kr.co.vaccorp.mypet.CHANGED"
        const val HIDE_MS = 30 * 60_000L
        /** 펫 키(dp) */
        const val BODY_DP = 64

        @Volatile var running = false

        fun start(c: Context, action: String? = null, pet: String? = null) {
            // 홈 배경·위젯 방식(0.4.0 기본): 상시 서비스를 띄우지 않음 — 같은 일을 서비스 없이 뒤에서 조용히(PetWork).
            // 다른 앱 위 창(over)은 권한 있는 사람용으로 남긴 것(화면에서는 뺌)
            if (!Store.overOn(c)) { PetWork.handle(c, action, pet); return }
            // 다른 앱 위 펫이 바뀌면 홈 화면 위젯도 같이 새로 그림(위젯을 같이 올려 둔 사람)
            if (action == A_RELOAD || action == A_SIZE || action == A_IMPORT) PetWidget.updateAll(c)
            c.startForegroundService(Intent(c, PetService::class.java).setAction(action).apply { if (pet != null) putExtra("pet", pet) })
        }

        fun changed(c: Context) = c.sendBroadcast(Intent(CHANGED).setPackage(c.packageName))
        /** '최근 앱'을 연 뒤 이만큼 지나면(앱을 고르지 않고 홈으로 돌아온 때 — 알림이 없음) 다시 홈으로 봄 */
        const val OVERVIEW_MAX = 6_000L
    }

    lateinit var windowContext: Context
        private set
    private lateinit var wm: WindowManager
    private val h = Handler(Looper.getMainLooper())
    private val io = Executors.newSingleThreadExecutor { r -> Thread({ android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_BACKGROUND); r.run() }, "pet-io") }
    private val pets = ArrayList<Pet>()
    private var packs: Map<String, Pack> = emptyMap()
    var room = Room(1080f, 2000f, 0f)
        private set
    @Volatile private var paused = false
    private var hidden = false
    private var ticking = false
    private var lastTrim = 0L
    private var hold: Act? = null
    @Volatile private var destroyed = false
    private lateinit var tilt: TiltSensor
    private var tiltOn = true
    private var tiltSense = 1f
    private var tiltGx = 0f
    private var tiltGy = 1f
    private var kickedGx = 0f
    private var kickedGy = 1f

    override fun onBind(intent: Intent?): IBinder? = null

    /** 다른 앱 위 방식이 아닌데 켜짐(안드로이드가 예전 서비스를 다시 살린 때 등) → 창·센서·구역 아무것도 안 띄우고 바로 끝냄 */
    private var widgetMode = false

    override fun onCreate() {
        super.onCreate()
        if (!Store.overOn(this)) {
            widgetMode = true
            // 앞 서비스 규칙(켠 뒤 알림 하나)만 지키고 onStartCommand 가 곧바로 끝냄
            getSystemService(NotificationManager::class.java).createNotificationChannel(
                NotificationChannel(CH, tr("펫", "Pet"), NotificationManager.IMPORTANCE_LOW).apply { setShowBadge(false); description = tr("펫이 화면에 나와 있는 동안", "While the pet is on screen") },
            )
            return
        }
        running = true
        live = this
        val dm = getSystemService(DisplayManager::class.java)
        windowContext = createWindowContext(dm.getDisplay(Display.DEFAULT_DISPLAY), WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, null)
        wm = windowContext.getSystemService(WindowManager::class.java)
        tiltOn = Store.tiltOn(this)
        tiltSense = Store.tiltSense(this) / 100f
        tilt = TiltSensor(this, h) { gx, gy ->
            tiltGx = gx; tiltGy = gy
            if (hypot(gx - kickedGx, gy - kickedGy) > 0.15f) {
                kickedGx = gx; kickedGy = gy
                if (pets.any { it.shown && it.brain.act != Act.FALL }) kick()
            }
        }
        windowContext.registerComponentCallbacks(object : ComponentCallbacks {
            override fun onConfigurationChanged(c: Configuration) {
                val was = room
                measure()
                updateRotation()
                // 화면 크기가 실제로 바뀔 때만(돌림·폴드 접고 폄) 끄던 펫을 놓음 — 어둡게·글자 크기 바뀜엔 그대로 끔
                if (room != was) letGoAll("화면 크기 바뀜")
                kick()
                // 점검표: 폴드 접고 폄·돌림 뒤 새 크기로 다시 돎(서비스가 살아 이 줄을 적음)
                if (room != was) Checks.mark(this@PetService, "fold", "${room.w.toInt()}×${room.floor.toInt()} 로 다시 돎")
            }
            @Deprecated("") override fun onLowMemory() { Sprites.trim(SystemClock.uptimeMillis() + Sprites.KEEP_MS * 2, inUse()) }
        })
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(CH, tr("펫", "Pet"), NotificationManager.IMPORTANCE_LOW).apply { setShowBadge(false); description = tr("펫이 화면에 나와 있는 동안", "While the pet is on screen") },
        )
        foreground() // 못 올리면 onStartCommand 가 끝냄
        // 1분 확인(TIME_TICK): 화면 켜짐 알림을 놓쳐 멈춘 채 남지 않게 — 1분에 한 번 받는 시스템 알림이라 따로 깨우지 않음
        val f = IntentFilter().apply { addAction(Intent.ACTION_SCREEN_OFF); addAction(Intent.ACTION_SCREEN_ON); addAction(Intent.ACTION_USER_PRESENT); addAction(Intent.ACTION_TIME_TICK) }
        registerReceiver(screen, f, RECEIVER_NOT_EXPORTED)
        // 시스템만 보내는 알림(안드로이드 12+ 앱은 못 보냄) — 시스템 알림이라 내보낸 받는 곳으로
        registerReceiver(sysDialogs, IntentFilter(Intent.ACTION_CLOSE_SYSTEM_DIALOGS), RECEIVER_EXPORTED)
        paused = !shouldRun()
        covered = screens > 0 // 설정 화면에서 켰으면 그 화면을 나갈 때 나옴
        measure()
        reload()
        dm.registerDisplayListener(displays, h) // 펫을 띄운 뒤에 듣기(화면 바뀜으로 다시 돎)
        importInbox()
        if (!paused) { startTick(); startGuard(); pollApps() }
        alerts()
        // 스스로 새 판 받기(Update.kt): 켤 때 한 번 + 1시간마다 잡(직접 까는 판만)
        Updater.schedule(this)
        Updater.kick(this)
        // 홈 화면 위젯은 펫 대신 '돌아다녀요' 칸(누르면 펫이 반가워함)으로 — 같은 펫을 두 번 보이지 않게
        PetWidget.updateAll(this)
    }

    override fun onDestroy() {
        if (widgetMode) { homeThread.quitSafely(); super.onDestroy(); return }
        running = false
        destroyed = true
        if (live === this) live = null
        endBubble()
        says.clear()
        calObs?.let { contentResolver.unregisterContentObserver(it) }; calObs = null
        Cal.schedule(this) // running=false → 일정 알림 지움
        PetWidget.updateAll(this) // 위젯 칸: 누르면 앱 열기로
        stopTick()
        syncTilt()
        h.removeCallbacksAndMessages(null)
        homeThread.quitSafely()
        homeOk = false
        dropImeWatch()
        try { unregisterReceiver(screen) } catch (_: Exception) {}
        try { unregisterReceiver(sysDialogs) } catch (_: Exception) {}
        try { getSystemService(DisplayManager::class.java).unregisterDisplayListener(displays) } catch (_: Exception) {}
        removeWindows()
        Sprites.drop(null)
        io.shutdownNow()
        changed(this)
        super.onDestroy()
    }

    override fun onStartCommand(i: Intent?, flags: Int, startId: Int): Int {
        if (widgetMode || !Store.overOn(this)) {
            // 홈 배경·위젯 방식: 다른 앱 위 펫·구역·기울기를 돌리지 않음
            if (foreground()) stopForeground(STOP_FOREGROUND_REMOVE)
            Log.i(TAG, "홈 배경 방식이라 다른 앱 위 펫을 띄우지 않음(${i?.action ?: "다시 켜짐"})")
            stopSelf()
            return START_NOT_STICKY
        }
        if (!foreground()) {
            // 앞 서비스로 못 올림(안드로이드가 뒤에서 다시 켠 때 등) → 조용히 끝냄. 앱을 열거나 폰을 다시 켜면 다시 켜짐
            stopSelf()
            return START_NOT_STICKY
        }
        when (i?.action) {
            A_STOP -> {
                with(Store) { petsOn = false }
                stopForeground(STOP_FOREGROUND_REMOVE)
                stopSelf()
                return START_NOT_STICKY
            }
            A_HIDE -> setHidden(true)
            A_SHOW -> setHidden(false)
            A_RELOAD -> reload()
            A_SIZE -> if (i.getIntExtra("size", 0) == 0 && i.getStringExtra("pet") != null) {
                // 메뉴의 [−][+] 를 빨리 여러 번 눌러도 창은 한 번만 새로 만듦(마지막 크기로)
                sizeWant.add(i.getStringExtra("pet")!!)
                h.removeCallbacks(sizeLater); h.postDelayed(sizeLater, 250)
            } else {
                // 메뉴는 크기를 저장한 뒤 그 펫 id 만 보냄. 시험은 size 를 같이 보내면 그 펫(없으면 모두)에 저장하고 바꿈
                val ids = i.getStringExtra("pet")?.let { listOf(it) } ?: pets.map { it.conf.id }
                val size = i.getIntExtra("size", 0)
                if (size > 0) ids.forEach { id -> Store.update(this, id) { it.copy(size = PetConf.clampSize(size)) } }
                ids.forEach { resize(it) }
            }
            A_IMPORT -> importInbox()
            A_ALERTS -> alerts()
            A_TILT -> { syncTilt(); kick() }
            A_ZONE -> { measure(); letGoAll("구역 바뀜"); Log.i(TAG, "구역 ${Store.zone(this).kind} → $room"); kick() }
            A_APPS -> { homesNow = null; pollApps() }
            A_TEST -> test(i)
            A_HOLD -> {
                hold = when (i.getStringExtra("act")) { "walk" -> Act.WALK; "idle" -> Act.IDLE; else -> null }
                i.getIntExtra("pets", 0).takeIf { it > 0 }?.let { ensurePets(it) }
                // 시험: 이 이름이 든 묶음만 한 마리씩(쉼표로 여럿)
                i.getStringExtra("packs")?.let { want -> onlyPacks(want.split(',').map { it.trim() }.filter { it.isNotEmpty() }) }
                pets.forEach { it.brain.hold = hold }
                Log.i(TAG, "hold=${hold} pets=${pets.size}")
            }
            A_STATS -> Log.i(TAG, "stats pets=${pets.size} shown=${pets.count { it.shown }} paused=$paused ticking=$ticking hidden=$hidden covered=$covered " +
                "interactive=${getSystemService(android.os.PowerManager::class.java).isInteractive} locked=${getSystemService(KeyguardManager::class.java).isKeyguardLocked} " +
                "appHidden=${!homeOk} home=${homeWhy.replace(' ', '_')} fg=$fgApp revived=$revived tilt=$tiltOn zone=${Store.zone(this).kind} " +
                "sprites=${Sprites.bytes() / 1024}KB drawn=${pets.sumOf { it.drawn }} acts=${pets.joinToString { it.brain.act.name }} arts=${pets.joinToString { it.artNow() }} " +
                "feet=${pets.joinToString { "${it.footY()}" }} floor=${room.floor.roundToInt()} room=${room.left.roundToInt()},${room.top.roundToInt()},${room.w.roundToInt()},${room.floor.roundToInt()} wins=${pets.joinToString { "${it.lp.width}x${it.lp.height}" }} sizes=${pets.joinToString { "${it.conf.id}:${it.conf.size}" }} " +
                // 펫 창 가로 자리(멈춤 시험: 오래 두는 동안 실제로 자리를 옮기는지)
                "xs=${pets.joinToString(",") { "${it.lp.x}" }} ys=${pets.joinToString(",") { "${it.lp.y}" }} degs=${pets.joinToString(",") { "%.1f".format(it.brain.tiltDeg) }} " +
                // 키보드 윗변(0 = 없음) · 기울기 거른 값
                "ime=$imeTop g=${"%.2f".format(tiltGx)},${"%.2f".format(tiltGy)}")
        }
        with(Store) { petsOn = true }
        return START_STICKY
    }

    // ---- 알림 하나: [30분 숨기기 / 다시 보이기]·[구역]·[끄기]

    private fun pi(action: String) = PendingIntent.getService(this, action.hashCode(), Intent(this, PetService::class.java).setAction(action), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)

    private fun note(): Notification {
        val n = pets.size
        val text = when {
            !Settings.canDrawOverlays(this) -> tr("'다른 앱 위에 표시'를 켜면 펫이 나와요 — 눌러서 켜기", "Turn on 'Display over other apps' to show the pet. Tap to turn on")
            // 홈 화면인지 알 길이 없으면 펫을 띄우지 않음
            !AppWatch.allowed(this) -> tr("'사용 정보 접근'을 켜면 홈 화면에 펫이 나와요 — 눌러서 켜기", "Turn on 'Usage access' to show the pet on your home screen. Tap to turn on")
            packs.isEmpty() -> tr("펫을 넣는 중이에요", "Adding your pets…")
            hidden -> { val back = java.time.Instant.ofEpochMilli(System.currentTimeMillis() + (hideUntil - SystemClock.elapsedRealtime()).coerceAtLeast(0)).atZone(java.time.ZoneId.systemDefault()).toLocalTime().let { "%02d:%02d".format(it.hour, it.minute) }; tr("30분 숨김 — ${back}에 다시 나와요", "Hidden for 30 min. Back at $back") }
            else -> tr("펫 ${n}마리 · 홈 화면에서만 놀아요", "$n pet${if (n == 1) "" else "s"} · only plays on the home screen")
        }
        lastNote = "$text|$hidden"
        // 누르면 앱 — 막힌 권한이 있으면 앱이 그 설정 화면을 바로 엶(MainActivity EXTRA_FIX)
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK).putExtra(MainActivity.EXTRA_FIX, true),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        return Notification.Builder(this, CH)
            .setSmallIcon(R.drawable.ic_note)
            .setContentTitle(tr("아이콘펫", "IconPet"))
            .setContentText(text)
            .setOngoing(true)
            .setShowWhen(false)
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(null, if (hidden) tr("다시 보이기", "Show again") else tr("30분 숨기기", "Hide for 30 min"), pi(if (hidden) A_SHOW else A_HIDE)).build())
            // 다닐 구역을 바로 — 구역 화면
            .addAction(Notification.Action.Builder(null, tr("구역", "Zone"), PendingIntent.getActivity(this, 7, Intent(this, ZoneActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)).build())
            .addAction(Notification.Action.Builder(null, tr("끄기", "Turn off"), pi(A_STOP)).build())
            .build()
    }

    private fun foreground(): Boolean = try {
        if (Build.VERSION.SDK_INT >= 34) startForeground(NOTE, note(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        else startForeground(NOTE, note())
        Checks.mark(this, "fg", "올림")
        Checks.clearFix(this)
        true
    } catch (e: Exception) {
        Log.w(TAG, "앞 서비스로 못 올림: ${e.message}")
        Checks.mark(this, "fg", "못 켬 · ${e.javaClass.simpleName}")
        false
    }

    /** 마지막으로 올린 알림 글 — 같으면 다시 올리지 않음(잇기 기다리는 동안 10초마다 다시 올려 알림 읽기까지 깨우던 것) */
    private var lastNote = ""

    private fun renote() {
        val before = lastNote
        val n = note()
        if (lastNote != before) getSystemService(NotificationManager::class.java).notify(NOTE, n)
    }

    // ---- 화면 켜짐·꺼짐
    //
    // 화면을 껐다 켜도 멈춰 있지 않게:
    // 예전엔 '화면이 켜져 있고 잠금이 풀려 있을 때'만 돌아, 잠금 값(isKeyguardLocked)·잠금 풂 알림(USER_PRESENT)이 기기마다
    // 다르게 오면 멈춤이 풀리지 않았음 → 펫이 굳고(멈춤) 말풍선이 안 나오고(멈춘 동안 미룸) 크기를 바꾼 펫이 안 그려지고
    // 놓은 펫이 그 자리에 섬(타이머 없음 — 끄는 동안만 손가락 따라 그림). 이제는 화면 켜짐만 봄: 잠금 화면 동안은 펫 창이
    // 잠금 화면 뒤에 가려 보이지 않을 뿐 그대로 돎(그 몇 초의 작은 그림 몇 장). 다시 돌 때 펫 창을 새로 띄우고(창이 그리기를
    // 멈춘 채 남지 않게), 도는 동안 3초마다 박자·그리기가 멈췄는지 보고(지킴이), 1분마다 화면이 켜졌는데 멈춰 있는지 봄.

    private val screen = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {
            if (i.action == Intent.ACTION_TIME_TICK) { hideExpired(); recheck("1분 확인"); return }
            Log.i(TAG, "화면 알림 ${i.action?.substringAfterLast('.')} · 잠금=${km.isKeyguardLocked} · 멈춤=$paused")
            when (i.action) {
                Intent.ACTION_SCREEN_OFF -> pause()
                Intent.ACTION_SCREEN_ON -> resume("화면 켬")
                Intent.ACTION_USER_PRESENT -> {
                    // 잠금 화면 뒤에서 미뤄 둔 그리기는 셈하지 않음(풀자마자 지킴이가 창을 괜히 새로 띄우지 않게)
                    pets.forEach { it.view.askedAt = 0L }
                    resume("잠금 풂")
                }
            }
        }
    }

    /**
     * '최근 앱' 화면. 런처가 그리는 화면이라 사용 정보 이벤트로는 홈과 같아 보임 →
     * 시스템이 시스템 창을 닫으라며 보내는 알림(CLOSE_SYSTEM_DIALOGS, 까닭 recentapps)을 받아 숨기고, 다른 앱이 앞에 나오거나
     * 홈 키(까닭 homekey)·화면 꺼짐까지 숨긴 채 둠(애매하면 숨김). 0 = 최근 앱 아님.
     * 앱을 고르지 않고 뒤로·빈 곳 누름으로 홈에 돌아오면 아무 알림도 없어 펫이 계속 숨어 있게 됨 →
     * OVERVIEW_MAX 가 지나면 최근 앱이 끝난 것으로 봄(최근 앱 화면을 그보다 오래 보면 그 위에 펫이 다시 보일 수 있음 — 남은 일로 적음)
     */
    @Volatile private var overviewAt = 0L

    private val sysDialogs = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) {
            val why = i.getStringExtra("reason") ?: return
            Log.i(TAG, "시스템 창 닫기 알림 · $why")
            when (why) {
                "recentapps" -> { overviewAt = System.currentTimeMillis(); setHome(false, "최근 앱") }
                "homekey" -> overviewAt = 0L
                else -> return
            }
            fastUntil = SystemClock.uptimeMillis() + 1_500
            if (!paused) pollApps()
        }
    }

    private val pm by lazy { getSystemService(android.os.PowerManager::class.java) }
    private val km by lazy { getSystemService(KeyguardManager::class.java) }

    /** 화면이 켜져 있음 = 펫이 돌아야 함(잠금 화면이어도 — 펫 창은 잠금 화면 뒤에 가림) */
    private fun shouldRun() = pm.isInteractive

    /** 화면 상태가 바뀜(켬·끔·폴드 접고 폄): 알림을 놓쳐도 맞춤 */
    private val displays = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(id: Int) {}
        override fun onDisplayRemoved(id: Int) {}
        override fun onDisplayChanged(id: Int) {
            if (id == Display.DEFAULT_DISPLAY) {
                updateRotation()
                recheck("화면 바뀜")
            }
        }
    }

    /** 화면 켜짐과 멈춤이 어긋났으면 맞춤(화면 바뀜·1분 확인·지킴이) */
    fun recheck(why: String) {
        if (destroyed) return
        val on = shouldRun()
        if (paused && on) resume(why) else if (!paused && !on) { Log.i(TAG, "화면 꺼짐을 놓쳐 멈춤($why)"); pause() }
    }

    /** 손가락이 펫에 닿음 = 화면이 켜져 있고 펫이 보임 → 멈춰 있었으면 바로 다시 돎(다른 값을 묻지 않음) */
    fun wake(why: String) {
        if (destroyed || !paused) return
        // 지금 누르는 창은 그대로 둠(새로 띄우면 손짓이 끊겨 뗌을 못 받음) — 다른 창이 그리기를 멈췄으면 지킴이가 살림
        resume(why, fresh = false)
    }

    // ---- 지킴이: 도는 동안 3초마다 — 박자(타이머)가 멈췄거나 펫 창이 그리기를 멈췄으면 다시 살림(타이머 하나, 화면 꺼지면 멈춤)

    private var lastBeat = 0L
    /** 지킴이가 살린 횟수(시험·진단) */
    private var revived = 0

    private val guard = object : Runnable {
        override fun run() {
            if (destroyed || paused) return
            val now = SystemClock.uptimeMillis()
            if (!pm.isInteractive) { Log.i(TAG, "화면 꺼짐을 놓쳐 멈춤(지킴이)"); pause(); return }
            syncTilt() // 잠금 화면 → 풂(알림을 놓쳐도) 때 센서를 켬
            if (shouldTick() && (!ticking || now - lastBeat > 3000)) {
                revived++
                Log.w(TAG, "박자가 멈춤을 봄(${if (ticking) "${now - lastBeat}ms 안 뜀" else "꺼져 있음"}) → 다시 켬")
                stopTick(); startTick()
            }
            // 잠금 화면 동안은 기기마다 그리기를 미루는 일이 있어 보지 않음
            if (!km.isKeyguardLocked) for (p in pets.toList()) {
                val w = p.drawWaitMs(now)
                if (p.shown && w > 2500) {
                    revived++
                    Log.w(TAG, "펫 창이 그리기를 멈춤을 봄(${w}ms) → 창을 새로 띄움")
                    readd(p)
                }
            }
            h.postDelayed(this, 3000)
        }
    }

    private fun startGuard() {
        h.removeCallbacks(guard)
        h.postDelayed(guard, 3000)
    }

    /** 박자가 돌아야 하는 때 */
    private fun shouldTick() = !paused && !hidden && !blocked() && pets.any { it.shown }

    /** 펫 창 하나를 빼고 다시 띄움(그리기가 멈춘 창 — 새 창은 지금 화면 상태로 시작) */
    private fun readd(p: Pet) {
        try { wm.removeViewImmediate(p.view) } catch (_: Exception) {}
        p.shown = false
        p.view.askedAt = 0L
        p.view.visibility = android.view.View.VISIBLE
        showWindows()
    }

    /**
     * 누르거나 끄던 펫을 놓음. 화면이 꺼지거나(전원 단추·시간 초과·폴드 접기) 창을 치우면 시스템이 펫 창에
     * 손 뗌을 보내지 않아, 펫이 '들린 그림'으로 공중·벽 가장자리에 굳던 것
     */
    private fun letGoAll(why: String) {
        val n = pets.count { it.letGo(room) }
        if (n > 0) Log.i(TAG, "끄던 펫 놓음($why) ${n}마리")
    }

    private fun pause() {
        if (!paused) Log.i(TAG, "멈춤(화면 꺼짐)")
        paused = true
        overviewAt = 0L
        letGoAll("화면 꺼짐")
        // 다시 켤 땐 홈 화면인지 새로 본 뒤에 보임(기본은 숨김)
        setHome(false, "화면 꺼짐")
        hh.removeCallbacksAndMessages(null)
        h.removeCallbacks(guard)
        stopTick()
        syncTilt()
        endBubble()
        h.removeCallbacks(nextSay)
        // 꺼진 동안은 지금 보이는 동작 말고 모두 놓음(켤 때 필요한 것만 다시 풂)
        Sprites.trim(SystemClock.uptimeMillis() + Sprites.KEEP_MS * 2, inUse())
    }

    private fun resume(why: String, fresh: Boolean = true) {
        if (!paused || destroyed) return
        paused = false
        hideExpired()
        Log.i(TAG, "다시 돎($why)")
        val now = SystemClock.uptimeMillis()
        pets.forEach { it.last = now }
        // 꺼진 동안 폴드를 접거나 폈을 수 있어 화면 크기를 다시 읽고, 펫 창은 새로 띄움(꺼질 때의 창이 그리기를 멈춘 채 남지 않게)
        measure()
        if (fresh) for (p in pets) if (p.shown) { try { wm.removeViewImmediate(p.view) } catch (_: Exception) {}; p.shown = false; p.view.askedAt = 0L }
        showWindows()
        startTick()
        startGuard()
        syncImeWatch()
        homesNow = null // 꺼진 동안 기본 홈(런처)을 바꿨을 수 있음
        pollApps()
        h.removeCallbacks(nextSay)
        h.postDelayed(nextSay, 1500)
    }

    // ---- 그리기 타이머(펫 모두 한 타이머) — 펫마다 그 동작의 fps 를 넘지 않게 다음 깰 때를 고름

    private val tick = object : Runnable {
        override fun run() {
            if (!ticking) return
            val now = SystemClock.uptimeMillis()
            lastBeat = now
            var next = 500L
            for (p in pets) if (p.shown) next = minOf(next, p.step(now, room, tiltGx, tiltGy, tiltOn, tiltSense))
            socialStep(now)
            if (bubble != null) placeBubble()
            // 20초마다: 안 쓰는 그림 놓기 · 화면 크기 다시 읽기(어둡게 바꿈·폴드 펼침 때 아래 줄 높이를 잠깐 0 으로 읽는 일이 있음)
            if (now - lastTrim > 20_000) { lastTrim = now; Sprites.trim(now, inUse()); measureOnly() }
            h.postDelayed(this, next)
        }
    }

    // 펫끼리: 던진 펫에 맞으면 아야 → 잇달아 맞으면 도망, 걷다 마주치면 가끔 인사 — 펫 둘 이상일 때(Social)
    private val social = Social()
    private var socialAt = 0L
    private fun socialStep(now: Long) {
        val dt = if (socialAt == 0L) 0f else (now - socialAt) / 1000f
        socialAt = now
        val list = pets.filter { it.shown }
        if (list.size < 2) return
        for (e in social.step(dt, list.map { Social.Who(it.conf.id, it.brain, it.body.toFloat(), it.half) }, room)) Log.i(TAG, "펫끼리 $e")
    }

    private fun inUse(): Set<Frames> = pets.mapNotNull { it.cur }.toSet()

    private fun startTick() {
        if (ticking || paused || hidden || blocked() || pets.none { it.shown }) { syncTilt(); return }
        ticking = true
        lastBeat = SystemClock.uptimeMillis()
        syncTilt()
        h.post(tick)
    }

    private fun stopTick() {
        ticking = false
        h.removeCallbacks(tick)
        syncTilt()
    }

    private fun updateRotation() {
        val r = getSystemService(DisplayManager::class.java)?.getDisplay(Display.DEFAULT_DISPLAY)?.rotation
            ?: windowContext.display?.rotation ?: Surface.ROTATION_0
        if (::tilt.isInitialized) tilt.rotation = r
    }

    private fun syncTilt() {
        if (!::tilt.isInitialized) return
        tiltOn = Store.tiltOn(this)
        tiltSense = Store.tiltSense(this) / 100f
        val want = tiltOn && !destroyed && !paused && !hidden && !blocked() && pm.isInteractive && !km.isKeyguardLocked && pets.any { it.shown }
        tilt.sensitivity = tiltSense
        if (want) updateRotation()
        tilt.setActive(want)
        if (!want) {
            tiltGx = 0f; tiltGy = 1f; kickedGx = 0f; kickedGy = 1f
        }
    }

    /** 점검표: 기울기를 듣는 중인지 · 듣기 시작한 때 · 마지막으로 값을 받은 때(elapsedRealtime) */
    class TiltNow(val active: Boolean, val since: Long, val lastAt: Long)

    fun tiltNow() = if (::tilt.isInitialized) TiltNow(tilt.active, tilt.since, tilt.lastAt) else TiltNow(false, 0L, 0L)

    /** 그림이 다 풀렸거나 손가락을 놓음 → 바로 한 번 */
    fun kick() {
        if (!ticking) { if (!paused) startTick(); return }
        h.removeCallbacks(tick)
        h.post(tick)
    }

    // ---- 화면 크기(돌림·폴드 펼침 때 다시)

    private val remeasure = Runnable { measureOnly() }

    /** 화면 전체(상태 줄·내비게이션 줄 안쪽) — 구역은 이 안에서 고름 */
    var screenRoom = Room(1080f, 2000f, 0f)
        private set

    private fun measureOnly() {
        val m = wm.currentWindowMetrics
        val ins = m.windowInsets.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
        val b = m.bounds
        screenRoom = Room((b.width() - ins.right).toFloat(), (b.height() - ins.bottom).toFloat(), ins.top.toFloat(), ins.left.toFloat())
        // 구역: 아래(기본)·위·왼쪽·오른쪽·직접 — 띠 두께는 가장 큰 펫 몸 높이로
        val body = pets.maxOfOrNull { bodyOf(it.conf) }?.toFloat() ?: bodyPx().toFloat()
        room = Zones.room(screenRoom, Store.zone(this), body)
        updateRotation()
    }

    private fun measure() {
        measureOnly()
        // 설정이 바뀐 바로 그때는 값이 덜 맞을 수 있어 조금 뒤 한 번 더
        h.removeCallbacks(remeasure)
        h.postDelayed(remeasure, 1500)
    }

    // ---- 펫 창

    private fun bodyPx() = (BODY_DP * resources.displayMetrics.density).roundToInt()

    /** 이 펫의 몸 높이(점): 기본 키 × 사람이 고른 크기(%) */
    private fun bodyOf(c: PetConf) = (bodyPx() * PetConf.clampSize(c.size) / 100f).roundToInt().coerceAtLeast(8)

    private val sizeWant = LinkedHashSet<String>()
    private val sizeLater = Runnable { val ids = sizeWant.toList(); sizeWant.clear(); ids.forEach { resize(it) } }

    /** 두 손가락으로 고른 크기 → 저장하고 그 펫만 새 크기로 */
    fun pinchSize(p: Pet, size: Int) {
        val id = p.conf.id
        Store.update(this, id) { it.copy(size = PetConf.clampSize(size)) }
        Log.i(TAG, "두 손가락 크기 ${PetConf.clampSize(size)}%")
        h.post { resize(id) }
    }

    /**
     * 크기 바꿈: 그 펫만 창을 빼고 새 크기로 다시 만듦. 서 있던 자리(가로)는 그대로, 발은 바닥에.
     * 새 크기 그림(지금 동작)이 다 풀린 뒤에 바꿈 — 그동안 옛 크기로 그대로 보임(바꾸는 사이 펫이 사라지지 않게)
     */
    private fun resize(id: String) {
        if (destroyed) return
        val k = pets.indexOfFirst { it.conf.id == id }
        val c = Store.pets(this).firstOrNull { it.id == id } ?: return
        if (k < 0) { reload(); return }
        val old = pets[k]
        val p = packs[c.pack] ?: return
        // 새 펫은 바닥에서 쉬기로 시작 → 그 그림이 새 크기로 풀린 뒤 바꿈
        if (old.shown && !paused && !Sprites.ready(p, p.art("idle"), bodyOf(c), SystemClock.uptimeMillis()) { h.post { resize(id) } }) return
        if (bubblePet === old) endBubble()
        if (old.shown) { try { wm.removeViewImmediate(old.view) } catch (_: Exception) {}; old.shown = false }
        val pet = Pet(this, c, p, bodyOf(c))
        // 크기만 바뀜 → 서 있던 자리·벽·높이 그대로
        pet.brain.takeOver(old.brain, room, bodyOf(c).toFloat())
        pet.brain.hold = hold
        pets[k] = pet
        // 자리(발 x,y · 동작)를 전·후로 남김 — 시험(size_e2e.sh)이 크기를 바꿔도 자리가 그대로인지 봄
        Log.i(TAG, "크기 ${c.size}% · 몸 ${bodyOf(c)}점 · 자리 ${old.brain.x.roundToInt()},${old.brain.y.roundToInt()} ${old.brain.act} → ${pet.brain.x.roundToInt()},${pet.brain.y.roundToInt()} ${pet.brain.act}")
        // 구역 띠(위·왼쪽·오른쪽) 두께가 가장 큰 펫을 따름
        measureOnly()
        showWindows()
        kick()
        changed(this)
    }

    private fun reload() {
        if (destroyed) return
        endBubble()
        removeWindows()
        packs = PackIo.all(Store.packsRoot(this)).associateBy { it.id }
        var confs = Store.pets(this)
        // 펫 그림이 생겼는데 펫이 없으면 한 마리를 내놓음(묻지 않음)
        if (confs.isEmpty() && packs.isNotEmpty()) { Store.addPet(this, packs.values.first().id); confs = Store.pets(this) }
        // 서버에서 빠진 그림을 쓰던 펫은 다른 그림으로
        confs.filter { it.pack !in packs }.forEach { c -> packs.values.firstOrNull()?.let { p -> Store.update(this, c.id) { it.copy(pack = p.id) } } }
        confs = Store.pets(this)
        val old = pets.associateBy { it.conf.id }
        pets.clear()
        for (c in confs) {
            val p = packs[c.pack] ?: continue
            val pet = Pet(this, c, p, bodyOf(c))
            val prev = old[c.id]
            if (prev != null && prev.pack.id == p.id) pet.brain.takeOver(prev.brain, room, bodyOf(c).toFloat())
            else pet.brain.place(room.left + (room.w - room.left) * (0.2f + 0.6f * kotlin.random.Random.nextFloat()), room.floor, room)
            pet.brain.hold = hold
            pets.add(pet)
        }
        measureOnly()
        showWindows()
        renote()
        changed(this)
        PetWidget.updateAll(this)
    }

    private fun onlyPacks(words: List<String>) {
        val pick = words.mapNotNull { w -> packs.values.firstOrNull { it.name.contains(w) } }
        if (pick.isEmpty()) { Log.w(TAG, "시험 묶음을 못 찾음: $words"); return }
        Store.savePets(this, emptyList())
        pick.forEach { Store.addPet(this, it.id); Thread.sleep(2) }
        reload()
        pets.forEach { it.brain.hold = hold }
        Log.i(TAG, "시험 펫: ${pick.joinToString { it.name }}")
    }

    private fun ensurePets(n: Int) {
        val list = packs.values.toList()
        if (list.isEmpty()) return
        var confs = Store.pets(this)
        while (confs.size < n) { Store.addPet(this, list[confs.size % list.size].id); confs = Store.pets(this) }
        reload()
    }

    private fun showWindows() {
        if (destroyed) return
        if (hidden || blocked() || !Settings.canDrawOverlays(this)) { stopTick(); return }
        val now = SystemClock.uptimeMillis()
        for (p in pets) {
            if (p.conf.hidden || p.shown) continue
            try {
                p.render(now, room)
                p.view.askedAt = 0L
                wm.addView(p.view, p.lp)
                p.shown = true
                p.last = now
            } catch (e: Exception) {
                Log.w(TAG, "펫 창을 못 띄움: ${e.message}")
            }
        }
        startTick()
    }

    private fun removeWindows() {
        stopTick()
        letGoAll("펫 창 치움")
        for (p in pets) if (p.shown) { try { wm.removeViewImmediate(p.view) } catch (_: Exception) {}; p.shown = false }
    }

    // ---- 키보드: 키보드가 떠 있는 동안 펫을 치움
    //      (홈 화면 검색창 키보드 포함 — 예전엔 위 띠로 날아 올라갔는데 홈 검색창이 위에 있어 그 위를 가렸음).
    //      다른 앱의 키보드 높이는 바로 알 수 없어(접근성 안 씀 — 직접 까는 판에 넣으면 설치가 막힘) 폭 1점·화면 높이의 투명 창 하나를
    //      홈 화면일 때 띄워 두고(펫 창과 따로 — 펫을 치워도 남아 키보드가 내려가는 것을 앎) 그 창이 받는 키보드 자리(WindowInsets ime)로 앎.
    //      누름·초점을 받지 않고 투명도 0(손가락은 아래 앱으로 그대로)

    /** 키보드 보기 창을 둘 때: 서비스가 돌고 화면이 켜져 있고 홈 화면이 앞일 때만 */
    private fun syncImeWatch() {
        if (!destroyed && !paused && !hidden && homeOk && Settings.canDrawOverlays(this)) addImeWatch() else dropImeWatch()
    }

    /** 키보드 윗변(화면 점) — 0 이면 키보드 없음 */
    private var imeTop = 0
    private var imeView: android.view.View? = null

    private fun addImeWatch() {
        if (imeView != null || destroyed) return
        val v = android.view.View(windowContext)
        v.setOnApplyWindowInsetsListener { _, ins -> onIme(ins); ins }
        val lp = WindowManager.LayoutParams(
            1, WindowManager.LayoutParams.MATCH_PARENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            // NOT_FOCUSABLE + ALT_FOCUSABLE_IM: 초점은 안 받되 '키보드 아래에 놓일 창'이 됨 — 안드로이드는 창마다 자기보다
            // 위에 있는 창의 인셋만 주므로, 이게 없으면 키보드가 이 창 아래(앱 바로 위)에 붙어 키보드 높이가 안 옴
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_ALT_FOCUSABLE_IM or
                WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE or
                WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            android.graphics.PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = android.view.Gravity.TOP or android.view.Gravity.START
            fitInsetsTypes = 0
            layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
            alpha = 0f
            title = "pet-ime"
            windowAnimations = 0
        }
        try { wm.addView(v, lp); imeView = v } catch (e: Exception) { Log.w(TAG, "키보드 보기 창을 못 띄움: ${e.message}") }
    }

    private fun dropImeWatch() {
        imeView?.let { try { wm.removeViewImmediate(it) } catch (_: Exception) {} }
        imeView = null
        if (imeTop != 0) setIme(0)
    }

    private fun onIme(ins: WindowInsets) {
        val v = imeView ?: return
        val b = ins.getInsets(WindowInsets.Type.ime()).bottom
        val top = if (ins.isVisible(WindowInsets.Type.ime()) && b > 0) {
            // 창 아래 끝(화면 점). 키보드가 이미 떠 있을 때 처음 인셋은 재기·배치 전에 와서 높이가 0 → 화면 높이로(창은 화면 위 끝부터 끝까지)
            val bottom = if (v.height > 0) IntArray(2).also { v.getLocationOnScreen(it) }[1] + v.height
            else wm.currentWindowMetrics.bounds.height()
            (bottom - b).coerceAtLeast(1)
        } else 0
        // 키보드가 움직이는 동안 몇 점씩 바뀌는 건 넘김(구역은 덮느냐 마느냐만 봄)
        if ((top == 0) != (imeTop == 0) || kotlin.math.abs(top - imeTop) > 48) setIme(top)
    }

    private fun setIme(top: Int) {
        val was = blocked()
        imeTop = top
        Log.i(TAG, if (top > 0) "키보드 올라옴(윗변 $top) → 펫 치움" else "키보드 내려감")
        blockChanged(was)
    }

    fun move(p: Pet) {
        try { wm.updateViewLayout(p.view, p.lp) } catch (_: Exception) {}
    }

    // ---- 알람 울림 화면·아이콘펫 자기 화면이 앞에 있는 동안: 펫 창을 치움(그 화면의 글·단추를 가리지 않게) — 나가면 다시
    private var covered = false
    private var ringCover = false
    private val uncover = Runnable { setCovered(false) }

    /** 알람 울림 화면이 부름 */
    fun cover(v: Boolean) { h.post { ringCover = v; recover() } }

    /** 덮을 까닭이 있으면 바로 치우고, 없어지면 잠깐 뒤 다시(자기 화면끼리 넘어갈 때 깜빡이지 않게) */
    fun recover() {
        h.post {
            h.removeCallbacks(uncover)
            if (ringCover || screens > 0) setCovered(true) else h.postDelayed(uncover, 400)
        }
    }

    private fun setCovered(v: Boolean) {
        if (destroyed || covered == v) return
        val was = blocked()
        covered = v
        Log.i(TAG, if (v) "펫 치움(앞 화면)" else "앞 화면 나감")
        blockChanged(was)
        if (!v) pollApps()
    }

    /** 펫을 치울 까닭: 자기 화면·알람 화면이 앞(covered) · 홈 화면이 맨 위인 게 확실하지 않음(!homeOk) · 키보드가 떠 있음 */
    private fun blocked() = covered || !homeOk || imeTop > 0

    private fun blockChanged(was: Boolean) {
        val now = blocked()
        if (now == was) return
        if (now) { endBubble(); removeWindows() } else { showWindows(); h.removeCallbacks(nextSay); h.postDelayed(nextSay, 1500) }
    }

    // ---- 홈 화면에서만:
    //      기본은 숨김. 사용 정보 이벤트 흐름(앞에 나옴·멈춤·내려감)으로 지금 앞에 있는 화면이 모두 기본 홈 앱일 때만 보임(HomeGate).
    //      권한이 없거나·잠금 화면이거나·읽지 못하면 숨김. 읽기는 뒤 스레드(pet-home)가 스스로 차례를 잡아 돎 — 화면을 만진 뒤 1.5초는 0.016초,
    //      펫이 보이는 동안 0.04초(홈에 온 뒤·만진 뒤 10초) 또는 0.1초(가만히), 숨어 있을 땐 0.4초마다(돌아올 때 조금 늦어도 되고, 앱이 열릴 땐 빨라야 함). 숨김은 큰 스레드 줄 맨 앞에 넣어 펫 그리기에 밀리지 않게.
    //      아이콘을 누르면 런처가 먼저 멈추므로(PAUSED) 앱 화면이 다 열리기 전에 펫이 사라짐.
    //      접근성은 직접 까는 판에 넣으면 플레이 프로텍트가 설치를 막아 쓰지 않음(0.2.1).
    //      늦는 곳(헤드리스 에뮬레이터에서 잼): 안드로이드가 런처 멈춤(PAUSED)을 사용 정보에 적는 데 앱을 연 뒤 0.01~0.3초(시스템 쪽 —
    //      앱이 열리며 CPU 가 바쁠수록 늦음). 홈에서 연 '최근 앱'은 사용 정보로는 홈과 같아, 런처가 보내는 시스템 창 닫기 알림(recentapps)을
    //      받아야 숨음(에뮬레이터 0.5초쯤 뒤). 알림창은 펫 창 위를 덮어 따로 숨기지 않음.

    @Volatile private var homeOk = false
    @Volatile private var homeWhy = "아직 안 봄"
    @Volatile private var fgApp = ""
    @Volatile private var lastAllowed: Boolean? = null
    /** 화면을 만진 뒤 이때까지 촘촘히 봄(uptime ms) */
    @Volatile private var fastUntil = 0L
    /** 펫이 홈 화면에 보이기 시작한 때(uptime ms) — 그 뒤 10초는 촘촘히 읽음 */
    @Volatile private var homeAt = 0L
    // 우선순위: 앱이 열릴 땐 그 앱이 CPU 를 거의 다 써서, 낮은 우선순위(BACKGROUND)면 읽기가 밀림(에뮬레이터 L07 — 설정 앱 위에 0.5초)
    private val homeThread = android.os.HandlerThread("pet-home", android.os.Process.THREAD_PRIORITY_DISPLAY).also { it.start() }
    private val hh = Handler(homeThread.looper)
    // 아래는 hh 스레드에서만
    private var gate: HomeGate? = null
    private var gateFrom = 0L
    private var dedup = EvDedup()
    private var allowedAt = 0L
    private var allowedNow = false
    /** 넣은 이벤트 가운데 가장 늦은 때(currentTimeMillis) — 숨김이 이벤트보다 얼마나 늦었는지 기록 */
    private var newestEv = 0L
    /** 앞서 읽기 시작한 때(uptime) — 숨김 기록의 '앞 읽기와 간격' */
    private var lastRead = 0L
    /** 이번 읽기에서 홈 → 홈 아님으로 바꾼 이벤트(기록용 "종류 패키지 @벽시계ms") */
    private var flipEv = ""
    /** 기본 홈(사람이 런처를 바꾸면 새로) — A_APPS·화면 켬 때 다시 읽음 */
    @Volatile private var homesNow: Set<String>? = null

    /** 홈 화면인지 지금 바로 봄 → 그 뒤는 뒤 스레드가 결과를 보고 다음 차례를 잡음 */
    private fun pollApps() {
        if (destroyed || paused) return
        hh.removeCallbacks(homeTick)
        hh.postAtFrontOfQueue(homeTick)
    }

    private val homeTick = object : Runnable {
        override fun run() {
            if (destroyed || paused) return
            val up = SystemClock.uptimeMillis()
            val gap = if (lastRead > 0L) up - lastRead else -1L
            lastRead = up
            // 권한은 1초마다만 다시 봄(꺼지면 읽기가 실패해 그 사이에도 숨김)
            if (up - allowedAt > 1000 || !allowedNow) { allowedNow = AppWatch.allowed(this@PetService); allowedAt = up }
            val allowed = allowedNow
            if (allowed != lastAllowed) { lastAllowed = allowed; h.post { renote(); changed(this@PetService); PetWidget.updateAll(this@PetService) } }
            val ov = overviewAt
            if (ov > 0L && System.currentTimeMillis() - ov > OVERVIEW_MAX) { overviewAt = 0L; Log.i(TAG, "최근 앱 ${OVERVIEW_MAX / 1000}초 지남 — 끝난 것으로 봄") }
            val r = when {
                !allowed -> false to "사용 정보 접근 없음"
                km.isKeyguardLocked -> false to "잠금 화면"
                else -> readHome().let { if (overviewAt > 0L) false to "최근 앱" else it }
            }
            if (r.first != homeOk) {
                // 기록(시험용): 이벤트 뒤(폰 벽시계 — 에뮬레이터는 시계 맞춤으로 조금 어긋날 수 있음) · 읽는 데 · 앞 읽기와 간격 · 판단에서 치움까지
                val decided = SystemClock.uptimeMillis()
                val ev = (if (newestEv > 0L) "이벤트 뒤 ${System.currentTimeMillis() - newestEv}ms · " else "") +
                    (if (!r.first && flipEv.isNotEmpty()) "바꾼 이벤트 $flipEv · " else "")
                flipEv = ""
                val set = Runnable {
                    if (!(r.first && paused)) setHome(r.first, r.second, "${ev}읽기 ${decided - up}ms · 앞 읽기와 ${gap}ms · 판단→치움 ${SystemClock.uptimeMillis() - decided}ms")
                }
                // 숨김은 큰 스레드 줄 맨 앞에(펫 그리기 뒤로 밀리지 않게)
                if (r.first) h.post(set) else h.postAtFrontOfQueue(set)
            } else homeWhy = r.second
            hh.removeCallbacks(this)
            // 손가락을 댄 뒤 1.5초(아이콘을 누르면 곧 앱이 열림)는 한 화면 칸마다(16ms). 펫이 보이는 동안은 홈에 온 뒤·마지막으로 만진 뒤 10초까지
            // 40ms(홈에 오면 곧 앱을 엶 — 알림창에서 누른 앱은 손 댐을 못 받아 이 간격에 달림), 그 뒤 홈에 가만히 있으면 0.1초(읽기 한 번 1~3ms — 자원 아낌),
            // 숨어 있을 땐 0.4초. 홈이라고 막 판단한 차례도 40ms(큰 스레드가 homeOk 를 아직 안 바꿨어도 — 0.4초 간격이라 연락처 위에 1초).
            // 늘 0.1초로 두니 앱 열기 14번 중 8번이 0.3초를 넘김(40ms 땐 2번)
            val fresh = (r.first && !homeOk) || up - maxOf(homeAt, fastUntil - 1_500) < 10_000
            hh.postDelayed(this, when { !allowed -> 3000L; up < fastUntil -> 16L; r.first || homeOk -> if (fresh) 40L else 100L; else -> 400L })
        }
    }

    /** 사용 정보 이벤트를 앞서 읽은 곳부터(조금 겹쳐) 읽어 넣음 — hh 스레드 */
    private fun readHome(): Pair<Boolean, String> {
        val now = System.currentTimeMillis()
        val homes = homesNow ?: AppWatch.homes(this).also { homesNow = it }
        var g = gate
        if (g == null || g.homes != homes) {
            g = HomeGate(homes); gate = g; dedup = EvDedup()
            gateFrom = now - 12 * 3600_000L // 처음: 지난 12시간에서 지금 앞에 있는 화면을 셈
        }
        val from = gateFrom - EvDedup.MARGIN_MS
        flipEv = ""
        try {
            val ev = getSystemService(android.app.usage.UsageStatsManager::class.java).queryEvents(from, now + 1)
            val e = android.app.usage.UsageEvents.Event()
            while (ev.hasNextEvent()) {
                ev.getNextEvent(e)
                val pkg = e.packageName ?: continue
                val x = HomeGate.Ev(e.eventType, pkg, e.className ?: "", e.timeStamp)
                if (!dedup.fresh(x, from)) continue
                val was = g.home()
                g.feed(x)
                if (was && !g.home()) flipEv = "${x.type} ${x.pkg} @${x.at}"
                if (x.at > newestEv) newestEv = x.at
                // 최근 앱에서 다른 앱을 고름 → 최근 앱 끝(그 앱이 앞이라 어차피 숨김). 홈 앱이 다시 앞에 나온 것은 최근 앱 화면일 수 있어 셈하지 않음
                val ov = overviewAt
                if (ov > 0L && x.type == HomeGate.RESUMED && x.at >= ov && pkg !in homes) overviewAt = 0L
            }
        } catch (ex: Exception) {
            return false to "못 읽음 ${ex.javaClass.simpleName}"
        }
        gateFrom = now
        fgApp = g.front()
        return g.home() to g.why()
    }

    /** note = 걸린 시간 기록(시험용) */
    private fun setHome(v: Boolean, why: String, note: String = "") {
        homeWhy = why
        if (destroyed || homeOk == v) return
        val was = blocked()
        homeOk = v
        if (v) homeAt = SystemClock.uptimeMillis()
        // 펫 창부터 치우고(앱 위에 한 장도 안 남게) 기록·키보드 보기 창은 그다음
        blockChanged(was)
        Log.i(TAG, (if (v) "펫 보임(홈 화면)" else "펫 숨김($why)") + if (note.isNotEmpty()) " · $note" else "")
        syncImeWatch()
    }

    /** 펫 창 밖을 누름(홈 화면 아이콘 등) — 앱이 열릴 수 있어 1.5초 동안 촘촘히 봄 */
    fun outside() {
        if (destroyed || paused) return
        val up = SystemClock.uptimeMillis()
        val was = fastUntil > up
        fastUntil = up + 1500
        if (!was) pollApps()
    }

    private val unhide = Runnable { setHidden(false) }
    /** 30분 숨김이 끝나는 때(elapsedRealtime — 화면이 꺼져 잠든 동안도 셈. 타이머는 잠든 동안 멈춰 다시 켤 때 이것으로 봄) */
    private var hideUntil = 0L

    /** 30분이 지났는데 아직 숨어 있으면 다시 보임(화면을 켤 때·1분 확인) */
    private fun hideExpired() { if (hidden && SystemClock.elapsedRealtime() >= hideUntil) { Log.i(TAG, "30분 숨김 끝"); setHidden(false) } }

    /** ms: 숨길 시간(시험은 짧게) */
    private fun setHidden(v: Boolean, ms: Long = HIDE_MS) {
        hidden = v
        h.removeCallbacks(unhide)
        if (v) {
            hideUntil = SystemClock.elapsedRealtime() + ms
            removeWindows()
            h.postDelayed(unhide, ms)
            // 숨긴 동안은 풀어 둔 그림도 놓음
            Sprites.drop(null)
            endBubble()
            pets.forEach { it.view.frames = null }
        } else { showWindows(); h.removeCallbacks(nextSay); h.postDelayed(nextSay, 1500) }
        syncImeWatch()
        renote()
        changed(this)
    }

    // ---- 말풍선(일정·앱 알림): 펫 하나가 나와(반가운 몸짓) 머리 위에 띄움. 누르면 그 알림·일정을 엶.
    //      화면이 꺼져 있거나 숨김이면 메모리에 두었다가 보일 때 차례로. 보여 준 뒤에는 버림(파일·기록 없음)

    private class Say(val head: String, val text: String, val open: (() -> Unit)?, val kind: String)

    private val says = ArrayDeque<Say>()
    private var bubble: android.view.View? = null
    private var bubbleLp: WindowManager.LayoutParams? = null
    private var bubblePet: Pet? = null
    private var bubbleSay: Say? = null
    private val bubbleEnd = Runnable { endBubble(); h.postDelayed(nextSay, 600) }
    private val nextSay = Runnable { showSay() }

    /** 어느 스레드에서나 부름 */
    fun say(head: String, text: String, open: (() -> Unit)?, kind: String) {
        h.post {
            if (destroyed) return@post
            // 같은 곳(앱·일정)에서 온 것이 아직 안 보였으면 새것으로 바꿈(꺼진 동안 쌓인 알림이 줄줄이 나오지 않게)
            says.removeAll { it.kind == kind && it.head == head }
            says.addLast(Say(head, text, open, kind))
            if (bubble == null) showSay()
        }
    }

    private fun showSay() {
        if (destroyed || bubble != null || says.isEmpty()) return
        // 화면 꺼짐·숨김·권한 없음 → 켜질 때 다시(resume·setHidden 이 부름)
        if (paused || hidden || blocked() || !Settings.canDrawOverlays(this)) return
        val p = pets.filter { it.shown }.minByOrNull { if (it.brain.onGround) 0 else 1 }
        if (p == null) { Log.i(TAG, "말풍선 버림: 보이는 펫 없음"); says.clear(); return }
        val s = says.removeFirst()
        val (v, lp) = bubbleOf(s.head, s.text) { openSay() }
        bubble = v; bubbleLp = lp; bubblePet = p; bubbleSay = s
        // 펫이 나와 반가워하고, 말풍선이 떠 있는 동안은 그 자리에서 쉼(말풍선이 따라 뛰지 않게)
        p.brain.hold = Act.IDLE
        p.brain.tap("hello")
        placeBubble(add = true)
        Log.i(TAG, "말풍선 보임(${s.kind})")
        h.postDelayed(bubbleEnd, SAY_MS)
        kick()
    }

    /** 말풍선 창 하나(head 가 있으면 위에 작은 제목) — 데스크톱 말풍선과 같은 panel · line2 */
    private fun bubbleOf(head: String?, text: String, click: (() -> Unit)?): Pair<android.view.View, WindowManager.LayoutParams> {
        val c = windowContext
        val pad = Ui.dp(c, 12)
        val v = Ui.col(c).apply {
            setPadding(pad, Ui.dp(c, if (head != null) 8 else 7), pad, Ui.dp(c, if (head != null) 10 else 8))
            background = android.graphics.drawable.GradientDrawable().apply {
                cornerRadius = Ui.dp(c, 14).toFloat(); setColor(c.getColor(R.color.panel)); setStroke(1, c.getColor(R.color.line2))
            }
            if (head != null) addView(Ui.text(c, head, 12f, R.color.sub, bold = true))
            addView(Ui.text(c, text, 15f).apply { maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END })
            contentDescription = listOfNotNull(head, text).joinToString(" ")
            if (click != null) setOnClickListener { click() }
        }
        val maxW = minOf(Ui.dp(c, 260), (room.w - Ui.dp(c, 16)).toInt().coerceAtLeast(Ui.dp(c, 120)))
        v.measure(android.view.View.MeasureSpec.makeMeasureSpec(maxW, android.view.View.MeasureSpec.AT_MOST), android.view.View.MeasureSpec.makeMeasureSpec(0, android.view.View.MeasureSpec.UNSPECIFIED))
        val lp = WindowManager.LayoutParams(
            v.measuredWidth, v.measuredHeight,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
                // 펫 말(누를 것 없음)은 손가락이 아래 런처로 지나가게
                (if (click == null) WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE else 0),
            android.graphics.PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = android.view.Gravity.TOP or android.view.Gravity.START
            fitInsetsTypes = 0
            title = "pet-say"
            windowAnimations = 0
        }
        return v to lp
    }

    /** 펫이 잠깐 하는 말(찌르기 '아야!'·부끄럼) — 알림 말풍선이 떠 있으면 그쪽이 먼저(말하지 않음) */
    private fun pop(p: Pet, text: String, ms: Long = 1_600L) {
        if (destroyed || bubble != null || !p.shown || blocked() || paused || hidden) return
        val (v, lp) = bubbleOf(null, text, null)
        bubble = v; bubbleLp = lp; bubblePet = p; bubbleSay = null
        placeBubble(add = true)
        h.removeCallbacks(bubbleEnd)
        h.postDelayed(bubbleEnd, ms)
    }

    private fun placeBubble(add: Boolean = false) {
        val p = bubblePet ?: return
        val v = bubble ?: return
        val lp = bubbleLp ?: return
        val x = (p.centerX() - lp.width / 2).coerceIn(0, (room.w.toInt() - lp.width).coerceAtLeast(0))
        val y = (p.headY() - lp.height - Ui.dp(this, 4)).coerceAtLeast(room.top.toInt())
        if (!add && x == lp.x && y == lp.y) return
        lp.x = x; lp.y = y
        try { if (add) wm.addView(v, lp) else wm.updateViewLayout(v, lp) } catch (e: Exception) { Log.w(TAG, "말풍선 창 못 띄움: ${e.message}"); if (add) { bubble = null; bubblePet?.brain?.hold = hold; bubblePet = null; bubbleSay = null } }
    }

    private fun endBubble() {
        h.removeCallbacks(bubbleEnd)
        bubble?.let { try { wm.removeViewImmediate(it) } catch (_: Exception) {} }
        bubblePet?.brain?.hold = hold
        bubble = null; bubbleLp = null; bubblePet = null; bubbleSay = null
    }

    private fun openSay() {
        val s = bubbleSay
        endBubble()
        s?.open?.invoke()
        h.removeCallbacks(nextSay)
        h.postDelayed(nextSay, 1500)
    }

    /** 앱 알림의 열기(contentIntent) — 다른 앱 위 표시 권한으로 뒤에서 화면을 열 수 있게 표시해 보냄 */
    fun openPending(pi: android.app.PendingIntent) {
        try {
            if (Build.VERSION.SDK_INT >= 34) {
                val o = android.app.ActivityOptions.makeBasic().setPendingIntentBackgroundActivityStartMode(android.app.ActivityOptions.MODE_BACKGROUND_ACTIVITY_START_ALLOWED)
                pi.send(this, 0, null, null, null, null, o.toBundle())
            } else pi.send()
        } catch (e: Exception) {
            Log.i(TAG, "알림 못 엶: ${e.message}")
        }
    }

    fun openUri(u: android.net.Uri) {
        try { startActivity(Intent(Intent.ACTION_VIEW, u).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (e: Exception) { Log.i(TAG, "일정 못 엶: ${e.message}") }
    }

    // ---- 알리미 켜고 끄기: 일정 바뀜 감지(ContentObserver — 타이머 아님) · 앱 알림 받기 붙이기/떼기

    private var calObs: android.database.ContentObserver? = null
    private val calRecheck = Runnable { if (!destroyed) io.execute { Cal.schedule(this) } }

    private fun alerts() {
        val cal = Store.calOn(this) && Cal.allowed(this)
        if (cal && calObs == null) {
            calObs = object : android.database.ContentObserver(h) {
                override fun onChange(self: Boolean) { h.removeCallbacks(calRecheck); h.postDelayed(calRecheck, 3000) }
            }.also { contentResolver.registerContentObserver(android.provider.CalendarContract.CONTENT_URI, true, it) }
        } else if (!cal && calObs != null) {
            calObs?.let { contentResolver.unregisterContentObserver(it) }
            calObs = null
        }
        io.execute { Cal.schedule(this) }
        try {
            if (!NotiListener.bundled(this)) Unit
            else if (Store.notiOn(this)) android.service.notification.NotificationListenerService.requestRebind(android.content.ComponentName(this, NotiListener::class.java))
            else NotiListener.live?.requestUnbind()
        } catch (e: Exception) {
            Log.i(TAG, "알림 읽기 아직 안 켜짐: ${e.message}")
        }
    }

    /** 시험(내보내지 않은 서비스라 이 앱·adb root 만 부름) */
    private fun test(i: Intent) {
        if (i.hasExtra("alarm")) {
            val t = java.time.ZonedDateTime.now().let { if (it.second > 45) it.plusMinutes(2) else it.plusMinutes(1) }
            Store.putAlarm(this, Alarm(Store.newAlarmId(), t.hour, t.minute, 0, "시험 알람", i.getIntExtra("alarm", 3)))
            Wake.schedule(this)
            Log.i(TAG, "시험 알람 %02d:%02d".format(t.hour, t.minute))
        }
        if (i.hasExtra("cal")) Store.setCal(this, i.getBooleanExtra("cal", true), i.getIntExtra("lead", Store.calLead(this)))
        i.getStringExtra("noti")?.let { pkg ->
            val label = try { packageManager.getApplicationLabel(packageManager.getApplicationInfo(pkg, 0)).toString() } catch (e: Exception) { pkg.substringAfterLast('.') }
            Store.setNotiOn(this, true)
            Store.setNotiApps(this, Store.notiApps(this) + (pkg to label))
        }
        i.getStringExtra("say")?.let { say("시험", it, null, "test") }
        // 시험: 모든 펫이 그 기분 동작을 함(love·sleep·sad·surprised·angry·cheer·dance — 머리 옆 감정 기호 사진용)
        i.getStringExtra("react")?.let { r -> pets.forEach { it.brain.tap(r) }; kick() }
        // 30분 숨기기를 짧게(초) — 시간이 지나면 저절로 다시 나오는지
        if (i.hasExtra("hideSecs")) setHidden(true, i.getIntExtra("hideSecs", 5) * 1000L)
        // 사용 정보 접근 길: 파일로 깐 앱처럼(제한된 설정 세 단계) — adb 로 깐 에뮬레이터는 잠기지 않아서
        if (i.hasExtra("gateLock")) UsageGate.forceLockable = i.getBooleanExtra("gateLock", true)
        // 구역: bottom·top·left·right·custom(zoneRect "l,t,r,b" 0~1)
        i.getStringExtra("zone")?.let { k ->
            val r = i.getStringExtra("zoneRect")?.split(',')?.mapNotNull { it.trim().toFloatOrNull() }
            Store.setZone(this, Zone(k, r?.getOrNull(0) ?: 0f, r?.getOrNull(1) ?: 0f, r?.getOrNull(2) ?: 1f, r?.getOrNull(3) ?: 1f))
            measure(); letGoAll("구역 바뀜"); Log.i(TAG, "구역 $k → $room"); kick()
        }
        // 앱에 따라(보일 곳): appRule = hide|only|home|off, apps = 패키지(쉼표)
        i.getStringExtra("appRule")?.let { m ->
            val apps = i.getStringExtra("apps")?.split(',')?.map { it.trim() }?.filter { it.isNotEmpty() }
                ?.associateWith { pkg -> try { packageManager.getApplicationLabel(packageManager.getApplicationInfo(pkg, 0)).toString() } catch (e: Exception) { pkg } }
                ?: Store.appRule(this).apps
            Store.setAppRule(this, AppRule(m != "off", when (m) { "only" -> AppRule.ONLY; "home" -> AppRule.HOME_ONLY; else -> AppRule.HIDE }, apps))
            pollApps()
        }
        // 멈춤 흉내: 박자 끊기(지킴이가 살리는지) · 펫 창 그리기 막기(창을 새로 띄우는지) · 멈춤 상태로만 두기(손가락·1분 확인이 푸는지)
        when (i.getStringExtra("stall")) {
            "tick" -> { h.removeCallbacks(tick); Log.i(TAG, "시험: 박자 끊음") }
            "draw" -> { pets.forEach { it.view.visibility = android.view.View.INVISIBLE }; Log.i(TAG, "시험: 펫 창 그리기 막음") }
            "pause" -> { paused = true; stopTick(); h.removeCallbacks(guard); Log.i(TAG, "시험: 멈춤 상태로 둠") }
        }
        alerts()
    }

    // ---- 누름 · 길게 누름

    fun tap(p: Pet) {
        // 말풍선을 띄운 펫을 누르면 그 알림·일정을 엶
        if (p === bubblePet && bubbleSay?.open != null) { openSay(); return }
        if (p.conf.mode == "app" && p.conf.app.isNotEmpty()) {
            val i = packageManager.getLaunchIntentForPackage(p.conf.app)
            if (i != null) {
                i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED)
                try { startActivity(i); p.brain.tap("hello") } catch (e: Exception) { p.brain.tap("sad") }
            } else {
                p.brain.tap("sad")
                Toast.makeText(this, tr("${p.conf.appLabel.ifEmpty { "그 앱" }}을 찾지 못했어요 — 길게 눌러 앱을 바꿔 주세요", "Couldn't find ${p.conf.appLabel.ifEmpty { "that app" }}. Long-press to change the app"), Toast.LENGTH_SHORT).show()
            }
        } else {
            // 데스크톱·위젯과 같은 차례(WidgetPlan.react): 처음 반가움 · 0.7초 안에 또(찌르기) 놀람 → 아야(말) ×2 → 그만 찔러요·도망
            val now = System.currentTimeMillis()
            val rx = WidgetPlan.react(now, touches[p.conf.id] ?: WidgetPlan.Touch(), { p.pack.art(it) }, { extraOf(p, it) }, { it.random() },
                pokeGap = WidgetPlan.POKE_GAP_DIRECT_MS, retapPets = false)
            touches[p.conf.id] = rx.next
            if (rx.kind == WidgetPlan.Kind.FLEE) p.brain.flee(room, p.half, p.body.toFloat()) else p.brain.tap(rx.art)
            rx.say?.let { pop(p, it) }
            Log.i(TAG, "누름 ${p.pack.name}: ${rx.kind}(${rx.art}) ${rx.say ?: ""}")
        }
        kick()
    }

    /** 홈 화면 위젯 칸을 누름(돌아다니는 펫 방식): 보이는 펫이 모두 반가워함 */
    fun hello() {
        var n = 0
        for (p in pets) if (p.shown) { p.brain.tap("hello"); n++ }
        Log.i(TAG, "위젯 칸 누름 → 펫 ${n}마리 반가워함")
        kick()
    }

    /** 누르기·문지르기 기록(펫 id → 마지막 누름·찌른 수·좋아한 때) */
    private val touches = HashMap<String, WidgetPlan.Touch>()

    /** 공방에서 더한 그 때의 동작(반쯤만 고름) */
    private fun extraOf(p: Pet, w: String): String? {
        val l = p.pack.motions.keys.filter { Motions.extraWhen(it) == w }
        return if (l.isNotEmpty() && kotlin.random.Random.nextBoolean()) l.random() else null
    }

    /** 문지름(데스크톱 쓰다듬기): 좋아함 → 20초 안에 또 문지르면 부끄럼(말) */
    fun rubbed(p: Pet) {
        if (p.conf.mode == "app" && p.conf.app.isNotEmpty()) return
        val now = System.currentTimeMillis()
        val rx = WidgetPlan.stroke(now, touches[p.conf.id] ?: WidgetPlan.Touch(), { p.pack.art(it) }, { extraOf(p, it) }, { it.random() })
        touches[p.conf.id] = rx.next
        p.brain.tap(rx.art)
        rx.say?.let { pop(p, it, 2_200L) }
        Log.i(TAG, "문지름 ${p.pack.name}: ${rx.kind}(${rx.art})")
        kick()
    }

    fun menu(p: Pet) {
        startActivity(Intent(this, MenuActivity::class.java).putExtra("pet", p.conf.id).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK))
    }

    // ---- 파일로 받은 묶음(데이터/inbox/*.zip) 넣기 — 앱의 [묶음 넣기]와 시험이 씀

    private fun importInbox() {
        val inbox = File(filesDir, "inbox")
        val zips = inbox.listFiles { f -> f.name.endsWith(".zip") } ?: return
        if (zips.isEmpty()) return
        io.execute {
            for (z in zips.sortedBy { it.name }) {
                try {
                    val id = "f" + Integer.toHexString(PackIo.nameOf(z).hashCode())
                    val p = PackIo.import(z, Store.packsRoot(this), id)
                    Log.i(TAG, "묶음 넣음: ${p.name} · ${p.motions.size}동작")
                    h.post { Sprites.drop(id) }
                } catch (e: Exception) {
                    Log.w(TAG, "묶음 못 넣음(${z.name}): ${e.message}")
                } finally {
                    z.delete()
                }
            }
            h.post { if (!destroyed) reload() }
        }
    }
}
