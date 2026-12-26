package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 홈 화면 펫 만지기:
 * 누르기는 데스크톱처럼 0.7초 안 다시 누름만 찌르기 · 문지르기(좌우 세 번 꺾기)는 좋아함 → 부끄럼 · 끌기와 문지르기 가름.
 */
class TouchTest {
    private val art = { n: String -> n }
    private val noExtra = { _: String -> null as String? }
    private val first = { l: List<String> -> l.first() }

    private fun direct(now: Long, t: WidgetPlan.Touch) =
        WidgetPlan.react(now, t, art, noExtra, first, pokeGap = WidgetPlan.POKE_GAP_DIRECT_MS, retapPets = false)

    @Test fun directTapIsHelloAndSlowRetapIsNotPoke() {
        var r = direct(10_000L, WidgetPlan.Touch())
        assertEquals(WidgetPlan.Kind.HELLO, r.kind)
        // 1초 뒤 다시 누름: 위젯(1.3초)이면 찌르기지만 홈 화면 펫은 0.7초라 다시 반가움 · 쓰다듬기 대신으로 치지 않음(문지르기가 따로)
        r = direct(11_000L, r.next)
        assertEquals(WidgetPlan.Kind.HELLO, r.kind)
        r = direct(25_000L, r.next)
        assertEquals(WidgetPlan.Kind.HELLO, r.kind)
    }

    @Test fun fastPokesEndInFlee() {
        var t = WidgetPlan.Touch()
        val kinds = ArrayList<WidgetPlan.Kind>()
        var now = 10_000L
        repeat(5) { val r = direct(now, t); kinds += r.kind; t = r.next; now += 400L }
        assertEquals(listOf(WidgetPlan.Kind.HELLO, WidgetPlan.Kind.SURPRISED, WidgetPlan.Kind.OUCH, WidgetPlan.Kind.OUCH, WidgetPlan.Kind.FLEE), kinds)
    }

    @Test fun strokeLovesThenShyThenLovesAgain() {
        var r = WidgetPlan.stroke(1_000L, WidgetPlan.Touch(), art, noExtra, first)
        assertEquals(WidgetPlan.Kind.LOVE, r.kind)
        r = WidgetPlan.stroke(5_000L, r.next, art, noExtra, first)
        assertEquals(WidgetPlan.Kind.SHY, r.kind)
        assertTrue(r.say!!.isNotEmpty())
        // 부끄럼 뒤엔 다시 좋아함부터
        r = WidgetPlan.stroke(7_000L, r.next, art, noExtra, first)
        assertEquals(WidgetPlan.Kind.LOVE, r.kind)
        // 20초 넘게 지나면 부끄럼이 아니라 좋아함
        r = WidgetPlan.stroke(40_000L, r.next, art, noExtra, first)
        assertEquals(WidgetPlan.Kind.LOVE, r.kind)
    }

    @Test fun rubNeedsThreeTurns() {
        val rub = Rub()
        rub.start(500f)
        val xs = listOf(520f, 540f, 510f, 480f, 510f, 540f) // 오른 → 왼(1) → 오른(2)
        assertFalse(xs.any { rub.move(it, 8f) })
        assertTrue("세 번째 꺾음에서 문지름", rub.move(500f, 8f))
        // 다음 번은 처음부터 다시 셈
        assertFalse(rub.move(540f, 8f))
    }

    @Test fun rubIgnoresTinyJitter() {
        val rub = Rub()
        rub.start(500f)
        // 손가락을 대고 가만히 있는 떨림(±3px)은 꺾기로 세지 않음
        var x = 500f
        repeat(40) { i -> x = 500f + if (i % 2 == 0) 3f else -3f; assertFalse(rub.move(x, 8f)) }
    }

    @Test fun dragVersusRub() {
        val slop = 16f
        val body = 170f
        val side = body * 0.6f
        // 위아래로 slop×2 넘게 → 끌기
        assertTrue(Rub.drags(0f, 40f, slop, side, rubbing = false))
        // 좌우로 몸 반 안에서 → 끌기 아님(문지르기일 수 있음), 위아래 조금 흔들림도 끌기 아님
        assertFalse(Rub.drags(60f, 20f, slop, side, rubbing = false))
        // 옆으로 멀리 → 끌기
        assertTrue(Rub.drags(120f, 0f, slop, side, rubbing = false))
        // 문지르는 중이면 크게 움직여도 끌지 않음
        assertFalse(Rub.drags(120f, 60f, slop, side, rubbing = true))
    }
}
