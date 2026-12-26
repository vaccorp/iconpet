package kr.co.vaccorp.mypet

import android.app.Activity
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.net.Uri

/**
 * 앱 밖에서 들어온 펫을 넣기 전에 물을지.
 * 폰에 든 파일 앱에서 고른 묶음과 브라우저에서 누른 갤러리 [폰 앱에 넣기]는 사람이 고른 것이라 바로 넣고,
 * 그 밖의 앱이 보낸 것(누가 보냈는지 모르는 것도)은 한 번 물음.
 */
object Incoming {
    /** 파일 앱: 안드로이드 · 삼성 내 파일 · 구글 Files. 이름만 같게 만든 앱이 아니게 폰에 처음부터 든 것만 봄 */
    private val FILES = setOf("com.google.android.documentsui", "com.android.documentsui", "com.sec.android.app.myfiles", "com.google.android.apps.nbu.files")

    /** 보낸 앱. system = 폰에 처음부터 든 앱, browser = 웹 주소를 여는 앱, chosen = 사람이 정한 기본 브라우저 */
    class Sender(val pkg: String?, val system: Boolean = false, val browser: Boolean = false, val chosen: Boolean = false)

    fun askFile(s: Sender) = !(s.system && s.pkg in FILES)

    /** 브라우저인 척은 아무 앱이나 할 수 있어, 처음부터 든 브라우저이거나 사람이 기본으로 정한 것만 */
    fun askLink(s: Sender) = !(s.chosen || (s.system && s.browser))

    /** 이 화면을 연 앱(onCreate·onNewIntent 안에서만 맞음) */
    fun sender(a: Activity): Sender {
        // referrer 는 보낸 쪽이 적은 EXTRA_REFERRER 를 먼저 돌려주므로, 빈 인텐트로 바꿔 두고 시스템이 적은 이름만 읽음
        val kept = a.intent
        a.intent = Intent()
        val pkg = try { a.referrer?.takeIf { it.scheme == "android-app" }?.authority } finally { a.intent = kept }
        if (pkg == null) return Sender(null)
        val pm = a.packageManager
        val system = try { pm.getApplicationInfo(pkg, PackageManager.ApplicationInfoFlags.of(0)).flags and ApplicationInfo.FLAG_SYSTEM != 0 } catch (e: PackageManager.NameNotFoundException) { false }
        val web = Intent(Intent.ACTION_VIEW, Uri.fromParts("https", "", null)).addCategory(Intent.CATEGORY_BROWSABLE)
        val browser = pm.queryIntentActivities(web, PackageManager.ResolveInfoFlags.of(PackageManager.MATCH_ALL.toLong())).any { it.activityInfo.packageName == pkg }
        val chosen = pm.resolveActivity(web, PackageManager.ResolveInfoFlags.of(PackageManager.MATCH_DEFAULT_ONLY.toLong()))?.activityInfo?.packageName == pkg
        return Sender(pkg, system, browser, chosen)
    }
}
