package kr.co.vaccorp.mypet

import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.Handler
import android.os.SystemClock
import android.view.Surface
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.sign
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * 기울기 센서 → 화면 좌표계 중력 벡터 변환 및 기울기 물리(순수 Kotlin, 단위 시험용).
 * - 화면 좌표: +x 오른쪽, +y 아래(바닥 쪽)
 * - 안드로이드 가속도/중력 센서: 기기 자연 방향 기준 정지 시 -g (위쪽이 +y, 화면 앞쪽이 +z)
 */
object TiltMath {
    const val G = 9.80665f
    /** 이 값(g)보다 작으면 바닥에 평평히 놓인 상태로 보고 기본 아래 중력(0, 1)을 씀 */
    const val FLAT_THRESH = 0.15f
    const val BOUNCE = 0.28f

    data class Vec2(val x: Float, val y: Float)

    /** 기기 센서 (ax, ay)를 화면 회전에 맞춰 화면 방향 중력 (gx, gy)로 바꿈 */
    fun mapToScreen(ax: Float, ay: Float, rotation: Int): Vec2 = when (rotation) {
        1 -> Vec2(ay, ax)     // Surface.ROTATION_90
        2 -> Vec2(ax, -ay)    // Surface.ROTATION_180
        3 -> Vec2(-ay, -ax)   // Surface.ROTATION_270
        else -> Vec2(-ax, ay) // Surface.ROTATION_0
    }

    /** 센서 값(m/s²)을 화면 좌표의 무차원 중력(g 단위, 세로 직립 시 (0, +1))으로 변환 */
    fun toGravityG(ax: Float, ay: Float, az: Float, rotation: Int): Vec2 {
        val mag = sqrt(ax * ax + ay * ay + az * az)
        if (!mag.isFinite() || mag < 1f) return Vec2(0f, 1f)
        val denom = max(G, mag)
        val s = mapToScreen(ax, ay, rotation)
        return Vec2(s.x / denom, s.y / denom)
    }

    /** 화면 중력 벡터가 향하는 각도(도, 0 = 아래, -90 = 오른쪽, +90 = 왼쪽, ±180 = 위) */
    fun gravityDeg(gx: Float, gy: Float): Float {
        if (hypot(gx, gy) <= 0.2f) return 0f
        return Math.toDegrees(atan2((-gx).toDouble(), gy.toDouble())).toFloat()
    }

    fun wrapDeg(deg: Float): Float {
        var d = deg % 360f
        if (d > 180f) d -= 360f
        if (d <= -180f) d += 360f
        return d
    }

    fun approachDeg(cur: Float, target: Float, maxDelta: Float): Float {
        val diff = wrapDeg(target - cur)
        return if (abs(diff) <= maxDelta) wrapDeg(target) else wrapDeg(cur + diff.sign * maxDelta)
    }

    /** TYPE_ACCELEROMETER 대체 시 흔들림을 걸러 내는 저역 통과 필터 */
    class LowPassFilter(private val alpha: Float = 0.8f) {
        private var has = false
        var x = 0f
            private set
        var y = 0f
            private set
        var z = 0f
            private set

        fun reset() {
            has = false
            x = 0f
            y = 0f
            z = 0f
        }

        fun update(ax: Float, ay: Float, az: Float) {
            if (!has) {
                x = ax; y = ay; z = az; has = true
            } else {
                x = alpha * x + (1f - alpha) * ax
                y = alpha * y + (1f - alpha) * ay
                z = alpha * z + (1f - alpha) * az
            }
        }
    }
}

/**
 * 센서 → 펫에 넘길 중력. 펫 물리 앞에서 한 번 거름:
 * 1) 저역 통과(시간 상수 0.3초) — 손 떨림·센서 잡음
 * 2) 평평함 이력: 화면 안 중력 세기가 TILT_ON(약 27°) 넘어야 기울임, TILT_OFF(약 20°) 밑이면 평평(곧은 아래).
 *    예전엔 0.15(약 9°) 하나로 갈라, 책상 위 살짝 기운 폰에서 펫이 천장으로 날아가거나 두 상태를 오가며 떨렸음
 * 3) 각도 데드존: 곧은 아래에서 dead(25°/민감도) 안쪽이면 곧은 아래, 넘으면 넘은 만큼만(끊기지 않게 늘여 이음)
 * 4) 내보내는 값은 STEP 넘게 바뀔 때만 — 쉬는 펫이 잡음을 따라 몸을 돌리거나 창이 1점씩 흔들리지 않게
 * 순수 Kotlin(단위 시험). 화면 좌표: +x 오른쪽, +y 아래.
 */
class TiltInput {
    var gx = 0f
        private set
    var gy = 1f
        private set
    var flat = true
        private set
    private var fx = 0f
    private var fy = 1f
    private var has = false

    fun reset() {
        has = false; flat = true; gx = 0f; gy = 1f; fx = 0f; fy = 1f
    }

    /** 센서 한 번(rx, ry: 화면 중력 g 단위 · dt: 지난 값과 사이 초) → 내보내는 값이 바뀌었으면 true */
    fun update(rx: Float, ry: Float, dt: Float, sensitivity: Float): Boolean {
        if (!rx.isFinite() || !ry.isFinite()) return false
        if (!has) { fx = rx; fy = ry; has = true } else {
            val a = (dt.coerceIn(0f, 0.5f) / (TAU + dt.coerceIn(0f, 0.5f))).coerceIn(0f, 1f)
            fx += a * (rx - fx)
            fy += a * (ry - fy)
        }
        val m = hypot(fx, fy)
        val wasFlat = flat
        flat = if (flat) m < TILT_ON else m < TILT_OFF
        val ox: Float
        val oy: Float
        if (flat) { ox = 0f; oy = 1f } else {
            val deg = TiltMath.gravityDeg(fx, fy)
            val d = dead(sensitivity)
            val a = abs(deg)
            val eff = if (a <= d) 0f else deg.sign * (a - d) * 180f / (180f - d)
            val r = Math.toRadians(eff.toDouble())
            // gravityDeg = atan2(-gx, gy) → gx = -sin·m, gy = cos·m
            ox = (-sin(r) * m).toFloat()
            oy = (cos(r) * m).toFloat()
        }
        if (wasFlat == flat && hypot(ox - gx, oy - gy) < STEP) return false
        gx = ox; gy = oy
        return true
    }

    companion object {
        const val TAU = 0.3f
        const val TILT_ON = 0.45f
        const val TILT_OFF = 0.35f
        const val STEP = 0.03f
        /** 곧은 아래로 보는 각도(도): 민감도 100% 에서 25° — 민감할수록 좁게 */
        fun dead(sensitivity: Float): Float = (25f / sensitivity.coerceIn(0.5f, 2f)).coerceIn(10f, 50f)
    }
}

/**
 * 펫 한 마리의 기울기 물리 상태(할당 없이 재사용).
 * restEdge: 0 = 아래 바닥, -1 = 왼쪽 끝, 1 = 오른쪽 끝, 2 = 위 끝
 */
class TiltState {
    var x = 0f
    var y = 0f
    var vx = 0f
    var vy = 0f
    var face = 1
    var deg = 0f
    var restEdge = 0
    var landed = false
    var rotating = false

    fun reset() {
        restEdge = 0
        deg = 0f
        landed = false
        rotating = false
    }
}

object TiltPhysics {
    private fun mu(sense: Float) = 0.22f / sense.coerceIn(0.5f, 2f)
    private fun minBreak(sense: Float) = 0.14f / sense.coerceIn(0.5f, 2f)
    /** 멈춘 펫이 미끄러지기 시작하는 문턱은 멈추는 문턱보다 높게(정지 마찰) — 문턱 근처에서 떨어짐·내려앉음을 되풀이하며 떨지 않게 */
    const val STATIC = 1.15f
    /** 쉬는 몸 각도: 이보다 작은 차이는 따라가지 않음(센서 잡음에 몸·창이 흔들리지 않게) */
    const val REST_HOLD_DEG = 6f
    /** 옆으로 미끄러지는 가속 — 아래로 떨어지는 빠르기는 그대로 */
    const val LATERAL = 0.75f

    fun isTilted(gx: Float, gy: Float, tiltOn: Boolean): Boolean =
        tiltOn && hypot(gx, gy) >= TiltMath.FLAT_THRESH

    /** 평평히 놓이거나 꺼졌으면 기본 아래 중력 (0, 1) */
    fun effGx(gx: Float, gy: Float, tiltOn: Boolean): Float = if (isTilted(gx, gy, tiltOn)) gx else 0f
    fun effGy(gx: Float, gy: Float, tiltOn: Boolean): Float = if (isTilted(gx, gy, tiltOn)) gy else 1f

    /** 기울기가 약해 땅 위에서 평소처럼 걷고 놀 수 있는지 */
    fun canRoam(gx: Float, gy: Float, tiltOn: Boolean, sensitivity: Float): Boolean {
        if (!isTilted(gx, gy, tiltOn)) return true
        val s = sensitivity.coerceIn(0.5f, 2f)
        // 거의 눕혀 든 폰(|g| 0.15~0.25)도 아래 방향이면 평소처럼 — gy ≥ 0.25 로 막으면 쉬기만 되풀이함
        return gy > 0f && abs(gx) <= mu(s) * gy + minBreak(s)
    }

    /** 벽 타기/매달리기 상태에서 기울기로 떨어져 나와야 하는지 */
    fun shouldDetachWall(wall: Int, gx: Float, gy: Float, tiltOn: Boolean, sensitivity: Float): Boolean {
        if (!isTilted(gx, gy, tiltOn)) return false
        val s = sensitivity.coerceIn(0.5f, 2f)
        val mb = minBreak(s)
        if (gy < -mb) return true
        return abs(gx) > mu(s) * max(0f, gy) + mb * 1.2f || (wall < 0 && gx > mb) || (wall > 0 && gx < -mb)
    }

    /** 가장자리에 머무르는 펫이 새 중력 방향으로 미끄러지거나 떨어져야 하는지 */
    fun shouldDetach(
        restEdge: Int,
        x: Float,
        y: Float,
        lo: Float,
        hi: Float,
        topY: Float,
        botY: Float,
        gx: Float,
        gy: Float,
        tiltOn: Boolean,
        sensitivity: Float,
    ): Boolean {
        val tilted = isTilted(gx, gy, tiltOn)
        val ex = if (tilted) gx else 0f
        val ey = if (tilted) gy else 1f
        val s = sensitivity.coerceIn(0.5f, 2f)
        val mu = mu(s)
        val mb = minBreak(s)
        val k = STATIC
        return when (restEdge) {
            -1 -> {
                val pullOff = ex > -mb * 0.5f
                val canSlideY = (ey < 0f && y > topY + 1f) || (ey > 0f && y < botY - 1f)
                pullOff || (canSlideY && abs(ey) > (mu * max(0f, -ex) + mb) * k)
            }
            1 -> {
                val pullOff = ex < mb * 0.5f
                val canSlideY = (ey < 0f && y > topY + 1f) || (ey > 0f && y < botY - 1f)
                pullOff || (canSlideY && abs(ey) > (mu * max(0f, ex) + mb) * k)
            }
            2 -> {
                val pullOff = ey > -mb * 0.5f
                val canSlideX = (ex < 0f && x > lo + 1f) || (ex > 0f && x < hi - 1f)
                pullOff || (canSlideX && abs(ex) > (mu * max(0f, -ey) + mb) * k)
            }
            else -> {
                if (!tilted) return false
                val pullOff = ey < -mb * 1.2f
                val canSlideX = (ex < 0f && x > lo + 1f) || (ex > 0f && x < hi - 1f)
                pullOff || (canSlideX && abs(ex) > (mu * max(0f, ey) + mb) * k)
            }
        }
    }

    /** 멈춰 있는 동안 몸 각도를 중력/바닥에 맞춰 부드럽게 돌림 */
    fun updateRestDeg(st: TiltState, dt: Float, gx: Float, gy: Float, tiltOn: Boolean, sensitivity: Float) {
        val target = if (!tiltOn || (st.restEdge == 0 && canRoam(gx, gy, tiltOn, sensitivity))) 0f
        else if (isTilted(gx, gy, tiltOn)) TiltMath.gravityDeg(gx, gy) else 0f
        // 기운 채 쉬는 펫: 작은 차이는 그대로 둠(잡음에 몸이 까딱이지 않게). 곧게(0°) 돌아갈 때는 끝까지
        if (target != 0f && abs(TiltMath.wrapDeg(target - st.deg)) < REST_HOLD_DEG) { st.rotating = false; return }
        val next = TiltMath.approachDeg(st.deg, target, 540f * dt)
        st.rotating = abs(TiltMath.wrapDeg(target - next)) > 0.5f
        st.deg = if (abs(target) < 0.5f && abs(next) < 0.5f) 0f else next
    }

    /** 기울기 중력 아래 FALL 한 걸음: 가속·공기 저항·가장자리 약한 튕김·안착 판정 */
    fun stepFall(
        st: TiltState,
        dt: Float,
        lo: Float,
        hi: Float,
        topY: Float,
        botY: Float,
        body: Float,
        gxIn: Float,
        gyIn: Float,
        tiltOn: Boolean,
        sensitivity: Float,
    ) {
        val s = sensitivity.coerceIn(0.5f, 2f)
        val tilted = isTilted(gxIn, gyIn, tiltOn)
        val gx = if (tilted) gxIn else 0f
        val gy = if (tilted) gyIn else 1f
        val accelScale = 0.7f + 0.3f * s
        val g = body * Brain.GRAVITY * accelScale

        st.vx += g * gx * LATERAL * dt
        st.vy += g * gy * dt
        val airDamp = (1f - 0.8f * dt).coerceAtLeast(0.5f)
        st.vx *= airDamp
        st.vy *= airDamp

        // 가장자리를 따라 미끄러질 때는 마찰(기울기가 임계 아래로 줄면 빠르게 멈춤)
        val mu = mu(s)
        val mb = minBreak(s)
        if ((st.y >= botY - 0.5f && gy > 0f) || (st.y <= topY + 0.5f && gy < 0f)) {
            val drag = if (abs(gx) <= mu * abs(gy) + mb) 5f else 1.5f
            st.vx *= (1f - drag * dt).coerceAtLeast(0.2f)
        }
        if ((st.x <= lo + 0.5f && gx < 0f) || (st.x >= hi - 0.5f && gx > 0f)) {
            val drag = if (abs(gy) <= mu * abs(gx) + mb) 5f else 1.5f
            st.vy *= (1f - drag * dt).coerceAtLeast(0.2f)
        }

        st.x += st.vx * dt
        st.y += st.vy * dt

        val minBounce = body * 1.4f
        val settleSpeed = body * 0.45f
        val bounce = TiltMath.BOUNCE

        if (st.x <= lo) {
            st.x = lo
            if (st.vx < 0f) {
                if (-st.vx > minBounce) { st.vx = -st.vx * bounce; st.vy *= 0.88f } else st.vx = 0f
            }
        } else if (st.x >= hi) {
            st.x = hi
            if (st.vx > 0f) {
                if (st.vx > minBounce) { st.vx = -st.vx * bounce; st.vy *= 0.88f } else st.vx = 0f
            }
        }
        if (st.y <= topY && (st.vy < 0f || gy < 0f)) {
            st.y = topY
            if (st.vy < 0f) {
                if (-st.vy > minBounce) { st.vy = -st.vy * bounce; st.vx *= 0.88f } else st.vy = 0f
            }
        }
        // 바닥 아래에서 위로 오르는 중(키보드를 피해 위 띠로 날아감·구역 밖에서 던짐)은 바닥에 안 걸림
        if (st.y >= botY && st.vy >= 0f) {
            st.y = botY
            if (st.vy > 0f) {
                if (st.vy > minBounce && gy > 0.1f) { st.vy = -st.vy * bounce; st.vx *= 0.88f } else st.vy = 0f
            }
        }

        if (abs(st.vx) > body * 0.25f) st.face = st.vx.sign.toInt()

        // 공중에서 기울기로 크게 미끄러져 날아갈 때는 데굴데굴 구름, 느려지거나 가장자리 근처에선 발 방향으로
        val gDeg = if (tilted) TiltMath.gravityDeg(gx, gy) else 0f
        val airborne = st.y < botY - 2f && st.y > topY + 2f && st.x > lo + 2f && st.x < hi - 2f
        val speed = hypot(st.vx, st.vy)
        if (tilted && airborne && abs(st.vx) > body * 1.2f && speed > body * 2.5f && (abs(gx) > mb || gy < -mb)) {
            val spin = st.vx.sign * (speed / body * 55f).coerceIn(120f, 420f)
            st.deg = TiltMath.wrapDeg(st.deg + spin * dt)
            st.rotating = true
        } else {
            val next = TiltMath.approachDeg(st.deg, gDeg, 540f * dt)
            st.rotating = abs(TiltMath.wrapDeg(gDeg - next)) > 0.5f
            st.deg = if (abs(gDeg) < 0.5f && abs(next) < 0.5f) 0f else next
        }

        // 네 가장자리 가운데 현재 중력이 누르는 쪽에서 속도가 줄면 안착
        val atLeft = st.x <= lo + 0.5f
        val atRight = st.x >= hi - 0.5f
        val atTop = st.y <= topY + 0.5f
        val atBot = st.y >= botY - 0.5f
        val xBlocked = (atLeft && gx <= 0f) || (atRight && gx >= 0f)
        val yBlocked = (atTop && gy <= 0f) || (atBot && gy >= 0f)

        val settleBot = atBot && abs(st.vy) <= settleSpeed && gy >= -mb &&
            abs(st.vx) <= settleSpeed && (abs(gx) <= mu * max(0f, gy) + mb || xBlocked)
        val settleTop = tilted && atTop && abs(st.vy) <= settleSpeed && gy <= -mb &&
            abs(st.vx) <= settleSpeed && (abs(gx) <= mu * max(0f, -gy) + mb || xBlocked)
        val settleLeft = tilted && atLeft && abs(st.vx) <= settleSpeed && gx <= -mb &&
            abs(st.vy) <= settleSpeed && (abs(gy) <= mu * max(0f, -gx) + mb || yBlocked)
        val settleRight = tilted && atRight && abs(st.vx) <= settleSpeed && gx >= mb &&
            abs(st.vy) <= settleSpeed && (abs(gy) <= mu * max(0f, gx) + mb || yBlocked)

        st.landed = false
        val edge = if (abs(gx) > abs(gy)) {
            when {
                settleLeft -> -1
                settleRight -> 1
                settleBot -> 0
                settleTop -> 2
                else -> null
            }
        } else {
            when {
                settleBot -> 0
                settleTop -> 2
                settleLeft -> -1
                settleRight -> 1
                else -> null
            }
        }
        if (edge != null) {
            when (edge) {
                0 -> st.y = botY
                2 -> st.y = topY
                -1 -> st.x = lo
                1 -> st.x = hi
            }
            st.vx = 0f; st.vy = 0f; st.restEdge = edge; st.landed = true
        }
    }
}

/**
 * 안드로이드 기울기 센서 듣기(TYPE_GRAVITY 우선, 없으면 TYPE_ACCELEROMETER + 저역 통과 필터).
 * 배터리: 펫이 화면에 보이고 화면이 켜져 있을 때만 SENSOR_DELAY_UI 로 등록하고, 꺼지거나 가려지면 즉시 해제.
 */
class TiltSensor(
    context: Context,
    private val handler: Handler,
    private val onGravity: (gx: Float, gy: Float) -> Unit,
) : SensorEventListener {
    private val sm = context.getSystemService(SensorManager::class.java)
    private val gravitySensor: Sensor? = sm?.getDefaultSensor(Sensor.TYPE_GRAVITY)
    private val accelSensor: Sensor? = if (gravitySensor == null) sm?.getDefaultSensor(Sensor.TYPE_ACCELEROMETER) else null
    private val sensor: Sensor? = gravitySensor ?: accelSensor
    private val usesAccel = gravitySensor == null && accelSensor != null
    private val lowPass = TiltMath.LowPassFilter(0.8f)
    private val input = TiltInput()
    private var lastNs = 0L

    var rotation: Int = Surface.ROTATION_0
    /** 민감도(0.5~2) — 데드존 폭 */
    var sensitivity: Float = 1f
    var active: Boolean = false
        private set
    /** 점검표: 듣기 시작한 때·마지막으로 값을 받은 때(elapsedRealtime, 0 = 아직) */
    @Volatile var since = 0L
        private set
    @Volatile var lastAt = 0L
        private set

    fun available(): Boolean = sensor != null

    companion object {
        /** 이 기기에 기울기를 알 센서(중력·가속도)가 있는지 — 없으면 설정 화면이 그 자리에서 까닭을 말함 */
        fun present(c: Context): Boolean = c.getSystemService(SensorManager::class.java)?.let {
            it.getDefaultSensor(Sensor.TYPE_GRAVITY) != null || it.getDefaultSensor(Sensor.TYPE_ACCELEROMETER) != null
        } ?: false
    }

    fun setActive(want: Boolean) {
        val s = sensor ?: return
        if (want == active) return
        active = want
        if (want) {
            lowPass.reset()
            input.reset()
            lastNs = 0L
            since = SystemClock.elapsedRealtime()
            sm?.registerListener(this, s, SensorManager.SENSOR_DELAY_UI, handler)
        } else {
            sm?.unregisterListener(this)
        }
    }

    override fun onSensorChanged(event: SensorEvent) {
        if (!active || event.values.size < 3) return
        lastAt = SystemClock.elapsedRealtime()
        val ax: Float
        val ay: Float
        val az: Float
        if (usesAccel) {
            lowPass.update(event.values[0], event.values[1], event.values[2])
            ax = lowPass.x; ay = lowPass.y; az = lowPass.z
        } else {
            ax = event.values[0]; ay = event.values[1]; az = event.values[2]
        }
        val g = TiltMath.toGravityG(ax, ay, az, rotation)
        val dt = if (lastNs == 0L) 0f else (event.timestamp - lastNs) / 1e9f
        lastNs = event.timestamp
        // 거른 값이 바뀔 때만 넘김(잡음에 펫이 떨지 않게)
        if (input.update(g.x, g.y, dt, sensitivity) || dt == 0f) onGravity(input.gx, input.gy)
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) {}
}
