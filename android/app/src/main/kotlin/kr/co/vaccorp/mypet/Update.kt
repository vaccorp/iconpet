package kr.co.vaccorp.mypet

// 스스로 새 판 받기.
// · 어디서: PC 판과 같은 공개 내려받기 저장소(vaccorp/mypet-releases)의 고정 칸 'android' 의 mypet-android.json
//   {version, code, package, file, size, sha256, cert}. 아이콘펫 주소(iconpet.co.kr/app/releases) 먼저,
//   안 되면 GitHub 직접.
// · 언제: 펫을 켤 때(10분 안에 본 적 없으면) + 1시간마다(잡 스케줄러, 망이 있을 때만 — 앱을 따로 깨워 두지 않음) + 펫 메뉴 [업데이트 확인].
//   판 정보는 1KB 도 안 되고 apk 도 수백 KB.
// · 확인: json 의 서명 지문이 지금 앱과 같고, 받은 apk 의 크기·sha256 이 json 과 같고, apk 안의 이름·판 번호·서명 인증서가
//   지금 깔린 앱과 맞을 때만 설치. 하나라도 다르면 지우고 조용히 다음에 다시(같은 판은 6시간 뒤, 사람이 누르면 바로).
// · 설치: PackageInstaller + setRequireUserAction(USER_ACTION_NOT_REQUIRED) + UPDATE_PACKAGES_WITHOUT_USER_ACTION —
//   이 앱이 자기 자신을 바꾸는 것이라(self-update) '이 출처 허용'을 한 번 켠 뒤부터는 손 안 대고 바뀜(안드로이드 12+).
//   안 켜져 있으면 알림 한 줄 — 누르면 그 설정 화면으로 바로, 켜고 돌아오면 바로 설치.
// · 직접 까는 판(side)에만: 설치 권한은 src/side/AndroidManifest.xml 에만 있고, 권한이 없는 판(플레이)은 이 기능이 꺼짐.
import android.app.Activity
import android.app.ActivityManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.content.pm.SigningInfo
import android.net.Uri
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.PersistableBundle
import android.provider.Settings
import android.util.Log
import android.widget.Toast
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.concurrent.Executors

/** 올라온 판 정보(mypet-android.json) */
data class UpdInfo(
    val version: String,
    val code: Long,
    val pkg: String,
    val file: String,
    val size: Long,
    val sha256: String,
    val cert: String,
)

/** 판 정보 읽기·받을지 정하기·주소 — 안드로이드 부품 없음(단위 시험 UpdTest) */
object Upd {
    /** 아이콘펫 주소 먼저(PC 판 update.rs UPDATE_BASE 와 같은 자리), 안 되면 공개 내려받기 저장소 */
    val BASES = listOf("https://iconpet.co.kr/app/releases", "https://github.com/vaccorp/mypet-releases/releases")
    /** 고정 칸(릴리스 태그) — PC 판의 v<판> 릴리스·latest 와 섞이지 않게 'android' 하나에 덮어 올림 */
    const val DIR = "download/android"
    const val JSON = "mypet-android.json"
    const val MAX_JSON = 64 * 1024
    const val MAX_APK = 200L * 1024 * 1024
    /** 같은 판을 받다·깔다 실패하면 이만큼 뒤에 다시(사람이 [업데이트 확인]을 누르면 바로) */
    const val RETRY_SAME_MS = 6 * 3600_000L

    private val VERSION = Regex("^\\d{1,4}\\.\\d{1,4}\\.\\d{1,4}$")
    // 파일 이름: 예전 mypet-android-… 와 새 이름 iconpet-android-… 둘 다.
    // 0.4.x 까지 깔린 폰은 mypet- 만 받으므로 판 정보(file)는 당분간 mypet- 이름. 새 판은 두 이름으로 올림
    private val FILE = Regex("^(mypet|iconpet)-android-\\d{1,4}\\.\\d{1,4}\\.\\d{1,4}\\.apk$")
    private val PKG = Regex("^[A-Za-z][A-Za-z0-9_]*(\\.[A-Za-z][A-Za-z0-9_]*)+$")
    private val HEX64 = Regex("^[0-9a-fA-F]{64}$")
    /** 시험 주소는 이 기기 안(adb reverse)만 — 망을 끈 에뮬레이터 시험용 */
    private val TEST_BASE = Regex("^http://(127\\.0\\.0\\.1|localhost):\\d{2,5}(/[A-Za-z0-9._/-]*)?$")

    /** 판 정보 글 → 모양이 하나라도 이상하면 null(받지 않음) */
    fun parse(s: String): UpdInfo? = try {
        val j = JSONObject(s)
        val i = UpdInfo(
            version = j.getString("version").trim(),
            code = j.getLong("code"),
            pkg = j.getString("package").trim(),
            file = j.getString("file").trim(),
            size = j.getLong("size"),
            sha256 = j.getString("sha256").trim().lowercase(),
            cert = j.getString("cert").trim().lowercase(),
        )
        val ok = VERSION.matches(i.version) && i.code in 1..2_100_000_000L && PKG.matches(i.pkg) && FILE.matches(i.file) &&
            i.size in 1..MAX_APK && HEX64.matches(i.sha256) && HEX64.matches(i.cert)
        if (ok) i else null
    } catch (e: Exception) {
        null
    }

    fun okTestBase(s: String?) = s != null && TEST_BASE.matches(s.trim().trimEnd('/'))

    /** 시도할 주소 차례. 시험 주소가 있으면 그것 하나만 */
    fun bases(test: String?): List<String> = if (okTestBase(test)) listOf(test!!.trim().trimEnd('/')) else BASES

    fun jsonUrl(base: String) = "$base/$DIR/$JSON"
    fun apkUrl(base: String, i: UpdInfo) = "$base/$DIR/${i.file}"

    /**
     * 받을까: 이 앱 이름 · 같은 서명 · 더 높은 판 번호 · (저절로 확인이면) 같은 판을 6시간 안에 받다 실패한 적 없음.
     * tried = "판번호 밀리초"(마지막으로 받기·깔기를 시작한 판)
     */
    fun wanted(i: UpdInfo, myCode: Long, myPkg: String, myCert: String, tried: String?, now: Long, manual: Boolean): Boolean {
        if (i.pkg != myPkg || i.code <= myCode || !i.cert.equals(myCert, ignoreCase = true)) return false
        if (manual || tried == null) return true
        val p = tried.trim().split(' ')
        val code = p.getOrNull(0)?.toLongOrNull() ?: return true
        val at = p.getOrNull(1)?.toLongOrNull() ?: return true
        return !(code == i.code && now - at in 0 until RETRY_SAME_MS)
    }

    fun hex(b: ByteArray) = b.joinToString("") { "%02x".format(it) }

    fun sha256(f: File): String {
        val md = MessageDigest.getInstance("SHA-256")
        f.inputStream().use { inp ->
            val buf = ByteArray(64 * 1024)
            while (true) {
                val n = inp.read(buf)
                if (n < 0) break
                md.update(buf, 0, n)
            }
        }
        return hex(md.digest())
    }

    /** 받은 파일이 판 정보가 알려 준 그 파일인가(크기·sha256·zip 머리 PK) */
    fun verify(f: File, i: UpdInfo): Boolean {
        if (!f.isFile || f.length() != i.size) return false
        val head = ByteArray(2)
        val n = f.inputStream().use { it.read(head) }
        return n == 2 && head[0] == 'P'.code.toByte() && head[1] == 'K'.code.toByte() && sha256(f) == i.sha256
    }

    /** 확인·받기가 안 된 까닭을 사람 말로(화면에 그대로 보임 — 숨기지 않음) */
    /** 우리가 적은 까닭(영어 말도 화면에 보임)의 머리표 */
    const val OWN = "\u200B"

    fun reason(e: Throwable): String {
        val m = e.message ?: ""
        return when {
            e is java.net.UnknownHostException -> tr("인터넷에 닿지 못했어요", "Couldn't reach the internet")
            e is java.net.SocketTimeoutException -> tr("서버가 늦게 답했어요", "The server was slow to respond")
            e is javax.net.ssl.SSLException -> tr("보안 연결을 만들지 못했어요", "Couldn't make a secure connection")
            e is java.net.ConnectException || e is java.net.NoRouteToHostException -> tr("서버에 이어지지 못했어요", "Couldn't connect to the server")
            e is java.net.SocketException || e is java.io.EOFException -> tr("연결이 중간에 끊겼어요", "The connection dropped midway")
            m.startsWith("HTTP ") -> tr("서버가 ${m}를 돌려줬어요", "The server returned $m")
            m.startsWith(OWN) -> m.drop(OWN.length)
            m.any { it in '가'..'힣' } -> m // 우리가 적은 한국어 까닭은 그대로
            else -> tr("알 수 없는 오류예요", "Unknown error") // 영어·구현 글은 화면에 내지 않고 로그에만(Log.w)
        }
    }

    /** 넘치지 않게 읽기(판 정보) */
    fun readMax(inp: InputStream, max: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(8 * 1024)
        while (true) {
            val n = inp.read(buf)
            if (n < 0) break
            out.write(buf, 0, n)
            if (out.size() > max) throw IOException(OWN + tr("판 정보가 너무 큼", "Version info is too large"))
        }
        return out.toByteArray()
    }
}

/** 스스로 새 판 받기·설치(안드로이드 부분) */
object Updater {
    private const val TAG = "mypet.update"
    const val JOB = 0x6d7570 // 'mup'
    const val A_STATUS = "kr.co.vaccorp.mypet.UPDATE_STATUS"
    /** 시험 고리(내보내지 않은 수신기 — adb root 로만): base = 시험 주소(빈 글 = 지움), check = 바로 확인 */
    const val A_TEST = "kr.co.vaccorp.mypet.UPDATE_TEST"
    private const val CH = "update"
    private const val NOTE_ID = 7301
    const val EVERY_MS = 3600_000L
    /** 한 번 더(30초 제한 뒤 · 앱을 쓰는 중이라 미룬 뒤) — 한 번만 도는 잡 */
    const val JOB_AGAIN = JOB + 1
    /** 켤 때 확인 사이 — 서비스·위젯이 켜질 때(자주 켜지므로 넉넉히) */
    private const val START_GAP_MS = 10 * 60_000L
    /** 앱 화면을 열 때 확인 사이 — 열 때마다 새 판을 봄(판 정보 1KB 도 안 됨) */
    const val OPEN_GAP_MS = 20_000L
    /** 위젯이 새로 그려질 때 확인 사이(시스템이 30분마다 부름 — 폰이 잠든 앱의 잡을 미뤄도 이 길이 하나 더) */
    const val WIDGET_GAP_MS = 3 * 3600_000L
    /** 저절로 확인이 안 돼도 마지막 성공이 이보다 최근이면 화면에 경고를 띄우지 않음 */
    private const val FAIL_SHOW_MS = 24 * 3600_000L
    private val CHECK_FAILED get() = tr("새 판을 확인하지 못했어요", "Couldn't check for a new version")
    private const val INSTALL_WAIT_MS = 3 * 60_000L
    /** 시스템이 준 확인 창(30초 제한 뒤에도 물을 때) — 알림을 못 띄우는 폰에서도 메뉴 [지금 바꾸기]로 열게 붙잡아 둠 */
    @Volatile private var confirm: Intent? = null

    enum class State { IDLE, CHECKING, LATEST, DOWNLOADING, NEED_ALLOW, NEED_CONFIRM, INSTALLING, WAIT, UPDATED, ERROR, OFF }
    data class Note(val state: State, val text: String)

    private val bg = Executors.newSingleThreadExecutor { r ->
        Thread({ android.os.Process.setThreadPriority(android.os.Process.THREAD_PRIORITY_BACKGROUND); r.run() }, "pet-update")
    }
    private val main = Handler(Looper.getMainLooper())
    @Volatile private var busy = false
    /** 열려 있는 메뉴가 듣는 바뀜(메인 실에서 부름) */
    @Volatile var listener: ((Note) -> Unit)? = null

    private fun prefs(c: Context) = c.getSharedPreferences("update", Context.MODE_PRIVATE)

    @Volatile private var on: Boolean? = null

    /** 설치 권한을 둔 판(직접 까는 side)만 — 판(apk)마다 정해져 있어 한 번만 봄 */
    fun enabled(c: Context): Boolean = on ?: (
        try {
            c.packageManager.getPackageInfo(c.packageName, PackageManager.PackageInfoFlags.of(PackageManager.GET_PERMISSIONS.toLong()))
                .requestedPermissions?.contains(android.Manifest.permission.REQUEST_INSTALL_PACKAGES) == true
        } catch (e: Exception) {
            false
        }
        ).also { on = it }

    /** 지금 판(보이는 이름, 판 번호) */
    fun me(c: Context): Pair<String, Long> {
        val p = c.packageManager.getPackageInfo(c.packageName, 0)
        return (p.versionName ?: "?") to p.longVersionCode
    }

    /** '이 출처 허용'(이 앱이 다른 앱을 깔 수 있음)이 켜져 있나 */
    fun allowed(c: Context) = c.packageManager.canRequestPackageInstalls()

    fun note(c: Context): Note {
        if (!enabled(c)) return Note(State.OFF, tr("이 판은 앱 스토어가 업데이트해요", "The app store updates this version"))
        val p = prefs(c)
        val st = runCatching { State.valueOf(p.getString("state", "IDLE")!!) }.getOrDefault(State.IDLE)
        val text = p.getString("text", "")!!
        // 받는 중·확인 중으로 남았는데 지금 하고 있지 않으면(앱이 꺼졌다 켜짐) 처음 모양으로
        if (!busy && (st == State.CHECKING || st == State.DOWNLOADING)) return Note(State.IDLE, tr("새 판이 있으면 저절로 받아 바꿔요", "New versions are installed automatically"))
        // 바꾸는 중으로 남았는데 3분이 지나도 결과가 없으면(설치 중 다시 켜짐 등) 처음 모양으로 — 단추가 꺼진 채 남지 않게
        if (st == State.INSTALLING && System.currentTimeMillis() - p.getLong("installAt", 0) !in 0 until INSTALL_WAIT_MS) return Note(State.IDLE, tr("새 판이 있으면 저절로 받아 바꿔요", "New versions are installed automatically"))
        if (st == State.NEED_ALLOW && allowed(c)) return Note(State.NEED_ALLOW, tr("허용됐어요 — 누르면 바로 바꿔요", "Allowed. Tap to update now"))
        return Note(st, text.ifEmpty { tr("새 판이 있으면 저절로 받아 바꿔요", "New versions are installed automatically") })
    }

    private fun say(c: Context, st: State, text: String): Note {
        prefs(c).edit().putString("state", st.name).putString("text", text).apply()
        val n = Note(st, text)
        main.post { listener?.invoke(n) }
        return n
    }

    /** 1시간마다 확인 잡(앱을 따로 깨워 두지 않음 — 시스템이 망이 있을 때 다른 일과 묶어 돌림) */
    fun schedule(c: Context) {
        if (!enabled(c)) return
        try {
            val js = c.getSystemService(JobScheduler::class.java)
            if (js.getPendingJob(JOB) != null) return
            js.schedule(
                JobInfo.Builder(JOB, ComponentName(c, UpdateJob::class.java))
                    .setPeriodic(EVERY_MS)
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                    .setPersisted(true)
                    .build(),
            )
        } catch (e: Exception) {
            Log.w(TAG, "확인 잡을 걸지 못함: ${e.message}")
        }
    }

    /** 켤 때: gap 안에 본 적 없으면 확인(앱 화면을 열 때·위젯이 그려질 때·펫 서비스가 켜질 때). done = 끝났거나 건너뜀 */
    fun kick(c: Context, gap: Long = START_GAP_MS, done: (() -> Unit)? = null) {
        if (!enabled(c)) { done?.invoke(); return }
        val now = System.currentTimeMillis()
        if (now - prefs(c).getLong("last", 0) in 0 until gap) { done?.invoke(); return }
        prefs(c).edit().putLong("last", now).apply() // 앱 화면·펫 서비스가 같이 켜져도 한 번만
        check(c, manual = false, done = done)
    }

    /** 올라와 있다고 알아 낸, 지금보다 높은 판(없으면 null) — 첫 화면 [업데이트] 칸이 이것을 보고 나타남 */
    fun available(c: Context): String? {
        if (!enabled(c)) return null
        val p = prefs(c)
        val code = p.getLong("newCode", 0)
        return if (code > me(c).second) p.getString("newVer", null) else null
    }

    /** 삼성 '자동 차단'이 켜져 있나 — 켜져 있으면 '출처를 알 수 없는 앱 설치'를 못 켬(읽을 수 없으면 false) */
    fun autoBlocker(c: Context): Boolean = try {
        Settings.Secure.getInt(c.contentResolver, "auto_blocker_enabled", 0) == 1
    } catch (e: Exception) {
        false
    }

    /**
     * 첫 화면 [업데이트] 한 단추: 지금 할 일 하나만 한다 — 허용이 꺼져 있으면 그 설정 화면으로, 시스템 확인 창이 기다리면 그 창을,
     * 받아 둔 판이 있으면 바로 깔고, 없으면 지금 확인해 받아 깐다(사람이 누른 것이라 앱 화면이 앞에 있어도 기다리지 않음).
     * 반환 true = 설정 화면으로 보냄(화면이 돌아오면 허용을 확인해 이어 깔도록 호출한 쪽이 표시해 둠)
     */
    fun go(a: Activity): Boolean {
        val st = note(a).state
        return when {
            !allowed(a) -> { openAllow(a); true }
            st == State.NEED_CONFIRM -> { openConfirm(a); false }
            else -> { installReady(a, manual = true); false }
        }
    }

    /** 확인(→ 받기 → 확인 → 설치)을 뒤 실에서. manual = 사람이 [업데이트 확인]을 누름 */
    fun check(c: Context, manual: Boolean, done: (() -> Unit)? = null) {
        val app = c.applicationContext
        if (!enabled(app)) { done?.invoke(); return }
        bg.execute {
            try {
                work(app, manual)
            } catch (e: Exception) {
                Log.w(TAG, "새 판 확인 안 됨: ${e.message}")
                say(app, State.ERROR, tr("새 판을 확인하지 못했어요 — ${Upd.reason(e)}", "Couldn't check for a new version: ${Upd.reason(e)}"))
            } finally {
                busy = false
                done?.invoke()
            }
        }
    }

    private fun myCert(c: Context): String = certs(
        c.packageManager.getPackageInfo(c.packageName, PackageManager.PackageInfoFlags.of(PackageManager.GET_SIGNING_CERTIFICATES.toLong())).signingInfo,
    ).firstOrNull() ?: ""

    private fun certs(s: SigningInfo?): List<String> {
        if (s == null) return emptyList()
        val md = MessageDigest.getInstance("SHA-256")
        return s.apkContentsSigners.map { Upd.hex(md.digest(it.toByteArray())) }.sorted()
    }

    private fun work(c: Context, manual: Boolean) {
        busy = true
        val p = prefs(c)
        val now = System.currentTimeMillis()
        p.edit().putLong("last", now).apply()
        if (manual) say(c, State.CHECKING, tr("확인하는 중…", "Checking…"))
        val (myName, myCode) = me(c)
        val bases = Upd.bases(p.getString("testBase", null))
        // 판 정보: 주소를 차례로(아이콘펫 주소가 로그인 화면·오류 쪽을 돌려줘도 다음 주소로).
        // 앞 주소의 판이 지금 판보다 높지 않으면(넘김 쪽 캐시가 예전 판을 줄 수 있음) 다음 주소도 보고 가장 높은 판을 씀
        var info: UpdInfo? = null
        var from = 0
        var why = ""
        val miss = ArrayList<String>()
        for ((k, b) in bases.withIndex()) {
            try {
                val i = Upd.parse(String(get(Upd.jsonUrl(b), 20_000) { Upd.readMax(it, Upd.MAX_JSON) }, Charsets.UTF_8))
                if (i == null) { miss.add("$b: 판 정보 모양이 이상함"); why = tr("판 정보가 이상해요", "The version info looks wrong"); continue }
                if (info == null || i.code > info.code) { info = i; from = k }
                if (i.code > myCode) break
            } catch (e: Exception) {
                miss.add("$b: ${e.message}")
                why = Upd.reason(e)
            }
        }
        miss.forEach { Log.i(TAG, "새 판 확인: $it") }
        val i = info ?: run {
            // 까닭을 첫 화면에 그대로 보임(숨기지 않음). 저절로 확인은 이미 더 중요한 안내(허용·확인 창·바뀜)를 덮어쓰지 않음
            // 저절로 확인(1시간 잡·위젯·앱 열기)이 잠깐 망이 끊겨 안 된 것까지 경고로 띄우지 않음 — 마지막으로 잘 본 지 하루가 넘었을 때만(사람이 누르면 늘)
            val keep = setOf(State.NEED_ALLOW.name, State.NEED_CONFIRM.name, State.UPDATED.name, State.WAIT.name, State.INSTALLING.name)
            val stale = now - p.getLong("okAt", 0) !in 0 until FAIL_SHOW_MS
            if (manual || (stale && p.getString("state", "") !in keep)) say(c, State.ERROR, "$CHECK_FAILED — ${why.ifEmpty { tr("서버에 닿지 못했어요", "Couldn't reach the server") }}")
            return
        }
        Log.i(TAG, "새 판 확인: ${bases[from]} → ${i.version}(${i.code}) · 지금 $myName($myCode)")
        p.edit().putLong("okAt", now).apply()
        // 지난 '확인하지 못했어요'는 이제 지난 일 — 새 판이 있다는 칸 아래에 남지 않게
        if (p.getString("state", "") == State.ERROR.name && (p.getString("text", "") ?: "").startsWith(CHECK_FAILED)) say(c, State.IDLE, tr("새 판이 있으면 저절로 받아 바꿔요", "New versions are installed automatically"))
        if (i.pkg != c.packageName) {
            // 되는 척 금지: 올라오는 판은 다른 이름(예: '아이콘펫 M' 용) — 이 앱은 스스로 받을 수 없음을 그대로 말함
            Log.w(TAG, "올라온 판 이름 ${i.pkg} ≠ 이 앱 ${c.packageName} — 받지 않음")
            say(c, State.ERROR, tr("이 앱(${c.packageName})은 올라오는 새 판(${i.pkg})과 이름이 달라 스스로 바꿀 수 없어요", "This app (${c.packageName}) has a different name from the new version (${i.pkg}), so it can't update itself"))
            return
        }
        val cert = myCert(c)
        val signedOk = i.cert.equals(cert, ignoreCase = true)
        // 첫 화면 [업데이트] 칸은 '깔 수 있는 새 판'만 알림(서명이 다른 판은 칸을 띄우지 않고 까닭만)
        if (i.code > myCode && signedOk) p.edit().putString("newVer", i.version).putLong("newCode", i.code).apply()
        else p.edit().remove("newVer").remove("newCode").apply()
        if (i.code > myCode && signedOk) main.post { listener?.invoke(note(c)) } // 열려 있는 첫 화면이 바로 칸을 그리게
        if (i.code <= myCode) {
            // 방금 바뀐 것("0.2.6 → 0.2.7 로 바뀌었어요")은 저절로 확인이 지우지 않음 — 사람이 누르면 '최신 판'
            if (manual || p.getString("state", "") != State.UPDATED.name) say(c, State.LATEST, tr("최신 판이에요", "You're up to date"))
            return
        }
        if (now - p.getLong("installAt", 0) in 0 until INSTALL_WAIT_MS) {
            Log.i(TAG, "설치하는 중 — 이번 확인은 건너뜀")
            // 사람이 누른 것이면 '확인하는 중…'에 멈춰 있지 않게
            if (manual) {
                if (p.getString("state", "") == State.NEED_CONFIRM.name) say(c, State.NEED_CONFIRM, tr("새 판 ${i.version} — 알림을 누르면 설치돼요", "Version ${i.version}: tap the notification to install"))
                else say(c, State.WAIT, tr("새 판 ${i.version} 로 바꾸는 중이에요 — 잠깐만요", "Updating to version ${i.version}, one moment"))
            }
            return
        }
        if (!signedOk) {
            // 다른 키로 서명한 판 → 깔리지 않음(덮어 깔기가 깨짐). 받지 않음
            Log.w(TAG, "올라온 판 ${i.version} 의 서명이 이 앱과 다름 — 받지 않음")
            say(c, State.ERROR, tr("새 판 ${i.version} 이 있지만 서명이 이 앱과 달라 깔 수 없어요", "Version ${i.version} exists, but its signature differs from this app, so it can't be installed"))
            return
        }
        val dir = File(c.cacheDir, "update").apply { mkdirs() }
        dir.listFiles()?.filter { it.name != i.file }?.forEach { it.delete() }
        val apk = File(dir, i.file)
        val ready = Upd.verify(apk, i)
        // 이미 받아 확인해 둔 판(허용을 기다리던 것)은 기다림 없이 바로 깖. 새로 받을 것만 6시간 기다림을 지킴
        if (!ready && !Upd.wanted(i, myCode, c.packageName, cert, p.getString("tried", null), now, manual)) {
            Log.i(TAG, "${i.version} 은 방금 받다 안 됨 — 조금 뒤 다시")
            return
        }
        if (!ready) {
            apk.delete()
            p.edit().putString("tried", "${i.code} $now").apply()
            say(c, State.DOWNLOADING, tr("새 판 ${i.version} 받는 중…", "Downloading version ${i.version}…"))
            val order = bases.drop(from) + bases.take(from)
            var got = false
            var dwhy = ""
            for (b in order) {
                try {
                    download(Upd.apkUrl(b, i), apk, i.size)
                    if (Upd.verify(apk, i)) { got = true; break }
                    Log.w(TAG, "$b: 받은 apk 가 판 정보와 다름(크기·sha256)")
                    dwhy = tr("받은 파일이 판 정보와 달라요", "The downloaded file doesn't match the version info")
                } catch (e: Exception) {
                    Log.w(TAG, "$b: apk 받기 안 됨 — ${e.message}")
                    dwhy = Upd.reason(e)
                }
                apk.delete()
            }
            if (!got) {
                say(c, State.ERROR, tr("새 판 ${i.version} 을 받지 못했어요 — $dwhy", "Couldn't download version ${i.version}: $dwhy"))
                return
            }
        }
        archiveProblem(c, apk, i)?.let {
            Log.w(TAG, "받은 ${i.file} 을 깔지 않음: $it")
            apk.delete()
            say(c, State.ERROR, tr("새 판 ${i.version} 이 이 앱과 맞지 않아 깔지 않았어요 — $it", "Version ${i.version} doesn't match this app, so it wasn't installed: $it"))
            return
        }
        p.edit().putString("ready", i.file).putLong("readyCode", i.code).putString("readyVer", i.version).apply()
        install(c, apk, i.version, i.code, manual)
    }

    /** 받아 확인까지 마친 판을 깖(허용을 켜고 돌아왔을 때 · 한 번 더 잡). manual = 사람이 누름 */
    fun installReady(c: Context, manual: Boolean = true, done: (() -> Unit)? = null) {
        val app = c.applicationContext
        bg.execute {
            try {
                val p = prefs(app)
                val f = File(File(app.cacheDir, "update"), p.getString("ready", "") ?: "")
                val code = p.getLong("readyCode", 0)
                val ver = p.getString("readyVer", "") ?: ""
                if (!f.isFile || code <= me(app).second) { work(app, manual); return@execute }
                install(app, f, ver, code, manual)
            } catch (e: Exception) {
                Log.w(TAG, "설치 안 됨: ${e.message}")
                say(app, State.ERROR, tr("새 판을 깔지 못했어요 — ${Upd.reason(e)}", "Couldn't install the new version: ${Upd.reason(e)}"))
            } finally {
                busy = false
                done?.invoke()
            }
        }
    }

    /** 한 번만 도는 잡으로 '받아 둔 판 깔기'를 다시(앱이 꺼져도 남음 — postDelayed 는 앱과 같이 사라짐) */
    private fun again(c: Context, ms: Long) {
        try {
            c.getSystemService(JobScheduler::class.java).schedule(
                JobInfo.Builder(JOB_AGAIN, ComponentName(c, UpdateJob::class.java))
                    .setMinimumLatency(ms)
                    .setOverrideDeadline(ms + 60_000L)
                    .setExtras(PersistableBundle().apply { putInt("again", 1) })
                    .build(),
            )
        } catch (e: Exception) {
            Log.w(TAG, "다시 하기 잡을 걸지 못함: ${e.message}")
        }
    }

    /** 이 앱 화면(메뉴·가져오기 등)이 맨 앞인가 — 펫 창·펫 서비스만 떠 있는 것은 아님 */
    private fun inFront(): Boolean {
        val ri = ActivityManager.RunningAppProcessInfo()
        ActivityManager.getMyMemoryState(ri)
        return ri.importance <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_FOREGROUND
    }

    private fun install(c: Context, apk: File, ver: String, code: Long, manual: Boolean) {
        if (!allowed(c)) {
            say(c, State.NEED_ALLOW, tr("새 판 $ver — 한 번만 허용하면 다음부터 알아서 바뀌어요", "Version $ver: allow once and future updates install themselves"))
            askAllow(c, ver, code, manual)
            return
        }
        if (Ringer.ringing) {
            // 알람이 울리는 중엔 바꾸지 않음(앱이 잠깐 꺼짐) — 5분 뒤 다시
            prefs(c).edit().remove("tried").apply()
            say(c, State.WAIT, tr("알람이 끝나면 새 판 $ver 로 바꿔요", "Will update to version $ver after the alarm ends"))
            again(c, 5 * 60_000L)
            return
        }
        if (!manual && inFront()) {
            // 사람이 앱 화면을 쓰는 중(펫 가져오기·메뉴 등)엔 저절로 바꾸지 않음 — 바꾸면 앱이 잠깐 꺼져 하던 일이 끊김
            say(c, State.WAIT, tr("앱 화면을 닫으면 새 판 $ver 로 바꿔요", "Will update to version $ver when you close the app"))
            again(c, 3 * 60_000L)
            return
        }
        val pi = c.packageManager.packageInstaller
        // 앞 세션을 버리면 시스템이 그 세션의 '중단됨' 결과를 보냄 — 지금 세션 번호를 먼저 지워 그 결과는 무시(onStatus)
        prefs(c).edit().remove("session").commit()
        pi.mySessions.forEach { s -> runCatching { pi.abandonSession(s.sessionId) } }
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
            setAppPackageName(c.packageName)
            setSize(apk.length())
            setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val id = pi.createSession(params)
        try {
            pi.openSession(id).use { s ->
                s.openWrite("base.apk", 0, apk.length()).use { out ->
                    apk.inputStream().use { it.copyTo(out) }
                    s.fsync(out)
                }
                prefs(c).edit().putString("from", me(c).first).putLong("installAt", System.currentTimeMillis()).putInt("session", id).commit()
                say(c, State.INSTALLING, tr("새 판 $ver 로 바꾸는 중이에요 — 펫이 잠깐 사라졌다 다시 나와요", "Updating to version $ver. The pet will disappear briefly and come back"))
                Log.i(TAG, "새 판 $ver($code) 설치 시작")
                val back = Intent(c, UpdateReceiver::class.java).setAction(A_STATUS).putExtra("version", ver).putExtra("code", code).putExtra("manual", manual)
                val pend = PendingIntent.getBroadcast(c, id, back, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE)
                s.commit(pend.intentSender)
            }
        } catch (e: Exception) {
            prefs(c).edit().remove("from").remove("installAt").remove("session").commit()
            runCatching { pi.abandonSession(id) }
            throw e
        }
    }

    /** 설치 결과(시스템 → 수신기) */
    fun onStatus(c: Context, i: Intent) {
        val st = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        val ver = i.getStringExtra("version") ?: ""
        val msg = i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE) ?: ""
        val sid = i.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1)
        val p = prefs(c)
        if (st != PackageInstaller.STATUS_SUCCESS && sid != p.getInt("session", -2)) {
            // 우리가 버린 앞 세션의 '중단됨' 같은 지난 결과 — 받아 둔 판을 지우지 않게 무시
            Log.i(TAG, "지난 설치 세션($sid) 결과 $st — 무시")
            return
        }
        Log.i(TAG, "설치 결과 $ver: $st $msg")
        when (st) {
            PackageInstaller.STATUS_PENDING_USER_ACTION -> {
                val code = i.getLongExtra("code", 0)
                val byHand = i.getBooleanExtra("manual", false) // 사람이 [업데이트]·[지금 바꾸기]를 눌러 시작한 설치
                if (allowed(c) && p.getLong("quiet", 0) != code && !byHand) {
                    // 안드로이드는 같은 앱을 30초 안에 연달아 무확인으로 바꾸면 확인을 물음(SilentUpdatePolicy).
                    // 허용이 켜져 있으면 알림 없이 45초 뒤 한 번 더 — 그래도 물으면 그때 알림
                    p.edit().putLong("quiet", code).remove("session").commit()
                    runCatching { c.packageManager.packageInstaller.abandonSession(sid) }
                    Log.i(TAG, "시스템이 확인을 물음 — 45초 뒤 조용히 다시")
                    say(c, State.WAIT, tr("곧 새 판 $ver 로 바꿔요", "Updating to version $ver soon"))
                    again(c, 45_000L)
                    return
                }
                // 허용을 켰는데도 시스템이 또 확인을 묻는 때 — 알림이나 메뉴 [지금 바꾸기]를 누르면 확인 창
                val ci = i.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java) ?: return
                ci.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                confirm = ci
                if (byHand) {
                    // 사람이 누른 설치 — 확인 창을 바로
                    runCatching { c.startActivity(Intent(ci)) }
                }
                val shown = post(c, tr("아이콘펫 새 판 $ver", "IconPet version $ver"), tr("누르면 설치돼요. 다음부터는 알아서 바뀌어요.", "Tap to install. Future updates install themselves."),
                    PendingIntent.getActivity(c, 2, Intent(ci), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
                say(c, State.NEED_CONFIRM, if (shown) tr("새 판 $ver — 알림이나 [지금 바꾸기]를 누르면 설치돼요", "Version $ver: tap the notification or [Update now] to install") else tr("새 판 $ver — [지금 바꾸기]를 누르면 설치돼요", "Version $ver: tap [Update now] to install"))
            }
            PackageInstaller.STATUS_SUCCESS -> {
                c.getSystemService(NotificationManager::class.java).cancel(NOTE_ID)
                // 바뀐 뒤 알림(onReplaced)이 먼저 '0.2.6 → 0.2.7' 을 적었으면 그대로
                if (me(c).first == ver && prefs(c).getString("state", "") != State.UPDATED.name) say(c, State.UPDATED, tr("새 판 $ver 로 바뀌었어요", "Updated to version $ver"))
            }
            else -> {
                // 깔다 안 됨 → 받아 둔 것도 지움(다음엔 6시간 뒤 새로 받아 다시)
                p.edit().remove("from").remove("installAt").remove("quiet").remove("session").apply()
                confirm = null
                File(c.cacheDir, "update").deleteRecursively()
                say(c, State.ERROR, tr("새 판 $ver 을 깔지 못했어요 — ${installWhy(st, msg)}", "Couldn't install version $ver: ${installWhy(st, msg)}"))
            }
        }
    }

    /** 시스템이 돌려준 설치 실패 코드 → 사람 말(코드 숫자·시스템 글도 끝에 붙여 까닭을 숨기지 않음) */
    private fun installWhy(st: Int, msg: String): String {
        val k = when (st) {
            PackageInstaller.STATUS_FAILURE_BLOCKED -> tr("이 폰이 설치를 막았어요(보안 설정·기기 관리)", "This phone blocked the install (security settings or device management)")
            PackageInstaller.STATUS_FAILURE_CONFLICT -> tr("깔린 앱과 서명이 맞지 않아요", "The signature doesn't match the installed app")
            PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> tr("이 폰에 맞지 않는 판이에요", "This version isn't compatible with this phone")
            PackageInstaller.STATUS_FAILURE_INVALID -> tr("받은 파일이 깨졌어요", "The downloaded file is corrupted")
            PackageInstaller.STATUS_FAILURE_STORAGE -> tr("저장 공간이 모자라요", "Not enough storage space")
            PackageInstaller.STATUS_FAILURE_ABORTED -> tr("설치 확인 창에서 취소했어요", "Canceled in the install prompt")
            else -> tr("설치가 안 됐어요", "The install didn't go through")
        }
        return if (msg.isEmpty()) k else "$k ($msg)"
    }

    /** 새 판으로 바뀐 뒤(MY_PACKAGE_REPLACED): 알림·받은 파일 치우고 메뉴에 한 줄 */
    fun onReplaced(c: Context) {
        val p = prefs(c)
        val from = p.getString("from", null)
        val now = me(c).first
        if (from != null && from != now) {
            p.edit().putString("state", State.UPDATED.name).putString("text", tr("$from → $now 로 바뀌었어요", "Updated from $from to $now")).apply()
            Log.i(TAG, "새 판으로 바뀜: $from → $now")
        }
        p.edit().remove("from").remove("installAt").remove("ready").remove("readyCode").remove("readyVer").remove("tried").remove("asked").remove("quiet").remove("session").remove("newVer").remove("newCode").apply()
        runCatching { c.getSystemService(NotificationManager::class.java).cancel(NOTE_ID) }
        File(c.cacheDir, "update").deleteRecursively()
        schedule(c)
    }

    /** 시험 고리 */
    fun onTest(c: Context, i: Intent) {
        if (i.hasExtra("base")) {
            val b = i.getStringExtra("base")?.trim().orEmpty()
            if (b.isEmpty()) prefs(c).edit().remove("testBase").apply()
            else if (Upd.okTestBase(b)) prefs(c).edit().putString("testBase", b.trimEnd('/')).apply()
            Log.i(TAG, "시험 주소: ${prefs(c).getString("testBase", "(없음)")}")
        }
        if (i.getBooleanExtra("check", false)) check(c, manual = i.getBooleanExtra("manual", false))
    }

    /** '이 출처 허용' 안내: 알림 한 줄(판마다 한 번. 사람이 누른 확인이면 메뉴가 보여 주므로 알림 없음) */
    private fun askAllow(c: Context, ver: String, code: Long, manual: Boolean) {
        val p = prefs(c)
        if (manual || p.getLong("asked", 0) == code) return
        p.edit().putLong("asked", code).apply()
        post(c, tr("아이콘펫 새 판 $ver", "IconPet version $ver"), tr("눌러서 '이 출처 허용'을 한 번만 켜 주세요. 다음부터는 알아서 바뀌어요.", "Tap to turn on 'Allow from this source' once. Future updates install themselves."),
            PendingIntent.getActivity(c, 1, Intent(c, UpdateActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
    }

    /** 알림을 띄움 — 실제로 보이면 true(알림 권한·이 칸이 꺼져 있으면 false: 메뉴 글이 그 까닭을 말함) */
    private fun post(c: Context, title: String, text: String, tap: PendingIntent): Boolean {
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CH, tr("새 판", "New version"), NotificationManager.IMPORTANCE_DEFAULT).apply {
            description = tr("새 판을 깔려면 한 번 허용이 필요할 때", "When one-time permission is needed to install a new version")
            setSound(null, null)
            setShowBadge(false)
        })
        try {
            nm.notify(NOTE_ID, Notification.Builder(c, CH)
                .setSmallIcon(R.drawable.ic_note)
                .setContentTitle(title)
                .setContentText(text)
                .setStyle(Notification.BigTextStyle().bigText(text))
                .setAutoCancel(true)
                .setContentIntent(tap)
                .build())
        } catch (e: SecurityException) {
            Log.i(TAG, "알림 권한이 없어 안내 알림을 못 띄움(메뉴에는 보임)")
            return false
        }
        return nm.areNotificationsEnabled() && nm.getNotificationChannel(CH)?.importance != NotificationManager.IMPORTANCE_NONE
    }

    /** 메뉴 [지금 바꾸기](시스템이 확인을 물을 때): 붙잡아 둔 확인 창을 엶. 없으면(앱이 다시 켜짐) 다시 깔기 → 확인 창이 바로 뜸 */
    fun openConfirm(a: Activity) {
        val ci = confirm
        if (ci != null && runCatching { a.startActivity(Intent(ci)) }.isSuccess) return
        installReady(a, manual = true)
    }

    /** 설정의 '출처를 알 수 없는 앱 설치 › 이 앱' 화면을 바로 엶 */
    fun openAllow(a: Activity) {
        try {
            a.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${a.packageName}")))
        } catch (e: Exception) {
            a.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${a.packageName}")))
        }
    }

    // ---- 받기

    private fun open(url: String, readMs: Int): HttpURLConnection = (URL(url).openConnection() as HttpURLConnection).apply {
        connectTimeout = 15_000
        readTimeout = readMs
        instanceFollowRedirects = true
        useCaches = false
        setRequestProperty("User-Agent", "IconPet-Android")
        setRequestProperty("Cache-Control", "no-cache")
    }

    private fun <T> get(url: String, readMs: Int, read: (InputStream) -> T): T {
        val c = open(url, readMs)
        try {
            val code = c.responseCode
            if (code != 200) throw IOException("HTTP $code")
            return c.inputStream.use(read)
        } finally {
            c.disconnect()
        }
    }

    private fun download(url: String, dest: File, size: Long) {
        val part = File(dest.parentFile, dest.name + ".part")
        part.delete()
        get(url, 60_000) { inp ->
            part.outputStream().use { out ->
                val buf = ByteArray(64 * 1024)
                var total = 0L
                while (true) {
                    val n = inp.read(buf)
                    if (n < 0) break
                    total += n
                    if (total > size) throw IOException(Upd.OWN + tr("알려 준 크기보다 큼", "Larger than the stated size"))
                    out.write(buf, 0, n)
                }
            }
        }
        if (part.length() != size) { part.delete(); throw IOException(Upd.OWN + tr("받은 크기가 다름(${part.length()} ≠ $size)", "Downloaded size differs (${part.length()} ≠ $size)")) }
        if (!part.renameTo(dest)) { part.delete(); throw IOException(Upd.OWN + tr("받은 파일을 옮기지 못함", "Couldn't move the downloaded file")) }
    }

    /** apk 안이 이 앱의 다음 판인가(이름·판 번호·서명 인증서). 맞으면 null, 아니면 까닭 */
    private fun archiveProblem(c: Context, f: File, i: UpdInfo): String? {
        val pm = c.packageManager
        val flags = PackageManager.PackageInfoFlags.of(PackageManager.GET_SIGNING_CERTIFICATES.toLong())
        val a = pm.getPackageArchiveInfo(f.path, flags) ?: return tr("apk 를 읽지 못함", "Couldn't read the apk")
        if (a.packageName != c.packageName) return tr("다른 앱(${a.packageName})", "A different app (${a.packageName})")
        if (a.longVersionCode != i.code) return tr("판 번호가 판 정보와 다름(${a.longVersionCode} ≠ ${i.code})", "Version number differs from the version info (${a.longVersionCode} ≠ ${i.code})")
        if (a.longVersionCode <= me(c).second) return tr("지금보다 높은 판이 아님", "Not newer than the current version")
        val mine = certs(pm.getPackageInfo(c.packageName, flags).signingInfo)
        val theirs = certs(a.signingInfo)
        if (mine.isEmpty() || mine != theirs) return tr("서명이 이 앱과 다름", "Signature differs from this app")
        if (!theirs.contains(i.cert)) return tr("서명이 판 정보와 다름", "Signature differs from the version info")
        return null
    }
}

/** 1시간마다 확인(시스템이 망이 있을 때 부름) */
class UpdateJob : JobService() {
    override fun onStartJob(p: JobParameters): Boolean {
        if (p.extras.getInt("again", 0) == 1) Updater.installReady(this, manual = false) { jobFinished(p, false) }
        else Updater.check(this, manual = false) { jobFinished(p, false) }
        return true
    }

    override fun onStopJob(p: JobParameters) = false
}

/** 설치 결과(시스템이 보냄)·시험 고리 — 내보내지 않음 */
class UpdateReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        when (i.action) {
            Updater.A_STATUS -> Updater.onStatus(c, i)
            Updater.A_TEST -> Updater.onTest(c, i)
        }
    }
}

/**
 * 안내 알림을 누름 → '이 출처 허용' 설정 화면을 바로 엶 → 켜고 돌아오면 받아 둔 새 판을 바로 깖.
 * 화면 없음(투명) — 사람이 볼 것은 설정 화면 하나
 */
class UpdateActivity : Activity() {
    private var sent = false

    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        sent = s?.getBoolean("sent") ?: false
    }

    override fun onSaveInstanceState(o: Bundle) {
        super.onSaveInstanceState(o)
        o.putBoolean("sent", sent)
    }

    override fun onResume() {
        super.onResume()
        if (Updater.allowed(this)) {
            Updater.installReady(this)
            Toast.makeText(this, tr("새 판으로 바꿔요 — 펫이 잠깐 사라졌다 다시 나와요", "Updating. The pet will disappear briefly and come back"), Toast.LENGTH_LONG).show()
            finish()
        } else if (!sent) {
            sent = true
            Updater.openAllow(this)
        } else {
            finish() // 안 켜고 돌아옴 — 펫 메뉴의 [허용하기]나 다음 새 판 알림으로 다시
        }
    }
}
