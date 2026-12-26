package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs

/**
 * 0.4.0 홈 배경(라이브 배경) 단위 시험: 바탕 사진 자르기(CropMath) · 말풍선 자리(BubbleSpot) · 홈 쪽 수(PetWall.pagesOf).
 */
class WallTest {
    private fun near(a: Float, b: Float, tol: Float = 0.6f) = abs(a - b) <= tol

    @Test fun 화면_갈래_폴드5_접은_펼친_가로() {
        assertEquals("n", CropMath.kind(904, 2316))   // 폴드5 겉(접은 화면)
        assertEquals("w", CropMath.kind(1812, 2176))  // 폴드5 안(펼친 화면)
        assertEquals("l", CropMath.kind(2176, 1812))  // 펼쳐 가로로
        assertEquals("n", CropMath.kind(1080, 2400))  // 보통 폰
        assertEquals("n", CropMath.kind(0, 0))
    }

    @Test fun 자르기_기본은_가운데를_꽉_채움() {
        // 4000×3000 가로 사진을 904×2316 세로 화면에: 높이를 맞추고 가로 가운데
        val r = CropMath.src(4000, 3000, 904, 2316, Crop())
        val vw = 3000f * 904 / 2316
        assertTrue(near(r[1], 0f) && near(r[3], 3000f))
        assertTrue(near(r[2] - r[0], vw))
        assertTrue(near((r[0] + r[2]) / 2f, 2000f))
        // 화면 비율 그대로(늘이거나 찌그러뜨리지 않음)
        assertTrue(abs((r[2] - r[0]) / (r[3] - r[1]) - 904f / 2316f) < 0.001f)
    }

    @Test fun 자르기는_사진_밖으로_안_나감() {
        val c = CropMath.clamp(4000, 3000, 904, 2316, Crop(cx = 0.99f, cy = 0.01f, zoom = 9f))
        assertEquals(CropMath.ZOOM_MAX, c.zoom)
        val r = CropMath.src(4000, 3000, 904, 2316, c)
        assertTrue(r[0] >= 0f && r[1] >= 0f && r[2] <= 4000.5f && r[3] <= 3000.5f)
        // 끝까지 오른쪽 위로 붙음
        assertTrue(near(r[2], 4000f) && near(r[1], 0f))
    }

    @Test fun 손가락으로_끌면_사진이_따라감() {
        val c0 = Crop()
        // 화면에서 오른쪽으로 100점 끌면 사진 왼쪽이 더 보임(가운데가 왼쪽으로)
        val c1 = CropMath.pan(4000, 3000, 904, 2316, c0, 100f, 0f)
        assertTrue(c1.cx < c0.cx)
        val s = CropMath.scale(4000, 3000, 904, 2316, c0)
        assertTrue(near((c0.cx - c1.cx) * 4000f, 100f / s, 0.01f))
        // 두 손가락 벌림: 커지고, 오므려도 꽉 채움보다 작아지지 않음
        assertTrue(CropMath.zoom(4000, 3000, 904, 2316, c0, 1.5f).zoom > 1f)
        assertEquals(1f, CropMath.zoom(4000, 3000, 904, 2316, c0, 0.2f).zoom)
    }

    @Test fun 접은_화면과_펼친_화면은_같은_사진에서_다른_네모() {
        val n = CropMath.src(4000, 3000, 904, 2316, Crop())
        val w = CropMath.src(4000, 3000, 1812, 2176, Crop())
        assertTrue((w[2] - w[0]) > (n[2] - n[0]) * 1.5f)
    }

    @Test fun 넘기면_같이_흐르기_가운데_쪽이_고른_자리() {
        val base = CropMath.src(4000, 3000, 904, 2316, Crop())
        val mid = CropMath.src(4000, 3000, 904, 2316, Crop(), page = 0.5f, flow = true)
        assertTrue(near(base[0], mid[0]))
        val left = CropMath.src(4000, 3000, 904, 2316, Crop(), page = 0f, flow = true)
        val right = CropMath.src(4000, 3000, 904, 2316, Crop(), page = 1f, flow = true)
        val vw = base[2] - base[0]
        // 왼쪽 끝 쪽 ~ 오른쪽 끝 쪽이 화면 폭의 FLOW 만큼 흐름
        assertTrue(near(right[0] - left[0], vw * CropMath.FLOW, 1f))
        // 흐르기를 끄면 쪽과 상관없이 같은 네모
        assertTrue(near(CropMath.src(4000, 3000, 904, 2316, Crop(), page = 0f)[0], base[0]))
    }

    @Test fun 사진이_좁으면_흐르는_띠도_사진_안에서만() {
        // 화면과 같은 비율 사진: 옆에 남는 곳이 없음 → 띠 = 사진 폭
        val (sl, sr) = CropMath.strip(904, 0f, 904f)
        assertTrue(sl >= 0f && sr <= 904f)
    }

    @Test fun 읽은_배경_색_견주기() {
        assertTrue(CropMath.near(0xFF336699.toInt(), 0xFF35689A.toInt()))
        assertFalse(CropMath.near(0xFF336699.toInt(), 0xFFFF0000.toInt()))
    }

    @Test fun 사진_저장_크기_한도() {
        assertEquals(4096 to 3072, CropMath.fit(8000, 6000))
        assertEquals(1000 to 800, CropMath.fit(1000, 800))
        val (w, h) = CropMath.fit(4000, 4000)
        assertTrue(w.toLong() * h <= 16_000_000L + 8000)
    }

    // ---- 말풍선

    private fun spot(headX: Float, headTop: Float, footY: Float, bw: Float = 200f, bh: Float = 60f, w: Float = 904f, top: Float = 80f, bottom: Float = 2200f) =
        BubbleSpot.place(headX, headTop, footY, bw, bh, w, top, bottom, edge = 16f, gap = 4f, tail = 12f, radius = 28f, tailHalf = 12f)

    @Test fun 말풍선은_펫_머리_위_가운데() {
        val s = spot(450f, 1500f, 1700f)
        assertTrue(near(s[0], 350f))                   // 가운데 맞춤
        assertTrue(near(s[1] + 60f + 12f + 4f, 1500f)) // 머리 위 꼬리·틈만큼
        assertTrue(near(s[2], 450f))                   // 꼬리는 머리 쪽
        assertEquals(0f, s[3])
    }

    @Test fun 말풍선은_화면_밖으로_안_나감() {
        val l = spot(20f, 1500f, 1700f)
        assertTrue(l[0] >= 16f)
        // 꼬리는 말풍선 둥근 모서리 안
        assertTrue(l[2] >= l[0] + 28f + 12f - 0.01f)
        val r = spot(900f, 1500f, 1700f)
        assertTrue(r[0] + 200f <= 904f - 16f + 0.01f)
        assertTrue(r[2] <= r[0] + 200f - 28f - 12f + 0.01f)
    }

    @Test fun 위에_자리가_없으면_발_아래로() {
        val s = spot(450f, 100f, 300f)
        assertEquals(1f, s[3])
        assertTrue(near(s[1], 300f + 4f + 12f))
        // 위도 아래도 자리가 없으면 화면 안 맨 위에(밖으로 안 나감)
        val t = spot(450f, 100f, 2190f)
        assertTrue(t[1] >= 80f + 16f - 0.01f)
    }

    @Test fun 좁은_화면에서도_말풍선_왼쪽_끝은_여백_안() {
        val s = spot(100f, 1500f, 1700f, bw = 300f, w = 320f)
        assertTrue(s[0] >= 16f - 0.01f)
    }

    @Test fun 홈_쪽_수() {
        assertEquals(1, PetWall.pagesOf(0f))
        assertEquals(2, PetWall.pagesOf(1f))
        assertEquals(3, PetWall.pagesOf(0.5f))
        assertEquals(5, PetWall.pagesOf(0.25f))
        assertEquals(1, PetWall.pagesOf(-1f))
    }

    // ---- 0.4.1 그리기 박자(FrameStats) · 다닐 자리(AreaMath) · 누를 때 감정(TapMood) · 앱에 든 기본 펫(WebP)

    @Test fun 박자_재기_늦음_건너뜀_초당() {
        val f = FrameStats()
        f.reset(1000L)
        // 33ms 를 바라고 33ms 마다: 늦음 0
        var t = 1000L
        for (i in 0 until 31) { f.frame(t, 2.0, 33L, "walk", i % 16, 16); t += 33 }
        assertEquals(0, f.late)
        assertEquals(0, f.skips)
        assertTrue(abs(f.gapAvg() - 33.0) < 0.01)
        // 그린 뒤부터 다시 33ms(고치기 전): 간격 55ms → 바란 33 + 화면 박자 17 넘음 = 늦음
        f.reset(t)
        for (i in 0 until 11) { f.frame(t, 22.0, 33L, "walk", i % 16, 16); t += 55 }
        assertEquals(10, f.late)
        // 쉬기를 2칸마다 풀면(고치기 전) 칸이 바뀔 때마다 건너뜀
        f.reset(t)
        for (i in 0 until 9) { f.frame(t, 1.0, 125L, "idle", (i * 2) % 80, 80); t += 125 }
        assertEquals(8, f.skips)
        assertTrue(f.artFps(t) in 7.0..8.5)
    }

    @Test fun 다닐_자리_기본은_쪽_점_위() {
        val d = 2.625f
        val r = AreaMath.room(null, 1812, 2176, 0, 84, 0, 63, d, 64 * d)
        // 바닥 = 내비게이션 줄 위 독(104dp)·쪽 점(28dp) 위
        assertTrue(near(r.floor, 2176f - 63f - 132 * d))
        assertTrue(near(r.top, 84f) && near(r.left, 0f) && near(r.w, 1812f))
        // 접은 화면도 같은 셈
        val n = AreaMath.room(null, 904, 2316, 0, 84, 0, 63, d, 64 * d)
        assertTrue(near(n.floor, 2316f - 63f - 132 * d))
    }

    @Test fun 다닐_자리_사람이_정한_네모() {
        val r = AreaMath.room(Area(0.1f, 0.2f, 0.9f, 0.6f), 1000, 2000, 0, 80, 0, 60, 2f, 128f)
        assertTrue(near(r.left, 100f) && near(r.top, 400f) && near(r.w, 900f) && near(r.floor, 1200f))
        // 너무 작은 네모는 펫 몸이 들어가게 넓힘(가로 1.6배·세로 1.3배), 화면 밖으로 안 나감
        val s = AreaMath.room(Area(0.98f, 0.5f, 0.99f, 0.51f), 1000, 2000, 0, 0, 0, 0, 2f, 128f)
        assertTrue(s.w - s.left >= 128f * 1.6f - 0.5f && s.w <= 1000f)
        assertTrue(s.floor - s.top >= 128f * 1.3f - 0.5f)
        // 뒤집어 끈 네모는 바로잡아 저장
        val a = AreaMath.toArea(900f, 1200f, 100f, 400f, 1000, 2000)
        assertTrue(near(a.l, 0.1f, 0.001f) && near(a.t, 0.2f, 0.001f) && near(a.r, 0.9f, 0.001f) && near(a.b, 0.6f, 0.001f))
    }

    @Test fun 누를_때마다_다른_감정_연달아_많이면_귀찮아함() {
        var s = TapMood.State()
        val seen = ArrayList<String>()
        var t = 10_000L
        // 3초마다(연달아 아님): 차례대로 돌아가며, 귀찮아하지 않음
        repeat(TapMood.ORDER.size + 2) {
            val o = TapMood.tap(t, s); s = o.state; t += 3_000
            assertFalse(o.annoyed)
            seen += o.mood.motion
        }
        assertEquals(TapMood.ORDER.map { it.motion }, seen.take(TapMood.ORDER.size))
        assertEquals(TapMood.ORDER[0].motion, seen[TapMood.ORDER.size])
        // 1초마다 다섯 번째에 귀찮아함(화남 표시) → 다시 처음부터 셈
        val out = (0 until TapMood.ANNOY_AT).map { val o = TapMood.tap(t, s); s = o.state; t += 1_000; o }
        assertFalse(out.dropLast(1).any { it.annoyed })
        assertTrue(out.last().annoyed && out.last().mood.mark == "💢")
        assertFalse(TapMood.tap(t, s).annoyed)
    }

    @Test fun 웹피_머리에서_크기() {
        // VP8L: 5312×1280
        val h = ByteArray(30)
        "RIFF".toByteArray().copyInto(h, 0); "WEBP".toByteArray().copyInto(h, 8); "VP8L".toByteArray().copyInto(h, 12)
        h[20] = 0x2f; h[21] = 0xBF.toByte(); h[22] = 0xD4.toByte(); h[23] = 0x3F; h[24] = 0x01
        assertEquals(5312 to 1280, PackIo.webpSize(h))
        assertEquals(null, PackIo.webpSize(ByteArray(30)))
    }

    @Test fun 앱에_든_기본_펫_셋이_넣어짐() {
        val root = kotlin.io.path.createTempDirectory("packs").toFile()
        try {
            for ((f, name) in listOf("rooki" to "루키", "nyangky" to "냥키", "mungky" to "멍키")) {
                val p = PackIo.import(java.io.File("src/main/assets/packs/$f.zip"), root, "b-$f")
                assertEquals(name, p.name)
                assertTrue(p.motions.keys.containsAll(listOf("idle", "walk", "turn", "climb", "cling", "sleep", "hello", "cheer", "look", "sad")))
                assertTrue(p.motions.values.all { it.file.endsWith(".webp") && p.file(it).isFile })
                assertEquals(256, p.motions.getValue("idle").h)
                assertTrue(p.motions.getValue("look").frames > 1) // 0.4.4 공식 펫 최신판 — 보기도 움직임(예전 판은 1칸)
                // 감정 동작이 없는 것은 비슷한 동작으로(규격 표): 좋아함 → 신남 · 놀람 → 보기
                assertEquals("cheer", p.art("love"))
                assertEquals("look", p.art("surprised"))
            }
            // 판(Official.kt): 앱에 든 12동작 판은 "lite-<서버 판>"
            val vers = org.json.JSONObject(java.io.File("src/main/assets/packs/versions.json").readText())
            for (f in listOf("rooki", "nyangky", "mungky")) assertTrue(vers.getString(f).startsWith("lite-"))
        } finally { root.deleteRecursively() }
    }
}
