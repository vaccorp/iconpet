package kr.co.vaccorp.mypet

import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime

// 알리미의 계산만(안드로이드 부품 없음 — 단위 시험): 깨우기 알람 다음 시각 · 일정 알림 다음 차례 · 앱 알림 거르기.

/**
 * 깨우기 알람 하나. days = 요일 비트(월=1, 화=2, … 일=64), 0 이면 한 번만.
 * taps = 끄려면 펫을 누를 횟수.
 */
data class Alarm(
    val id: String,
    val hour: Int,
    val minute: Int,
    val days: Int = 0,
    val name: String = tr("깨우기", "Wake up"),
    val taps: Int = 10,
    val on: Boolean = true,
) {
    /** now(밀리초) 뒤 처음 울릴 때(밀리초). 꺼져 있으면 null */
    fun nextAt(now: Long, zone: ZoneId): Long? {
        if (!on) return null
        var d: LocalDate = Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
        // 8일 안에 꼭 한 번은 걸림(요일이 하나라도 있으면 7일 안, 한 번만이면 오늘·내일)
        repeat(8) {
            val at = ZonedDateTime.of(d, LocalTime.of(hour, minute), zone).toInstant().toEpochMilli()
            if (at > now && (days and 0x7F == 0 || days and bit(d.dayOfWeek) != 0)) return at
            d = d.plusDays(1)
        }
        return null
    }

    fun time() = "%02d:%02d".format(hour, minute)

    companion object {
        fun bit(d: DayOfWeek) = 1 shl (d.value - 1)
        const val WEEKDAYS = 0b0011111
        const val WEEKEND = 0b1100000
        val NAMES: List<String> get() = if (I18n.ko) listOf("월", "화", "수", "목", "금", "토", "일") else listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")

        /** 요일 비트 → "매일" · "평일" · "주말" · "월·수·금" · "한 번" */
        fun daysLabel(days: Int): String = when (days and 0x7F) {
            0 -> tr("한 번", "Once")
            0x7F -> tr("매일", "Every day")
            WEEKDAYS -> tr("평일", "Weekdays")
            WEEKEND -> tr("주말", "Weekends")
            else -> NAMES.indices.filter { days and (1 shl it) != 0 }.joinToString(if (I18n.ko) "·" else ", ") { NAMES[it] }
        }

        /** 알람 여럿 가운데 가장 먼저 울릴 때와 그때 울릴 알람들 */
        fun next(list: List<Alarm>, now: Long, zone: ZoneId): Pair<Long, List<Alarm>>? {
            val at = list.mapNotNull { a -> a.nextAt(now, zone)?.let { it to a } }
            val first = at.minOfOrNull { it.first } ?: return null
            return first to at.filter { it.first == first }.map { it.second }
        }
    }
}

/** 폰 캘린더 일정 하나(그날 나온 차례) */
data class Ev(val id: Long, val begin: Long, val end: Long, val title: String, val allDay: Boolean) {
    val key: String get() = "$id@$begin"
}

object Agenda {
    /** 알려 줄 다음 때: 하루 종일 일정은 빼고, 아직 시작 전이고 이미 알린 것이 아닌 것 가운데 (begin − lead) 가 가장 이른 것 */
    fun nextAlert(evs: List<Ev>, now: Long, leadMs: Long, done: Set<String>): Pair<Long, Ev>? =
        evs.asSequence()
            .filter { !it.allDay && it.begin > now && it.key !in done }
            .map { maxOf(it.begin - leadMs, now) to it }
            .minByOrNull { it.first }

    /** 지금 알릴 일정들: 알릴 때가 지났고(30초 여유) 아직 끝나지 않았고 이미 알린 것이 아닌 것 */
    fun due(evs: List<Ev>, now: Long, leadMs: Long, done: Set<String>): List<Ev> =
        evs.filter { !it.allDay && it.key !in done && it.begin - leadMs <= now + 30_000 && it.end > now }

    /** 말풍선 글: "10:00 회의" */
    fun say(e: Ev, zone: ZoneId): String {
        val t = Instant.ofEpochMilli(e.begin).atZone(zone)
        return "%02d:%02d %s".format(t.hour, t.minute, e.title.ifBlank { tr("일정", "Event") })
    }
}

/** 앱 알림 거르기 */
object Notices {
    const val YOUTUBE = "com.google.android.youtube"

    /**
     * 펫이 알려 줄 알림인지: 고른 앱이고, 계속 떠 있는 알림(음악·내려받기)·묶음 머리가 아니고,
     * 이미 본 알림(같은 열쇠로 고쳐 올린 것)이 아님.
     */
    fun show(pkg: String, self: String, chosen: Set<String>, ongoing: Boolean, groupSummary: Boolean, seen: Boolean): Boolean =
        pkg != self && pkg in chosen && !ongoing && !groupSummary && !seen

    /** 다시 띄울 때 잠금 화면 등급: 그 앱이 정한 것보다 더 보이게 하지 않음(비밀 -1 은 비밀 그대로, 그 밖은 보통 0) */
    fun lockScreen(source: Int): Int = minOf(source, 0)
}
