package kr.co.vaccorp.mypet

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.os.SystemClock
import android.util.Log
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors

/**
 * 공식 펫 최신판(0.4.4):
 * 갤러리 목록 맨 앞 공식 펫(official, version = 묶음 해시)과 폰에 있는 같은 펫(앱에 든 b-…, 예전 판이 받은 s<n>, 갤러리에서 받은 g<id> — 이름이 같으면 같은 펫)의
 * 판이 다르면 받아서 그 자리(같은 묶음 id)를 바꿈 → 사람이 정한 크기·차례는 그대로.
 * 받기는 와이파이(데이터 요금 없는 망)일 때만 뒤에서, 한 마리씩(복댕이 묶음 약 100MB). 받는 중은 첫 화면 펫 칸 아래 한 줄. 못 받으면 예전 판 그대로.
 * 폰에 없는 공식 펫은 받지 않음(펫 더하기에서 [키우기]를 눌러야 받음). 앱에 든 기본 펫 판은 assets/packs/versions.json(tools/official_assets.py 가 만듦) —
 * 앱 크기 때문에 12동작만 든 "lite-<판>": 그림은 같은 판이라 새 판으로 치되, 펫으로 쓰는 중이면 와이파이에서 모든 동작이 든 묶음으로 바꿈.
 */
object Official {
    private const val SP = "official"
    private const val GAP_MS = 10 * 60_000L
    // 단위 시험(JVM)에서 same() 만 부를 때 안드로이드 부품을 만들지 않게 by lazy
    private val io by lazy { Executors.newSingleThreadExecutor { r -> Thread({ Process.setThreadPriority(Process.THREAD_PRIORITY_BACKGROUND); r.run() }, "pet-official") } }
    private val main by lazy { Handler(Looper.getMainLooper()) }
    @Volatile private var lastAt = -GAP_MS
    @Volatile private var running = false

    /** 받는 중 글(없으면 null) — 첫 화면이 보임 */
    @Volatile var note: String? = null
        private set
    /** 첫 화면이 보는 동안만(메인 스레드에서 부름) */
    var listener: (() -> Unit)? = null

    fun ver(c: Context, packId: String): String = c.getSharedPreferences(SP, Context.MODE_PRIVATE).getString("ver:$packId", "").orEmpty()
    fun setVer(c: Context, packId: String, v: String) {
        c.getSharedPreferences(SP, Context.MODE_PRIVATE).edit().putString("ver:$packId", v).apply()
    }

    /** 앱에 든 기본 펫 판(assets/packs/versions.json — "rooki" → 해시). 못 읽으면 빈 값 */
    fun assetVers(c: Context): Map<String, String> = try {
        val j = JSONObject(c.assets.open("packs/versions.json").bufferedReader().use { it.readText() })
        j.keys().asSequence().associateWith { j.optString(it) }
    } catch (e: Exception) {
        emptyMap()
    }

    /** 폰의 이 묶음 판이 서버 판과 같은 그림인지(앱에 든 12동작 판 포함) */
    fun current(c: Context, packId: String, g: Gallery.Pet): Boolean = ver(c, packId).removePrefix("lite-") == g.ver

    /** 폰의 이 묶음이 이 공식 펫인지(같은 갤러리 펫이거나, 앱에 든·예전 판이 받은 묶음 가운데 이름이 같음) */
    fun same(packId: String, packName: String, g: Gallery.Pet): Boolean =
        g.official && (packId == Gallery.packId(g.id) || ((PackDedupe.builtin(packId) || PackDedupe.fromWork(packId)) && packName == g.name))

    /** 와이파이 등 데이터 요금 없는 망인지 */
    fun unmetered(c: Context): Boolean {
        val cm = c.getSystemService(ConnectivityManager::class.java) ?: return false
        val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
        return caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET) && caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
    }

    private fun say(s: String?) {
        note = s
        main.post { listener?.invoke() }
    }

    /** 앱을 열 때(10분에 한 번까지) — 뒤에서 확인하고 필요하면 받음 */
    fun check(c: Context, force: Boolean = false) {
        val app = c.applicationContext
        val now = SystemClock.elapsedRealtime()
        if (running || (!force && now - lastAt < GAP_MS)) return
        lastAt = now
        running = true
        // 앱에 든 기본 펫 넣기(PetWork.io 에 먼저 들어간 일)가 끝난 뒤에 봄 — 막 바뀐 기본 펫 판을 보고 정하게
        PetWork.io.execute {
            io.execute {
                try { refresh(app) } catch (t: Throwable) { Log.w(PetWork.TAG, "공식 펫 확인 안 됨: ${t.message}") } finally { running = false; say(null) }
            }
        }
    }

    /** 뒤 스레드: 판이 다른 폰의 공식 펫을 바꿈. 하나라도 바꿨으면 true */
    fun refresh(app: Context): Boolean {
        val offs = Gallery.page(0).pets.filter { it.official && it.ver.isNotEmpty() }
        val root = Store.packsRoot(app)
        var changed = false
        for (g in offs) {
            // 펫으로 쓰는 묶음만(안 쓰는 예전 판은 펫 더하기에서 [키우기]를 누를 때 새로 받음)
            val used = Store.pets(app).map { it.pack }.toSet()
            val stale = PackIo.all(root).filter { it.id in used && same(it.id, it.name, g) && ver(app, it.id) != g.ver }
            if (stale.isEmpty()) continue
            if (!unmetered(app)) {
                Log.i(PetWork.TAG, "공식 펫 새 판(${g.name}) — 와이파이에서 받음")
                continue
            }
            val tmp = File(app.cacheDir, "official-${g.id}.zip")
            try {
                var last = 0L
                Gallery.download(g, tmp) { got, total ->
                    val t = SystemClock.uptimeMillis()
                    if (t - last >= 500 || got == total) { last = t; say(tr("${g.name} 새 판", "New ${g.name}") + " · " + Gallery.progress(got, total)) }
                }
                say(tr("${g.name} 새 판으로 바꾸는 중", "Updating ${g.name}"))
                for (p in stale) {
                    PackIo.import(tmp, root, p.id)
                    setVer(app, p.id, g.ver)
                    main.post { Sprites.drop(p.id); Clips.drop(p.id) }
                    Log.i(PetWork.TAG, "공식 펫 새 판: ${g.name} → ${p.id} (${g.ver})")
                    changed = true
                }
            } catch (e: Exception) {
                Log.w(PetWork.TAG, "공식 펫 새 판 못 받음(${g.name}) — 예전 판 그대로: ${e.message}")
            } finally {
                tmp.delete()
            }
        }
        if (changed) {
            PetWork.ensurePets(app)
            try { PetWidget.renderAllSync(app) } catch (_: Throwable) {}
            main.post { PetWork.changed(app) }
        }
        return changed
    }
}
