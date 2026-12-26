package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

/** 던지기 · 다닐 구역 · 다른 앱이 열려 있을 때 보이기/숨기기 */
class ThrowZoneTest {
    private val room = Room(1000f, 2000f, 100f)
    private val body = 170f
    private val half = body * 0.35f

    private fun brain(have: Set<String>, seed: Int = 1) =
        Brain(Random(seed), { Motions.resolve(it, have, emptyMap()) }, { 1f }, { it == "idle" || it == "walk" })

    private fun run(b: Brain, r: Room, secs: Float, tilt: Boolean = false, check: (Brain) -> Unit = {}) {
        var t = 0f
        while (t < secs) { b.step(1f / 30, r, half, body, 0f, 1f, tilt, 1f); check(b); t += 1f / 30 }
    }

    private fun held(b: Brain, x: Float, y: Float) {
        b.place(x, room.floor, room)
        b.dragTo(x, y, room, half, body)
        assertEquals(Act.DRAG, b.act)
    }

    @Test fun flingFliesUpThenLandsElsewhere() {
        for (tilt in listOf(false, true)) {
            val b = brain(setOf("idle", "walk", "fly", "fall", "land"))
            // 오른쪽 위로 가볍게(옆 끝에 안 닿을 만큼) — 세게 던지면 끝에 튕겨 돌아오니 따로(throwBounces…)
            held(b, 200f, 1500f)
            b.release(room, half, body, 300f, -1500f)
            assertEquals(Act.FALL, b.act)
            assertTrue(b.thrown)
            assertEquals("오르는 동안은 날기", "fly", b.motion())
            var top = 1500f
            var landX = Float.NaN
            run(b, room, 6f, tilt) { top = minOf(top, it.y); if (landX.isNaN() && it.onGround) landX = it.x }
            assertTrue("위로 날아야 함(기울기 $tilt): 가장 높이 $top", top < 1500f - body)
            assertEquals(room.floor, b.y, 0.5f)
            assertTrue("내려앉음", b.onGround)
            assertTrue("던진 쪽으로 가서 내려앉음(기울기 $tilt): x=$landX", landX > 200f + body)
        }
    }

    @Test fun slowReleaseJustDropsWhereLetGo() {
        val b = brain(setOf("idle", "walk", "fall", "land"))
        held(b, 500f, 1500f)
        b.release(room, half, body, 200f, 100f)
        assertFalse(b.thrown)
        run(b, room, 3f)
        assertEquals(500f, b.x, 0.5f)
        assertEquals(room.floor, b.y, 0.5f)
    }

    @Test fun throwBouncesOffSideWallAndFloor() {
        val b = brain(setOf("idle", "walk", "fall", "land"))
        held(b, 500f, 1500f)
        b.release(room, half, body, 3500f, 0f)
        val hi = room.w - half
        var hitWall = false
        var backFromWall = false
        var touched = false
        var hopped = false
        run(b, room, 6f) {
            if (it.act != Act.FALL) return@run
            if (it.x >= hi - 0.5f) hitWall = true else if (hitWall && it.x < hi - body * 0.3f) backFromWall = true
            if (it.y >= room.floor - 0.5f) touched = true else if (touched && it.y < room.floor - 5f) hopped = true
        }
        assertTrue("옆 끝에 닿음", hitWall)
        assertTrue("옆 끝에서 튕겨 돌아옴", backFromWall)
        assertTrue("바닥에서 콩 튐", hopped)
        assertTrue(b.onGround)
        assertTrue("화면 안", b.x in (half - 0.5f)..(hi + 0.5f))
    }

    @Test fun zoneWithLeftEdgeKeepsPetInside() {
        val z = Room(1000f, 2000f, 100f, 600f)
        for (seed in 1..10) {
            val b = brain(setOf("idle", "walk", "turn", "land", "climb", "cling"), seed)
            b.place(800f, z.floor, z)
            run(b, z, 300f) {
                assertTrue("x ${it.x}", it.x >= z.left + half - 0.5f && it.x <= z.w - half + 0.5f)
                assertTrue("y ${it.y}", it.y <= z.floor + 0.5f)
            }
        }
    }

    @Test fun narrowSideZoneClimbsMore() {
        val z = Zones.room(Room(1000f, 2000f, 100f), Zone(Zone.LEFT), body)
        val b = brain(setOf("idle", "walk", "turn", "land", "climb", "cling"), 5)
        b.place(z.left + body * 0.8f, z.floor, z)
        val acts = HashSet<Act>()
        run(b, z, 300f) { acts.add(it.act); assertTrue(it.x <= z.w - half + 0.5f) }
        assertTrue("좁은 구역에서도 벽을 탐: $acts", Act.CLIMB in acts)
    }

    @Test fun releasedBelowTopZoneComesBackToItsFloor() {
        val z = Zones.room(room, Zone(Zone.TOP), body)
        // 구역 아래에서 그냥 놓음 → 구역 바닥으로
        val b = brain(setOf("idle", "walk", "fall", "land"))
        b.place(500f, z.floor, z)
        b.dragTo(500f, 1500f, z, half, body)
        b.release(z, half, body)
        run(b, z, 2f)
        assertEquals(z.floor, b.y, 0.5f)
        // 구역 아래에서 위로 던짐 → 올라와 구역 바닥에 내려앉음
        val c = brain(setOf("idle", "walk", "fall", "land"))
        c.place(500f, z.floor, z)
        c.dragTo(500f, 1500f, z, half, body)
        c.release(z, half, body, 0f, -3000f)
        assertTrue(c.thrown)
        run(c, z, 6f)
        assertEquals(z.floor, c.y, 0.5f)
        assertTrue(c.onGround)
    }

    /** 구역 화면에서 누른 쪽: 두 대각선으로 나눈 네 조각 — 위쪽 설명 상자 바로 밑(세로 32%) 가운데를 눌러도 '위' */
    @Test fun zoneTapPicksNearestSide() {
        assertEquals(Zone.TOP, Zones.sideAt(0.5f, 0.32f))
        assertEquals(Zone.TOP, Zones.sideAt(0.5f, 0.05f))
        assertEquals(Zone.BOTTOM, Zones.sideAt(0.5f, 0.9f))
        assertEquals(Zone.BOTTOM, Zones.sideAt(0.4f, 0.65f))
        assertEquals(Zone.LEFT, Zones.sideAt(0.1f, 0.5f))
        assertEquals(Zone.RIGHT, Zones.sideAt(0.9f, 0.5f))
        // 귀 가까이는 더 가까운 변으로, 화면 밖 값은 끝으로 잘라 봄
        assertEquals(Zone.LEFT, Zones.sideAt(0.05f, 0.2f))
        assertEquals(Zone.TOP, Zones.sideAt(0.3f, 0.1f))
        assertEquals(Zone.BOTTOM, Zones.sideAt(0.5f, 1.4f))
    }

    @Test fun zonePresets() {
        val s = Room(1080f, 2200f, 80f, 0f)
        val b = 200f
        assertEquals(s, Zones.room(s, Zone(Zone.BOTTOM), b))
        Zones.room(s, Zone(Zone.TOP), b).let { assertEquals(330f, it.floor, 0.01f); assertEquals(80f, it.top, 0.01f); assertEquals(1080f, it.w, 0.01f) }
        Zones.room(s, Zone(Zone.LEFT), b).let { assertEquals(0f, it.left, 0.01f); assertEquals(320f, it.w, 0.01f); assertEquals(2200f, it.floor, 0.01f) }
        Zones.room(s, Zone(Zone.RIGHT), b).let { assertEquals(760f, it.left, 0.01f); assertEquals(1080f, it.w, 0.01f) }
        Zones.room(s, Zone(Zone.CUSTOM, 0.25f, 0.5f, 0.75f, 1f), b).let {
            assertEquals(270f, it.left, 0.01f); assertEquals(810f, it.w, 0.01f); assertEquals(1140f, it.top, 0.01f); assertEquals(2200f, it.floor, 0.01f)
        }
        // 너무 작으면 가운데를 두고 늘림, 화면 밖으로는 안 나감
        Zones.room(s, Zone(Zone.CUSTOM, 0.5f, 0.5f, 0.5f, 0.5f), b).let {
            assertEquals(380f, it.left, 0.01f); assertEquals(700f, it.w, 0.01f); assertEquals(990f, it.top, 0.01f); assertEquals(1290f, it.floor, 0.01f)
        }
        Zones.room(s, Zone(Zone.CUSTOM, 0f, 0f, 0.01f, 0.01f), b).let {
            assertEquals(0f, it.left, 0.01f); assertEquals(320f, it.w, 0.01f); assertEquals(80f, it.top, 0.01f); assertEquals(380f, it.floor, 0.01f)
        }
        // 거꾸로 적어도(오른쪽 < 왼쪽) 바로잡음
        Zones.room(s, Zone(Zone.CUSTOM, 0.75f, 1f, 0.25f, 0.5f), b).let { assertEquals(270f, it.left, 0.01f); assertEquals(810f, it.w, 0.01f) }
    }

    @Test fun weakTiltStillWalks() {
        // 폰을 거의 눕혀 들면(|g| 0.15~0.25) 쉬기만 되풀이하던 것
        assertTrue(TiltPhysics.canRoam(0f, 0.18f, tiltOn = true, sensitivity = 1f))
        assertFalse("옆으로 많이 기울면 못 걸음", TiltPhysics.canRoam(0.6f, 0.18f, tiltOn = true, sensitivity = 1f))
        val b = brain(setOf("idle", "walk", "turn", "land"), 2)
        b.place(500f, room.floor, room)
        val acts = HashSet<Act>()
        var t = 0f
        while (t < 120f) { b.step(1f / 30, room, half, body, 0.02f, 0.18f, true, 1f); acts.add(b.act); t += 1f / 30 }
        assertTrue("약하게 기울어도 걸음: $acts", Act.WALK in acts)
    }

    @Test fun appRules() {
        val apps = mapOf("com.game" to "게임", AppRule.HOME to "홈 화면")
        val homes = setOf("com.launcher")
        val hide = AppRule(true, AppRule.HIDE, apps)
        assertTrue(AppRules.hide(hide, "com.game", homes))
        assertTrue("홈 화면도 고를 수 있음", AppRules.hide(hide, "com.launcher", homes))
        assertFalse(AppRules.hide(hide, "com.mail", homes))
        assertFalse("앞 앱을 모르면 숨기지 않음", AppRules.hide(hide, "", homes))
        val only = AppRule(true, AppRule.ONLY, apps)
        assertFalse(AppRules.hide(only, "com.game", homes))
        assertTrue(AppRules.hide(only, "com.mail", homes))
        assertFalse(AppRules.hide(only, "", homes))
        assertFalse("꺼져 있으면 숨기지 않음", AppRules.hide(hide.copy(on = false), "com.game", homes))
        assertFalse("고른 앱이 없으면 숨기지 않음", AppRules.hide(AppRule(true, AppRule.ONLY), "com.mail", homes))
        // 홈 화면에서만(0.2.4): 고른 앱 목록 없이 — 홈 화면이 아니면 숨김, 홈 화면 앱·앞 앱을 모르면 숨기지 않음
        val home = AppRule(true, AppRule.HOME_ONLY)
        assertFalse(AppRules.hide(home, "com.launcher", homes))
        assertTrue(AppRules.hide(home, "com.mail", homes))
        assertFalse(AppRules.hide(home, "", homes))
        assertFalse(AppRules.hide(home, "com.mail", emptySet()))
        assertFalse(home.needsApps())
        assertTrue(hide.needsApps())
    }
}
