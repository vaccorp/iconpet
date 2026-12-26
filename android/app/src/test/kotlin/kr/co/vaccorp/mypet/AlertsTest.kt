package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.ZoneId
import java.time.ZonedDateTime

class AlertsTest {
    private val seoul = ZoneId.of("Asia/Seoul")
    private fun ms(y: Int, mo: Int, d: Int, h: Int, mi: Int) = ZonedDateTime.of(y, mo, d, h, mi, 0, 0, seoul).toInstant().toEpochMilli()

    // 2026-12-12 은 토요일
    private val satNoon = ms(2026, 12, 12, 12, 0)

    @Test fun oneShotTodayOrTomorrow() {
        assertEquals(ms(2026, 12, 12, 13, 0), Alarm("a", 13, 0).nextAt(satNoon, seoul))
        assertEquals(ms(2026, 12, 13, 7, 0), Alarm("a", 7, 0).nextAt(satNoon, seoul))
        // 바로 그 분이면 다음 날(지금보다 뒤만)
        assertEquals(ms(2026, 12, 13, 12, 0), Alarm("a", 12, 0).nextAt(satNoon, seoul))
    }

    @Test fun weekdaysSkipWeekend() {
        val a = Alarm("a", 7, 0, Alarm.WEEKDAYS)
        assertEquals(ms(2026, 12, 14, 7, 0), a.nextAt(satNoon, seoul)) // 월요일
        val fri = ms(2026, 12, 11, 6, 0)
        assertEquals(ms(2026, 12, 11, 7, 0), a.nextAt(fri, seoul))
    }

    @Test fun singleDayAWeekLater() {
        val sat = Alarm("a", 11, 0, 1 shl 5) // 토
        assertEquals(ms(2026, 12, 19, 11, 0), sat.nextAt(satNoon, seoul))
    }

    @Test fun offAlarmNeverRings() {
        assertNull(Alarm("a", 7, 0, on = false).nextAt(satNoon, seoul))
    }

    @Test fun nextPicksEarliestAndGroupsSameTime() {
        val list = listOf(Alarm("a", 8, 0), Alarm("b", 7, 30), Alarm("c", 7, 30, taps = 3), Alarm("d", 6, 0, on = false))
        val n = Alarm.next(list, satNoon, seoul)!!
        assertEquals(ms(2026, 12, 13, 7, 30), n.first)
        assertEquals(setOf("b", "c"), n.second.map { it.id }.toSet())
        assertNull(Alarm.next(emptyList(), satNoon, seoul))
    }

    @Test fun daysLabel() {
        assertEquals("한 번", Alarm.daysLabel(0))
        assertEquals("매일", Alarm.daysLabel(0x7F))
        assertEquals("평일", Alarm.daysLabel(Alarm.WEEKDAYS))
        assertEquals("주말", Alarm.daysLabel(Alarm.WEEKEND))
        assertEquals("월·수·금", Alarm.daysLabel(1 or 4 or 16))
    }

    @Test fun calendarNextAlert() {
        val now = ms(2026, 12, 12, 9, 0)
        val evs = listOf(
            Ev(1, ms(2026, 12, 12, 0, 0), ms(2026, 12, 13, 0, 0), "하루 종일", true),
            Ev(2, ms(2026, 12, 12, 10, 0), ms(2026, 12, 12, 11, 0), "회의", false),
            Ev(3, ms(2026, 12, 12, 9, 5), ms(2026, 12, 12, 9, 30), "통화", false),
        )
        val lead = 10 * 60_000L
        // 9:05 통화는 알릴 때(8:55)가 지났으니 지금 바로
        val n = Agenda.nextAlert(evs, now, lead, emptySet())!!
        assertEquals(now, n.first); assertEquals(3L, n.second.id)
        // 통화를 알린 뒤엔 9:50(10:00 회의의 10분 전)
        val n2 = Agenda.nextAlert(evs, now, lead, setOf(evs[2].key))!!
        assertEquals(ms(2026, 12, 12, 9, 50), n2.first); assertEquals(2L, n2.second.id)
        // 다 알렸으면 없음
        assertNull(Agenda.nextAlert(evs, now, lead, setOf(evs[1].key, evs[2].key)))
    }

    @Test fun calendarDueAndText() {
        val lead = 10 * 60_000L
        val e = Ev(2, ms(2026, 12, 12, 10, 0), ms(2026, 12, 12, 11, 0), "회의", false)
        assertTrue(Agenda.due(listOf(e), ms(2026, 12, 12, 9, 50), lead, emptySet()).isNotEmpty())
        assertTrue(Agenda.due(listOf(e), ms(2026, 12, 12, 9, 40), lead, emptySet()).isEmpty())
        // 화면이 꺼져 있다 늦게 와도 끝나기 전이면 알림
        assertTrue(Agenda.due(listOf(e), ms(2026, 12, 12, 10, 30), lead, emptySet()).isNotEmpty())
        assertTrue(Agenda.due(listOf(e), ms(2026, 12, 12, 11, 30), lead, emptySet()).isEmpty())
        assertTrue(Agenda.due(listOf(e), ms(2026, 12, 12, 9, 55), lead, setOf(e.key)).isEmpty())
        assertEquals("10:00 회의", Agenda.say(e, seoul))
    }

    @Test fun noticeFilter() {
        val yt = setOf(Notices.YOUTUBE)
        assertTrue(Notices.show(Notices.YOUTUBE, "me", yt, ongoing = false, groupSummary = false, seen = false))
        assertFalse(Notices.show("com.other", "me", yt, false, false, false))
        assertFalse(Notices.show(Notices.YOUTUBE, "me", yt, ongoing = true, groupSummary = false, seen = false))
        assertFalse(Notices.show(Notices.YOUTUBE, "me", yt, ongoing = false, groupSummary = true, seen = false))
        assertFalse(Notices.show(Notices.YOUTUBE, "me", yt, ongoing = false, groupSummary = false, seen = true))
        assertFalse(Notices.show("me", "me", setOf("me"), false, false, false))
    }

    @Test fun repostedNoticeIsNeverMoreVisible() {
        assertEquals("비밀은 비밀 그대로", -1, Notices.lockScreen(-1))
        assertEquals(0, Notices.lockScreen(0))
        assertEquals("모두 공개도 보통까지만", 0, Notices.lockScreen(1))
    }
}
