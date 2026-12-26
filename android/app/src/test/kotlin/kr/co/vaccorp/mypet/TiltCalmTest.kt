package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/**
 * 센서 잡음을 섞어 몇십 초 넣어도
 * 가만히 있어야 할 펫의 자리·몸 각도가 그대로인지. 센서는 두 걸음에 한 번(약 16Hz, SENSOR_DELAY_UI), 그리기는 30Hz.
 * 예전 코드(0.2.3)에서는 같은 장면에서 30° 손떨림에 미끄러짐, 책상 위 기운 폰에서 천장으로, 벽에 붙은 몸 각도가 잡음을 따라감.
 */
class TiltCalmTest {
    private val room = Room(1000f, 2000f, 100f)
    private val body = 170f
    private val half = body * 0.35f

    private fun brain(seed: Int = 1) =
        Brain(Random(seed), { Motions.resolve(it, setOf("idle", "walk", "fall", "land", "climb", "cling"), emptyMap()) }, { 1f }, { it == "idle" || it == "walk" })
            .also { it.hold = Act.IDLE } // 스스로 걷지 않게(걷기는 떨림이 아님)

    /** 화면 중력(g 단위): 곧은 아래에서 deg 도(+ = 왼쪽으로 기움 — gravityDeg 와 같은 뜻), 세기 m */
    private fun g(deg: Double, m: Double) = Pair((-sin(Math.toRadians(deg)) * m).toFloat(), (cos(Math.toRadians(deg)) * m).toFloat())

    private class Trace { val xs = ArrayList<Float>(); val ys = ArrayList<Float>(); val degs = ArrayList<Float>(); val acts = HashSet<Act>() }

    /** filtered = 새 거르기(TiltInput)를 거침 · false 면 예전처럼 센서 값을 그대로 */
    private fun run(b: Brain, secs: Int, filtered: Boolean, sense: Float = 1f, raw: (Int) -> Pair<Float, Float>): Trace {
        val inp = TiltInput()
        var gx = 0f; var gy = 1f
        val tr = Trace()
        for (i in 0 until secs * 30) {
            if (i % 2 == 0) {
                val (x, y) = raw(i)
                if (filtered) { inp.update(x, y, 1f / 15f, sense); gx = inp.gx; gy = inp.gy } else { gx = x; gy = y }
            }
            b.step(1f / 30f, room, half, body, gx, gy, tiltOn = true, sensitivity = sense)
            tr.acts.add(b.act)
            if (i >= 90) { tr.xs.add(b.x); tr.ys.add(b.y); tr.degs.add(b.tiltDeg) } // 자리·각도는 처음 3초(거르기가 자리 잡는 동안) 뒤부터
        }
        return tr
    }

    private fun spread(v: List<Float>) = v.max() - v.min()

    @Test fun phoneOnSlightlyTiltedDeskStaysPut() {
        // 책상 위 10~15° 기운 폰, 기운 쪽은 위(화면 위쪽이 낮음) + 잡음 ±0.04: 예전엔 9° 문턱을 넘어 펫이 천장으로 날아감
        val rnd = Random(7)
        val raw = { _: Int -> g(180.0 + rnd.nextDouble(-20.0, 20.0), 0.21 + rnd.nextDouble(-0.04, 0.04)) }
        val raw0 = brain(); raw0.place(500f, room.floor, room)
        assertTrue("거르기 없이 센서 값을 그대로 넣으면 펫이 바닥을 떠남", Act.FALL in run(raw0, 20, filtered = false, raw = raw).acts)

        val b = brain(); b.place(500f, room.floor, room)
        val t = run(b, 30, filtered = true, raw = raw)
        assertFalse(Act.FALL in t.acts)
        assertEquals(0f, spread(t.xs), 0f)
        assertEquals(0f, spread(t.ys), 0f)
        assertEquals(0f, spread(t.degs), 0f)
        assertEquals(room.floor, b.y, 0.01f)
    }

    @Test fun nearlyFlatPhoneWithNoiseInEveryDirectionDoesNotShake() {
        // 가만히 둔 폰(세기 0.13~0.19, 방향은 사방으로 흔들림): 0.2.3 은 30초에 70번 떨어졌다 내려앉으며 가로 42px·세로 9px 떨렸음
        val rnd = Random(5)
        val raw = { _: Int -> g(rnd.nextDouble(-180.0, 180.0), 0.16 + rnd.nextDouble(-0.03, 0.03)) }
        val b = brain(); b.place(500f, room.floor, room)
        val t = run(b, 30, filtered = true, raw = raw)
        assertFalse(Act.FALL in t.acts)
        assertEquals(0f, spread(t.xs), 0f)
        assertEquals(0f, spread(t.ys), 0f)
        assertEquals(0f, spread(t.degs), 0f)
    }

    @Test fun handHeldTremorDoesNotSlideOrShake() {
        // 손에 든 폰(세기 0.8)을 30° 기울임 + 떨림 ±4°: 예전엔 미끄러짐, 이제는 제자리(확실히 기울여야 움직임)
        val rnd = Random(11)
        val raw = { _: Int -> g(-30.0 + rnd.nextDouble(-4.0, 4.0), 0.8 + rnd.nextDouble(-0.03, 0.03)) }
        val b = brain(); b.place(500f, room.floor, room)
        val t = run(b, 30, filtered = true, raw = raw)
        assertFalse(Act.FALL in t.acts)
        assertEquals(0f, spread(t.xs), 0f)
        assertEquals(0f, spread(t.ys), 0f)
        assertEquals(0f, spread(t.degs), 0f)
    }

    @Test fun petRestingOnSideWallKeepsStillUnderNoise() {
        // 옆으로 눕힌 폰(오른쪽이 아래) + 잡음 ±5°: 오른쪽 끝에 붙어 쉬는 펫의 몸 각도가 잡음을 따라 까딱이지 않음
        val rnd = Random(3)
        val raw = { _: Int -> g(-88.0 + rnd.nextDouble(-5.0, 5.0), 0.95 + rnd.nextDouble(-0.03, 0.03)) }
        val b = brain(); b.place(500f, room.floor, room)
        val t = run(b, 30, filtered = true, raw = raw)
        assertEquals(1, b.tiltEdge)
        assertEquals(room.w - half, b.x, 0.5f)
        val last = t.degs.takeLast(600)
        assertEquals(0f, spread(last), 0f)
        assertEquals(0f, spread(t.xs.takeLast(600)), 0f)
        assertEquals(0f, spread(t.ys.takeLast(600)), 0f)
    }

    @Test fun heldTiltedWithTremorSlidesOnceThenRestsStill() {
        // 손에 들고 확실히 기울인 채(70°) 손떨림 ±5°·세기 흔들림 — 한 번 미끄러져 끝에 닿은 뒤에는
        // 자리·몸 각도가 한 픽셀·한 도도 흔들리지 않음(마지막 10초)
        val rnd = Random(21)
        val raw = { _: Int -> g(-70.0 + rnd.nextDouble(-5.0, 5.0), 0.9 + rnd.nextDouble(-0.04, 0.04)) }
        val b = brain(); b.place(500f, room.floor, room)
        val t = run(b, 25, filtered = true, raw = raw)
        assertEquals(room.w - half, b.x, 1f)
        assertEquals(0f, spread(t.xs.takeLast(300)), 0f)
        assertEquals(0f, spread(t.ys.takeLast(300)), 0f)
        assertEquals(0f, spread(t.degs.takeLast(300)), 0f)
    }

    @Test fun clearTiltStillSlidesAndUpsideDownStillFalls() {
        // 확실히 기울이면(70°) 미끄러져 오른쪽 끝으로
        val b = brain(); b.place(500f, room.floor, room)
        val t = run(b, 10, filtered = true) { g(-70.0, 0.95) }
        assertTrue(Act.FALL in t.acts)
        assertEquals(room.w - half, b.x, 1f)
        // 거꾸로 들면 위 끝으로
        val u = brain(); u.place(500f, room.floor, room)
        run(u, 10, filtered = true) { g(180.0, 0.95) }
        assertEquals(2, u.tiltEdge)
    }

    @Test fun flatGateHasHysteresisAndDeadZone() {
        val inp = TiltInput()
        fun feed(deg: Double, m: Double, n: Int = 60) { repeat(n) { val (x, y) = g(deg, m); inp.update(x, y, 1f / 15f, 1f) } }
        feed(180.0, 0.40); assertTrue("0.40 은 평평(곧은 아래)", inp.flat); assertEquals(1f, inp.gy, 0f)
        feed(180.0, 0.50); assertFalse("0.50 은 기울임", inp.flat); assertTrue(inp.gy < 0f)
        feed(180.0, 0.40); assertFalse("한 번 기울면 0.35 밑까지는 기울임(오가며 떨지 않게)", inp.flat)
        feed(180.0, 0.30); assertTrue(inp.flat)
        // 데드존: 곧은 아래에서 20° 는 곧은 아래, 40° 는 넘은 15° 만큼만(늘여 이음 → 약 17.4°)
        feed(-20.0, 0.9); assertEquals(0f, inp.gx, 0.001f)
        feed(-40.0, 0.9); assertEquals(-17.4f, TiltMath.gravityDeg(inp.gx, inp.gy), 0.6f)
        // 민감도 200% 면 데드존이 좁아(12.5°) 20° 에도 조금 기욺
        val s = TiltInput()
        repeat(60) { val (x, y) = g(-20.0, 0.9); s.update(x, y, 1f / 15f, 2f) }
        assertTrue(s.gx > 0.05f)
    }
}
