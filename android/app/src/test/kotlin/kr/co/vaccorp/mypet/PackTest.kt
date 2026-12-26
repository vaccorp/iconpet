package kr.co.vaccorp.mypet

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Assume.assumeTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.zip.CRC32
import java.util.zip.Deflater
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** 그림을 풀지 않고 PNG 머리만 보는지까지 — 시험 그림은 IHDR 만 맞춘 가짜 PNG */
fun fakePng(w: Int, h: Int): ByteArray {
    val o = ByteArrayOutputStream()
    o.write(byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte(), 0x0D, 0x0A, 0x1A, 0x0A))
    val ihdr = ByteArrayOutputStream().apply {
        write("IHDR".toByteArray())
        for (v in intArrayOf(w, h)) write(byteArrayOf((v ushr 24).toByte(), (v ushr 16).toByte(), (v ushr 8).toByte(), v.toByte()))
        write(byteArrayOf(8, 6, 0, 0, 0))
    }.toByteArray()
    o.write(byteArrayOf(0, 0, 0, 13)); o.write(ihdr)
    val crc = CRC32().apply { update(ihdr) }.value.toInt()
    o.write(byteArrayOf((crc ushr 24).toByte(), (crc ushr 16).toByte(), (crc ushr 8).toByte(), crc.toByte()))
    return o.toByteArray()
}

fun zipOf(f: File, files: Map<String, ByteArray>, store: Boolean = false) {
    ZipOutputStream(f.outputStream()).use { z ->
        if (store) z.setLevel(Deflater.NO_COMPRESSION)
        for ((n, b) in files) { z.putNextEntry(ZipEntry(n)); z.write(b); z.closeEntry() }
    }
}

fun petJson(name: String = "콩이", vscale: Boolean = false, extra: JSONObject.() -> Unit = {}): JSONObject {
    val m = JSONObject()
    for ((id, w) in listOf("idle" to 220, "walk" to 178, "cheer" to 332, "climb" to 200)) {
        m.put(id, JSONObject().put("file", "motions/$id.png").put("frames", 20).put("w", w).put("cols", 16).put("fps", 16).put("loop", id != "cheer").put("foot", 0.02).apply {
            if (vscale) put("vscale", if (id == "cheer") 0.4 else 0.5)
        })
    }
    return JSONObject().put("format", "iconpet-pet").put("version", 1).put("name", name).put("h", 256).put("motions", m).apply(extra)
}

fun packFiles(j: JSONObject, prefix: String = ""): Map<String, ByteArray> {
    val out = LinkedHashMap<String, ByteArray>()
    out["${prefix}pet.json"] = j.toString().toByteArray()
    val m = j.getJSONObject("motions")
    for (k in m.keys()) { val w = m.getJSONObject(k).getInt("w"); out[prefix + m.getJSONObject(k).getString("file")] = fakePng(w * 16, 256 * 2) }
    return out
}

class PackTest {
    @get:Rule val tmp = TemporaryFolder()

    @Test fun dragArtFallsBackByTable() {
        // 끄는 동안의 '날기'가 묶음에 없으면 규격 표(날기 → 기쁨), 그것도 없으면 쉬기(Pack.art)
        assertEquals("fly", Motions.resolve("fly", setOf("idle", "walk", "fly", "cheer"), emptyMap()))
        assertEquals("cheer", Motions.resolve("fly", setOf("idle", "walk", "cheer"), emptyMap()))
        assertEquals(null, Motions.resolve("fly", setOf("idle", "walk"), emptyMap()))
        assertEquals("hello", Motions.resolve("cling", setOf("idle", "walk", "hello"), mapOf("cling" to "hello")))
    }

    @Test fun importsStudioPack() {
        val z = tmp.newFile("a.zip")
        zipOf(z, packFiles(petJson(extra = { put("character", JSONObject().put("plan", JSONObject().put("use", JSONObject().put("cling", "cheer").put("idle", "walk")))) })))
        val root = tmp.newFolder("packs")
        val p = PackIo.import(z, root, "s1")
        assertEquals("콩이", p.name)
        assertEquals(setOf("idle", "walk", "cheer", "climb"), p.motions.keys)
        val idle = p.motions.getValue("idle")
        assertEquals(256, idle.h); assertEquals(16, idle.cols); assertEquals(1f, idle.k)
        assertEquals("cheer", p.strict("cling"))
        assertEquals("cheer", p.strict("fall"), "규격: 떨어짐 없으면 기쁨")
        assertEquals("idle", p.art("look"))
        assertNull(p.strict("sleep"))
        assertEquals(mapOf("cling" to "cheer"), p.use)
        assertTrue(File(root, "s1/motions/idle.png").isFile)
        assertEquals(0, root.listFiles()!!.count { it.name.startsWith(".new") })
        // 다시 불러도 같음
        assertEquals(p.motions, PackIo.load(File(root, "s1"))!!.motions)
    }

    private fun assertEquals(a: Any?, b: Any?, msg: String) = org.junit.Assert.assertEquals(msg, a, b)

    /** 냥키 걷기: 같은 칸 높이에 몸이 1.3배 큰 그림은 잰 값(≈0.77)이 나옴, 같은 크기면 1 */
    @Test fun sizeProbeMatchesBody() {
        fun sheet(w: Int, h: Int, bw: Int, bh: Int): DoubleArray {
            val px = IntArray(w * h)
            for (y in h - bh until h) for (x in (w - bw) / 2 until (w + bw) / 2) px[y * w + x] = 0xFF000000.toInt()
            return SizeProbe.measure(px, w, w, h, 1, 1)!!
        }
        val idle = sheet(200, 256, 100, 190)
        org.junit.Assert.assertEquals(1.0, SizeProbe.k(idle, sheet(200, 256, 100, 190))!!, 1e-6)
        org.junit.Assert.assertEquals(190.0 / 247.0, SizeProbe.k(idle, sheet(230, 256, 130, 247))!!, 0.02)
        org.junit.Assert.assertNull(SizeProbe.measure(IntArray(200 * 256), 200, 200, 256, 1, 1))
        org.junit.Assert.assertNull(SizeProbe.k(idle, sheet(230, 256, 230, 190))) // 몸 높이는 같은데 너비가 2배 — 셋이 안 맞음
    }

    @Test fun sameScalePackGetsHeightRatio() {
        val z = tmp.newFile("b.zip")
        zipOf(z, packFiles(petJson(vscale = true), prefix = "콩이/"), store = true)
        val p = PackIo.import(z, tmp.newFolder("p"), "s2")
        assertEquals(1f, p.motions.getValue("idle").k, 1e-4f)
        assertEquals(1.25f, p.motions.getValue("cheer").k, 1e-4f)
    }

    @Test fun badSheetIsSkippedButPackStays() {
        val j = petJson()
        val files = packFiles(j).toMutableMap()
        j.getJSONObject("motions").getJSONObject("cheer").put("w", 999) // 그림(332×16)보다 넓은 칸
        files["pet.json"] = j.toString().toByteArray()
        val z = tmp.newFile("c.zip"); zipOf(z, files)
        val p = PackIo.import(z, tmp.newFolder("p"), "s3")
        assertTrue("cheer" !in p.motions)
    }

    @Test fun refusesWithoutIdleOrWalkOrWrongFormat() {
        val j = petJson(); j.getJSONObject("motions").remove("walk")
        val z = tmp.newFile("d.zip"); zipOf(z, packFiles(j))
        val root = tmp.newFolder("p")
        try { PackIo.import(z, root, "s4"); fail() } catch (e: PackError) { assertTrue(e.message!!.contains("walk")) }
        assertTrue(root.listFiles()!!.isEmpty())
        val z2 = tmp.newFile("e.zip"); zipOf(z2, packFiles(petJson().put("format", "other")))
        try { PackIo.import(z2, root, "s5"); fail() } catch (e: PackError) {}
        val z3 = tmp.newFile("f.zip"); z3.writeText("not a zip")
        try { PackIo.import(z3, root, "s6"); fail() } catch (e: PackError) {}
    }

    @Test fun pathsCannotEscape() {
        val j = petJson(); j.getJSONObject("motions").getJSONObject("cheer").put("file", "../../evil.png")
        val files = packFiles(j).toMutableMap(); files["../../evil.png"] = fakePng(332 * 16, 512)
        val z = tmp.newFile("g.zip"); zipOf(z, files)
        val root = tmp.newFolder("deep", "packs")
        val p = PackIo.import(z, root, "s7")
        assertTrue("cheer" !in p.motions)
        assertTrue(!File(root.parentFile.parentFile, "evil.png").exists())
    }

    @Test fun extrasAreKept() {
        val j = petJson()
        j.getJSONObject("motions").put("x-poke-tickle", JSONObject().put("file", "motions/x.png").put("frames", 4).put("w", 100).put("cols", 4))
        val files = packFiles(j).toMutableMap(); files["motions/x.png"] = fakePng(400, 256)
        val z = tmp.newFile("h.zip"); zipOf(z, files)
        val p = PackIo.import(z, tmp.newFolder("p"), "s8")
        assertTrue("x-poke-tickle" in p.motions)
        assertEquals("poke", Motions.extraWhen("x-poke-tickle"))
    }

    @Test fun pngSizeReadsHeaderOnly() {
        assertEquals(3520 to 512, PackIo.pngSize(fakePng(3520, 512)))
        assertNull(PackIo.pngSize(ByteArray(24)))
    }

    /** 3D 굽기 묶음(tools/bake, 게임 캐릭터 전환): 구운 화분 묶음이 폰에도 들어감 — 폰이 아는 동작 모두, 칸 높이 256, 같은 배율(k = 1), 같은 바닥선 */
    /** 밖에서 구운 묶음 하나(MYPET_PACK=…zip)를 넣어 봄 — 힉스필드 결과처럼 저장소에 넣지 않는 시험 재료용. 값이 없으면 건너뜀 */
    @Test fun importsPackFromEnv() {
        val path = System.getenv("MYPET_PACK")
        assumeTrue("MYPET_PACK 없음 — 건너뜀", !path.isNullOrBlank())
        val z = File(path!!)
        assertTrue("묶음: ${z.absolutePath}", z.isFile)
        val p = PackIo.import(z, tmp.newFolder("env"), "e1")
        assertTrue(p.name.isNotBlank())
        assertEquals(Motions.KNOWN, p.motions.keys)
        val foot = p.motions.getValue("idle").foot
        for ((id, m) in p.motions) {
            assertEquals(256, m.h, id)
            assertEquals(foot, m.foot, 1e-6f)
            assertTrue(id, m.frames >= 2 && m.cols in 1..16 && m.fps == 16f)
        }
        assertTrue(p.preview.isFile)
        println("넣음: ${p.name} ${p.motions.size}동작 " + p.motions.entries.joinToString(" ") { "${it.key}:${it.value.frames}" })
    }

    @Test fun importsBakedPack() {
        val z = File("../../tools/bake/testdata/plant.zip") // 시험은 android/app 에서 돎
        assertTrue("굽기 묶음 시험 파일: ${z.absolutePath}", z.isFile)
        val p = PackIo.import(z, tmp.newFolder("baked"), "b1")
        assertEquals("굽기 화분", p.name)
        assertEquals(Motions.KNOWN - setOf("turnin", "turnout"), p.motions.keys, "폰이 아는 동작 모두 — 벽에서 놀기 wallplay 도 0.4.6 부터 받음(굽기 화분엔 돌아서기 들·날 칸이 없음)")
        val foot = p.motions.getValue("idle").foot
        for ((id, m) in p.motions) {
            assertEquals(256, m.h, id)
            assertEquals(1f, m.k, 1e-4f)
            assertEquals(foot, m.foot, 1e-6f)
            assertTrue(id, m.frames >= 8 && m.cols in 1..16 && m.fps == 16f)
        }
        assertTrue(p.preview.isFile)
    }
}
