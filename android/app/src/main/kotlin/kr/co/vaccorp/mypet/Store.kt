package kr.co.vaccorp.mypet

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * 펫 한 마리 설정. mode = "play"(놀기만, 기본) | "app"(누르면 그 앱을 엶).
 * size = 전체 크기(%) — 묶음에 든 동작별 크기·자리(만든 사람이 정한 값) 위에 이것만 곱함(앱이 동작마다 다시 맞추지 않음)
 */
data class PetConf(
    val id: String,
    val pack: String,
    val mode: String = "play",
    val app: String = "",
    val appLabel: String = "",
    val hidden: Boolean = false,
    val size: Int = SIZE_DEFAULT,
) {
    fun json(): JSONObject = JSONObject().put("id", id).put("pack", pack).put("mode", mode).put("app", app).put("appLabel", appLabel).put("hidden", hidden).put("size", size)

    companion object {
        const val SIZE_DEFAULT = 100
        /** 작게는 손가락으로 집을 만큼. 크게는 폰 메모리(칸을 보이는 크기로 풀어 둠 — 크기의 제곱으로 늚)·화면을 덮지 않을 만큼. 칸 높이 256 묶음은 약 150% 넘으면 늘려 그려 조금 흐려짐 */
        const val SIZE_MIN = 50
        const val SIZE_MAX = 250
        const val SIZE_STEP = 10
        fun clampSize(v: Int) = v.coerceIn(SIZE_MIN, SIZE_MAX)
        fun of(j: JSONObject) = PetConf(j.getString("id"), j.getString("pack"), j.optString("mode", "play"), j.optString("app"), j.optString("appLabel"), j.optBoolean("hidden"),
            clampSize(j.optInt("size", SIZE_DEFAULT)))
    }
}

/** 앱 설정 한 곳(SharedPreferences 하나) */
object Store {
    private fun sp(c: Context) = c.getSharedPreferences("pet", Context.MODE_PRIVATE)

    fun packsRoot(c: Context) = File(c.filesDir, "packs")

    /** 0.4.5: 예전 판이 남긴 서버 잇기 열쇠·상태 파일을 지움(받아 둔 펫 묶음은 그대로 둠) */
    fun dropOldLink(c: Context) {
        for (n in listOf("sync.key", "sync.json", ".sync.json.new")) File(c.filesDir, n).delete()
    }

    fun pets(c: Context): List<PetConf> = try {
        val a = JSONArray(sp(c).getString("pets", "[]"))
        val list = (0 until a.length()).map { PetConf.of(a.getJSONObject(it)) }
        // 같은 밀리초에 더한 펫은 id 가 같았음(시험 ensurePets 등) → "이 펫만" 크기가 두 마리를 바꾸고 한 마리는 안 바뀜.
        // id 는 창·메뉴 찾기에만 쓰여(파일 열쇠 아님) 뒤의 것을 새 id 로 고쳐 저장
        if (list.distinctBy { it.id }.size == list.size) list
        else {
            val seen = HashSet<String>()
            list.map { p -> if (seen.add(p.id)) p else p.copy(id = freeId(seen)).also { seen.add(it.id) } }
                .also { savePets(c, it); android.util.Log.i("mypet", "같은 id 펫 고침: ${list.map { it.id }} → ${it.map { it.id }}") }
        }
    } catch (e: Exception) {
        emptyList()
    }

    /** 아직 안 쓴 펫 id("p" + 밀리초 36진수, 쓰였으면 1씩 올림) */
    fun freeId(used: Set<String>): String {
        var t = System.currentTimeMillis()
        while ("p" + t.toString(36) in used) t++
        return "p" + t.toString(36)
    }

    fun savePets(c: Context, list: List<PetConf>) {
        sp(c).edit().putString("pets", JSONArray(list.map { it.json() }).toString()).apply()
    }

    fun update(c: Context, id: String, f: (PetConf) -> PetConf) = savePets(c, pets(c).map { if (it.id == id) f(it) else it })

    fun addPet(c: Context, pack: String): PetConf {
        val list = pets(c)
        val p = PetConf(freeId(list.map { it.id }.toSet()), pack)
        savePets(c, list + p)
        return p
    }

    fun removePet(c: Context, id: String) = savePets(c, pets(c).filter { it.id != id })

    /** 펫 목록·다닐 구역·받은 묶음이 바뀌었는지 견줄 값(홈 배경이 안 보이는 동안 바뀐 것을 다시 보일 때 알아챔) */
    fun petsStamp(c: Context): String =
        sp(c).getString("pets", "") + "|" + sp(c).getString("zone", "") + "|" +
            (packsRoot(c).listFiles()?.sortedBy { it.name }?.joinToString(",") { it.name + ":" + it.lastModified() } ?: "")

    /** 서비스를 켜 둘지(알림 [끄기]로 끔, 앱을 열면 다시 켬) */
    var Context.petsOn: Boolean
        get() = sp(this).getBoolean("on", true)
        set(v) { sp(this).edit().putBoolean("on", v).apply() }

    // ---- 깨우기 알람: 기기 보호 저장소(폰을 다시 켜고 잠금을 풀기 전에도 읽혀야 다시 맞춤)

    private fun de(c: Context) = c.createDeviceProtectedStorageContext().getSharedPreferences("alarm", Context.MODE_PRIVATE)

    fun alarms(c: Context): List<Alarm> = try {
        val a = JSONArray(de(c).getString("list", "[]"))
        (0 until a.length()).map { i ->
            val j = a.getJSONObject(i)
            Alarm(j.getString("id"), j.getInt("hour"), j.getInt("minute"), j.optInt("days"), j.optString("name", tr("깨우기", "Wake up")), j.optInt("taps", 10), j.optBoolean("on", true))
        }.sortedBy { it.hour * 60 + it.minute }
    } catch (e: Exception) {
        emptyList()
    }

    fun saveAlarms(c: Context, list: List<Alarm>) {
        val a = JSONArray(list.map { JSONObject().put("id", it.id).put("hour", it.hour).put("minute", it.minute).put("days", it.days).put("name", it.name).put("taps", it.taps).put("on", it.on) })
        de(c).edit().putString("list", a.toString()).commit()
    }

    fun putAlarm(c: Context, a: Alarm) = saveAlarms(c, alarms(c).filter { it.id != a.id } + a)
    fun removeAlarm(c: Context, id: String) = saveAlarms(c, alarms(c).filter { it.id != id })
    fun newAlarmId() = "a" + System.currentTimeMillis().toString(36)

    // ---- 일정 알림 · 앱 알림 (켤 때만 권한을 물음)

    fun calOn(c: Context) = sp(c).getBoolean("calOn", false)
    fun calLead(c: Context) = sp(c).getInt("calLead", 10)
    fun setCal(c: Context, on: Boolean = calOn(c), lead: Int = calLead(c)) = sp(c).edit().putBoolean("calOn", on).putInt("calLead", lead).apply()

    /** 이미 알린 일정(id@시작) — 하루 지난 것은 지움 */
    fun calDone(c: Context): Set<String> = sp(c).getStringSet("calDone", emptySet())!!.toSet()
    @Synchronized fun addCalDone(c: Context, keys: Collection<String>, now: Long) {
        val keep = calDone(c).filter { (it.substringAfter('@').toLongOrNull() ?: 0) > now - 86_400_000 }
        sp(c).edit().putStringSet("calDone", (keep + keys).toSet()).apply()
    }

    fun notiOn(c: Context) = sp(c).getBoolean("notiOn", false)
    fun setNotiOn(c: Context, on: Boolean) = sp(c).edit().putBoolean("notiOn", on).apply()

    /** 알림을 펫이 알려 줄 앱(패키지 → 이름). 기본: 유튜브 */
    fun notiApps(c: Context): Map<String, String> = try {
        val j = JSONObject(sp(c).getString("notiApps", null) ?: JSONObject().put(Notices.YOUTUBE, "YouTube").toString())
        j.keys().asSequence().associateWith { j.getString(it) }
    } catch (e: Exception) {
        emptyMap()
    }

    fun setNotiApps(c: Context, m: Map<String, String>) = sp(c).edit().putString("notiApps", JSONObject(m).toString()).apply()

    // ---- 기울기 움직임 (기본 켜짐)
    fun tiltOn(c: Context) = sp(c).getBoolean("tiltOn", true)
    fun setTiltOn(c: Context, on: Boolean) = sp(c).edit().putBoolean("tiltOn", on).apply()
    fun tiltSense(c: Context) = sp(c).getInt("tiltSense", 100).coerceIn(50, 200)
    fun setTiltSense(c: Context, v: Int) = sp(c).edit().putInt("tiltSense", v.coerceIn(50, 200)).apply()

    // ---- 펫 메뉴 크기 범위: "one"(이 펫만)·"all"(모든 펫) — 마지막에 고른 쪽(데스크톱 pm.sizeScope 와 같은 뜻)
    fun sizeScope(c: Context): String? = sp(c).getString("sizeScope", null)
    fun setSizeScope(c: Context, v: String) = sp(c).edit().putString("sizeScope", v).apply()

    // ---- 펫이 나오는 곳(0.4.0):
    //      wall = 홈 배경(라이브 배경 — 바탕은 사람이 고른 자기 사진, 특별 권한 없음, 기본) ·
    //      widget = 홈 화면 위젯 한 칸(펫이 가만히, 누르면 반응) · over = 다른 앱 위 창(0.3.0 방식 — 권한 있는 사람용, 화면에서는 뺌)
    const val WALL = "wall"
    const val WIDGET = "widget"
    const val OVER = "over"

    fun where(c: Context): String {
        migrate040(c)
        return sp(c).getString("where", WALL)!!.takeIf { it == WALL || it == WIDGET || it == OVER } ?: WALL
    }
    fun setWhere(c: Context, v: String) = sp(c).edit().putString("where", v).apply()
    /** 위젯 한 칸 방식 */
    fun widgetOn(c: Context) = where(c) == WIDGET
    /** 다른 앱 위 창 방식(PetService 가 펫 창을 띄움) — 아니면 서비스는 창·센서 없이 바로 끝냄 */
    fun overOn(c: Context) = where(c) == OVER

    /**
     * 0.4.0 으로 처음 켤 때 한 번: 누구나 홈 배경 방식으로(0.3.0 의 다른 앱 위 창·위젯 모두). 기능은 알람 하나만 남김 →
     * 일정·앱 알림 말풍선은 끔.
     * 앱을 처음 열 때 배경 사진 고르기를 한 번 보이게(wallIntro). 바꿨으면 true(예전 판에서 올라옴)
     */
    @Synchronized fun migrate040(c: Context): Boolean {
        val p = sp(c)
        if (p.getBoolean("m040", false)) return false
        val old = p.getBoolean("m030", false) || p.contains("widgetOn") || p.contains("pets")
        p.edit().putBoolean("m040", true).putBoolean("m030", true).putString("where", WALL)
            .remove("widgetOn").remove("whereUser").remove("fix030").remove("wallOn").remove("wallPage").remove("wallPages")
            .putBoolean("calOn", false).putBoolean("notiOn", false).putBoolean("wallIntro", true)
            .commit()
        android.util.Log.i(PetWork.TAG, "0.4.0 첫 켬: 홈 배경 방식으로${if (old) "(예전 판에서 올라옴)" else ""}")
        return old
    }

    /** 앱을 처음 열 때 배경 사진 고르기를 한 번 보일지(보이면 지움) */
    @Synchronized fun takeWallIntro(c: Context): Boolean {
        val p = sp(c)
        if (!p.getBoolean("wallIntro", false)) return false
        p.edit().remove("wallIntro").commit()
        return true
    }

    /** 이전 판(0.2.5~0.2.6)에서 사람이 고른 홈 배경 사진 — 새 바탕 사진이 없을 때 그것으로 씀(WallPhoto.adoptLegacy) */
    fun wallBg(c: Context) = File(c.filesDir, "wall_bg.jpg")

    // ---- 펫이 다닐 구역 (기본 아래)
    fun zone(c: Context): Zone {
        val p = sp(c)
        val k = p.getString("zone", Zone.BOTTOM)!!.takeIf { it in Zone.KINDS } ?: Zone.BOTTOM
        return Zone(k, p.getFloat("zoneL", 0f), p.getFloat("zoneT", 0.5f), p.getFloat("zoneR", 1f), p.getFloat("zoneB", 1f))
    }

    fun setZone(c: Context, z: Zone) = sp(c).edit().putString("zone", z.kind)
        .apply { if (z.kind == Zone.CUSTOM) putFloat("zoneL", z.l).putFloat("zoneT", z.t).putFloat("zoneR", z.r).putFloat("zoneB", z.b) }.apply()

    // ---- 앱에 따라 숨기기/보이기 (기본 꺼짐)
    fun appRule(c: Context): AppRule {
        val p = sp(c)
        val apps = try {
            val j = JSONObject(p.getString("ruleApps", null) ?: "{}")
            j.keys().asSequence().associateWith { j.getString(it) }
        } catch (e: Exception) {
            emptyMap()
        }
        val mode = p.getString("ruleMode", AppRule.HIDE).takeIf { it == AppRule.ONLY || it == AppRule.HOME_ONLY } ?: AppRule.HIDE
        return AppRule(p.getBoolean("ruleOn", false), mode, apps)
    }

    fun setAppRule(c: Context, r: AppRule) = sp(c).edit().putBoolean("ruleOn", r.on).putString("ruleMode", r.mode)
        .putString("ruleApps", JSONObject(r.apps).toString()).apply()

    /** 권한 화면으로 한 번 보냈는지 */
    fun once(c: Context, key: String): Boolean {
        if (sp(c).getBoolean("once_$key", false)) return false
        sp(c).edit().putBoolean("once_$key", true).apply()
        return true
    }
}
