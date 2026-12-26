package kr.co.vaccorp.mypet

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import android.widget.Toast

/**
 * '사용 정보 접근' 켜기 길.
 * 안드로이드 15(API 35) 부터 파일·내려받기로 깐 앱은 사용 정보 접근이 '제한된 설정'으로 잠기고, 푸는 길은
 * 앱 정보 → 오른쪽 위 ⋮ → '제한된 설정 허용' 하나뿐(앱이 대신 풀 수 없음). 그 ⋮ 메뉴는 잠긴 스위치를 한 번 눌러
 * '제한된 설정' 안내 창을 본 뒤에야 나옴.
 * 잠겼는지는 앱이 읽을 수 없음(시스템 값 'android:access_restricted_settings' 는 GET_APP_OPS_STATS 권한이 있어야 읽힘 —
 * 에뮬레이터 36 에서 확인). 그래서 시스템이 잠그는 기준과 같은 '깐 길'(파일·내려받기)로 잠길 수 있는지만 보고,
 * 돌아올 때마다 다음 화면을 바로 엶(단계 안내 글 없이):
 *   잠길 수 있음: ① 사용 정보 접근 → ② 앱 정보 → ③ 사용 정보 접근
 *   아님:        ③ 하나
 * ② 만은 누를 곳(⋮ 메뉴)이 화면에 안 보여 그 이름 한 줄만 토스트로(설정 앱 위에도 보이는 시스템 알림 — 다른 앱 위 창은 설정 앱이 가림).
 * 중간에 켜지면 거기서 끝. 권한이 없어도 펫은 그대로 돌고 '보일 곳'만 모든 화면(조용히).
 */
object UsageGate {
    const val TRY = 0
    const val MENU = 1
    const val OPEN = 2

    /** 시험: 파일로 깐 앱처럼(에뮬레이터는 adb 로 깔아 잠기지 않음) — 서비스 시험 고리가 켬 */
    @Volatile var forceLockable = false

    /** 이 앱이 '제한된 설정'에 걸릴 수 있는지: 15+ 에서 파일·내려받기로 깐 앱(시스템이 잠그는 기준과 같음) */
    fun lockable(c: Context): Boolean {
        if (forceLockable) return true
        if (Build.VERSION.SDK_INT < 35) return false
        return try {
            val s = c.packageManager.getInstallSourceInfo(c.packageName).packageSource
            s == PackageInstaller.PACKAGE_SOURCE_LOCAL_FILE || s == PackageInstaller.PACKAGE_SOURCE_DOWNLOADED_FILE
        } catch (e: Exception) {
            false
        }
    }

    /** 열 화면 차례 */
    fun steps(c: Context): List<Int> = if (lockable(c)) listOf(TRY, MENU, OPEN) else listOf(OPEN)

    /** 그 단계의 설정 화면을 바로 엶 */
    fun open(a: Activity, step: Int) {
        val pkg = Uri.parse("package:${a.packageName}")
        val (intent, say) = when (step) {
            MENU -> Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, pkg) to tr("⋮ → 제한된 설정 허용", "⋮ → Allow restricted settings")
            else -> Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS, pkg) to null
        }
        Log.i(PetService.TAG, "사용 정보 접근 길: ${listOf("켜 보기", "앱 정보 ⋮", "켜기")[step]}")
        try {
            a.startActivity(intent)
        } catch (e: Exception) {
            // 이 앱 화면으로 바로 못 가는 기기 → 목록 화면
            try { a.startActivity(Intent(if (step == MENU) Settings.ACTION_APPLICATION_SETTINGS else Settings.ACTION_USAGE_ACCESS_SETTINGS)) } catch (_: Exception) { return }
        }
        if (say != null) Toast.makeText(a.applicationContext, say, Toast.LENGTH_LONG).show()
    }
}
