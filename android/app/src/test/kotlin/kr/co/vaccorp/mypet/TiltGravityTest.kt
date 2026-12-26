package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

class TiltGravityTest {
    private val room = Room(1000f, 2000f, 100f)
    private val foldInner = Room(1812f, 2100f, 96f)
    private val body = 170f
    private val half = body * 0.35f

    private fun brain(have: Set<String> = setOf("idle", "walk", "fall", "land", "climb", "cling"), seed: Int = 1) =
        Brain(Random(seed), { Motions.resolve(it, have, emptyMap()) }, { 1f }, { it == "idle" || it == "walk" })

    @Test fun mapsUprightGravityAcrossAllDisplayRotations() {
        val g = TiltMath.G
        // ROTATION_0: 폰 자연 세로 직립 → 센서 (0, +g, 0) → 화면 (0, +1)
        val r0 = TiltMath.toGravityG(0f, g, 0f, 0)
        assertEquals(0f, r0.x, 0.01f)
        assertEquals(1f, r0.y, 0.01f)

        // ROTATION_90: 반시계 90° 회전 상태 직립 → 왼쪽 모서리(-x)가 아래 → 센서 (+g, 0, 0) → 화면 (0, +1)
        val r90 = TiltMath.toGravityG(g, 0f, 0f, 1)
        assertEquals(0f, r90.x, 0.01f)
        assertEquals(1f, r90.y, 0.01f)

        // ROTATION_180: 거꾸로 직립 → 센서 (0, -g, 0) → 화면 (0, +1)
        val r180 = TiltMath.toGravityG(0f, -g, 0f, 2)
        assertEquals(0f, r180.x, 0.01f)
        assertEquals(1f, r180.y, 0.01f)

        // ROTATION_270: 시계 90° 회전 상태 직립 → 오른쪽 모서리(+x)가 아래 → 센서 (-g, 0, 0) → 화면 (0, +1)
        val r270 = TiltMath.toGravityG(-g, 0f, 0f, 3)
        assertEquals(0f, r270.x, 0.01f)
        assertEquals(1f, r270.y, 0.01f)
    }

    @Test fun mapsSideTiltsAndUpsideDownCorrectly() {
        val g = TiltMath.G
        // ROTATION_0에서 오른쪽으로 90° 기울임(화면 오른쪽이 아래) → 센서 (-g, 0, 0) → 화면 (+1, 0)
        val right0 = TiltMath.toGravityG(-g, 0f, 0f, 0)
        assertEquals(1f, right0.x, 0.01f)
        assertEquals(0f, right0.y, 0.01f)

        // ROTATION_0에서 왼쪽으로 90° 기울임(화면 왼쪽이 아래) → 센서 (+g, 0, 0) → 화면 (-1, 0)
        val left0 = TiltMath.toGravityG(g, 0f, 0f, 0)
        assertEquals(-1f, left0.x, 0.01f)
        assertEquals(0f, left0.y, 0.01f)

        // ROTATION_0에서 180° 뒤집음(화면 위쪽이 아래) → 센서 (0, -g, 0) → 화면 (0, -1)
        val up0 = TiltMath.toGravityG(0f, -g, 0f, 0)
        assertEquals(0f, up0.x, 0.01f)
        assertEquals(-1f, up0.y, 0.01f)

        // ROTATION_90에서 화면 오른쪽(기기 -y 쪽)으로 기울임 → 센서 (0, +g, 0) → 화면 (+1, 0)
        val right90 = TiltMath.toGravityG(0f, g, 0f, 1)
        assertEquals(1f, right90.x, 0.01f)
        assertEquals(0f, right90.y, 0.01f)

        // ROTATION_270에서 화면 오른쪽(기기 +y 쪽)으로 기울임 → 센서 (0, -g, 0) → 화면 (+1, 0)
        val right270 = TiltMath.toGravityG(0f, -g, 0f, 3)
        assertEquals(1f, right270.x, 0.01f)
        assertEquals(0f, right270.y, 0.01f)
    }

    @Test fun flatTableAndZeroSensorAndSpikeClamping() {
        val g = TiltMath.G
        // 책상 위에 평평히 놓음: 화면 평면 중력은 (0, 0)
        val flat = TiltMath.toGravityG(0f, 0f, g, 0)
        assertEquals(0f, flat.x, 0.01f)
        assertEquals(0f, flat.y, 0.01f)
        assertFalse(TiltPhysics.isTilted(flat.x, flat.y, tiltOn = true))
        assertEquals(1f, TiltPhysics.effGy(flat.x, flat.y, tiltOn = true), 0.01f)

        // 미초기화/영점 센서 → 안전한 직립 중력 (0, +1)
        val zero = TiltMath.toGravityG(0f, 0f, 0f, 0)
        assertEquals(0f, zero.x, 0.01f)
        assertEquals(1f, zero.y, 0.01f)

        // 가속도 충격(>1g)도 단위 벡터 안쪽으로 눌림
        val spike = TiltMath.toGravityG(-25f, 0f, 0f, 0)
        assertEquals(1f, spike.x, 0.01f)
    }

    @Test fun lowPassFilterInitializesAndSmooths() {
        val lp = TiltMath.LowPassFilter(0.8f)
        lp.update(0f, 9.81f, 0f)
        assertEquals(9.81f, lp.y, 0.01f)
        // 갑작스런 흔들림 스파이크가 바로 튀지 않고 부드럽게 따라감
        lp.update(10f, 9.81f, 0f)
        assertEquals(2f, lp.x, 0.01f)
    }

    @Test fun smallTiltKeepsPetOnFloorAndLargeTiltSlidesToRightEdge() {
        val b = brain()
        b.place(500f, room.floor, room)
        // 살짝 10도 정도 기울임(sin10 ≈ 0.17, cos10 ≈ 0.98): 바닥에 그대로
        repeat(60) { b.step(1f / 30f, room, half, body, gxIn = 0.17f, gyIn = 0.98f, tiltOn = true, sensitivity = 1f) }
        assertTrue(b.onGround)
        assertEquals(room.floor, b.y, 1f)
        assertEquals(0f, b.tiltDeg, 0.1f)

        // 오른쪽으로 90° 기울임 → 떨어지고 미끄러져 오른쪽 끝에 닿아 쉼
        val acts = HashSet<Act>()
        repeat(150) {
            b.step(1f / 30f, room, half, body, gxIn = 1f, gyIn = 0f, tiltOn = true, sensitivity = 1f)
            acts.add(b.act)
        }
        assertTrue(Act.FALL in acts)
        assertEquals(room.w - half, b.x, 1f)
        assertEquals(1, b.tiltEdge)
        assertTrue(b.onGround)
        assertEquals(-90f, b.tiltDeg, 2f)

        // 다시 세로 직립으로 돌리면 바닥으로 떨어져 착지함
        repeat(150) { b.step(1f / 30f, room, half, body, gxIn = 0f, gyIn = 1f, tiltOn = true, sensitivity = 1f) }
        assertEquals(room.floor, b.y, 1f)
        assertEquals(0, b.tiltEdge)
        assertTrue(b.onGround)
        assertEquals(0f, b.tiltDeg, 2f)
    }

    @Test fun upsideDownFallsToTopEdgeAndReturnsWhenDisabled() {
        val b = brain()
        b.place(500f, foldInner.floor, foldInner)
        // 폴드 펼친 화면에서 거꾸로 뒤집음 → 위쪽 가장자리(room.top + body)로 떨어져 안착
        repeat(180) { b.step(1f / 30f, foldInner, half, body, gxIn = 0f, gyIn = -1f, tiltOn = true, sensitivity = 1f) }
        assertEquals(foldInner.top + body, b.y, 1f)
        assertEquals(2, b.tiltEdge)
        assertEquals(180f, kotlin.math.abs(b.tiltDeg), 2f)

        // 설정에서 기울기 끄면 바닥으로 돌아옴
        repeat(180) { b.step(1f / 30f, foldInner, half, body, gxIn = 0f, gyIn = -1f, tiltOn = false, sensitivity = 1f) }
        assertEquals(foldInner.floor, b.y, 1f)
        assertEquals(0, b.tiltEdge)
        assertEquals(0f, b.tiltDeg, 1f)
    }

    @Test fun bouncingOffEdgeHappensBeforeSettling() {
        val b = brain()
        b.place(100f, room.floor, room)
        // 오른쪽으로 강하게 기울여 떨어뜨리는 동안 최고 속도에 도달한 뒤 벽에 부딪혀 살짝 튕김
        var hitRight = false
        var bounced = false
        var prevX = b.x
        repeat(120) {
            b.step(1f / 30f, room, half, body, gxIn = 1f, gyIn = 0f, tiltOn = true, sensitivity = 1.5f)
            if (b.x >= room.w - half - 1f) hitRight = true
            else if (hitRight && b.x < prevX - 1f) bounced = true
            prevX = b.x
        }
        assertTrue("오른쪽 끝에 닿은 뒤 살짝 튕겨 나와야 함", hitRight && bounced)
        assertEquals(room.w - half, b.x, 1f)
    }

    @Test fun sensitivityChangesSlideThreshold() {
        // 둔함(0.5x)에서는 ~20° 기울기로 안 미끄러지고, 민감(2.0x)에서는 같은 기울기에서 미끄러짐
        val gx = 0.35f
        val gy = 0.93f
        assertTrue(TiltPhysics.canRoam(gx, gy, tiltOn = true, sensitivity = 0.5f))
        assertFalse(TiltPhysics.canRoam(gx, gy, tiltOn = true, sensitivity = 2.0f))
    }

    @Test fun climbingPetDetachesWhenTiltedUpsideDown() {
        val b = brain()
        b.place(500f, room.floor, room)
        b.dragTo(room.w - half, 800f, room, half, body)
        b.release(room, half, body)
        assertEquals(Act.CLING, b.act)
        b.step(1f / 30f, room, half, body, gxIn = 0f, gyIn = -1f, tiltOn = true, sensitivity = 1f)
        assertEquals(Act.FALL, b.act)
    }
}
