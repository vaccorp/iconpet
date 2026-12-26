package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 홈 화면 위젯(PetWidget · WidgetPlan) 단위 시험. (예전 라이브 배경 보호 LegacyWall 은 0.4.0 에서 홈 배경이 기본이 되며 없앰 — WallTest)
 */
class WidgetTest {
    private fun motion(name: String, frames: Int = 16, fps: Float = 16f, foot: Float = 0.05f, k: Float = 1f) =
        Motion(name, "motions/$name.png", frames, 256, 256, 4, fps, true, 0, foot, k)

    @Test fun 위젯_가로폭에_따른_최대_슬롯_수() {
        assertEquals(1, WidgetPlan.maxCols(56))   // 1x1 좁은 칸
        assertEquals(1, WidgetPlan.maxCols(140))  // 2x2 기본 칸(한 마리 크게)
        assertEquals(2, WidgetPlan.maxCols(180))  // 3칸 가로
        assertEquals(3, WidgetPlan.maxCols(260))  // 4칸 가로
        assertEquals(4, WidgetPlan.maxCols(400))  // 폴드 넓은 가로(최대 4)
    }

    @Test fun 여러_펫과_여러_위젯_나눠_맡기() {
        val pets = listOf(
            PetConf("p1", "rooki"),
            PetConf("p2", "nyangky"),
            PetConf("p3", "mungky"),
        )
        // 넓은 위젯 1개(3칸 이상) → 3마리 모두 한 위젯에 나란히
        assertEquals(listOf("p1", "p2", "p3"), WidgetPlan.pickPets(pets, maxCols = 3, widgetIndex = 0, widgetCount = 1).map { it.id })

        // 1마리씩 들어가는 좁은 위젯 3개 → 위젯마다 차례로 1마리씩 나눠 맡음
        assertEquals(listOf("p1"), WidgetPlan.pickPets(pets, maxCols = 1, widgetIndex = 0, widgetCount = 3).map { it.id })
        assertEquals(listOf("p2"), WidgetPlan.pickPets(pets, maxCols = 1, widgetIndex = 1, widgetCount = 3).map { it.id })
        assertEquals(listOf("p3"), WidgetPlan.pickPets(pets, maxCols = 1, widgetIndex = 2, widgetCount = 3).map { it.id })
    }

    @Test fun 앱_크기_설정과_위젯_칸_리사이즈_반영() {
        val b50 = WidgetPlan.targetBodyPx(200, 200, 50)
        val b100 = WidgetPlan.targetBodyPx(200, 200, 100)
        val b150 = WidgetPlan.targetBodyPx(200, 200, 150)
        assertEquals(b100 * 0.5f, b50, 0.01f)
        assertEquals(b100 * 1.5f, b150, 0.01f)
        assertTrue("위젯 칸을 넓히면 펫도 커짐", WidgetPlan.targetBodyPx(512, 598, 100) > WidgetPlan.targetBodyPx(222, 260, 100))
    }

    @Test fun 그림_배율은_칸_실제_크기_원본보다_크게_안_그림() {
        // 0.2.8: 칸이 512×598점이어도 260점으로 줄여 그려 런처가 2배 넘게 늘림(뭉갬). 이제 원본이 칸보다 크면 칸 그대로(1)
        assertEquals(1f, WidgetPlan.outScale(512, 598, maxUp = 0.9f, maxPx = 600_000), 0.001f)
        // 원본보다 크게 그려야 하는 칸(원본 1점 → 칸 2점): 원본 그대로(0.5)까지만 그리고 런처가 늘림 — 없는 점을 지어내지 않음
        assertEquals(0.5f, WidgetPlan.outScale(1000, 1000, maxUp = 2f, maxPx = 600_000), 0.001f)
        // 칸 점 수 한도(런처 메모리): 1500×1500 = 225만 → 60만 안으로
        val o = WidgetPlan.outScale(1500, 1500, maxUp = 0.5f, maxPx = 600_000)
        assertTrue("한도 안($o)", 1500f * 1500f * o * o <= 600_000f * 1.001f)
        assertTrue("한도 때문에만 줄임", o > 0.5f)
    }

    @Test fun 고르게_뽑은_칸() {
        assertEquals(listOf(0, 4, 8, 12), WidgetPlan.samples(16, 4))
        assertEquals(listOf(0, 0, 1, 1), WidgetPlan.samples(2, 4))
        assertEquals(listOf(0), WidgetPlan.samples(0, 1))
    }

        @Test fun 프레임_시퀀스_고르기와_넓은_칸_걷기_이음새() {
        val motions = mapOf(
            "idle" to motion("idle", frames = 12),
            "walk" to motion("walk", frames = 16),
        )
        val seq = WidgetPlan.pickSequence(motions, seed = 0, wideSlot = true)
        assertEquals(12, seq.size)
        assertEquals(6, seq.count { it.art == "idle" })
        assertEquals(6, seq.count { it.art == "walk" })
        // 처음과 끝 프레임은 제자리(0)라 무한 반복할 때 위치가 튀지 않음
        assertEquals(0f, seq.first().shiftRatio, 0.001f)
        assertEquals(0f, seq.last().shiftRatio, 0.001f)
        assertTrue("중간에는 가로로 걸어감", seq.any { it.shiftRatio > 0f })
    }

    @Test fun 모든_프레임이_같은_배율과_발줄로_잘리지_않음() {
        val cw = 180
        val ch = 180
        val pad = WidgetPlan.PAD_PX
        // 200% 크기로 키워 원래 픽셀 범위가 캔버스보다 큰 동작(머리 150px, 양옆 110px)도 잘리지 않게 단일 배율로 맞춤
        val spans = listOf(
            WidgetPlan.RawSpan(extL = 80f, extR = 80f, extUp = 150f, extDown = 6f, offsetX = 0f),
            WidgetPlan.RawSpan(extL = 105f, extR = 95f, extUp = 165f, extDown = 8f, offsetX = 12f),
        )
        val pl = WidgetPlan.fitPlacement(cw, ch, pad, spans)
        assertTrue("단일 축소 배율 적용", pl.scale in 0.1f..1f)
        for (s in spans) {
            val left = pl.centerX + (s.offsetX - s.extL) * pl.scale
            val right = pl.centerX + (s.offsetX + s.extR) * pl.scale
            val top = pl.footY - s.extUp * pl.scale
            val bottom = pl.footY + s.extDown * pl.scale
            assertTrue("왼쪽 안 잘림($left)", left >= pad - 0.05f)
            assertTrue("오른쪽 안 잘림($right)", right <= cw - pad + 0.05f)
            assertTrue("머리 안 잘림($top)", top >= pad - 0.05f)
            assertTrue("발 안 잘림($bottom)", bottom <= ch - pad + 0.05f)
        }
    }

    @Test fun 누르면_데스크톱처럼_반응() {
        val art = { n: String -> n }
        val noExtra = { _: String -> null as String? }
        val first = { l: List<String> -> l.first() }
        var t = WidgetPlan.Touch()
        // 처음 누름: 반가움
        var r = WidgetPlan.react(10_000L, t, art, noExtra, first)
        assertEquals(WidgetPlan.Kind.HELLO, r.kind); assertEquals("hello", r.art); t = r.next
        // 빨리 또(찌르기): 놀람 → 아야(말) → 아야(말) → 도망(말)
        r = WidgetPlan.react(10_500L, t, art, noExtra, first); assertEquals(WidgetPlan.Kind.SURPRISED, r.kind); t = r.next
        r = WidgetPlan.react(11_000L, t, art, noExtra, first); assertEquals(WidgetPlan.Kind.OUCH, r.kind); assertEquals("아야!", r.say); t = r.next
        r = WidgetPlan.react(11_500L, t, art, noExtra, first); assertEquals(WidgetPlan.Kind.OUCH, r.kind); t = r.next
        r = WidgetPlan.react(12_000L, t, art, noExtra, first); assertEquals(WidgetPlan.Kind.FLEE, r.kind); assertEquals("그만 찔러요~", r.say); t = r.next
        // 조금 있다(1.3초 넘어 20초 안) 다시: 좋아함 → 또: 부끄럼(말)
        r = WidgetPlan.react(16_000L, t, art, noExtra, first); assertEquals(WidgetPlan.Kind.LOVE, r.kind); assertEquals("love", r.art); t = r.next
        r = WidgetPlan.react(20_000L, t, art, noExtra, first); assertEquals(WidgetPlan.Kind.SHY, r.kind); assertEquals("헤헤, 부끄러워요", r.say); t = r.next
        // 한참 뒤: 다시 반가움
        r = WidgetPlan.react(60_000L, t, art, noExtra, first); assertEquals(WidgetPlan.Kind.HELLO, r.kind)
        // 공방에서 더한 동작(그 때)이 있으면 그것을 씀
        r = WidgetPlan.react(100_000L, WidgetPlan.Touch(), art, { w -> if (w == "hello") "x-hello-wave" else null }, first)
        assertEquals("x-hello-wave", r.art)
    }

    @Test fun 반응_길이와_칸_사이() {
        val (ms, iv) = WidgetPlan.reactTiming(frames = 16, fps = 12f, n = 10)
        assertTrue("1.2~2.6초($ms)", ms in 1_200L..2_600L)
        assertEquals(ms, iv.toLong() * 10)
        // 아주 짧은 동작도 1.2초는 보임
        assertTrue(WidgetPlan.reactTiming(frames = 4, fps = 24f, n = 10).first >= 1_200L)
    }

    @Test fun 기울기_쪽과_걸어가기() {
        assertEquals(1, WidgetPlan.tiltDir(0.33f, 0.9f))    // 오른쪽으로 기울임
        assertEquals(-1, WidgetPlan.tiltDir(-0.4f, 0.9f))   // 왼쪽
        assertEquals(0, WidgetPlan.tiltDir(0.1f, 0.99f))    // 거의 곧음
        assertEquals(0, WidgetPlan.tiltDir(0.6f, -0.6f))    // 거꾸로 — 위젯 칸엔 위 끝이 없어 그대로
        val offs = WidgetPlan.moveOffsets(8, from = 0f, to = 1f, maxShift = 100f, scale = 0.5f)
        assertEquals(8, offs.size)
        assertEquals(0f, offs.first(), 0.001f)
        assertEquals(200f, offs.last(), 0.001f) // 배치 전 점: 100 / 0.5
        assertTrue("고르게 늘어남", offs.zipWithNext().all { (a, b) -> b > a })
    }

    @Test fun 누르면_열_대상() {
        // 기본(놀기만) → 반응(빈 패키지 · 앱은 구석 단추로)
        assertEquals("", WidgetPlan.clickTarget(PetConf("p1", "rooki", mode = "play")))
        // 아이콘 펫(연결한 앱 있음) → 그 앱 열기
        assertEquals("com.google.android.youtube", WidgetPlan.clickTarget(PetConf("p2", "nyangky", mode = "app", app = "com.google.android.youtube", appLabel = "YouTube")))
    }
}
