package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.abs
import kotlin.random.Random

/** 배경 가상 블록(0.4.9) */
class BlocksTest {
    // 폰(1080×2400, 2.625배): 블록 52dp = 136px, 펫 64dp = 168px, 기본 다닐 자리 = 상태 줄 아래 ~ 독 위
    private val s = 136f
    private val body = 168f
    private val half = body * 0.35f
    private val phone = Room(1080f, 1920f, 80f)

    private fun brain(seed: Int, have: Set<String> = setOf("idle", "walk", "turn", "sleep", "look", "climb", "cling", "jump", "land", "angry")) =
        Brain(Random(seed), { Motions.resolve(it, have, emptyMap()) }, { 1f }, { it == "idle" || it == "walk" || it == "climb" || it == "cling" })

    @Test fun countFollowsRoomSize() {
        assertEquals("가로 3칸 아래 — 펫 걸을 자리 먼저", 0, Blocks.count(s * 2.5f, s * 10f, s))
        assertEquals("세로가 너무 낮음", 0, Blocks.count(s * 8f, s * 1.4f, s))
        assertEquals("좁으면 2", 2, Blocks.count(s * 4f, s * 6f, s))
        assertEquals("보통(폰) 3", 3, Blocks.count(s * 8f, s * 12f, s))
        assertEquals("넓으면 4", 4, Blocks.count(s * 14f, s * 10f, s))
        assertEquals("아무리 넓어도 4", 4, Blocks.count(s * 60f, s * 40f, s))
        assertEquals("넓이가 작으면 2까지", 2, Blocks.count(s * 7f, s * 1.65f, s))
        // 실제 폰·폴드 펼친 화면
        assertEquals(3, Blocks.count(phone.w - phone.left, phone.floor - phone.top, s))
        assertEquals(4, Blocks.count(1812f, 1500f, s))
    }

    @Test fun staysInsideTheRoomWithoutOverlap() {
        val rooms = listOf(phone, Room(1812f, 1700f, 80f), Room(900f, 1500f, 900f, 300f), Room(700f, 1900f, 1400f, 100f), Room(2400f, 900f, 80f))
        for (room in rooms) for (seed in 1..60) {
            val f = Blocks(Random(seed))
            f.layout(room, s, body, on = true, now = 0L)
            val n = Blocks.count(room.w - room.left, room.floor - room.top, s)
            assertTrue("개수 $room ${f.list.size} > $n", f.list.size <= n && f.list.size <= Blocks.MAX)
            if (n > 0 && Blocks.levels(room, s, body) >= 0) assertTrue("자리가 있으면 블록 $room", f.list.size >= 2)
            inside(f, room)
        }
    }

    /** 바닥에 닿는 블록 0개, 가로 구역이 한쪽에 몰리지 않음, 높이는 서로 다르게 */
    @Test fun noFloorBlocksSpreadAcrossWithDifferentHeights() {
        var touching = 0
        var distinctAll = 0
        val rooms = listOf(phone, Room(1812f, 1700f, 80f))
        for (room in rooms) for (seed in 1..60) {
            val f = Blocks(Random(seed))
            f.layout(room, s, body, on = true, now = 0L)
            touching += f.list.count { it.bottom > room.floor - s * 0.3f }
            assertEquals("구역 수 = 블록 수", f.zones, f.list.size)
            // 왼쪽 끝 구역·오른쪽 끝 구역에도 하나씩 — 가운데만 아님
            val first = f.list.minOf { it.cx }
            val last = f.list.maxOf { it.cx }
            assertTrue("왼쪽 구역에 있음 $first", first < f.zoneL + f.zoneW)
            assertTrue("오른쪽 구역에 있음 $last", last >= f.zoneL + (f.zones - 1) * f.zoneW)
            assertTrue("다들 오를 수 있음", f.allReachable())
            // 양 끝 블록의 가운데가 다닐 자리 가운데에서 한 변 반 넘게 쏠리지 않음
            val mid = f.zoneL + f.zones * f.zoneW / 2f
            assertTrue("한쪽에 쏠리지 않음 $first $last mid $mid", abs((first + last) / 2f - mid) <= s * 1.5f)
            val lv = f.list.map { it.level }.toSet().size
            assertTrue("높이가 두 가지 넘음 $room ${f.list.map { it.level }}", lv >= 2)
            if (lv == minOf(f.list.size, Blocks.levels(room, s, body) + 1)) distinctAll++
        }
        assertEquals("바닥 줄에 닿는 블록", 0, touching)
        assertTrue("높이가 모두 다른 판이 대부분($distinctAll/120)", distinctAll >= 90)
    }

    private fun inside(f: Blocks, room: Room) {
        val live = f.list.filter { it.alive }
        for (b in live) {
            assertTrue("왼쪽", b.l >= room.left + Blocks.edge(s, body) - 0.5f)
            assertTrue("오른쪽", b.r <= room.w - Blocks.edge(s, body) + 0.5f)
            assertTrue("바닥 아래로 안 감", b.bottom <= room.floor + 0.5f)
            assertTrue("위에 선 펫 머리까지 다닐 자리 안(맨 위·시계 자리엔 안 둠)", b.top - body * 1.1f >= room.top - 0.5f)
            assertTrue("바닥 줄에 닿지 않음(떠 있는 발판) bottom ${b.bottom} floor ${room.floor}", b.bottom <= room.floor - s * 0.3f)
            assertTrue("첫 칸은 바닥에서 뛰어 닿는 높이", b.level > 0 || room.floor - b.top <= f.maxUp(body))
        }
        // 가로 구역마다 하나(한쪽·가운데에 몰리지 않음)
        if (live.isNotEmpty()) {
            val zs = live.map { ((it.cx - f.zoneL) / f.zoneW).toInt().coerceIn(0, f.zones - 1) }
            assertEquals("구역마다 하나 $zs", zs.size, zs.toSet().size)
        }
        for (a in live) for (b in live) if (a !== b) assertTrue("겹치지 않음", abs(a.cx - b.cx) >= s * Blocks.PITCH_MIN - 0.5f)
    }

    @Test fun offMeansNoBlocks() {
        val f = Blocks(Random(1))
        f.layout(phone, s, body, on = true)
        assertTrue(f.list.isNotEmpty())
        f.layout(phone, s, body, on = false)
        assertTrue(f.list.isEmpty())
    }

    @Test fun sameRoomKeepsBlocks() {
        val f = Blocks(Random(2))
        f.layout(phone, s, body, on = true)
        val ids = f.list.map { it.id }
        assertFalse(f.layout(phone, s, body, on = true))
        assertEquals("같은 자리면 펫이 앉은 블록이 그대로", ids, f.list.map { it.id })
    }

    @Test fun brokenBlockComesBackElsewhereAfterOneToTwoMinutes() {
        var moved = 0
        for (seed in 1..30) {
            val f = Blocks(Random(seed))
            f.layout(phone, s, body, on = true, now = 0L)
            val n = f.list.size
            f.tick(1_000L)
            val old = f.list.filter { it.level == 0 }.minByOrNull { if (f.props(it)) 1 else 0 }!! // 펫처럼 받침 아닌 것 먼저
            val oldZone = old.zone
            val prop = f.props(old)
            assertTrue(f.canSmash())
            assertTrue(f.smash(old.id))
            assertFalse("한 번에 하나만", f.canSmash())
            assertTrue("조각 효과", f.animating(1_200L))
            f.tick(1_000L + Blocks.BACK_MIN_MS - 1)
            assertEquals("1분 안엔 안 생김", n - 1, f.list.count { it.alive })
            f.tick(1_000L + Blocks.BACK_MAX_MS)
            assertEquals("2분이면 다시 생김", n, f.list.count { it.alive })
            val back = f.list.first { it.bornAt > 0L }
            assertTrue("1~2분 사이", back.bornAt in 1_000L + Blocks.BACK_MIN_MS..1_000L + Blocks.BACK_MAX_MS)
            assertEquals("같은 구역에 다시 생김(구역마다 하나)", oldZone, back.zone)
            if (abs(back.l - old.l) >= s * 0.3f || back.level != old.level) moved++
            if (!prop) assertTrue("받침이 아니면 다른 자리·높이", abs(back.l - old.l) > s || back.level != old.level)
            assertTrue("다시 생긴 뒤 모두 오를 수 있음", f.allReachable())
            assertTrue("톡 생김", f.animating(back.bornAt + 10))
            inside(f, phone)
        }
        // 계단 받침(첫 칸이 하나뿐인 판)은 위 칸이 이어지게 거의 같은 자리로 — 그 밖엔 다른 자리·높이
        assertTrue("다른 자리·높이에 다시 생긴 판이 있음 $moved/30", moved >= 5)
    }

    @Test fun petLandsOnABlockAndFallsWhenItBreaks() {
        val f = Blocks(Random(3))
        f.layout(phone, s, body, on = true)
        val b = brain(4)
        b.blocks = f
        f.brains = listOf(b)
        val low = f.list.first { it.level == 0 }
        b.place(low.cx, low.top - 400f, phone) // 위에서 떨어뜨림 → 블록 위에 내려앉음
        var now = 0L
        repeat(30) { b.step(1f / 30, phone, half, body); now += 33; f.tick(now) }
        assertEquals(low.id, b.perch)
        assertEquals(low.top, b.y, 0.5f)
        f.smash(low.id)
        repeat(60) { b.step(1f / 30, phone, half, body); now += 33; f.tick(now) }
        assertEquals("받침이 없어지면 떨어져 바닥", -1, b.perch)
        assertEquals(phone.floor, b.y, 0.5f)
    }

    /** 기울기 켬 + 폰을 곧게 세워 듦: 블록 위에 그대로 있고, 뛰어올라 닿음. 옆으로 눕히면 떨어짐 */
    @Test fun uprightPhoneWithTiltOnKeepsPetsOnBlocks() {
        val f = Blocks(Random(7))
        f.layout(phone, s, body, on = true)
        val b = brain(8).also { it.blocks = f }
        f.brains = listOf(b)
        val low = f.list.first { it.level == 0 }
        b.perchAt(low)
        repeat(60) { b.step(1f / 30, phone, half, body, 0f, 1f, tiltOn = true) }
        assertEquals("세워 든 폰에선 블록 위 그대로", low.id, b.perch)
        // 떨어뜨려도 기울기 켠 채로 블록 위에 내려앉음
        b.place(low.cx, low.top - 300f, phone)
        repeat(90) { b.step(1f / 30, phone, half, body, 0.02f, 0.99f, tiltOn = true) }
        assertEquals(low.id, b.perch)
        // 옆으로 크게 기울이면 미끄러져 내려옴
        repeat(90) { b.step(1f / 30, phone, half, body, 0.9f, 0.3f, tiltOn = true) }
        assertEquals(-1, b.perch)
    }

    /** 기울기 켜고 세워 든 채 여럿이 10분: 블록에 오름(점프가 기울기 물리로 끊기지 않음) */
    @Test fun petsClimbWithTiltOn() {
        val f = Blocks(Random(11))
        f.layout(phone, s, body, on = true)
        val pets = (0 until 2).map { brain(30 + it).also { b -> b.blocks = f } }
        f.brains = pets
        pets.forEachIndexed { i, b -> b.place(250f + i * 400f, phone.floor, phone) }
        var on = 0L; var all = 0L; var now = 0L
        repeat(10 * 60 * 30) {
            now += 33; f.tick(now)
            for (b in pets) { b.step(1f / 30, phone, half, body, 0f, 1f, tiltOn = true); all++; if (b.perch >= 0) on++ }
        }
        assertTrue("기울기 켠 채로도 블록 위(${on * 100 / all}%)", on * 100 / all >= 10)
    }

    @Test fun takenBlockIsNotChosenTwice() {
        val f = Blocks(Random(5))
        f.layout(phone, s, body, on = true)
        val a = brain(1).also { it.blocks = f }
        val b = brain(2).also { it.blocks = f }
        f.brains = listOf(a, b)
        val blk = f.list.first()
        a.perchAt(blk)
        assertTrue("a 가 앉은 블록은 b 에게 찼음", f.taken(blk.id, b))
        assertFalse("a 자신에겐 아님", f.taken(blk.id, a))
        // b 를 그 위로 떨어뜨려도 앉지 않고 지나쳐 바닥으로
        b.place(blk.cx, blk.top - 300f, phone)
        repeat(90) { b.step(1f / 30, phone, half, body) }
        assertEquals(-1, b.perch)
        assertEquals(phone.floor, b.y, 0.5f)
    }

    /** 세 마리가 20분 놂: 블록 위엔 한 마리씩만, 바닥에만 있지 않고 블록 위로 퍼짐, 가끔 부수고 다시 생김 */
    @Test fun petsSpreadOntoBlocksOnePerBlock() {
        var smashed = 0
        var reborn = 0
        for (seed in 1..6) {
            val f = Blocks(Random(seed))
            f.layout(phone, s, body, on = true)
            val pets = (0 until 3).map { brain(seed * 10 + it).also { b -> b.blocks = f } }
            f.brains = pets
            pets.forEachIndexed { i, b -> b.place(phone.left + 200f + i * 300f, phone.floor, phone) }
            val first = f.list.map { "${it.level}@${it.l.toInt()}" }
            var now = 0L
            var onBlock = 0L
            var all = 0L
            var wasAlive = f.list.count { it.alive }
            var upHigh = false
            repeat(20 * 60 * 30) {
                now += 33
                f.tick(now)
                for (b in pets) b.step(1f / 30, phone, half, body)
                for (blk in f.list) assertTrue("한 블록 최대 ${Blocks.MAX_ON}마리", pets.count { it.perch == blk.id } <= Blocks.MAX_ON)
                for (b in pets) {
                    all++
                    if (b.perch >= 0) {
                        onBlock++
                        val blk = f.get(b.perch)
                        assertNotNull(blk)
                        if (blk!!.level > 0) upHigh = true
                        if (b.onGround) assertEquals("블록 위 발은 블록 위 끝", blk.top, b.y, 0.5f)
                    }
                    assertTrue("x 다닐 자리 안", b.x >= phone.left + half - 0.5f && b.x <= phone.w - half + 0.5f)
                    assertTrue("y 다닐 자리 안", b.y <= phone.floor + 0.5f && b.y >= phone.top)
                }
                val alive = f.list.count { it.alive }
                if (alive < wasAlive) smashed++
                if (alive > wasAlive) reborn++
                wasAlive = alive
            }
            assertTrue("블록 위에 있는 때가 꽤 됨(seed $seed ${onBlock * 100 / all}% ${f.list.map { "${it.level}@${it.l.toInt()}" }})", onBlock * 100 / all >= 10)
            assertTrue("위 칸까지 오름(seed $seed 처음 $first 끝 ${f.list.map { "${it.level}@${it.l.toInt()}" }})", upHigh || first.all { it.startsWith("0@") })
        }
        assertTrue("가끔 부숨(여섯 판 20분씩 $smashed 번)", smashed >= 6)
        assertTrue("부순 블록은 다시 생김($reborn / $smashed)", reborn >= smashed - 6)
    }
}
