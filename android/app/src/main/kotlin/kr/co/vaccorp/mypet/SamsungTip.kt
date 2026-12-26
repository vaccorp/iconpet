package kr.co.vaccorp.mypet

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.provider.Settings

/**
 * 삼성 "두 번 눌러 화면 끄기" 안내(0.4.7).
 * 우리 앱에는 화면을 끄는 코드가 없다 — 삼성 One UI 홈 화면의 그 기능이 빈 곳(라이브 배경 위 펫) 두 번 누름을 먼저 가져간다.
 * 앱이 그 기능을 막거나 몰래 끌 수 없으므로(WRITE_SETTINGS 안 씀) 켜져 있을 때만 까닭과 [그 설정 열기]를 보여 준다.
 * 설정 값은 읽기만. 못 읽으면(키 없음·막힘) 켜져 있다고 보지 않고 안 보임.
 */
object SamsungTip {
    /** 삼성이 쓰는 키 이름은 판마다 달라 여럿을 읽음(System·Secure·Global 모두, 읽기만) */
    val KEYS = listOf("double_tab_to_sleep", "double_tap_to_sleep", "double_tap_to_sleep_enabled")

    private fun sp(c: Context) = c.getSharedPreferences("samsungtip", Context.MODE_PRIVATE)

    fun dismissed(c: Context) = sp(c).getBoolean("dismissed", false)
    fun dismiss(c: Context) = sp(c).edit().putBoolean("dismissed", true).apply()

    /** 알림을 보일지: 삼성 폰 · 값 하나라도 켜짐("1") · 닫지 않음. 값은 전부 못 읽으면(null) 안 보임 */
    fun shouldShow(maker: String, values: List<String?>, dismissed: Boolean): Boolean =
        !dismissed && maker.equals("samsung", ignoreCase = true) && values.any { it?.trim() == "1" }

    /** 지금 폰의 값을 읽어 옴(읽기만 — 실패는 null) */
    fun read(c: Context): List<String?> = KEYS.flatMap { k ->
        listOf(
            { Settings.System.getString(c.contentResolver, k) },
            { Settings.Secure.getString(c.contentResolver, k) },
            { Settings.Global.getString(c.contentResolver, k) },
        ).map { f -> try { f() } catch (e: Exception) { null } }
    }

    /**
     * 시험용(에뮬레이터 사진): "제조사:값,값,…" 이 있으면 읽은 값 대신 씀, "제조사:db" 면 제조사만 바꾸고 값은 실제 설정에서 읽음.
     * 사용자 설정은 건드리지 않음
     */
    private fun forced(c: Context): Pair<String, List<String?>?>? =
        sp(c).getString("test", null)?.split(":", limit = 2)?.takeIf { it.size == 2 }
            ?.let { it[0] to (if (it[1] == "db") null else it[1].split(",").map { v -> v.ifEmpty { null } }) }

    /** 지금 설정 값(시험 값이 있으면 그것) */
    fun current(c: Context): List<String?> = forced(c)?.second ?: read(c)

    fun visible(c: Context): Boolean = shouldShow(forced(c)?.first ?: android.os.Build.MANUFACTURER, current(c), dismissed(c))

    /** 꺼졌는지: 하나라도 읽혔고("0" 등) 켜짐("1")이 하나도 없음. 전부 못 읽으면(null) 꺼졌다고 보지 않음 */
    fun turnedOff(values: List<String?>): Boolean = values.any { it != null } && values.none { it?.trim() == "1" }

    /** 지금 켜짐("1")으로 읽힌 키(없으면 null) — 설정 화면 항목 강조에 씀 */
    fun matchedKey(c: Context): String? {
        val f = forced(c)?.second
        if (f != null) return KEYS.first().takeIf { f.any { it?.trim() == "1" } }
        return KEYS.firstOrNull { k -> listOf(
            { Settings.System.getString(c.contentResolver, k) },
            { Settings.Secure.getString(c.contentResolver, k) },
            { Settings.Global.getString(c.contentResolver, k) },
        ).any { f2 -> try { f2()?.trim() == "1" } catch (e: Exception) { false } } }
    }

    /** 설정 화면 단계: 지금 열린 화면이 ①유용한 기능 가는 길(설정 첫 화면) ②모션 및 제스처 가는 길 ③그 항목이 있는 화면 */
    enum class Step(val n: Int) { HOME(1), ADV(2), MOTION(3) }

    private const val PKG = "com.android.settings"
    private fun comp(cls: String) = Intent().setComponent(ComponentName(PKG, cls))

    /** 앱이 열어 볼 화면 후보(차례로). 삼성 화면 이름은 One UI 판마다 달라 안 되면 다음 후보로 */
    private fun candidates(key: String?): List<Pair<Step, Intent>> = listOf(
        Step.MOTION to comp("com.samsung.android.settings.motion.MotionSettings"),
        Step.MOTION to comp("com.samsung.android.settings.motion.MotionAndGesturesSettings"),
        Step.MOTION to comp("com.samsung.android.settings.motion.MotionsAndGesturesSettings"),
        Step.MOTION to comp("com.android.settings.Settings\$MotionSettingsActivity"),
        Step.ADV to Intent("com.samsung.settings.ADVANCED_FEATURES"),
        Step.ADV to comp("com.samsung.android.settings.advancedfeatures.AdvancedFeaturesSettings"),
        Step.HOME to Intent(Settings.ACTION_SETTINGS),
    ).map { (st, i) ->
        // 안드로이드 설정의 항목 강조(안 먹어도 해 없음)
        if (key != null) {
            i.putExtra(":settings:fragment_args_key", key)
            i.putExtra(":settings:show_fragment_args", android.os.Bundle().apply { putString(":settings:fragment_args_key", key) })
        }
        st to i
    }

    /** 삼성 설정 화면을 열고, 열린 화면의 단계를 돌려줌(못 열면 HOME 취급 — 설정 앱이 아예 안 열리면 null) */
    fun open(a: Activity): Step? {
        for ((st, i) in candidates(matchedKey(a))) {
            try { a.startActivity(i); return st } catch (e: Exception) { /* 다음 길 */ }
        }
        return null
    }
}
