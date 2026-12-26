package kr.co.vaccorp.mypet

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.util.Log
import java.io.File
import java.util.concurrent.Executors

/**
 * 위젯·홈 배경 방식: 상시 포그라운드 서비스 없이 뒤에서 펫 묶음 넣기(앱에 든 기본 펫·파일로 받은 것)·위젯 갱신·일정/앱 알림만 조용히 처리.
 * 다른 앱 위 방식이면 같은 일을 PetService 가 함.
 */
object PetWork {
    const val TAG = "mypet"
    const val CHANGED = PetService.CHANGED
    private const val ALERT_CH = "pet_alerts"

    val io = Executors.newSingleThreadExecutor { r ->
        Thread({ Process.setThreadPriority(Process.THREAD_PRIORITY_BACKGROUND); r.run() }, "pet-work")
    }
    private val main = Handler(Looper.getMainLooper())
    private var reloadLater = Runnable {}

    fun changed(c: Context) {
        c.sendBroadcast(Intent(CHANGED).setPackage(c.packageName))
    }

    /** PetService.start(action) 가 위젯 방식에서 서비스 대신 여기로 옴 — 서비스가 하던 일 가운데 위젯에 뜻 있는 것만 */
    fun handle(c: Context, action: String?, pet: String?) {
        when (action) {
            PetService.A_IMPORT -> importInbox(c)
            // 크기 [+]를 빨리 여러 번 눌러도 마지막 값으로 한 번만 새로 그림
            PetService.A_RELOAD, PetService.A_SIZE, null -> {
                val app = c.applicationContext
                main.removeCallbacks(reloadLater)
                reloadLater = Runnable { reload(app) }
                main.postDelayed(reloadLater, 200)
            }
            // 숨기기·끄기·구역·앱 규칙은 다른 앱 위 방식에만 있음. 기울기 켜고 끄기는 홈 배경이 다시 읽게 알림
            else -> changed(c.applicationContext)
        }
    }

    /** 묶음이 생겼는데 펫이 없으면 한 마리를 내놓고, 빠진 묶음을 가리키던 펫은 있는 묶음으로 고침 */
    fun ensurePets(c: Context): Pair<List<PetConf>, Map<String, Pack>> {
        val packs = PackIo.all(Store.packsRoot(c)).associateBy { it.id }
        var confs = Store.pets(c)
        if (confs.isEmpty() && packs.isNotEmpty()) {
            Store.addPet(c, (packs[FIRST_PET] ?: packs.values.first()).id)
            confs = Store.pets(c)
        }
        val firstPack = packs.values.firstOrNull()
        if (firstPack != null) {
            var fixed = false
            val next = confs.map { p ->
                if (p.pack in packs) p else {
                    fixed = true
                    p.copy(pack = firstPack.id)
                }
            }
            if (fixed) {
                Store.savePets(c, next)
                confs = Store.pets(c)
            }
        }
        return confs to packs
    }

    /** 설정(펫·크기·앱·숨기기)이 바뀜 → 위젯과 열려 있는 화면을 바로 새로 고침 */
    fun reload(c: Context, done: (() -> Unit)? = null) {
        val app = c.applicationContext
        io.execute {
            try {
                ensurePets(app)
                PetWidget.renderAllSync(app)
            } catch (e: Throwable) {
                Log.w(TAG, "위젯 새로 고침 안 됨: ${e.message}")
            } finally {
                main.post {
                    changed(app)
                    done?.invoke()
                }
            }
        }
    }

    /**
     * 앱에 든 기본 펫 묶음(assets/packs/<이름>.zip → 묶음 id "b-<이름>") — 판(BUILTIN_VER)이 바뀌면 다시 넣음.
     * 2(0.4.4): 공식 펫 최신판(tools/official_assets.py) — 폰의 그 펫이 이미 같은 판(Official.ver)이면 그대로
     */
    const val BUILTIN_VER = 2
    /** 처음 내놓는 펫 */
    const val FIRST_PET = "b-rooki"

    /**
     * 앱에 든 기본 펫(루키·냥키·멍키)을 넣어 둠 — 받지 않고 앱에서 바로 고름.
     * 뒤 스레드(io)에서 부름. 새로 넣었으면 true
     */
    fun installBuiltins(c: Context): Boolean {
        val app = c.applicationContext
        val root = Store.packsRoot(app)
        val sp = app.getSharedPreferences("pet", Context.MODE_PRIVATE)
        val fresh = sp.getInt("builtinVer", 0) == BUILTIN_VER
        // 같은 펫의 새 판이 폰에 있어 정리한 기본 펫(dedupe)은 다시 넣지 않음
        val off = sp.getStringSet(BUILTIN_OFF, emptySet()).orEmpty()
        var put = false
        var bad = false
        val vers = Official.assetVers(app)
        for (name in app.assets.list("packs").orEmpty().filter { it.endsWith(".zip") }.sorted()) {
            val id = "b-" + name.removeSuffix(".zip")
            val av = vers[name.removeSuffix(".zip")].orEmpty()
            if (id in off) continue
            if (fresh && File(root, id).isDirectory) continue
            // 폰의 그 펫이 이미 같은 그림 판이면(12동작 판이든 와이파이에서 받은 전체 묶음이든) 그대로
            if (File(root, id).isDirectory && av.isNotEmpty() && Official.ver(app, id).removePrefix("lite-") == av.removePrefix("lite-")) continue
            val tmp = File(app.cacheDir, "builtin-$name")
            try {
                app.assets.open("packs/$name").use { inp -> tmp.outputStream().use { inp.copyTo(it) } }
                val p = PackIo.import(tmp, root, id)
                Official.setVer(app, id, av)
                main.post { Sprites.drop(id); Clips.drop(id) }
                put = true
                Log.i(TAG, "기본 펫 넣음: ${p.name} · ${p.motions.size}동작")
            } catch (e: Exception) {
                bad = true
                Log.w(TAG, "기본 펫 못 넣음($name): ${e.message}")
            } finally {
                tmp.delete()
            }
        }
        if (!bad) sp.edit().putInt("builtinVer", BUILTIN_VER).apply()
        return put
    }

    private const val BUILTIN_OFF = "builtinOff"

    /**
     * 같은 펫이 두 번 있으면(PackDedupe — 앱에 든 기본 펫과 예전 판이 받은 같은 공식 펫) 새 판 하나만 남김:
     * 예전 판을 가리키던 펫은 새 판으로 옮기고 예전 판 묶음은 지움(기본 펫이면 다시 넣지 않게 적어 둠). 뒤 스레드(io)에서. 바꿨으면 true
     */
    fun dedupe(c: Context): Boolean {
        val app = c.applicationContext
        val root = Store.packsRoot(app)
        val sp = app.getSharedPreferences("pet", Context.MODE_PRIVATE)
        val packs = PackIo.all(root)
        // 대신하던 새 판이 없어졌으면 기본 펫을 다시 넣게 풀어 둠(다음 켤 때 installBuiltins)
        val off0 = sp.getStringSet(BUILTIN_OFF, emptySet()).orEmpty()
        val off = off0.filter { b -> packs.any { PackDedupe.fromWork(it.id) && it.name == PackDedupe.OFFICIAL[b] } }.toMutableSet()
        val plan = PackDedupe.plan(packs.map { PackDedupe.Info(it.id, it.name, it.motions.size) })
        if (plan.isEmpty()) {
            if (off != off0) sp.edit().putStringSet(BUILTIN_OFF, off).apply()
            return false
        }
        val pets = Store.pets(app)
        if (pets.any { it.pack in plan }) Store.savePets(app, pets.map { p -> plan[p.pack]?.let { p.copy(pack = it) } ?: p })
        for ((gone, keep) in plan) {
            if (PackDedupe.builtin(gone)) off.add(gone)
            File(root, gone).deleteRecursively()
            main.post { Sprites.drop(gone) }
            Log.i(TAG, "같은 펫 정리: $gone → $keep")
        }
        sp.edit().putStringSet(BUILTIN_OFF, off).apply()
        return true
    }

    fun builtins(c: Context) {
        val app = c.applicationContext
        io.execute {
            val put = try { installBuiltins(app) } catch (e: Throwable) { Log.w(TAG, "기본 펫 넣기 안 됨: ${e.message}"); false }
            val dup = try { dedupe(app) } catch (e: Throwable) { Log.w(TAG, "같은 펫 정리 안 됨: ${e.message}"); false }
            if (put || dup) {
                ensurePets(app)
                try { PetWidget.renderAllSync(app) } catch (_: Throwable) {}
                main.post { changed(app) }
            }
        }
    }

    /** 데이터 inbox 폴더의 zip 묶음을 풀어 넣고 위젯을 새로 고침 */
    fun importInbox(c: Context, done: (() -> Unit)? = null) {
        val app = c.applicationContext
        io.execute {
            val inbox = File(app.filesDir, "inbox")
            val zips = inbox.listFiles { f -> f.name.endsWith(".zip") }?.sortedBy { it.name }.orEmpty()
            var imported = false
            for (z in zips) {
                try {
                    val id = "f" + Integer.toHexString(PackIo.nameOf(z).hashCode())
                    val p = PackIo.import(z, Store.packsRoot(app), id)
                    Log.i(TAG, "묶음 넣음: ${p.name} · ${p.motions.size}동작")
                    main.post { Sprites.drop(id) }
                    imported = true
                } catch (e: Exception) {
                    Log.w(TAG, "묶음 못 넣음(${z.name}): ${e.message}")
                } finally {
                    z.delete()
                }
            }
            if (imported) {
                ensurePets(app)
                PetWidget.renderAllSync(app)
                main.post { changed(app) }
            }
            main.post { done?.invoke() }
        }
    }

    /** 일정·앱 알림: 오버레이 없이 시스템 알림으로 정직하게 표시 */
    fun notifyAlert(c: Context, head: String, text: String, tap: PendingIntent?, idSeed: String, visibility: Int = Notification.VISIBILITY_PRIVATE): Boolean {
        val nm = c.getSystemService(NotificationManager::class.java)
        // 알림 권한을 거절했거나 채널을 껐으면 실제로 안 뜸 → 알렸다고 적지 않게 false (일정은 켜질 때 다시 맞춤)
        if (!nm.areNotificationsEnabled()) { Log.i(TAG, "알림 꺼져 있음 — 못 알림($head)"); return false }
        nm.createNotificationChannel(NotificationChannel(ALERT_CH, "일정 · 앱 알림", NotificationManager.IMPORTANCE_DEFAULT).apply {
            description = "펫이 알려 주는 일정과 알림"
            setShowBadge(false)
        })
        if (nm.getNotificationChannel(ALERT_CH)?.importance == NotificationManager.IMPORTANCE_NONE) { Log.i(TAG, "알림 채널 꺼져 있음 — 못 알림($head)"); return false }
        return try {
            val b = Notification.Builder(c, ALERT_CH)
                .setSmallIcon(R.drawable.ic_note)
                .setContentTitle(head)
                .setContentText(text)
                .setStyle(Notification.BigTextStyle().bigText(text))
                .setVisibility(visibility)
                .setAutoCancel(true)
            if (tap != null) b.setContentIntent(tap)
            nm.notify(8100 + (idSeed.hashCode() and 0x3ff), b.build())
            Log.i(TAG, "알림 보임($head)")
            true
        } catch (e: SecurityException) {
            Log.i(TAG, "알림 권한 없음: ${e.message}")
            false
        }
    }
}
