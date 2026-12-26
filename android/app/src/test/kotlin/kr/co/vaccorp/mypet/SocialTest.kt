package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

class SocialTest {
    private val room = Room(1600f, 2000f, 100f)
    private val body = 170f
    private val half = body * 0.35f
    private val have = setOf("idle", "walk", "turn", "hello", "ouch", "surprised", "fall", "land", "fly")

    private fun brain(seed: Int) = Brain(Random(seed), { Motions.resolve(it, have, emptyMap()) }, { 1f }, { it == "idle" || it == "walk" })

    /** 땅 위에 세워 두고 쉬기만(제멋대로 걷지 않게) */
    private fun standing(x: Float, seed: Int = 1) = brain(seed).also { it.place(x, room.floor, room); it.hold = Act.IDLE }

    /** a 를 b 쪽으로 던짐(옆으로 빠르게, 거의 바닥 높이) */
    private fun thrownAt(a: Brain, fromX: Float, vx: Float) {
        a.place(fromX, room.floor, room)
        a.grab()
        a.dragTo(fromX, room.floor - body * 0.3f)
        a.release(room, half, body, vx, -body * 1f)
    }

    private fun run(s: Social, list: List<Social.Who>, secs: Float, until: (List<String>) -> Boolean = { false }): List<String> {
        val all = ArrayList<String>()
        var t = 0f
        while (t < secs) {
            for (w in list) w.brain.step(1f / 30, room, w.half, w.body)
            val ev = s.step(1f / 30, list, room)
            all += ev
            if (until(ev)) break
            t += 1f / 30
        }
        return all
    }

    @Test fun thrownPetHurtsTheOneItHits() {
        val b = standing(800f)
        val a = brain(2)
        thrownAt(a, 500f, body * 8f)
        val s = Social()
        val list = listOf(Social.Who("a", a, body, half), Social.Who("b", b, body, half))
        val ev = run(s, list, 2f) { it.isNotEmpty() }
        assertTrue("부딪힘 $ev", ev.contains("hit a>b"))
        assertEquals(Act.REACT, b.act)
        assertEquals("맞은 쪽(왼쪽)을 봄", -1, b.face)
        assertTrue(b.motion() == "surprised" || b.motion() == "ouch")
        assertEquals("맞아도 자리 그대로", 800f, b.x, 0.01f)
    }

    @Test fun hitThreeTimesRunsAway() {
        val b = standing(800f)
        b.hold = null
        assertTrue(b.hurt(1, room, half, body))
        assertTrue(b.hurt(1, room, half, body))
        assertEquals(Act.REACT, b.act)
        assertTrue(b.hurt(1, room, half, body))
        assertTrue("도망 걷기 ${b.act}", b.act == Act.WALK || b.act == Act.TURN)
        var t = 0f
        while (t < 4f && b.act != Act.IDLE) { b.step(1f / 30, room, half, body); t += 1f / 30 }
        assertTrue("밀린 쪽(오른쪽)으로 펫 2개 넘게 ${b.x}", b.x > 800f + body * 2f)
        assertTrue("빨리 — 돌아서기 포함 4초 안에 닿음(보통 걸음이면 5초 넘음) ${b.act} ${t}", b.act == Act.IDLE)
    }

    @Test fun cornerRunsTheOtherWay() {
        val b = standing(room.w - half)
        b.hold = null
        repeat(3) { b.hurt(1, room, half, body) }
        var t = 0f
        while (t < 4f && b.act != Act.IDLE) { b.step(1f / 30, room, half, body); t += 1f / 30 }
        assertTrue("오른쪽 벽에 몰림 → 왼쪽으로 ${b.x}", b.x < room.w - half - body * 2f)
    }

    @Test fun hitsSpreadOutDontCount() {
        val b = standing(800f)
        b.hurt(1, room, half, body)
        repeat((Brain.HURT_GAP * 30).toInt() + 10) { b.step(1f / 30, room, half, body) }
        b.hurt(1, room, half, body)
        repeat(60) { b.step(1f / 30, room, half, body) }
        b.hurt(1, room, half, body)
        assertEquals("5초 넘어 맞은 건 따로 — 아직 도망 안 감", Act.REACT, b.act)
    }

    @Test fun walkingIntoAnotherGreetsOnceInAWhile() {
        val b = standing(1000f)
        val a = brain(3)
        a.place(600f, room.floor, room)
        a.hold = Act.WALK // 양 끝을 오감 → 오른쪽 끝으로 가다 b 를 만남
        val s = Social(greetGap = 600f)
        val list = listOf(Social.Who("a", a, body, half), Social.Who("b", b, body, half))
        val ev = run(s, list, 20f)
        val greets = ev.filter { it.startsWith("greet") }
        assertEquals("오가며 여러 번 지나가도 한 번 $ev", 1, greets.size)
        val ev2 = run(Social(greetGap = 1f), list, 90f)
        assertTrue("간격이 짧으면 또 인사 $ev2", ev2.count { it.startsWith("greet") } >= 2)
    }

    @Test fun fleeingKeepsRunningAndDoesNotGreet() {
        val b = standing(600f)
        b.hold = null
        repeat(3) { b.hurt(1, room, half, body) }
        repeat(30) { b.step(1f / 30, room, half, body) } // 돌아서기 끝 → 빨리 걷는 중
        assertTrue(b.fleeing)
        assertTrue(b.hurt(1, room, half, body))
        assertTrue("또 맞아도 달아남 ${b.act}", b.fleeing)
        val c = standing(b.x + body * 0.5f)
        val ev = Social().step(1f / 30, listOf(Social.Who("b", b, body, half), Social.Who("c", c, body, half)), room)
        assertTrue("도망가는 펫은 인사 안 함 $ev", ev.none { it.startsWith("greet") })
    }

    @Test fun staysPutWhileTalking() {
        val b = standing(800f) // hold = IDLE(말풍선을 보이는 동안과 같음)
        repeat(4) { b.hurt(1, room, half, body) }
        assertEquals(Act.REACT, b.act)
        assertEquals(800f, b.x, 0.01f)
    }

    @Test fun onePetDoesNothing() {
        val a = standing(500f)
        assertTrue(Social().step(0.1f, listOf(Social.Who("a", a, body, half)), room).isEmpty())
    }

    @Test fun notHurtInTheAir() {
        val b = brain(4)
        b.place(800f, room.floor - body * 2, room) // 떨어지는 중
        assertEquals(false, b.hurt(1, room, half, body))
    }
}
