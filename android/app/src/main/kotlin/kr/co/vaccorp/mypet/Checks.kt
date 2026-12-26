package kr.co.vaccorp.mypet

import android.app.Activity
import android.app.ActivityManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.PowerManager
import android.os.SystemClock
import android.provider.Settings
import android.text.format.DateFormat
import kr.co.vaccorp.mypet.Store.petsOn

/**
 * 보안·권한 점검표: 앱 첫 화면에 한 칸씩(됨/막힘 · 까닭 한 줄). 막힌 칸을 누르면 그 설정 화면을 앱이 바로 엶.
 * 펫이 안 보이거나 멈춘 까닭이 막힌 권한이면 그 칸은 빨강(BAD). 단계 안내 글은 쓰지 않음 — 화면을 직접 엶.
 * 부팅·새 판·폴드 화면 바뀜·앞 서비스 실패는 그때그때 기록(mark)해 두고 이 표가 읽음.
 */
object Checks {
    enum class Lv { OK, WARN, BAD, OFF }

    /** 한 칸: 이름 · 상태 낱말(됨/막힘/…) · 까닭 한 줄 · 누르면 열 화면(null = 열 것 없음) */
    class Row(val key: String, val title: String, val state: String, val why: String, val lv: Lv, val fix: String? = null)

    // 누르면 여는 것
    const val F_OVERLAY = "overlay"
    const val F_USAGE = "usage"
    const val F_NOTIFY = "notify"
    const val F_BATTERY = "battery"
    const val F_RESTRICT = "restrict"
    const val F_SERVICE = "service"
    const val F_INSTALL = "install"
    const val F_SECURITY = "security"

    /** 권한이 없을 때 띄우는 알림(누르면 앱이 그 설정 화면을 바로 엶) */
    const val FIX_NOTE = 77
    private const val FIX_CH = "fix"

    private fun sp(c: Context) = c.getSharedPreferences("checks", Context.MODE_PRIVATE)

    /** 일어난 일 기록: 부팅(boot)·새 판(replaced)·폴드 화면 바뀜(fold)·앞 서비스(fg) */
    fun mark(c: Context, key: String, text: String) {
        sp(c).edit().putLong("$key.at", System.currentTimeMillis()).putString("$key.txt", text).apply()
    }

    private fun seen(c: Context, key: String): Pair<Long, String>? {
        val p = sp(c)
        val at = p.getLong("$key.at", 0L)
        return if (at <= 0L) null else at to (p.getString("$key.txt", "") ?: "")
    }

    private fun stamp(c: Context, at: Long) = DateFormat.format(tr("M월 d일 HH:mm", "MMM d, HH:mm"), at).toString()

    /** 펫이 나오려면 꼭 있어야 하는 것이 빠짐(다른 앱 위 표시 · 홈 화면 알기) — 홈 배경·위젯 방식은 둘 다 필요 없음 */
    fun needOverlay(c: Context) = Store.overOn(c) && !Settings.canDrawOverlays(c)
    fun needUsage(c: Context) = Store.overOn(c) && !AppWatch.allowed(c)

    fun rows(c: Context): List<Row> {
        val widget = !Store.overOn(c)
        val out = ArrayList<Row>()

        // 다른 앱 위 표시 — 없으면 펫 창을 못 띄움
        out += when {
            widget -> Row("overlay", tr("다른 앱 위 표시", "Display over other apps"), tr("안 씀", "Not used"), tr("위젯 방식이라 필요 없어요", "Not needed in widget mode"), Lv.OFF)
            Settings.canDrawOverlays(c) -> Row("overlay", tr("다른 앱 위 표시", "Display over other apps"), tr("됨", "On"), tr("홈 화면에 펫 창을 띄워요", "Shows the pet window on your home screen"), Lv.OK)
            else -> Row("overlay", tr("다른 앱 위 표시", "Display over other apps"), tr("막힘", "Blocked"), tr("꺼져 있어 펫이 못 나와요", "It's off, so the pet can't appear"), Lv.BAD, F_OVERLAY)
        }
        // 홈 화면 알기(사용 정보 접근) — 없으면 앱 위로 새지 않게 펫을 아예 숨김
        out += when {
            widget -> Row("usage", tr("홈 화면 알기", "Detect home screen"), tr("안 씀", "Not used"), tr("위젯 방식이라 필요 없어요", "Not needed in widget mode"), Lv.OFF)
            AppWatch.allowed(c) -> Row("usage", tr("홈 화면 알기", "Detect home screen"), tr("됨", "On"), tr("앞 앱 이름만 봐요 · 밖으로 안 보내요", "Only reads the front app's name · never sent out"), Lv.OK)
            UsageGate.lockable(c) -> Row("usage", tr("홈 화면 알기", "Detect home screen"), tr("막힘", "Blocked"), tr("'사용 정보 접근'이 꺼져 펫이 숨어 있어요 · 제한된 설정", "Usage access is off, so the pet stays hidden · restricted setting"), Lv.BAD, F_USAGE)
            else -> Row("usage", tr("홈 화면 알기", "Detect home screen"), tr("막힘", "Blocked"), tr("'사용 정보 접근'이 꺼져 펫이 숨어 있어요", "Usage access is off, so the pet stays hidden"), Lv.BAD, F_USAGE)
        }
        // 접근성 — 넣지 않음(되는 척 금지: 왜 없는지 그대로)
        out += Row(
            "access", tr("접근성", "Accessibility"), tr("안 씀", "Not used"),
            if (NotiListener.bundled(c)) tr("홈 화면은 사용 정보로 알아요", "The home screen is detected through usage access") else tr("넣으면 플레이 프로텍트가 설치를 막아요 · 홈은 사용 정보로", "Including it would make Play Protect block installs · home is detected through usage access"),
            Lv.OFF,
        )
        // 알림 — 꺼져도 펫은 돌지만 알람·일정·권한 알림이 안 보임
        val nm = c.getSystemService(NotificationManager::class.java)
        out += if (nm.areNotificationsEnabled()) Row("notify", tr("알림", "Notifications"), tr("됨", "On"), tr("알람·일정·권한 알림이 보여요", "Alarm, event and permission notifications are shown"), Lv.OK)
        else Row("notify", tr("알림", "Notifications"), tr("꺼짐", "Off"), tr("펫은 돌지만 알람·일정 알림이 안 보여요", "The pet runs, but alarm and event notifications won't show"), Lv.WARN, F_NOTIFY)
        // 배터리 — '제한'이면 펫이 멈춤(빨강), 최적화 중이면 오래 두면 재울 수 있음
        val am = c.getSystemService(ActivityManager::class.java)
        val pm = c.getSystemService(PowerManager::class.java)
        out += when {
            am.isBackgroundRestricted -> Row("battery", tr("배터리", "Battery"), tr("막힘", "Blocked"), tr("배터리 '제한'이라 펫이 멈춰요", "Battery is set to Restricted, so the pet stops"), Lv.BAD, F_RESTRICT)
            !pm.isIgnoringBatteryOptimizations(c.packageName) -> Row("battery", tr("배터리", "Battery"), tr("최적화 중", "Optimized"), tr("오래 두면 폰이 펫을 재울 수 있어요", "Left alone, the phone may put the pet to sleep"), Lv.WARN, F_BATTERY)
            else -> Row("battery", tr("배터리", "Battery"), tr("됨", "On"), tr("제한 없음 · 뒤에서도 돌아요", "No limit · keeps running in the background"), Lv.OK)
        }
        // 펫 서비스(앞 서비스) — 꺼졌으면 마지막 실패 까닭
        val fg = seen(c, "fg")
        out += when {
            widget -> Row("service", tr("펫 서비스", "Pet service"), tr("안 씀", "Not used"), tr("위젯 방식은 상시 서비스 없이 돌아요", "Widget mode runs without an always-on service"), Lv.OFF)
            !c.petsOn -> Row("service", tr("펫 서비스", "Pet service"), tr("꺼 둠", "Off"), tr("[펫 켜기]를 누르면 나와요", "Tap [Turn on pet] to bring it out"), Lv.OFF)
            PetService.running -> Row("service", tr("펫 서비스", "Pet service"), tr("돎", "Running"), tr("홈 화면에서만 나와요", "Appears only on the home screen"), Lv.OK)
            !Settings.canDrawOverlays(c) -> Row("service", tr("펫 서비스", "Pet service"), tr("멈춤", "Stopped"), tr("'다른 앱 위 표시'가 꺼져 못 켜요", "Display over other apps is off, so it can't start"), Lv.BAD, F_OVERLAY)
            fg != null && fg.second.startsWith("못") -> Row("service", tr("펫 서비스", "Pet service"), tr("멈춤", "Stopped"), "${stamp(c, fg.first)} ${fg.second.replace("못 켬", tr("못 켬", "Couldn't start"))}", Lv.BAD, F_SERVICE)
            else -> Row("service", tr("펫 서비스", "Pet service"), tr("멈춤", "Stopped"), tr("꺼져 있어요 · 누르면 다시 켜요", "It's off · tap to turn it back on"), Lv.BAD, F_SERVICE)
        }
        // 기울기 센서 — 펫이 보일 때만 들음(그 밖엔 쉼). 마지막으로 받은 때
        out += tiltRow(c, widget)
        // 폴드 안팎 전환 뒤 다시 돎(서비스가 새 크기를 재고 다시 돌았을 때 기록)
        val fold = seen(c, "fold")
        out += if (fold != null) Row("fold", tr("화면 바뀜(폴드)", "Screen change (fold)"), tr("됨", "On"), "${stamp(c, fold.first)} ${tr(fold.second, fold.second.substringBefore(" 로 다시 돎") + " restarted")}", Lv.OK)
        else Row("fold", tr("화면 바뀜(폴드)", "Screen change (fold)"), tr("아직", "Not yet"), tr("접거나 펴면 새 크기로 다시 돌아요", "Fold or unfold and it restarts at the new size"), Lv.OFF)
        // 폰 다시 켬 → 펫 다시 켜짐
        val boot = seen(c, "boot")
        out += when {
            boot == null -> Row("boot", tr("폰 다시 켤 때", "When the phone restarts"), tr("아직", "Not yet"), tr("다시 켜면 펫도 저절로 나와요", "After a restart the pet comes back on its own"), Lv.OFF)
            boot.second == "펫 켬" || widget -> Row("boot", tr("폰 다시 켤 때", "When the phone restarts"), tr("됨", "On"), tr("${stamp(c, boot.first)} 다시 켬 · ${boot.second}", "${stamp(c, boot.first)} Restarted · ${if (boot.second == "펫 켬") "pet started" else "received"}"), Lv.OK)
            c.petsOn -> Row("boot", tr("폰 다시 켤 때", "When the phone restarts"), tr("못 켬", "Couldn't start"), tr("${stamp(c, boot.first)} 다시 켰을 때 권한이 없어 못 켰어요", "${stamp(c, boot.first)} Couldn't start after restart: permission missing"), Lv.WARN, if (Settings.canDrawOverlays(c)) null else F_OVERLAY)
            else -> Row("boot", tr("폰 다시 켤 때", "When the phone restarts"), tr("됨", "On"), tr("${stamp(c, boot.first)} 다시 켬 · 펫은 꺼 둠", "${stamp(c, boot.first)} Restarted · pet is off"), Lv.OK)
        }
        // 스스로 새 판(직접 까는 판만)
        if (Updater.enabled(c)) out += when {
            Updater.allowed(c) -> Row("install", tr("새 판 스스로 받기", "Auto-update"), tr("됨", "On"), tr("새 판이 나오면 저절로 바꿔요", "Updates itself when a new version comes out"), Lv.OK)
            Updater.autoBlocker(c) -> Row("install", tr("새 판 스스로 받기", "Auto-update"), tr("막힘", "Blocked"), tr("삼성 '자동 차단'이 켜져 새 판을 못 깔아요", "Samsung Auto Blocker is on, so updates can't be installed"), Lv.WARN, F_SECURITY)
            else -> Row("install", tr("새 판 스스로 받기", "Auto-update"), tr("꺼짐", "Off"), tr("'설치 허용'이 꺼져 새 판을 못 바꿔요", "Install permission is off, so updates can't be installed"), Lv.WARN, F_INSTALL)
        }
        return out
    }

    private fun tiltRow(c: Context, widget: Boolean): Row {
        val title = tr("기울기 센서", "Tilt sensor")
        if (!TiltSensor.present(c)) return Row("tilt", title, tr("없음", "None"), tr("이 기기엔 기울기 센서가 없어요", "This device has no tilt sensor"), Lv.OFF)
        if (!Store.tiltOn(c)) return Row("tilt", title, tr("꺼 둠", "Off"), tr("아래 '기울기로 움직이기'로 켜요", "Turn it on with 'Move by tilting' below"), Lv.OFF)
        if (widget) return Row("tilt", title, tr("됨", "On"), tr("위젯 펫을 누른 뒤 1분 들어요", "Listens for 1 minute after you tap the widget pet"), Lv.OK)
        val t = PetService.live?.tiltNow() ?: return Row("tilt", title, tr("쉼", "Idle"), tr("펫 서비스가 돌 때 들어요", "Listens while the pet service runs"), Lv.OFF)
        val now = SystemClock.elapsedRealtime()
        return when {
            t.active && t.lastAt > 0 -> Row("tilt", title, tr("받는 중", "Receiving"), tr("${((now - t.lastAt) / 1000).coerceAtLeast(0)}초 전에 받음", "Received ${((now - t.lastAt) / 1000).coerceAtLeast(0)} s ago"), Lv.OK)
            // 듣기 시작하고 3초가 지나도 값이 하나도 안 옴 — 센서가 멈춤(되는 척 금지)
            t.active && now - t.since > 3_000 -> Row("tilt", title, tr("안 옴", "No data"), tr("듣는데 센서 값이 안 와요", "Listening, but no sensor values arrive"), Lv.WARN)
            t.lastAt > 0 -> Row("tilt", title, tr("됨", "On"), tr("펫이 보일 때만 들어요 · ${((now - t.lastAt) / 60_000).coerceAtLeast(0)}분 전에 받음", "Listens only while the pet is visible · received ${((now - t.lastAt) / 60_000).coerceAtLeast(0)} min ago"), Lv.OK)
            else -> Row("tilt", title, tr("쉼", "Idle"), tr("펫이 홈 화면에 보일 때만 들어요", "Listens only while the pet is on the home screen"), Lv.OFF)
        }
    }

    /** 누른 칸의 설정 화면을 바로 엶. 사용 정보 접근(제한된 설정을 넘는 길)은 MainActivity 가 맡음 → false */
    fun open(a: Activity, fix: String): Boolean {
        val pkg = Uri.parse("package:${a.packageName}")
        fun go(vararg tries: Intent): Boolean {
            for (i in tries) try { a.startActivity(i); return true } catch (_: Exception) {}
            return false
        }
        val details = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, pkg)
        return when (fix) {
            F_OVERLAY -> go(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, pkg), details)
            F_NOTIFY -> go(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, a.packageName), details)
            // 직접 까는 판: '항상 뒤에서 돌기' 허용 창 하나(권한은 side 판 매니페스트에만). 플레이 판은 최적화 목록 화면
            F_BATTERY -> if (a.checkSelfPermission("android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS") == android.content.pm.PackageManager.PERMISSION_GRANTED)
                go(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, pkg), Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS), details)
            else go(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS), details)
            F_RESTRICT -> go(details)
            F_SERVICE -> { with(Store) { a.petsOn = true }; PetService.start(a); true }
            F_INSTALL -> { Updater.openAllow(a); true }
            F_SECURITY -> go(Intent(Settings.ACTION_SECURITY_SETTINGS), Intent(Settings.ACTION_SETTINGS))
            else -> false
        }
    }

    /** 펫을 켜야 하는데 꼭 있어야 할 권한이 없음 → 알림 하나(누르면 앱이 그 설정 화면을 바로 엶). 뒤에서 설정 화면을 직접 띄울 수는 없음 */
    fun notifyFix(c: Context) {
        val text = when {
            needOverlay(c) -> tr("'다른 앱 위에 표시'를 켜면 홈 화면에 펫이 나와요 — 눌러서 켜기", "Turn on 'Display over other apps' to show the pet on your home screen. Tap to turn on")
            needUsage(c) -> tr("'사용 정보 접근'을 켜면 홈 화면에 펫이 나와요 — 눌러서 켜기", "Turn on 'Usage access' to show the pet on your home screen. Tap to turn on")
            else -> { clearFix(c); return }
        }
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(FIX_CH, tr("권한 알림", "Permission alerts"), NotificationManager.IMPORTANCE_DEFAULT).apply {
            setShowBadge(false); description = tr("펫이 나오려면 켜야 할 권한이 꺼져 있을 때", "When a permission the pet needs is off")
        })
        val open = PendingIntent.getActivity(c, FIX_NOTE, Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK).putExtra(MainActivity.EXTRA_FIX, true),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        try {
            nm.notify(FIX_NOTE, Notification.Builder(c, FIX_CH)
                .setSmallIcon(R.drawable.ic_note)
                .setContentTitle(tr("아이콘펫", "IconPet"))
                .setContentText(text)
                .setStyle(Notification.BigTextStyle().bigText(text))
                .setAutoCancel(true)
                .setContentIntent(open)
                .build())
        } catch (_: Exception) {}
    }

    fun clearFix(c: Context) {
        try { c.getSystemService(NotificationManager::class.java).cancel(FIX_NOTE) } catch (_: Exception) {}
    }
}
