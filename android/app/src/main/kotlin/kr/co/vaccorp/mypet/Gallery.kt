package kr.co.vaccorp.mypet

import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.Locale

/**
 * 갤러리에서 받기(0.4.3): 우리 펫 페이지의 앱용 읽기 전용 길
 * iconpet.co.kr/app/gallery(목록 한 쪽 48마리 · /<id> 한 마리 · /<id>/motion/<동작> 그림 · /<id>/pack.zip 묶음). 로그인·키 없음.
 * 0.4.5: 사이트 갤러리 [폰 앱에 넣기] 가 iconpet://pet/<id> 로 앱을 열면 그 한 마리를 받아 펫으로 넣음(linkId · detail).
 * 받은 묶음은 파일로 넣은 펫과 같은 길(PackIo.import)로 packs/g<갤러리 id> 에 넣음 — 같은 펫을 다시 받으면 그 자리를 새 것으로.
 * 목록 읽기·글은 안드로이드 부품 없음(단위 시험). 인터넷은 뒤 스레드에서만.
 */
object Gallery {
    const val BASE = "https://iconpet.co.kr"
    /** 앱 안 [갤러리에서 가져오기]가 여는 우리 펫 페이지 — 첫 화면(언어는 사이트가 고름) */
    const val SITE = "https://iconpet.co.kr/"
    const val PAGE = "/app/gallery"

    /**
     * official = 아이콘펫 공식 펫(0.4.4 — 목록 맨 앞, 서버가 붙임) · ver = 그 펫 판(바뀌면 폰의 같은 공식 펫을 새로 받음, Official.kt).
     * 대표 그림(cover)은 쉬기 동작 한 장: 칸 cols×rows · frames · fps
     */
    data class Pet(
        val id: String, val name: String, val creator: String, val source: String, val motions: Int,
        val cover: String?, val cols: Int, val rows: Int, val pack: String,
        val frames: Int = cols * rows, val fps: Float = 16f, val loop: Boolean = true,
        val official: Boolean = false, val ver: String = "",
    )
    /** 큰 모습에서 더 틀 동작 한 장(상세 /app/gallery/<id> 의 motions) */
    data class Clip(val id: String, val url: String, val cols: Int, val rows: Int, val frames: Int, val fps: Float, val loop: Boolean)
    data class Page(val total: Int, val next: Int?, val pets: List<Pet>)

    private val ID = Regex("[A-Za-z0-9_-]{1,64}")

    /** 폰에 넣을 묶음 id(packs/ 아래 폴더 이름) */
    fun packId(id: String) = "g$id"
    fun fromGallery(packId: String) = packId.length > 1 && packId[0] == 'g' && ID.matches(packId.substring(1))

    /** 상대 주소(/app/gallery/…) → 전체 주소. 다른 곳을 가리키면 null(그 펫은 뺌) */
    fun url(u: String?): String? {
        val s = u?.trim().orEmpty()
        return when {
            s.startsWith("/") && !s.startsWith("//") -> BASE + s
            s.startsWith("$BASE/") -> s
            else -> null
        }
    }

    fun listUrl(offset: Int) = "$BASE$PAGE?offset=${offset.coerceAtLeast(0)}"

    /** 펫 한 마리 JSON(목록 한 칸 · 상세의 pet) → Pet. 이름·묶음 주소가 없거나 id 가 이상하면 null */
    fun petOf(o: JSONObject): Pet? {
        val id = o.optString("id")
        val name = o.optString("name").trim().take(24)
        val pack = url(o.optString("pack_url"))
        if (!ID.matches(id) || name.isEmpty() || pack == null) return null
        val c = o.optJSONObject("cover")
        val cols = c?.optInt("cols", 1)?.coerceAtLeast(1) ?: 1
        val rows = c?.optInt("rows", 1)?.coerceAtLeast(1) ?: 1
        return Pet(
            id, name, o.optString("creator").trim(), o.optString("source").trim(), o.optInt("motion_count", 0).coerceAtLeast(0),
            url(c?.optString("url")), cols, rows, pack,
            c?.optInt("frames", cols * rows)?.coerceIn(1, cols * rows) ?: (cols * rows),
            (c?.optDouble("fps", 16.0) ?: 16.0).let { if (it.isFinite()) it.toFloat().coerceIn(1f, 60f) else 16f },
            c?.optBoolean("loop", true) ?: true,
            o.optBoolean("official", false), ver(o),
        )
    }

    /** 목록 JSON → 쪽. 이름·묶음 주소가 없거나 id 가 이상한 펫은 뺌. creator·source 는 빈 값일 수 있음 */
    fun parse(json: String): Page {
        val j = JSONObject(json)
        val arr = j.optJSONArray("pets")
        val pets = ArrayList<Pet>()
        for (i in 0 until (arr?.length() ?: 0)) petOf(arr!!.optJSONObject(i) ?: continue)?.let { pets.add(it) }
        // 공식 펫이 맨 앞(서버 차례 그대로 — 둘 사이 차례는 바꾸지 않음)
        pets.sortBy { if (it.official) 0 else 1 }
        val next = if (j.isNull("next")) null else j.optInt("next", -1).takeIf { it > 0 }
        return Page(j.optInt("total", pets.size), next, pets)
    }

    /** 상세 JSON(/app/gallery/<id>) → 그 한 마리. 못 읽으면 null */
    fun parseDetail(json: String): Pet? = JSONObject(json).optJSONObject("pet")?.let { petOf(it) }

    private val LINK = Regex("^iconpet://pet/([A-Za-z0-9_-]{1,64})/?(?:[?#].*)?$")

    /** 사이트 [폰 앱에 넣기]가 여는 주소 iconpet://pet/<id> → id. 다른 모양이면 null */
    fun linkId(uri: String?): String? = uri?.trim()?.let { LINK.matchEntire(it)?.groupValues?.get(1) }

    /** 판 비교 값(서버가 붙이는 이름이 정해지기 전이라 흔한 이름을 차례로 봄) — 없으면 빈 값 */
    fun ver(o: JSONObject): String {
        for (k in listOf("version", "ver", "pack_version", "updated_at", "hash", "etag")) {
            val v = o.opt(k)
            if (v != null && v != JSONObject.NULL && v.toString().isNotBlank()) return v.toString().trim()
        }
        return ""
    }

    /** 상세 JSON(/app/gallery/<id>) → 큰 모습에서 틀 동작들 */
    fun parseClips(json: String): List<Clip> {
        val arr = JSONObject(json).optJSONObject("pet")?.optJSONArray("motions") ?: return emptyList()
        val out = ArrayList<Clip>()
        for (i in 0 until arr.length()) {
            val o = arr.optJSONObject(i) ?: continue
            val u = url(o.optString("url")) ?: continue
            val cols = o.optInt("cols", 1).coerceAtLeast(1)
            val rows = o.optInt("rows", 1).coerceAtLeast(1)
            out.add(Clip(o.optString("id"), u, cols, rows, o.optInt("frames", cols * rows).coerceIn(1, cols * rows),
                o.optDouble("fps", 16.0).let { if (it.isFinite()) it.toFloat().coerceIn(1f, 60f) else 16f }, o.optBoolean("loop", true)))
        }
        return out
    }

    /** 큰 모습 한 줄: 있음 · 만든 이 · 출처 · 동작 수(빈 것은 뺌) */
    fun sub(p: Pet, have: Boolean): String =
        listOf(if (have) tr("✓ 폰에 있음", "✓ On this phone") else "", p.creator, p.source, if (p.motions > 0) tr("동작 ${p.motions}개", "${p.motions} motions") else "")
            .filter { it.isNotEmpty() }.joinToString(" · ")

    private fun mb(b: Long) = String.format(Locale.ROOT, "%.1f", b / 1048576.0)

    /** 받는 중 글. 크기를 모르면(Content-Length 없음) 받은 양만 */
    fun progress(got: Long, total: Long): String =
        if (total > 0) tr("받는 중", "Downloading") + " ${(got * 100 / total).coerceIn(0, 100)}% · ${mb(got)}/${mb(total)}MB" else tr("받는 중", "Downloading") + " ${mb(got)}MB"

    // ---- 인터넷(뒤 스레드)

    private fun open(url: String, readMs: Int): HttpURLConnection = (URL(url).openConnection() as HttpURLConnection).apply {
        connectTimeout = 15_000
        readTimeout = readMs
        instanceFollowRedirects = true
        setRequestProperty("User-Agent", "IconPet-Android")
    }

    private fun <T> get(url: String, readMs: Int, read: (HttpURLConnection, InputStream) -> T): T {
        val c = open(url, readMs)
        try {
            val code = c.responseCode
            if (code != 200) throw IOException("HTTP $code")
            return c.inputStream.use { read(c, it) }
        } finally {
            c.disconnect()
        }
    }

    fun page(offset: Int): Page = parse(get(listUrl(offset), 20_000) { _, s -> String(s.readBytes(), Charsets.UTF_8) })

    /** 한 마리 정보. 갤러리에 없으면 IOException("HTTP 404"), 못 읽으면 IOException */
    fun detail(id: String): Pet {
        if (!ID.matches(id)) throw IOException("HTTP 404")
        return parseDetail(get("$BASE$PAGE/$id", 20_000) { _, s -> String(s.readBytes(), Charsets.UTF_8) }) ?: throw IOException("HTTP 404")
    }

    fun clips(id: String): List<Clip> = parseClips(get("$BASE$PAGE/$id", 20_000) { _, s -> String(s.readBytes(), Charsets.UTF_8) })

    /**
     * 그림 한 장(동작 칸 그림)을 폰 임시 칸(cache/gallery)에 받아 둠 — 있으면 그것. 못 받으면 null.
     * 같은 주소라도 판이 바뀌면 다른 파일(ver 를 이름에 넣음)
     */
    fun image(cacheDir: File, url: String, ver: String = ""): File? {
        val dir = File(cacheDir, "gallery").apply { mkdirs() }
        val f = File(dir, Integer.toHexString("$url|$ver".hashCode()) + ".img")
        if (f.isFile && f.length() > 0) return f
        return try {
            val tmp = File(dir, f.name + ".part")
            get(url, 20_000) { _, s -> tmp.outputStream().use { s.copyTo(it) } }
            if (tmp.renameTo(f)) f else null
        } catch (e: IOException) {
            null
        }
    }

    /** 묶음 zip 을 파일로 흘려받음(한꺼번에 메모리에 올리지 않음). step(받은 양, 전체 — 모르면 -1). 끊기면 IOException */
    fun download(p: Pet, to: File, step: (Long, Long) -> Unit) {
        get(p.pack, 30_000) { c, inp ->
            val total = c.contentLengthLong
            if (total > PackIo.MAX_ZIP) throw PackError(tr("묶음이 너무 커요(200MB 넘음)", "The pack is too big (over 200MB)"))
            to.outputStream().use { out ->
                val buf = ByteArray(64 * 1024)
                var got = 0L
                var shown = 0L
                step(0, total)
                while (true) {
                    if (Thread.currentThread().isInterrupted) throw IOException("그만둠")
                    val n = inp.read(buf)
                    if (n < 0) break
                    out.write(buf, 0, n)
                    got += n
                    if (got > PackIo.MAX_ZIP) throw PackError(tr("묶음이 너무 커요(200MB 넘음)", "The pack is too big (over 200MB)"))
                    if (got - shown >= 256 * 1024) { shown = got; step(got, total) }
                }
                step(got, total)
                if (total > 0 && got != total) throw IOException("incomplete")
            }
        }
    }
}
