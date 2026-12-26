package kr.co.vaccorp.mypet

import android.app.AppOpsManager
import android.app.usage.UsageEvents
import android.app.usage.UsageStatsManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Process

/**
 * 펫이 다닐 구역 — 아래(기본)·위·왼쪽·오른쪽·직접.
 * 직접(custom)은 쓸 수 있는 화면(상태 줄·내비게이션 줄 안쪽)에 대한 비율 l·t·r·b(0~1).
 */
data class Zone(val kind: String = BOTTOM, val l: Float = 0f, val t: Float = 0f, val r: Float = 1f, val b: Float = 1f) {
    companion object {
        const val BOTTOM = "bottom"
        const val TOP = "top"
        const val LEFT = "left"
        const val RIGHT = "right"
        const val CUSTOM = "custom"
        val KINDS = listOf(BOTTOM, TOP, LEFT, RIGHT, CUSTOM)
    }
}

object Zones {
    /** 위 띠 높이·옆 띠 너비(몸 높이 배) */
    const val TOP_BAND = 1.25f
    const val SIDE_BAND = 1.6f
    /** 직접 정한 네모의 가장 작은 크기(몸 높이 배) — 이보다 작으면 가운데를 두고 늘림 */
    const val MIN_W = 1.6f
    const val MIN_H = 1.5f

    /** 구역 화면에서 누른 자리(쓸 수 있는 화면에 대한 비율 0~1) → 가장 가까운 변의 띠. 화면을 두 대각선으로 나눈 네 조각
     *  (설명 상자가 위나 아래를 덮어도 그 조각의 남은 곳을 누르면 됨) */
    fun sideAt(fx: Float, fy: Float): String {
        val x = fx.coerceIn(0f, 1f); val y = fy.coerceIn(0f, 1f)
        val side = minOf(x, 1f - x)
        return when { y <= side -> Zone.TOP; 1f - y <= side -> Zone.BOTTOM; x < 0.5f -> Zone.LEFT; else -> Zone.RIGHT }
    }

    /** 화면 전체(screen) 안에서 구역 하나 — Room(오른쪽 끝, 바닥, 천장, 왼쪽 끝) */
    fun room(screen: Room, z: Zone, body: Float): Room {
        val l0 = screen.left
        val r0 = screen.w
        val t0 = screen.top
        val b0 = screen.floor
        return when (z.kind) {
            Zone.TOP -> Room(r0, (t0 + body * TOP_BAND).coerceAtMost(b0), t0, l0)
            Zone.LEFT -> Room((l0 + body * SIDE_BAND).coerceAtMost(r0), b0, t0, l0)
            Zone.RIGHT -> Room(r0, b0, t0, (r0 - body * SIDE_BAND).coerceAtLeast(l0))
            Zone.CUSTOM -> {
                val w = r0 - l0
                val h = b0 - t0
                val (x1, x2) = span(l0 + w * z.l.coerceIn(0f, 1f), l0 + w * z.r.coerceIn(0f, 1f), body * MIN_W, l0, r0)
                val (y1, y2) = span(t0 + h * z.t.coerceIn(0f, 1f), t0 + h * z.b.coerceIn(0f, 1f), body * MIN_H, t0, b0)
                Room(x2, y2, y1, x1)
            }
            else -> screen
        }
    }

    /** a~b 를 가장 작은 길이 min 이상으로(가운데 그대로), lo~hi 밖으로 나가지 않게 */
    private fun span(a: Float, b: Float, min: Float, lo: Float, hi: Float): Pair<Float, Float> {
        var s = minOf(a, b)
        var e = maxOf(a, b)
        if (hi - lo <= min) return lo to hi
        if (e - s < min) {
            val c = (s + e) / 2f
            s = c - min / 2f
            e = c + min / 2f
        }
        if (s < lo) { e += lo - s; s = lo }
        if (e > hi) { s -= e - hi; e = hi }
        return s.coerceAtLeast(lo) to e
    }
}

/**
 * 앱에 따라 펫 숨기기/보이기(보일 곳): 꺼짐 = 모든 화면 · hide = 고른 앱에서 숨김 · only = 고른 앱에서만 보임 ·
 * home = 홈 화면에서만 보임. apps = 패키지 → 이름
 */
data class AppRule(val on: Boolean = false, val mode: String = HIDE, val apps: Map<String, String> = emptyMap()) {
    companion object {
        const val HIDE = "hide"
        const val ONLY = "only"
        const val HOME_ONLY = "home"
        /** 홈 화면(런처) — 기기마다 패키지가 달라 이 이름으로 둠 */
        const val HOME = "@home"
    }
}

object AppRules {
    /** 앞 앱(fg, 모르면 빈 값)에서 펫을 숨길지. 모르는 때는 숨기지 않음 */
    fun hide(rule: AppRule, fg: String, homes: Set<String> = emptySet()): Boolean {
        if (!rule.on || fg.isEmpty()) return false
        // 홈 화면에서만: 앞 앱이 홈 화면(런처)이 아니면 숨김. 홈 화면 앱을 모르면 숨기지 않음
        if (rule.mode == AppRule.HOME_ONLY) return homes.isNotEmpty() && fg !in homes
        if (rule.apps.isEmpty()) return false
        val hit = fg in rule.apps || (AppRule.HOME in rule.apps && fg in homes)
        return if (rule.mode == AppRule.ONLY) !hit else hit
    }
}

/** 고른 앱 목록이 있어야 하는 방식인지(홈 화면에서만은 목록 없이 됨) */
fun AppRule.needsApps() = mode != AppRule.HOME_ONLY

/** 앞에 있는 앱 알기: '사용 정보 접근'(사람이 설정에서 켬). 접근성·알림 읽기는 쓰지 않음(직접 까는 판 설치를 막는 권한) */
object AppWatch {
    fun allowed(c: Context): Boolean = try {
        val ao = c.getSystemService(AppOpsManager::class.java)
        val m = ao.unsafeCheckOpNoThrow(AppOpsManager.OPSTR_GET_USAGE_STATS, Process.myUid(), c.packageName)
        if (m == AppOpsManager.MODE_DEFAULT) c.checkSelfPermission(android.Manifest.permission.PACKAGE_USAGE_STATS) == PackageManager.PERMISSION_GRANTED
        else m == AppOpsManager.MODE_ALLOWED
    } catch (e: Exception) {
        false
    }

    /** from~to 사이에 마지막으로 앞에 나온 앱(없으면 null) */
    fun front(c: Context, from: Long, to: Long): String? = try {
        val ev = c.getSystemService(UsageStatsManager::class.java).queryEvents(from, to)
        val e = UsageEvents.Event()
        var last: String? = null
        while (ev.hasNextEvent()) {
            ev.getNextEvent(e)
            if (e.eventType == UsageEvents.Event.ACTIVITY_RESUMED) last = e.packageName
        }
        last
    } catch (e: Exception) {
        null
    }

    /**
     * 홈 화면 앱(런처) 패키지: 지금 기본 홈 하나. 홈 쪽 화면을 가진 앱은 여럿(설정 앱의 FallbackHome·깔아 둔 다른 런처)이라
     * 모두 넣으면 그 앱 위에서도 펫이 보였음. 기본을 아직 안 골랐으면(고르기 창 'android') 설정 앱·고르기 창을 뺀 나머지
     */
    fun homes(c: Context): Set<String> = try {
        val pm = c.packageManager
        val main = Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
        // 홈이 아닌 것: 고르기 창(android)·설정의 임시 홈(FallbackHome — 런처가 아직 안 떴을 때)·이 앱. 이것들은 기본 홈으로 나와도 믿지 않음(설정 위에 펫이 뜨지 않게)
        fun ok(p: String) = p != "android" && p != "com.android.settings" && p != c.packageName
        val def = pm.resolveActivity(main, PackageManager.MATCH_DEFAULT_ONLY)?.activityInfo?.packageName
        if (def != null && ok(def)) setOf(def)
        else pm.queryIntentActivities(main, PackageManager.MATCH_DEFAULT_ONLY).map { it.activityInfo.packageName }.filter(::ok).toSet()
    } catch (e: Exception) {
        emptySet()
    }
}
