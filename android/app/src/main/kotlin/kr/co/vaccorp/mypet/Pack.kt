package kr.co.vaccorp.mypet

// 펫 묶음(펫묶음_규격.md v1) 풀기·읽기 — 안드로이드 부품을 쓰지 않아 JVM 단위 시험으로 돌림.
// Kotlin 으로 한 까닭: 폰에 이미 있는 zip·PNG·JSON 을 그대로 써서 앱에 더 실을 것이 없음(Rust 면 .so 와 JNI 다리가 더 붙음).
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipFile

class PackError(msg: String) : Exception(msg)

/**
 * 같은 배율 묶음의 옆모습 동작 크기를 실제 칸으로 재어 봄(PC pack.rs measured_k 와 같은 셈).
 * 공방 vscale 은 영상 첫 장면과 '시작 그림'의 몸 높이로 셈해, 옆모습 영상이 앞모습 쉬기와 다른 크기로 나오면 어긋남(냥키 걷기: 몸이 쉬기의 0.68 로 보였음).
 * 몸 높이·머리 너비·면적(제곱근) 셋으로 쉬기와 견준 값의 가운데 값이 공방 값과 1할 2푼 넘게 다르면 잰 값을 씀.
 */
object SizeProbe {
    /** 서 있는 자세로 쉬기와 견줄 수 있는 동작(옆모습 포함) — 서서 쉬는 발 달린 펫만(네 발·발 없음은 앉기와 걷기의 몸 높이가 원래 달라 안 맞춤) */
    val UPRIGHT = setOf("walk", "turn", "turnin", "turnout", "think", "work", "hello", "look", "sad")
    const val OFF = 0.12
    private const val SOLID = 40

    /** 칸 격자 그림(ARGB)에서 칸마다 잰 (몸 높이, 머리 너비, 면적)의 가운데 값. 모두 칸 높이 몫. 그려진 칸이 없으면 null */
    fun measure(px: IntArray, sheetW: Int, w: Int, h: Int, n: Int, cols: Int): DoubleArray? {
        val hs = ArrayList<Double>(); val ds = ArrayList<Double>(); val ar = ArrayList<Double>()
        for (i in 0 until n) {
            val cx = (i % cols) * w; val cy = (i / cols) * h
            val span = IntArray(h); var y0 = -1; var y1 = -1; var area = 0
            for (y in 0 until h) {
                var l = -1; var r = -1; val o = (cy + y) * sheetW + cx
                for (x in 0 until w) {
                    val a = px[o + x] ushr 24
                    if (a > 128) area++
                    if (a > SOLID) { if (l < 0) l = x; r = x }
                }
                if (l >= 0) { span[y] = r - l + 1; if (y0 < 0) y0 = y; y1 = y }
            }
            if (y0 < 0) continue
            val bh = y1 - y0 + 1
            var head = 0
            for (y in y0 until y0 + bh / 2) head = maxOf(head, span[y])
            hs += bh.toDouble() / h; ds += head.toDouble() / h; ar += area.toDouble() / (h.toDouble() * h)
        }
        if (hs.isEmpty()) return null
        fun med(v: List<Double>) = v.sorted()[v.size / 2]
        return doubleArrayOf(med(hs), med(ds), med(ar))
    }

    /** 쉬기와 같은 크기로 보이게 할 그림 높이 배율(쉬기 = 1) — 셋으로 셈한 값의 가운데 값 */
    fun k(idle: DoubleArray, s: DoubleArray): Double? {
        if (s[0] <= 0 || s[1] <= 0 || s[2] <= 0) return null
        val v = doubleArrayOf(idle[0] / s[0], idle[1] / s[1], Math.sqrt(idle[2] / s[2])).sorted()
        return if (v[2] / v[0] <= 1.2) v[1] else null // 셋이 서로 2할 넘게 다르면 자세·몸 모양이 달라서 — 못 믿으니 공방 값 그대로
    }

    /** 폰에서 칸 그림을 읽어 잼. 못 읽으면(시험 JVM·메모리 부족 등) null → 공방 값 그대로 */
    fun of(png: File, w: Int, h: Int, n: Int, cols: Int): DoubleArray? = try {
        val bm = android.graphics.BitmapFactory.decodeFile(png.path)
        if (bm == null) null else {
            val px = IntArray(bm.width * bm.height)
            bm.getPixels(px, 0, bm.width, 0, 0, bm.width, bm.height)
            val sw = bm.width
            bm.recycle()
            measure(px, sw, w, h, n, cols)
        }
    } catch (t: Throwable) {
        null
    }
}

/** 동작 하나: 칸 그림 한 장의 자리와 그리는 법. k = 쉬기 대비 그림 높이(같은 배율 묶음일 때만 1 이 아님) */
data class Motion(
    val name: String,
    val file: String,
    val frames: Int,
    val w: Int,
    val h: Int,
    val cols: Int,
    val fps: Float,
    val loop: Boolean,
    val still: Int,
    val foot: Float,
    val k: Float,
    /** 묶음이 적은 이 그림의 보는 쪽: "side"(옆모습 — 왼쪽으로 가면 뒤집음) · "front"(앞모습 — 안 뒤집음) · ""(안 적음 — 예전처럼 뒤집음) */
    val view: String = "",
) {
    /** 한 번 도는 길이(초) */
    val secs: Float get() = frames / fps
}

/** 넣어 둔 펫 묶음 하나(폴더 = 데이터/packs/<id>) */
class Pack(val id: String, val name: String, val dir: File, val motions: Map<String, Motion>, val use: Map<String, String>) {
    /** 이 이름의 그림(없으면 그 펫의 '대신 쓰는 칸' → 규격의 '없으면' 차례). 끝까지 없으면 null */
    fun strict(name: String): String? = Motions.resolve(name, motions.keys, use)

    /** 늘 그릴 것이 있게: 없으면 쉬기 */
    fun art(name: String): String = strict(name) ?: "idle"

    fun file(m: Motion) = File(dir, m.file)
    val preview: File get() = File(dir, "preview.png")
}

object Motions {
    /** 규격 표의 '없으면' 칸 */
    val FALLBACK = mapOf(
        "turn" to "walk", "look" to "idle", "fly" to "cheer",
        "surprised" to "look", "angry" to "sad", "love" to "cheer", "shy" to "hello", "bored" to "idle", "ouch" to "sad",
        "jump" to "cheer", "fall" to "cheer", "land" to "idle", "dance" to "cheer",
    )
    val KNOWN = setOf(
        "idle", "walk", "turn", "think", "work", "sleep", "hello", "cheer", "sad", "look", "climb", "cling", "fly",
        "surprised", "angry", "love", "shy", "bored", "ouch", "jump", "fall", "land", "dance",
        // 공방이 만드는데 폰엔 쓸 곳이 아직 없는 것 — 버리지 않고 갖고만 있음(갤러리 판다가 28 → 25 동작이 되던 것)
        "turnin", "turnout", "wallplay",
    )
    /** 갖고만 있는 동작(그림 높이 배율 셈에서 빠짐 — vscale 이 없어도 다른 동작의 같은 배율 셈을 깨지 않게) */
    val HELD = setOf("turnin", "turnout", "wallplay")
    /** 폰에서 꼭 있어야 하는 것(쉬기·걷기). 나머지는 없으면 대신 씀 */
    val REQUIRED = listOf("idle", "walk")
    private val EXTRA = Regex("^x-(solo|poke|pet|bored|done|fail|hello|attack|jump|work)-[a-z0-9]{1,40}$")

    fun isExtra(id: String) = EXTRA.matches(id)
    fun extraWhen(id: String): String? = if (isExtra(id)) id.split('-')[1] else null

    /** 일하기 한 번 바뀌는 사이(PC ui/pet.html WORK_SWAP 과 같음) */
    const val WORK_SWAP_MS = 20_000L

    /**
     * 일하는 동안 보일 그림(PC workArt 와 같은 규칙): 묶음에 언제 = work 인 더한 동작(x-work-노트북·붓·책 …)이 있으면
     * 일하기 → 더한 것 하나 → 일하기 → 다음 것 … 20초마다 번갈아, 없으면 예전처럼 일하기만. 일한 지 얼마(ms)인지만 받아 계산(시계 안 봄).
     */
    fun workArt(extras: List<String>, workedMs: Long): String {
        val l = extras.filter { extraWhen(it) == "work" }.sorted()
        if (l.isEmpty()) return "work"
        val n = (workedMs.coerceAtLeast(0L) / WORK_SWAP_MS).toInt()
        return if (n % 2 == 1) l[((n - 1) / 2) % l.size] else "work"
    }

    /**
     * 왼쪽을 볼 때 그림을 뒤집을지(PC 묶음 view 규칙): 앞모습(front)이면 안 뒤집음 — 예전 펫 스킬의 날기처럼 정면 그림이 거울로 보이면 어색함.
     * 옆모습(side)이거나 안 적었으면 가는 쪽으로 뒤집음. 더한 동작(x-)·돌아서기(turn…)는 늘 예전대로
     */
    fun flips(face: Int, art: String, view: String): Boolean {
        if (face >= 0) return false
        if (view == "front" && !art.startsWith("x-") && !art.startsWith("turn")) return false
        return true
    }

    fun resolve(name: String, have: Set<String>, use: Map<String, String>): String? {
        var n = name
        repeat(8) {
            if (n in have) return n
            use[n]?.let { if (it in have) return it }
            n = FALLBACK[n] ?: return null
        }
        return null
    }
}

object PackIo {
    /** zip 크기이자, 푼 파일 합계(PC pack.rs MAX_ZIP · 서버 unzipBytes 와 같음) */
    const val MAX_ZIP = 200L * 1024 * 1024
    /** 묶음 안 파일 하나(PC pack.rs MAX_FILE · 규격 64MB) */
    const val MAX_FILE = 64L * 1024 * 1024
    /** 동작 하나의 칸 수(PC pack.rs MAX_FRAMES · 서버와 같음) */
    const val MAX_FRAMES = 240
    /** 칸 그림 한 장을 푼 크기(서버 decodeBytes 와 같음) */
    const val MAX_SHEET = 200L * 1024 * 1024
    private const val APP_JSON = "app.json"

    /** PNG 머리에서 (너비, 높이) — 그림을 풀지 않고 */
    fun pngSize(head: ByteArray): Pair<Int, Int>? {
        val sig = byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte(), 0x0D, 0x0A, 0x1A, 0x0A)
        if (head.size < 24 || !head.copyOfRange(0, 8).contentEquals(sig)) return null
        if (String(head, 12, 4, Charsets.US_ASCII) != "IHDR") return null
        fun be(o: Int) = ((head[o].toInt() and 0xff) shl 24) or ((head[o + 1].toInt() and 0xff) shl 16) or ((head[o + 2].toInt() and 0xff) shl 8) or (head[o + 3].toInt() and 0xff)
        val w = be(16)
        val h = be(20)
        return if (w > 0 && h > 0) w to h else null
    }

    /**
     * WebP 머리에서 (너비, 높이) — 앱에 든 기본 펫은 칸 그림을 무손실 WebP 로 실음(0.4.1: 그림은 PNG 와 한 점도 같고 크기는 1/3).
     * VP8X(확장) · VP8L(무손실) · VP8(손실) 셋
     */
    fun webpSize(head: ByteArray): Pair<Int, Int>? {
        if (head.size < 30 || String(head, 0, 4, Charsets.US_ASCII) != "RIFF" || String(head, 8, 4, Charsets.US_ASCII) != "WEBP") return null
        fun u(o: Int) = head[o].toInt() and 0xff
        val (w, h) = when (String(head, 12, 4, Charsets.US_ASCII)) {
            "VP8X" -> (1 + (u(24) or (u(25) shl 8) or (u(26) shl 16))) to (1 + (u(27) or (u(28) shl 8) or (u(29) shl 16)))
            "VP8L" -> if (u(20) != 0x2f) return null else
                (1 + (u(21) or ((u(22) and 0x3f) shl 8))) to (1 + ((u(22) shr 6) or (u(23) shl 2) or ((u(24) and 0x0f) shl 10)))
            "VP8 " -> if (u(23) != 0x9d || u(24) != 0x01 || u(25) != 0x2a) return null else
                ((u(26) or (u(27) shl 8)) and 0x3fff) to ((u(28) or (u(29) shl 8)) and 0x3fff)
            else -> return null
        }
        return if (w > 0 && h > 0) w to h else null
    }

    /** 칸 그림 머리(30바이트) → (너비, 높이, 확장자) */
    fun imgSize(head: ByteArray): Triple<Int, Int, String>? =
        pngSize(head)?.let { Triple(it.first, it.second, "png") } ?: webpSize(head)?.let { Triple(it.first, it.second, "webp") }

    /** max 까지만 옮김. 넘으면 false(옮기던 것은 부른 쪽이 지움) */
    fun copyMax(inp: InputStream, out: OutputStream, max: Long): Boolean {
        val buf = ByteArray(64 * 1024)
        var got = 0L
        while (true) {
            val n = inp.read(buf)
            if (n < 0) return true
            got += n
            if (got > max) return false
            out.write(buf, 0, n)
        }
    }

    private fun metaEntry(z: ZipFile): ZipEntry? =
        z.entries().asSequence().firstOrNull { (it.name == "pet.json" || it.name.endsWith("/pet.json")) && !it.name.startsWith("__MACOSX") && !it.isDirectory }

    /** pet.json 읽기. 너무 크거나(메모리가 모자라도) 너무 깊거나 JSON 이 아니면 null */
    private fun meta(z: ZipFile, e: ZipEntry): JSONObject? = try {
        val o = ByteArrayOutputStream()
        if (e.size <= MAX_FILE && z.getInputStream(e).use { copyMax(it, o, MAX_FILE) }) JSONObject(o.toString("UTF-8")) else null
    } catch (e: Exception) {
        null
    } catch (e: OutOfMemoryError) {
        null
    } catch (e: StackOverflowError) { // 폰의 org.json 은 겹친 깊이를 막지 않음
        null
    }

    private fun safeName(id: String) = id.replace(Regex("[^a-z0-9-]"), "_")

    /**
     * zip → root/<id>/ (app.json · motions/<동작>.png · preview.png). 같은 id 는 새 것으로 바뀜.
     * 칸 크기가 그림과 안 맞는 동작은 그것만 빼고, 쉬기·걷기가 없으면 넣지 않음.
     * 한 번에 하나만: 갤러리·공식 펫 새 판·파일 넣기가 저마다 다른 뒤 스레드라, 같은 펫이 겹치면 풀던 폴더를 서로 지움.
     */
    @Synchronized
    fun import(zip: File, root: File, id: String): Pack {
        if (!zip.isFile) throw PackError(tr("파일을 읽지 못했어요", "Could not read the file"))
        if (zip.length() > MAX_ZIP) throw PackError(tr("묶음이 너무 커요(200MB 넘음)", "The pack is too big (over 200MB)"))
        val zf = try { ZipFile(zip) } catch (e: Exception) { throw PackError(tr("zip 이 아니에요", "Not a zip file")) }
        // 어디서 멈추든 풀던 폴더는 남기지 않음(다 넣었으면 이름이 바뀌어 이미 없음)
        return try { zf.use { unpack(it, root, id) } } finally { File(root, ".new-$id").deleteRecursively() }
    }

    private fun unpack(z: ZipFile, root: File, id: String): Pack {
        val metaEntry = metaEntry(z)
            ?: throw PackError(tr("pet.json 이 없어요 — 아이콘펫 묶음이 아니에요", "No pet.json — not an IconPet pack"))
        val prefix = metaEntry.name.removeSuffix("pet.json")
        val man = meta(z, metaEntry) ?: throw PackError(tr("pet.json 을 읽지 못했어요", "Could not read pet.json"))
        if (man.optString("format") != "iconpet-pet") throw PackError(tr("아이콘펫 묶음이 아니에요", "Not an IconPet pack"))
        if (man.optInt("version", 1) > 1) throw PackError(tr("더 새 묶음 규격(v${man.optInt("version")})이에요 — 앱을 새 판으로 바꿔 주세요", "Newer pack format (v${man.optInt("version")}) — please update the app"))
        val name = man.optString("name").trim().take(24).ifEmpty { "새 펫" }
        val topFoot = man.optDouble("foot", 0.0)
        val mm = man.optJSONObject("motions") ?: throw PackError(tr("동작이 없어요", "No motions"))

        root.mkdirs()
        val tmp = File(root, ".new-$id")
        tmp.deleteRecursively()
        File(tmp, "motions").mkdirs()
        val motions = JSONObject()
        val extras = man.optJSONArray("extras")
        fun viewOf(mid: String, info: JSONObject): String {
            val v = info.optString("view").ifEmpty {
                var e = ""
                if (extras != null) for (i in 0 until extras.length()) { val x = extras.optJSONObject(i); if (x != null && x.optString("id") == mid) { e = x.optString("view"); break } }
                e
            }
            return if (v == "side" || v == "front") v else ""
        }
        val unit = HashMap<String, Double>()
        val probe = HashMap<String, DoubleArray>()
        var skipped = 0
        var left = MAX_ZIP // 더 풀 수 있는 양(묶음 전체)
        /** 묶음 안 파일 하나를 풂. 파일 하나 상한을 넘으면 false, 묶음 전체 상한을 넘으면 PackError */
        fun take(e: ZipEntry, to: File): Boolean {
            if (e.size > MAX_FILE) return false
            val ok = z.getInputStream(e).use { inp -> to.outputStream().use { copyMax(inp, it, minOf(MAX_FILE, left)) } }
            if (ok) left -= to.length() else {
                to.delete()
                if (left < MAX_FILE) throw PackError(tr("묶음 안 파일이 너무 커요", "The files in the pack are too big"))
            }
            return ok
        }
        for (mid in mm.keys()) {
            if (mid !in Motions.KNOWN && !Motions.isExtra(mid)) continue
            val info = mm.optJSONObject(mid) ?: continue
            val path = info.optString("file")
            if (path.isEmpty() || path.contains("..") || path.startsWith("/")) { skipped++; continue }
            val e = z.getEntry(prefix + path)
            val n = info.optInt("frames", 0)
            val w = info.optInt("w", 0)
            if (e == null || n !in 1..MAX_FRAMES || w < 1 || w > 2048) { skipped++; continue }
            val cols = info.optInt("cols", n).coerceIn(1, n)
            val rows = (n + cols - 1) / cols
            val got = File(tmp, "motions/${safeName(mid)}.part")
            if (!take(e, got)) { skipped++; continue }
            val size = got.inputStream().use { imgSize(it.readNBytes(30)) }
            if (size == null || size.first < w * cols || size.second % rows != 0 || size.second / rows !in 16..1024 || size.first.toLong() * size.second * 4 > MAX_SHEET) {
                got.delete(); skipped++; continue
            }
            val file = "motions/${safeName(mid)}.${size.third}"
            val dest = File(tmp, file)
            if (!got.renameTo(dest)) { got.delete(); skipped++; continue }
            val h = size.second / rows
            val dy = info.optDouble("dy", 0.0).let { if (it.isFinite()) it.coerceIn(-0.5, 0.5) else 0.0 }
            val foot = (info.optDouble("foot", topFoot).let { if (it.isFinite()) it else 0.0 } - dy).coerceIn(-0.5, 0.45)
            info.optDouble("vscale", Double.NaN).takeIf { it.isFinite() && it > 0.01 && it < 100 }?.let { unit[mid] = h / it }
            if (mid == "idle" || mid in SizeProbe.UPRIGHT) SizeProbe.of(dest, w, h, n, cols)?.let { probe[mid] = it }
            motions.put(mid, JSONObject()
                .put("file", file).put("frames", n).put("w", w).put("h", h).put("cols", cols)
                .put("fps", info.optDouble("fps", 16.0).let { if (it.isFinite()) it else 16.0 }.coerceIn(1.0, 60.0))
                .put("loop", info.optBoolean("loop", true))
                .put("still", info.optInt("still", 0).coerceIn(0, n - 1)).put("foot", foot).put("view", viewOf(mid, info)))
        }
        val missing = Motions.REQUIRED.filter { !motions.has(it) }
        if (missing.isNotEmpty()) throw PackError(tr("꼭 있어야 할 동작이 비었어요: ", "Required motions missing: ") + missing.joinToString("·"))
        // 같은 배율 묶음(모든 동작에 vscale): 동작마다 그림 높이를 쉬기에 견줌(PC pack.rs 와 같은 셈). 쉬기 크기(motions.idle.scale)도 곱함
        val same = motions.keys().asSequence().filter { it !in Motions.HELD }.all { it in unit }
        val idleK = mm.optJSONObject("idle")?.optDouble("scale", 1.0)?.takeIf { it.isFinite() && it > 0 }?.coerceIn(0.4, 2.0) ?: 1.0
        val baseObj = man.optJSONObject("character")?.optJSONObject("base")
        val standUp = baseObj?.optString("legs") != "none" && baseObj?.optString("pose") != "sit" // 서서 쉬는 발 달린 펫만(공방이 모르면 고양이도 네 발로 적음)
        for (mid in motions.keys()) {
            var base = if (same) (unit[mid] ?: unit.getValue("idle")) / unit.getValue("idle") else 1.0
            if (same && standUp && mid in SizeProbe.UPRIGHT) {
                val km = probe["idle"]?.let { i -> probe[mid]?.let { s -> SizeProbe.k(i, s) } }
                if (km != null && Math.abs(base / km - 1.0) > SizeProbe.OFF) base = km // 공방 값이 잰 값과 1할 2푼 넘게 다르면 잰 값
            }
            val k = if (same) (base * idleK).coerceIn(0.3, 3.0) else 1.0
            motions.getJSONObject(mid).put("k", k)
        }
        val use = JSONObject()
        man.optJSONObject("character")?.optJSONObject("plan")?.optJSONObject("use")?.let { u ->
            for (k in u.keys()) { val v = u.optString(k); if (v.isNotEmpty() && k != v && k != "idle") use.put(k, v) }
        }
        man.optString("preview").takeIf { it.isNotEmpty() && !it.contains("..") }?.let { p ->
            z.getEntry(prefix + p)?.let { e ->
                val f = File(tmp, "preview.png")
                // 쉬기 한 칸을 담은 작은 그림 — 칸 너비 상한보다 크면 빼고 쉬기 첫 칸으로 보임
                if (take(e, f) && f.inputStream().use { imgSize(it.readNBytes(30)) }.let { it == null || it.first > 2048 || it.second > 2048 }) f.delete()
            }
        }
        File(tmp, APP_JSON).writeText(JSONObject().put("name", name).put("motions", motions).put("use", use).put("skipped", skipped).toString())
        val dir = File(root, id)
        dir.deleteRecursively()
        if (!tmp.renameTo(dir)) throw PackError(tr("저장하지 못했어요", "Could not save"))
        return load(dir) ?: throw PackError(tr("넣은 묶음을 읽지 못했어요", "Could not read the added pack"))
    }

    /** 묶음 안 pet.json 의 이름(못 읽으면 파일 이름) — 같은 펫을 두 번 넣어도 한 번호로 */
    fun nameOf(zip: File): String = try {
        ZipFile(zip).use { z ->
            metaEntry(z)?.let { meta(z, it) }?.optString("name").orEmpty().trim().take(24).ifEmpty { zip.nameWithoutExtension }
        }
    } catch (e: Exception) {
        zip.nameWithoutExtension
    }

    fun load(dir: File): Pack? = try {
        val j = JSONObject(File(dir, APP_JSON).readText())
        val ms = j.getJSONObject("motions")
        val motions = ms.keys().asSequence().associateWith { k ->
            val m = ms.getJSONObject(k)
            Motion(k, m.getString("file"), m.getInt("frames"), m.getInt("w"), m.getInt("h"), m.getInt("cols"),
                m.getDouble("fps").toFloat(), m.getBoolean("loop"), m.optInt("still"), m.optDouble("foot", 0.0).toFloat(), m.optDouble("k", 1.0).toFloat(), m.optString("view"))
        }
        val u = j.optJSONObject("use") ?: JSONObject()
        Pack(dir.name, j.getString("name"), dir, motions, u.keys().asSequence().associateWith { u.getString(it) })
    } catch (e: Exception) {
        null
    }

    fun all(root: File): List<Pack> = (root.listFiles() ?: emptyArray()).filter { it.isDirectory && !it.name.startsWith(".") }.mapNotNull { load(it) }.sortedBy { it.name }
}

/**
 * 같은 펫 두 번 안 보이게(0.4.2): 앱에 든 기본 펫(b-…, 0.4.1 부터)과
 * 예전 판(0.4.0 까지)이 받아 둔 묶음(s<번호>) 가운데 이름이 같은 공식 펫(루키·냥키·멍키)은 같은 펫 —
 * 동작이 가장 많은 판(새 판) 하나만 남김(같으면 앱에 든 것). 파일로 넣은 펫(f…)과 그 밖 이름은 이름이 같아도 그대로(사람이 따로 만든 펫).
 * 안드로이드 부품 없음(단위 시험).
 */
object PackDedupe {
    data class Info(val id: String, val name: String, val motions: Int)

    /** 앱에 든 기본 펫 묶음 id → 공식 이름(assets/packs/<이름>.zip) */
    val OFFICIAL = mapOf("b-rooki" to "루키", "b-nyangky" to "냥키", "b-mungky" to "멍키")

    fun builtin(id: String) = id.startsWith("b-")
    fun fromWork(id: String) = id.length > 1 && id[0] == 's' && id.substring(1).all { it.isDigit() }

    /** 빠질 묶음 id → 대신 쓸 묶음 id */
    fun plan(list: List<Info>): Map<String, String> {
        val out = HashMap<String, String>()
        list.filter { (builtin(it.id) && it.id in OFFICIAL) || (fromWork(it.id) && it.name in OFFICIAL.values) }
            .groupBy { OFFICIAL[it.id] ?: it.name }
            .values.filter { it.size > 1 }
            .forEach { g ->
                val keep = g.maxWith(compareBy<Info>({ it.motions }, { if (builtin(it.id)) 1 else 0 }, { it.id }))
                for (x in g) if (x.id != keep.id) out[x.id] = keep.id
            }
        return out
    }

    /** 어디서 온 펫인지(펫 고르기 목록 부제) */
    fun source(id: String): String = when {
        builtin(id) -> tr("앱에 든 펫", "Built into the app")
        fromWork(id) -> tr("예전 판에서 받은 펫", "From an earlier version")
        id.startsWith("f") -> tr("파일로 넣은 펫", "Added from a file")
        Gallery.fromGallery(id) -> tr("갤러리에서 받은 펫", "From the gallery")
        else -> ""
    }
}
