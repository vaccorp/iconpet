package kr.co.vaccorp.mypet

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 삼성 '두 번 눌러 화면 끄기' 안내(SamsungTip) — 켜짐·꺼짐·읽기 실패·삼성 아님·닫음 */
class SamsungTipTest {
    @Test fun 켜져_있으면_보임() {
        assertTrue(SamsungTip.shouldShow("samsung", listOf(null, "1", null), dismissed = false))
        assertTrue(SamsungTip.shouldShow("SAMSUNG", listOf("1"), dismissed = false))
    }
    @Test fun 꺼져_있으면_안_보임() {
        assertFalse(SamsungTip.shouldShow("samsung", listOf("0", null, "0"), dismissed = false))
    }
    @Test fun 읽기_실패면_안_보임() {
        assertFalse(SamsungTip.shouldShow("samsung", listOf(null, null, null), dismissed = false))
        assertFalse(SamsungTip.shouldShow("samsung", emptyList(), dismissed = false))
    }
    @Test fun 삼성이_아니면_안_보임() {
        assertFalse(SamsungTip.shouldShow("Google", listOf("1"), dismissed = false))
    }
    @Test fun 닫았으면_안_보임() {
        assertFalse(SamsungTip.shouldShow("samsung", listOf("1"), dismissed = true))
    }
}

/** 0.4.8 설정 화면 위 안내 띠: 값이 꺼지는 순간 한 번만 끝냄 · 단계 글 */
class SamsungGuideTest {
    @Test fun 꺼지는_순간_한_번만_끝남() {
        var vals: List<String?> = listOf(null, "1", null)
        var done = 0
        val w = SamsungGuide.Watch({ vals }) { done++ }
        w.check(); w.check()
        org.junit.Assert.assertEquals(0, done); assertFalse(w.finished)
        vals = listOf(null, "0", null)
        w.check(); w.check()
        org.junit.Assert.assertEquals(1, done); assertTrue(w.finished)
        vals = listOf(null, "1", null)
        w.check()
        org.junit.Assert.assertEquals(1, done)
    }
    @Test fun 못_읽으면_끝난_걸로_보지_않음() {
        var done = 0
        val w = SamsungGuide.Watch({ listOf(null, null, null) }) { done++ }
        w.check()
        org.junit.Assert.assertEquals(0, done)
    }
    @Test fun 하나라도_켜져_있으면_안_끝남() {
        var done = 0
        val w = SamsungGuide.Watch({ listOf("0", "1") }) { done++ }
        w.check()
        org.junit.Assert.assertEquals(0, done)
        assertTrue(SamsungTip.turnedOff(listOf("0", null)))
        assertFalse(SamsungTip.turnedOff(listOf("0", "1")))
    }
    @Test fun 단계마다_글이_다르고_번호로_시작() {
        I18n.force = "ko"
        val t = SamsungTip.Step.values().map { SamsungGuide.now(it) }
        org.junit.Assert.assertEquals(3, t.toSet().size)
        assertTrue(t[0].startsWith("①") && t[1].startsWith("②") && t[2].startsWith("③"))
    }
}
