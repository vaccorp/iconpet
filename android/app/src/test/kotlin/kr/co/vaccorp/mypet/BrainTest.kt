package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

class BrainTest {
    private val room = Room(1000f, 2000f, 100f)
    private val body = 170f
    private val half = body * 0.35f

    private fun brain(have: Set<String>, seed: Int = 1, use: Map<String, String> = emptyMap()) =
        Brain(Random(seed), { Motions.resolve(it, have, use) }, { 1f }, { it == "idle" || it == "walk" })

    private fun run(b: Brain, secs: Float, check: (Brain) -> Unit = {}) {
        var t = 0f
        while (t < secs) { b.step(1f / 16, room, half, body); check(b); t += 1f / 16 }
    }

    @Test fun staysOnScreenAndOnTheFloor() {
        for (seed in 1..20) {
            val b = brain(setOf("idle", "walk", "sleep", "turn", "land"), seed)
            b.place(500f, room.floor, room)
            run(b, 600f) {
                assertTrue("x ${it.x}", it.x >= half - 0.01f && it.x <= room.w - half + 0.01f)
                if (it.onGround) assertEquals(room.floor, it.y, 0.01f)
                assertTrue("벽 그림이 없으면 벽에 안 감", it.act != Act.CLIMB && it.act != Act.CLING)
            }
        }
    }

    // 스스로 날기: 날기 그림이 있으면 몇 분에 한 번 떠올라 다닐 자리 네모 안에서만 날다 바닥에 내려앉음
    @Test fun soarsSometimesInsideTheRoom() {
        val b = brain(setOf("idle", "walk", "fly", "land"), 5)
        b.place(300f, room.floor, room)
        var soared = 0
        var high = room.floor
        var was = Act.IDLE
        run(b, 1500f) {
            if (it.act == Act.SOAR) {
                if (was != Act.SOAR) soared++
                assertEquals("fly", it.motion())
                assertTrue("x ${it.x}", it.x >= half - 0.01f && it.x <= room.w - half + 0.01f)
                assertTrue("y ${it.y}", it.y >= room.top + body - 0.01f && it.y <= room.floor + 0.01f)
                high = minOf(high, it.y)
            }
            if (was == Act.SOAR && it.act != Act.SOAR) assertEquals("내려앉음", room.floor, it.y, 0.01f)
            was = it.act
        }
        assertTrue("25분에 몇 번은 남($soared)", soared in 3..10)
        assertTrue("위로 떠오름($high)", high < room.floor - body)
    }

    @Test fun noFlyArtNoSoar() {
        val b = brain(setOf("idle", "walk", "land"), 5)
        b.place(300f, room.floor, room)
        run(b, 1500f) { assertTrue(it.act != Act.SOAR) }
    }

    @Test fun walksSometimes() {
        val b = brain(setOf("idle", "walk"), 3)
        b.place(500f, room.floor, room)
        val acts = HashSet<Act>()
        run(b, 300f) { acts.add(it.act) }
        assertTrue(Act.WALK in acts)
    }

    @Test fun climbsOnlyWithWallArtAndThenFallsBackToFloor() {
        val b = brain(setOf("idle", "walk", "climb", "cling"), 7)
        b.place(500f, room.floor, room)
        val acts = HashSet<Act>()
        run(b, 900f) {
            acts.add(it.act)
            if (it.act == Act.CLING) assertTrue(it.wall != 0 && it.y < room.floor && it.y >= room.top)
        }
        assertTrue("벽 타기·매달리기·떨어짐이 나와야 함: $acts", acts.containsAll(listOf(Act.CLIMB, Act.CLING, Act.FALL)))
    }

    @Test fun useMapCountsAsWallArt() {
        val b = brain(setOf("idle", "walk", "cheer"), use = mapOf("climb" to "walk", "cling" to "cheer"))
        assertTrue(b.canClimb)
        assertTrue(!brain(setOf("idle", "walk")).canClimb)
    }

    @Test fun dropFallsAndLands() {
        val b = brain(setOf("idle", "walk", "land"))
        b.place(500f, room.floor, room)
        b.dragTo(500f, 600f)
        assertEquals(Act.DRAG, b.act)
        b.release(room, half, body)
        assertEquals(Act.FALL, b.act)
        run(b, 3f)
        assertEquals(room.floor, b.y, 0.01f)
        assertTrue(b.onGround)
    }

    @Test fun dragShowsFlyThenFallThenLand() {
        // 끄는 동안은 날기, 놓으면 떨어짐 → 착지 → 쉬기
        val b = brain(setOf("idle", "walk", "fly", "fall", "land"))
        b.place(500f, room.floor, room)
        b.dragTo(500f, 900f, room, half, body)
        assertEquals(Act.DRAG, b.act)
        assertEquals("fly", b.motion())
        b.dragTo(520f, 700f, room, half, body)
        assertEquals("fly", b.motion())
        b.release(room, half, body)
        assertEquals("fall", b.motion())
        val seen = ArrayList<String>()
        run(b, 4f) { if (seen.lastOrNull() != it.motion()) seen.add(it.motion()) }
        assertEquals(listOf("fall", "land", "idle"), seen.take(3))
        assertTrue(b.onGround)
    }

    @Test fun dragNearWallShowsClingAndLetGoClings() {
        val b = brain(setOf("idle", "walk", "climb", "cling", "fly"))
        b.place(500f, room.floor, room)
        b.dragTo(room.w - half, 800f, room, half, body)
        assertEquals("cling", b.motion())
        assertEquals(1, b.wall)
        b.dragTo(500f, 800f, room, half, body)
        assertEquals("fly", b.motion())
        assertEquals(0, b.wall)
        b.dragTo(half, 800f, room, half, body)
        assertEquals(-1, b.wall)
        b.release(room, half, body)
        assertEquals(Act.CLING, b.act)
        assertEquals(-1, b.wall)
    }

    @Test fun dragWithoutWallArtNeverClings() {
        val b = brain(setOf("idle", "walk"))
        b.place(500f, room.floor, room)
        b.dragTo(room.w - half, 800f, room, half, body)
        assertEquals("fly", b.motion())
        assertEquals(0, b.wall)
    }

    @Test fun dropNearWallClingsWhenItCan() {
        val b = brain(setOf("idle", "walk", "climb", "cling"))
        b.place(500f, room.floor, room)
        b.dragTo(room.w - half, 800f)
        b.release(room, half, body)
        assertEquals(Act.CLING, b.act)
        assertEquals(1, b.wall)
    }

    @Test fun tapReactsOnGroundAndDropsFromWall() {
        val b = brain(setOf("idle", "walk", "hello", "climb", "cling"))
        b.place(500f, room.floor, room)
        b.tap("hello")
        assertEquals(Act.REACT, b.act)
        assertEquals("hello", b.motion())
        b.dragTo(room.w - half, 800f); b.release(room, half, body)
        b.tap("hello")
        assertEquals(Act.FALL, b.act)
    }

    @Test fun holdWalkNeverRests() {
        val b = brain(setOf("idle", "walk"))
        b.place(500f, room.floor, room)
        b.hold = Act.WALK
        run(b, 10f)
        val acts = HashSet<Act>()
        run(b, 60f) { acts.add(it.act) }
        assertEquals(setOf(Act.WALK), acts)
    }

    @Test fun floorMovesOnRotation() {
        val b = brain(setOf("idle", "walk"))
        b.place(500f, room.floor, room)
        b.hold = Act.IDLE
        val wide = Room(2000f, 3000f, 100f)
        b.step(0.05f, wide, half, body)
        assertEquals(Act.FALL, b.act)
        repeat(100) { b.step(0.05f, wide, half, body) }
        assertEquals(wide.floor, b.y, 0.01f)
    }

    // ---- 크기를 바꿔 새 두뇌로 갈아탐

    @Test fun takeOverKeepsStandingSpot() {
        val old = brain(setOf("idle", "walk"))
        old.place(321f, room.floor, room)
        val b = brain(setOf("idle", "walk"), 2)
        b.takeOver(old, room, body * 1.3f)
        assertEquals(321f, b.x, 0.01f)
        assertEquals(room.floor, b.y, 0.01f)
        assertEquals(Act.IDLE, b.act)
        assertEquals(old.face, b.face)
    }

    @Test fun takeOverKeepsWallAndHeight() {
        val have = setOf("idle", "walk", "climb", "cling")
        val old = brain(have)
        old.place(500f, room.floor, room)
        old.dragTo(half, 900f, room, half, body)
        old.release(room, half, body)
        assertEquals(Act.CLING, old.act)
        val b = brain(have, 3)
        b.takeOver(old, room, body * 1.2f)
        assertEquals("예전엔 바닥으로 내려왔음", Act.CLING, b.act)
        assertEquals(-1, b.wall)
        assertEquals(900f, b.y, 0.01f)
        // 한 걸음 뒤에도 그 벽에(새 몸 반 너비로 벽에 붙음)
        b.step(1f / 16, room, half * 1.2f, body * 1.2f)
        assertEquals(Act.CLING, b.act)
        assertEquals(900f, b.y, 0.01f)
    }

    @Test fun takeOverKeepsFalling() {
        val old = brain(setOf("idle", "walk"))
        old.place(400f, 700f, room)
        assertEquals(Act.FALL, old.act)
        val b = brain(setOf("idle", "walk"), 4)
        b.takeOver(old, room, body)
        assertEquals(Act.FALL, b.act)
        assertEquals(700f, b.y, 0.01f)
        assertEquals(400f, b.x, 0.01f)
    }
}
