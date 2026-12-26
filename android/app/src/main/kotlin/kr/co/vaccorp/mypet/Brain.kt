package kr.co.vaccorp.mypet

import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.sign
import kotlin.random.Random

// 펫 한 마리의 움직임 — 쉬기·걷기(구역 아래 가장자리)·돌아서기·잠·벽 타기·매달리기·떨어짐·던짐(튕김)·착지·끌기·반응.
// 안드로이드 부품 없음(단위 시험). 화면 크기·몸 크기는 점(px)으로 밖에서 받음.

enum class Act { IDLE, WALK, TURN, SLEEP, FALL, LAND, CLIMB, CLING, DRAG, REACT, SOAR }

/**
 * 펫이 다니는 구역(화면 점). w = 오른쪽 끝 x, floor = 발이 닿는 바닥 y(내비게이션 줄 위), top = 위 끝(상태 줄 아래),
 * left = 왼쪽 끝 x(기본 0 = 화면 왼쪽). 구역 설정이 이 넷을 좁힘
 */
data class Room(val w: Float, val floor: Float, val top: Float, val left: Float = 0f)

class Brain(
    private val rnd: Random,
    /** 논리 동작 → 실제 그림 이름(대신 쓰는 칸까지 따라감). 끝까지 없으면 null */
    private val strict: (String) -> String?,
    /** 그림 한 번 길이(초) · 되풀이 그림인지 */
    private val secs: (String) -> Float,
    private val loops: (String) -> Boolean,
    /** 혼자 놀 때 가끔 할 더한 동작(x-solo-*) 하나, 없으면 null */
    private val solo: () -> String? = { null },
    /** 블록을 부술 때 쓸 공격 동작(x-attack-*) 하나, 없으면 null */
    private val attack: () -> String? = { null },
) {
    /** 홈 배경의 가상 블록(0.4.9) — 없으면 예전처럼 바닥·벽만 */
    var blocks: Blocks? = null
    /** 올라선 블록(-1 = 바닥) · 가려는 블록(뛰기·기어오르기·부수기, -1 = 없음) */
    var perch = -1
        private set
    var goal = -1
        private set
    /** 가려는 블록에 닿으면 할 일(PLAN_*) · 블록으로 뛰는 중 · 뛰어오른 블록(그 위로 다시 내려앉지 않게) · 부수기를 이미 했는지 */
    private var plan = 0
    var leaping = false
        private set
    private var leapFrom = -1
    private var smashed = false
    /** 이번 걸음에 폰이 옆으로 기울어 걷지 못할 만큼인지(canRoam 아님 — 세워 든 폰은 아님) — 그동안은 블록에 내려앉지 않음(앉자마자 미끄러져 떨어짐을 되풀이하지 않게) */
    private var tiltedNow = false
    var x = 0f
        private set
    var y = 0f
        private set
    var act = Act.IDLE
        private set
    /** 1 = 오른쪽을 봄, -1 = 왼쪽(그림은 오른쪽을 보니 왼쪽이면 뒤집어 그림) */
    var face = 1
        private set
    /** 붙은 벽: -1 왼쪽, 1 오른쪽, 0 없음 */
    var wall = 0
        private set
    /** REACT 때 보일 그림 */
    var react: String? = null
        private set
    /** 지금 동작에 들어선 뒤 흐른 시간(초) */
    var t = 0f
        private set
    /** 재기(시험)용: 이 동작에 붙잡아 둠(WALK = 양 끝을 오가며 걷기만, IDLE = 쉬기만) */
    var hold: Act? = null

    private var dur = 0f
    private var tx = 0f
    private var vx = 0f
    private var vy = 0f
    private var then: Act? = null
    private var climbTo = 0f
    private var pendingWall = 0
    private val tilt = TiltState()
    /** 던져져 나는 중(놓는 순간 빠르기로) · 바닥에서 콩 튄 횟수 · 내려앉은 뒤 좋아할지 */
    var thrown = false
        private set
    private var hops = 0
    private var cheer = false
    /** 지난 걸음의 중력 방향(기울기 — 꺼져 있으면 아래). 던진 펫이 오르는 중인지(날기 그림) 볼 때 씀 */
    private var gNowX = 0f
    private var gNowY = 1f
    /** 걷는 빠르기 배수(도망칠 때 빨리) · 두뇌가 산 시간(초) · 잇달아 맞은 수와 마지막으로 맞은 때 */
    private var speed = 1f
    private var age = 0f
    private var hurtN = 0
    private var hurtAt = -99f
    /** 스스로 날기(SOAR): 다음에 날 때(두뇌 나이, 초) · 가는 쪽 · 갈 x · 나는 높이 · 0 오름 1 날기 2 내려옴 */
    private var soarAt = -1f
    private var soarDir = 1
    private var soarTx = 0f
    private var soarY = 0f
    private var soarPh = 0
    /** 나는 중의 실제 빠르기(px/초) — 차례마다 가고 싶은 빠르기로 천천히 다가가 길이 갑자기 꺾이지 않음(PC 0.9.73 날기 길) */
    private var soarVx = 0f
    private var soarVy = 0f
    /** 던져져 나는 쪽(-1·0·1) — 다른 펫에 부딪힐 때 맞은 펫이 밀리는 쪽 */
    val flyDir: Int get() = if (thrown && act == Act.FALL) vx.sign.toInt() else 0
    /** 맞고 도망가는 중(빨리 걷기) — 인사하지 않고, 또 맞아도 멈추지 않음 */
    val fleeing: Boolean get() = speed > 1f && (act == Act.WALK || act == Act.TURN)

    val tiltDeg: Float get() = tilt.deg
    val tiltAnimating: Boolean get() = tilt.rotating
    val tiltEdge: Int get() = tilt.restEdge

    val canClimb: Boolean get() = strict("climb") != null && strict("cling") != null
    val onGround: Boolean get() = act in GROUND

    /** 지금 보일 논리 동작 */
    fun motion(): String = when (act) {
        Act.IDLE -> "idle"
        Act.WALK -> "walk"
        Act.TURN -> "turn"
        Act.SLEEP -> "sleep"
        // 던져져 중력을 거슬러 오르는 동안은 날기, 내려오면 떨어짐(PC 판과 같음)
        Act.FALL -> if (leaping) "jump" else if (thrown && vx * gNowX + vy * gNowY < 0f) "fly" else "fall"
        // 끄는 중(PC 판과 같음): 들고 다니면 날기, 벽 곁이면 그 쪽으로 매달리기. 그림이 없으면 묶음의 '없으면' 표로 대신함
        Act.DRAG -> if (wall != 0) "cling" else "fly"
        Act.LAND -> "land"
        Act.CLIMB -> "climb"
        Act.CLING -> "cling"
        Act.REACT -> react ?: "hello"
        Act.SOAR -> "fly"
    }

    fun place(x: Float, y: Float, room: Room) {
        this.x = x
        this.y = y
        tilt.reset()
        perch = -1
        if (y >= room.floor - 1f) go(Act.IDLE, rnd.range(1f, 3f)) else { vx = 0f; vy = 0f; go(Act.FALL, 0f) }
    }

    /**
     * 크기·묶음을 다시 읽어 새 두뇌로 갈아탈 때 예전 자리를 그대로 이어 받음.
     * 벽에 붙어 있었으면 그 벽·그 높이에 매달린 채, 땅 위면 그 x 에 그대로 서서(발은 바닥), 떨어지던 중이면 그 자리에서 떨어짐을 이어 감.
     * 예전엔 place(x, 바닥)이라 벽·공중 펫이 바닥으로 내려왔음
     */
    fun takeOver(o: Brain, room: Room, body: Float) {
        x = o.x
        face = o.face
        tilt.reset()
        val top = (room.top + body).coerceAtMost(room.floor)
        when {
            (o.act == Act.CLING || o.act == Act.CLIMB) && o.wall != 0 && canClimb -> {
                y = o.y.coerceIn(top, (room.floor - body * 0.5f).coerceAtLeast(top))
                go(Act.CLING, rnd.range(3f, 8f))
                wall = o.wall
                face = o.wall
            }
            o.act == Act.FALL || o.act == Act.DRAG || o.act == Act.CLING || o.act == Act.CLIMB -> {
                y = o.y.coerceIn(top, room.floor)
                vx = 0f; vy = 0f
                if (y >= room.floor - 1f) { y = room.floor; go(Act.IDLE, rnd.range(1f, 3f)) } else go(Act.FALL, 0f)
            }
            else -> {
                // 블록 위에 앉아 있었으면 그 블록 위 그대로
                val b = blocks?.get(o.perch)
                y = b?.top ?: room.floor
                go(Act.IDLE, rnd.range(1f, 3f))
                if (b != null) perch = b.id
            }
        }
    }

    /**
     * 다닐 곳이 위로 올라감(키보드가 덮음) → 새 바닥보다 아래 있으면 위로 날아 올라감(던진 것처럼 날기 그림, 끄는 중이면 그대로).
     * 새 바닥보다 몸 0.3 만큼 더 오를 빠르기 — 내려오며 새 바닥에 내려앉음(오르는 동안은 바닥에 안 걸림)
     */
    fun flyUp(room: Room, body: Float) {
        if (act == Act.DRAG) return
        val h = y - room.floor
        if (h <= 2f) return
        tilt.reset()
        go(Act.FALL, 0f)
        thrown = true
        vx = 0f
        vy = -kotlin.math.sqrt(2f * body * GRAVITY * (h + body * 0.3f))
    }

    private fun go(a: Act, d: Float) {
        act = a
        dur = d
        t = 0f
        if (a != Act.IDLE && a != Act.LAND && a != Act.REACT) tilt.restEdge = 0
        if (a != Act.CLIMB && a != Act.CLING) wall = 0
        if (a != Act.WALK && a != Act.TURN) { then = null; pendingWall = 0 }
        if (a != Act.FALL) { thrown = false; hops = 0 }
        if (a != Act.LAND) cheer = false
        if (a != Act.WALK && a != Act.TURN) speed = 1f
        if (a != Act.WALK && a != Act.TURN) { goal = -1; plan = 0 }
        if (a !in GROUND) perch = -1
        if (a != Act.FALL) { leaping = false; leapFrom = -1 }
    }

    fun step(
        dtIn: Float,
        room: Room,
        half: Float,
        body: Float,
        gxIn: Float = 0f,
        gyIn: Float = 1f,
        tiltOn: Boolean = false,
        sensitivity: Float = 1f,
    ) {
        val dt = dtIn.coerceIn(0f, 0.25f)
        t += dt
        age += dt
        val lo = room.left + half
        val hi = (room.w - half).coerceAtLeast(lo)
        val topY = (room.top + body).coerceAtMost(room.floor)
        val botY = room.floor
        val tilted = TiltPhysics.isTilted(gxIn, gyIn, tiltOn)
        tiltedNow = !TiltPhysics.canRoam(gxIn, gyIn, tiltOn, sensitivity)
        gNowX = if (tilted) gxIn else 0f
        gNowY = if (tilted) gyIn else 1f
        // 화면이 바뀌면(돌림·폴드 펼침) 땅 위 펫은 새 바닥으로: 바닥이 내려갔으면 떨어지고, 올라왔으면 그 위에
        if (tilt.restEdge == 0 && act in GROUND) {
            // 블록 위: 블록이 부서졌거나, 폰을 기울였거나, 걸어서 끝을 넘으면 떨어짐
            val pb = if (perch >= 0) blocks?.get(perch) else null
            if (perch >= 0 && (pb == null || tiltedNow || x < pb.l || x > pb.r)) {
                val walking = act == Act.WALK && pb != null
                perch = -1
                vx = if (walking) face * body * WALK * speed * 0.8f else 0f; vy = 0f
                go(Act.FALL, 0f)
            } else {
                val gnd = pb?.top ?: room.floor
                if (y < gnd - 2f) { vx = 0f; vy = 0f; go(Act.FALL, 0f) } else y = gnd
                x = x.coerceIn(lo, hi)
            }
        } else if (tilt.restEdge != 0) {
            x = when (tilt.restEdge) {
                -1 -> lo
                1 -> hi
                else -> x.coerceIn(lo, hi)
            }
            y = if (tilt.restEdge == 2) topY else y.coerceIn(topY, botY)
        }
        if (act == Act.CLIMB || act == Act.CLING) {
            if (TiltPhysics.shouldDetachWall(wall, gxIn, gyIn, tiltOn, sensitivity)) { vx = 0f; vy = 0f; go(Act.FALL, 0f) }
        } else if (act in GROUND && perch < 0) {
            if (TiltPhysics.shouldDetach(tilt.restEdge, x, y, lo, hi, topY, botY, gxIn, gyIn, tiltOn, sensitivity)) {
                vx = 0f; vy = 0f; go(Act.FALL, 0f)
            } else if ((act == Act.WALK || act == Act.TURN) && !TiltPhysics.canRoam(gxIn, gyIn, tiltOn, sensitivity)) {
                go(Act.IDLE, rnd.range(1.5f, 4f))
            }
        }
        if (act != Act.FALL) {
            when (act) {
                Act.DRAG -> {
                    tilt.deg = TiltMath.approachDeg(tilt.deg, 0f, 540f * dt)
                    tilt.rotating = abs(tilt.deg) > 0.5f
                }
                Act.CLIMB, Act.CLING, Act.SOAR -> { tilt.deg = 0f; tilt.rotating = false }
                else -> TiltPhysics.updateRestDeg(tilt, dt, gxIn, gyIn, tiltOn, sensitivity)
            }
        }
        when (act) {
            Act.IDLE -> if (t >= dur) {
                if (tilt.restEdge != 0 || !TiltPhysics.canRoam(gxIn, gyIn, tiltOn, sensitivity)) go(Act.IDLE, rnd.range(2f, 5f))
                else next(room, half, body)
            }
            Act.SLEEP, Act.REACT -> {
                // 블록 부수기: 공격 동작 가운데쯤 블록이 깨짐
                if (act == Act.REACT && plan == PLAN_SMASH && !smashed && t >= dur * SMASH_AT) { smashed = true; blocks?.smash(goal) }
                if (t >= dur) go(Act.IDLE, rnd.range(2f, 5f))
            }
            // 던져져 내려앉으면 좋아함(PC 판 "내려앉아 좋아함")
            Act.LAND -> if (t >= dur) { if (cheer) playReact("cheer") else go(Act.IDLE, rnd.range(1.5f, 4f)) }
            Act.TURN -> if (t >= dur) go(Act.WALK, 0f)
            Act.WALK -> {
                val sp = body * WALK * speed * dt
                val d = tx - x
                if (abs(d) <= sp) {
                    x = tx
                    if (then == Act.CLIMB) climbStart(room, body)
                    else if (plan != 0 && goal >= 0) arrive(room, half, body)
                    else if (hold == Act.WALK) { speed = 1f; walkTo(if (x - lo < hi - x) hi else lo, room) }
                    else go(Act.IDLE, rnd.range(2f, 6f))
                    then = null
                } else {
                    x += sp * d.sign
                    face = d.sign.toInt()
                }
            }
            Act.CLIMB -> if (goal >= 0) {
                // 블록 옆면을 기어올라 위에 올라섬(블록이 그새 부서지면 떨어짐)
                val b = blocks?.get(goal)
                if (b == null) { vx = 0f; vy = 0f; go(Act.FALL, 0f) }
                else {
                    x = if (wall > 0) b.l - half else b.r + half
                    y -= body * CLIMB * dt
                    if (y <= b.top + body * 0.08f) mount(b)
                }
            } else {
                x = if (wall > 0) hi else lo
                y -= body * CLIMB * dt
                if (y <= climbTo) { y = climbTo; go(Act.CLING, rnd.range(3f, 8f)) }
            }
            Act.CLING -> {
                x = if (wall > 0) hi else lo
                if (y > room.floor - body * 0.5f) y = room.floor - body * 0.5f
                if (t >= dur) { vx = 0f; vy = 0f; go(Act.FALL, 0f) }
            }
            Act.FALL -> fall(dt, room, lo, hi, topY, botY, body, gxIn, gyIn, tiltOn, sensitivity)
            Act.SOAR -> soarStep(dt, lo, hi, topY, botY, body)
            Act.DRAG -> {}
        }
    }

    // ---- 스스로 날기(PC 판 ui/pet.html soar 와 같은 규칙): 날기 그림이 진짜로 있는 펫만, 3~6분에 한 번쯤.
    // 다닐 자리 네모 안에서만 — 비스듬히 떠올라(바닥에서 위 끝까지의 5~8할 높이) 한쪽으로 살랑살랑 날다가 천천히 내려와 바닥에 내려앉음

    private fun soarDue(room: Room, lo: Float, hi: Float, body: Float): Boolean {
        if (strict("fly") != "fly") return false
        if (soarAt < 0f) { soarAt = age + rnd.range(SOAR_GAP_MIN * 0.5f, SOAR_GAP_MAX * 0.5f); return false } // 켜자마자는 안 함
        return age >= soarAt && hi - lo > body * 2f && room.floor - (room.top + body) > body * 1.2f
    }

    private fun soarStart(room: Room, lo: Float, hi: Float, body: Float) {
        soarAt = age + rnd.range(SOAR_GAP_MIN, SOAR_GAP_MAX)
        soarDir = if (x < (lo + hi) / 2) 1 else -1
        soarTx = (x + soarDir * (hi - lo) * rnd.range(0.33f, 0.66f)).coerceIn(lo, hi)
        val topY = (room.top + body).coerceAtMost(room.floor)
        soarY = room.floor - (room.floor - topY) * rnd.range(0.5f, 0.8f)
        soarPh = 0
        soarVx = 0f
        soarVy = -body * SOAR_RISE * 0.3f
        face = soarDir
        go(Act.SOAR, 0f)
    }

    private fun soarStep(dt: Float, lo: Float, hi: Float, topY: Float, botY: Float, body: Float) {
        var tvx: Float
        var tvy: Float
        when (soarPh) {
            0 -> {
                tvx = soarDir * body * SOAR_SPEED * 0.5f; tvy = -body * SOAR_RISE
                if (y <= soarY + body * 0.15f) soarPh = 1
            }
            1 -> {
                tvx = soarDir * body * SOAR_SPEED
                tvy = (soarY + kotlin.math.sin(t * 2.2f) * min(18f, body * 0.14f) - y) * 2.2f
                if ((soarDir > 0 && x >= soarTx) || (soarDir < 0 && x <= soarTx) || (soarDir > 0 && x >= hi - body * 0.3f) || (soarDir < 0 && x <= lo + body * 0.3f)) soarPh = 2
            }
            else -> {
                // 천천히 내려옴 — 바닥 가까이선 더 늦춰 사뿐히
                tvx = soarDir * body * SOAR_SPEED * 0.35f
                tvy = min(body * SOAR_RISE * 0.75f, (botY - y) * 2f).coerceAtLeast(body * 0.25f)
            }
        }
        // 옆 끝에 다가가면 가로 빠르기가 부드럽게 줄어 — 끝에 닿아 갑자기 멈추며 길이 꺾이지 않음
        val toEdge = if (soarDir > 0) hi - x else x - lo
        tvx *= (toEdge / (body * 1.2f)).coerceIn(0f, 1f)
        val ease = min(1f, dt * SOAR_EASE)
        soarVx += (tvx - soarVx) * ease
        soarVy += (tvy - soarVy) * ease
        x += soarVx * dt
        y += soarVy * dt
        x = x.coerceIn(lo, hi)
        y = y.coerceIn(topY, botY)
        if ((soarPh == 2 && y >= botY) || t > 25f) { y = botY; land() }
    }

    /**
     * 떨어짐·던짐 한 걸음. 기울기가 켜져 있으면 기울기 물리(중력 방향·가장자리 튕김·안착)에 맡기고,
     * 꺼져 있으면 아래로: 던진 펫은 옆 끝·천장에 튕기고 바닥에서 두 번까지 콩 튄 뒤 내려앉음
     */
    private fun fall(dt: Float, room: Room, lo: Float, hi: Float, topY: Float, botY: Float, body: Float, gxIn: Float, gyIn: Float, tiltOn: Boolean, sensitivity: Float) {
        // 던진 펫은 PC 판처럼 8할 빠르기로 날아감
        val d = if (thrown) dt * FLY_PACE else dt
        val wasVx = vx
        val prevY = y
        // 블록으로 뛰는 중(기울이지 않았을 때)은 곧은 포물선 — 기울기 물리의 공기 저항이면 블록에 못 닿음
        if (leaping && tiltedNow) leaping = false
        if (tiltOn && !leaping) {
            tilt.x = x; tilt.y = y; tilt.vx = vx; tilt.vy = vy; tilt.face = face
            TiltPhysics.stepFall(tilt, d, lo, hi, topY, botY, body, gxIn, gyIn, tiltOn, sensitivity)
            x = tilt.x; y = tilt.y; vx = tilt.vx; vy = tilt.vy; face = tilt.face
            val hit = if (x <= lo + 0.5f && wasVx < 0f) -1 else if (x >= hi - 0.5f && wasVx > 0f) 1 else 0
            if (hit != 0 && grabWall(hit, wasVx, botY, body, gNowY)) return
            if (!tilt.landed && vy > 0f && perchOn(prevY)) return
            if (tilt.landed) land()
            return
        }
        vy += body * GRAVITY * d
        x += vx * d
        y += vy * d
        if (!leaping) vx *= (1f - 0.3f * d).coerceAtLeast(0.5f)
        tilt.deg = TiltMath.approachDeg(tilt.deg, 0f, 540f * dt)
        tilt.rotating = abs(tilt.deg) > 0.5f
        if (x < lo || x > hi) {
            val side = if (x < lo) -1 else 1
            x = x.coerceIn(lo, hi)
            if (grabWall(side, wasVx, botY, body, 1f)) return
            vx = if (thrown) -vx * BOUNCE_WALL else 0f
        }
        if (y < topY) { y = topY; if (vy < 0f) vy = -vy * BOUNCE_CEIL }
        if (vy > 0f && perchOn(prevY)) return
        // 바닥 아래에서 위로 던진 펫은 올라오는 동안 바닥에 안 걸림(구역 밖에서 던져 구역으로 돌아옴)
        if (y >= botY && vy >= 0f) {
            y = botY
            if (thrown && vy > body * HOP_MIN && hops < 2) { vy = -vy * BOUNCE_FLOOR; vx *= 0.7f; hops++; return }
            land()
        }
    }

    /** 던져져 날다 옆 끝에 세게 닿음 → 벽 그림이 있으면 열에 여섯은 붙잡아 매달림(PC 판 grabWall) */
    private fun grabWall(side: Int, hitVx: Float, botY: Float, body: Float, gy: Float): Boolean {
        if (!thrown || !canClimb || gy < 0.7f || y > botY - body || abs(hitVx) < body * 2f || rnd.nextFloat() > GRAB) return false
        go(Act.CLING, rnd.range(2f, 5f))
        wall = side
        face = side
        vx = 0f; vy = 0f
        return true
    }

    private fun land() {
        val c = thrown && strict("cheer") != null
        val l = strict("land")
        go(Act.LAND, if (l == "land") secs("land").coerceIn(0.3f, 0.9f) else 0.35f)
        cheer = c
    }

    private fun next(room: Room, half: Float, body: Float) {
        val lo = room.left + half
        val hi = (room.w - half).coerceAtLeast(lo)
        if (hold == Act.IDLE) { go(Act.IDLE, 5f); return }
        if (hold == Act.WALK) { walkTo(if (x < (lo + hi) / 2) hi else lo, room); return }
        if (perch >= 0) { perchNext(room, half, body); return }
        if (soarDue(room, lo, hi, body)) { soarStart(room, lo, hi, body); return }
        if (blocks?.list?.isNotEmpty() == true) {
            val q = rnd.nextFloat()
            if (q < SMASH_TRY && smashTry(room, half, body)) return
            if (q < BLOCK_TRY && blockUp(room, half, body)) return
        }
        val r = rnd.nextFloat()
        // 좁은 구역(왼쪽·오른쪽 가장자리): 걸을 데가 없으니 벽 타기를 더 자주
        val narrow = hi - lo <= body * 0.6f
        when {
            narrow && canClimb && r < 0.5f && room.floor - room.top > body * 3f -> {
                then = Act.CLIMB
                pendingWall = if (x - lo < hi - x) -1 else 1
                walkTo(if (pendingWall > 0) hi else lo, room)
            }
            r < 0.50f && hi - lo > body * 0.6f -> {
                var to = rnd.range(lo, hi)
                if (abs(to - x) < body * 0.6f) to = if (x - lo > hi - x) lo else hi
                walkTo(to, room)
            }
            r < 0.65f && canClimb && room.floor - room.top > body * 3f -> {
                val side = if (rnd.nextBoolean()) 1 else -1
                then = Act.CLIMB
                pendingWall = side
                walkTo(if (side > 0) hi else lo, room)
            }
            r < 0.73f && strict("sleep") != null -> go(Act.SLEEP, rnd.range(20f, 50f))
            r < 0.80f -> {
                val s = solo()
                if (s != null) playReact(s) else go(Act.IDLE, rnd.range(2f, 6f))
            }
            else -> go(Act.IDLE, rnd.range(2f, 6f))
        }
    }

    private fun walkTo(to: Float, room: Room) {
        tx = to
        val want = (to - x).sign.toInt().let { if (it == 0) face else it }
        if (want != face && strict("turn") == "turn") {
            face = want
            go(Act.TURN, secs("turn").coerceAtMost(0.8f))
        } else {
            face = want
            go(Act.WALK, 0f)
        }
    }

    private fun climbStart(room: Room, body: Float) {
        val side = if (pendingWall != 0) pendingWall else if (x > (room.left + room.w) / 2) 1 else -1
        go(Act.CLIMB, 0f)
        wall = side
        face = side
        val span = (room.floor - room.top - body * 1.5f).coerceAtLeast(0f)
        climbTo = room.floor - span * rnd.range(0.3f, 0.8f)
        pendingWall = 0
    }

    // ---- 블록(0.4.9 — PC 판 아이콘 계단 stairUp·stairDown·hopOff 와 같은 규칙을 배경 블록에)

    /** 떨어지다 이번 걸음에 블록 위 끝을 지났으면 그 위에 내려앉음 */
    private fun perchOn(prevY: Float): Boolean {
        if (tiltedNow) return false
        val b = blocks?.landOn(x, prevY, y, if (leaping) leapFrom else -1, this) ?: return false
        y = b.top
        vx = 0f; vy = 0f
        land()
        perch = b.id
        return true
    }

    /** 바닥에서: 비어 있고 한 번에 닿는 블록 하나로 — 옆에서 뛰어오르거나(벽 그림이 있으면 가끔 바닥 칸은 기어오름) */
    private fun blockUp(room: Room, half: Float, body: Float): Boolean {
        val f = blocks ?: return false
        val up = f.maxUp(body)
        val lo = room.left + half
        val hi = (room.w - half).coerceAtLeast(lo)
        val c = f.list.filter { it.alive && !f.taken(it.id, this) && room.floor - it.top <= up + 0.5f }
            .minByOrNull { abs(it.cx - x) + rnd.nextFloat() * body * 2f } ?: return false
        val fromLeft = x < c.cx
        // 첫 칸은 바닥에서 조금 떠 있음(0.4.10) — 선 채로 옆면에 손이 닿는 높이면 기어오름
        val climbIt = canClimb && c.level == 0 && room.floor - c.bottom < body * 0.6f && rnd.nextFloat() < CLIMB_BLOCK
        // 뛰는 자리·기어오를 자리: 블록 옆(다닐 자리 안이어야 — 아니면 반대쪽)
        fun spot(left: Boolean) = if (climbIt) (if (left) c.l - half else c.r + half) else (if (left) c.l - c.s * 0.3f - half * 0.5f else c.r + c.s * 0.3f + half * 0.5f)
        var side = fromLeft
        if (spot(side) !in lo..hi) side = !side
        val to = spot(side)
        if (to !in lo..hi) return false
        walkTo(to, room)
        goal = c.id
        plan = if (climbIt) PLAN_CLIMB else PLAN_LEAP
        return true
    }

    /** 가끔 바닥 칸 블록 옆으로 가 때려 부숨(한 번에 하나, 아무도 안 쓰는 블록만) */
    private fun smashTry(room: Room, half: Float, body: Float): Boolean {
        val f = blocks ?: return false
        if (!f.canSmash()) return false
        val lo = room.left + half
        val hi = (room.w - half).coerceAtLeast(lo)
        val c = f.list.filter { it.alive && it.level == 0 && !f.taken(it.id, this) }
            .minByOrNull { abs(it.cx - x) + if (f.props(it)) 10_000f else 0f } ?: return false // 계단 받침은 다른 게 없을 때만
        var to = if (x < c.cx) c.l - half * 0.8f else c.r + half * 0.8f
        if (to !in lo..hi) to = if (x < c.cx) c.r + half * 0.8f else c.l - half * 0.8f
        if (to !in lo..hi) return false
        walkTo(to, room)
        goal = c.id
        plan = PLAN_SMASH
        return true
    }

    /** 가려던 블록 옆에 옴 → 뛰기·기어오르기·부수기(그새 부서졌거나 다른 펫이 먼저 오르면 그만) */
    private fun arrive(room: Room, half: Float, body: Float) {
        val f = blocks
        val b = f?.get(goal)
        val p = plan
        if (f == null || b == null || f.taken(b.id, this)) { go(Act.IDLE, rnd.range(1f, 3f)); return }
        when (p) {
            PLAN_LEAP -> leapTo(b.cx, b.top, body, b.id)
            PLAN_CLIMB -> {
                val w = if (x < b.cx) 1 else -1
                go(Act.CLIMB, 0f)
                goal = b.id
                wall = w
                face = w
            }
            PLAN_SMASH -> {
                if (!f.canSmash()) { go(Act.IDLE, rnd.range(1f, 3f)); return }
                face = if (b.cx > x) 1 else -1
                val a = attack() ?: if (strict("angry") == "angry") "angry" else "jump"
                playReact(a)
                goal = b.id
                plan = PLAN_SMASH
                smashed = false
            }
            else -> go(Act.IDLE, rnd.range(1f, 3f))
        }
    }

    /** 기어올라 블록 위에 올라섬 — 블록 가장자리 안쪽에 서서 잠깐 착지 */
    private fun mount(b: Block) {
        x = if (wall > 0) b.l + b.s * 0.3f else b.r - b.s * 0.3f
        y = b.top
        land()
        perch = b.id
    }

    /**
     * (tx, ty) 로 폴짝: 그곳보다 몸 0.35 만큼 더 높이 솟았다 내려앉는 포물선(블록 위면 그 위, 바닥이면 바닥).
     * to = 가려는 블록(바닥이면 -1) — 가는 동안 다른 펫이 그 블록을 고르지 않음
     */
    private fun leapTo(tx: Float, ty: Float, body: Float, to: Int) {
        val from = perch
        val g = body * GRAVITY
        val rise = y - ty
        val apex = kotlin.math.max(rise, 0f) + body * LEAP_ARC
        val up = kotlin.math.sqrt(2f * apex / g)
        val down = kotlin.math.sqrt(2f * (apex - rise).coerceAtLeast(body * 0.05f) / g)
        if (tx > x + 1f) face = 1 else if (tx < x - 1f) face = -1
        go(Act.FALL, 0f)
        thrown = false
        leaping = true
        leapFrom = from
        goal = to
        vx = (tx - x) / (up + down)
        vy = -g * up
    }

    /** 블록 위에서: 쉬기·자기·두리번 · 가끔 다른 블록으로 건너뜀(위·옆) · 가끔 아래 블록이나 바닥으로 폴짝 */
    private fun perchNext(room: Room, half: Float, body: Float) {
        val f = blocks
        val cur = f?.get(perch)
        if (f == null || cur == null) { go(Act.IDLE, rnd.range(1f, 3f)); return }
        val r = rnd.nextFloat()
        when {
            r < 0.22f -> if (!hopBlock(cur, body, down = true)) hopDown(cur, room, half, body)
            r < 0.40f -> if (!hopBlock(cur, body, down = false)) go(Act.IDLE, rnd.range(4f, 10f))
            r < 0.55f && strict("look") != null -> playReact("look")
            r < 0.68f && strict("sleep") != null -> go(Act.SLEEP, rnd.range(20f, 45f))
            else -> go(Act.IDLE, rnd.range(6f, 15f))
        }
    }

    /** 다른 블록으로 건너뜀: down 이면 더 낮은 블록, 아니면 같거나 높은 블록(한 번에 닿는 것만, 빈 것만) */
    private fun hopBlock(cur: Block, body: Float, down: Boolean): Boolean {
        val f = blocks ?: return false
        val up = f.maxUp(body)
        val far = f.maxX(body)
        val b = f.list.filter {
            it.alive && it.id != cur.id && !f.taken(it.id, this) && abs(it.cx - cur.cx) <= far &&
                (if (down) it.top > cur.top + 2f else it.top <= cur.top + 2f && cur.top - it.top <= up)
        }.minByOrNull { abs(it.cx - cur.cx) } ?: return false
        leapTo(b.cx, b.top, body, b.id)
        return true
    }

    /** 블록 옆 바닥으로 폴짝(다닐 자리 가운데 쪽으로) */
    private fun hopDown(cur: Block, room: Room, half: Float, body: Float) {
        val lo = room.left + half
        val hi = (room.w - half).coerceAtLeast(lo)
        var dir = if (cur.cx < (lo + hi) / 2f) 1 else -1
        if (rnd.nextFloat() < 0.3f) dir = -dir
        var tx = cur.cx + dir * (cur.s * 0.5f + body * 0.5f)
        if (tx !in lo..hi) tx = cur.cx - dir * (cur.s * 0.5f + body * 0.5f)
        leapTo(tx.coerceIn(lo, hi), room.floor, body, -1)
    }

    /** 기어오르는 블록 옆면 x(그릴 때 — 벽처럼 그 줄에 붙여 그림). 블록을 안 오를 땐 NaN */
    val wallX: Float get() = if (act == Act.CLIMB && goal >= 0) blocks?.get(goal)?.let { if (wall > 0) it.l else it.r } ?: Float.NaN else Float.NaN

    /** 시험: 이 블록 위에 바로 세움 */
    fun perchAt(b: Block) {
        x = b.cx; y = b.top
        go(Act.IDLE, 8f)
        perch = b.id
    }

    /** 시험: 이 블록 옆에 세우고 바로 부수기 시작 */
    fun smashAt(b: Block, room: Room, half: Float) {
        val lo = room.left + half
        val hi = (room.w - half).coerceAtLeast(lo)
        x = (b.l - half * 0.8f).let { if (it < lo) b.r + half * 0.8f else it }.coerceIn(lo, hi)
        y = room.floor
        perch = -1
        go(Act.IDLE, 1f)
        goal = b.id
        plan = PLAN_SMASH
        arrive(room, half, 0f)
    }

    // ---- 손가락

    fun grab() {
        then = null
        go(Act.DRAG, 0f)
    }

    /** 끄는 중: 발 자리를 바로 옮김. room 을 주면 벽 곁인지 보고 매달리는 그림으로 */
    fun dragTo(nx: Float, ny: Float, room: Room? = null, half: Float = 0f, body: Float = 0f) {
        if (act != Act.DRAG) grab()
        x = nx
        y = ny
        wall = if (room != null) wallNear(room, half, body) else 0
        if (wall != 0) face = wall
    }

    /** 벽 그림이 있고 바닥에서 떠 있을 때 옆 끝 가까이면 그 쪽(-1·1), 아니면 0 */
    private fun wallNear(room: Room, half: Float, body: Float): Int {
        if (!canClimb || y >= room.floor - body) return 0
        val near = half * 0.6f
        return when {
            x <= room.left + half + near -> -1
            x >= room.w - half - near -> 1
            else -> 0
        }
    }

    /**
     * 놓음. 놓는 순간 빠르기(px/초, 손가락 빠르기)가 몸 높이 × THROW_MIN 넘으면 그 빠르기로 던져짐(FLY_MAX 까지).
     * 아니면 옆 끝 가까이에서 벽 그림이 있으면 매달리고, 아니면 떨어짐. 구역 밖에서 놓으면 구역 안으로
     */
    fun release(room: Room, half: Float, body: Float, throwVx: Float = 0f, throwVy: Float = 0f) {
        val lo = room.left + half
        val hi = (room.w - half).coerceAtLeast(lo)
        val sp = hypot(throwVx, throwVy)
        val fling = sp >= body * THROW_MIN
        val side = if (fling) 0 else wallNear(room, half, body)
        if (side != 0) {
            go(Act.CLING, rnd.range(3f, 8f))
            wall = side
            face = side
            return
        }
        x = x.coerceIn(lo, hi)
        if (fling) {
            val k = min(1f, body * FLY_MAX / sp)
            vx = throwVx * k
            vy = throwVy * k
            if (y > room.floor && vy >= 0f) y = room.floor
            go(Act.FALL, 0f)
            thrown = true
            hops = 0
            if (abs(vx) > body * 0.25f) face = vx.sign.toInt()
            return
        }
        vx = 0f
        vy = 0f
        if (y >= room.floor - 1f) { y = room.floor; go(Act.IDLE, rnd.range(1f, 3f)) } else go(Act.FALL, 0f)
    }

    /** 눌림(놀기만): 땅 위면 반응 그림, 매달려 있으면 떨어짐 */
    fun tap(reaction: String) {
        when (act) {
            Act.CLING, Act.CLIMB -> { vx = 0f; vy = 0f; go(Act.FALL, 0f) }
            Act.FALL, Act.DRAG -> {}
            else -> playReact(reaction)
        }
    }

    // ---- 펫끼리(PC 판 게임 모드 맞음과 같은 반응)

    /**
     * 다른 펫에 맞음(던진 펫이 부딪힘). dir = 밀리는 쪽(1 오른쪽). 땅 위에서만 — 때린 쪽을 보고 놀람·아야,
     * HURT_GAP 초 안에 HURT_MANY 번 맞으면 반대쪽으로 빨리 도망(벽에 몰렸으면 반대로 빠져나감). 반응했으면 true
     */
    fun hurt(dir: Int, room: Room, half: Float, body: Float): Boolean {
        if (act !in GROUND) return false
        if (fleeing) return true // 도망가는 중에 또 맞음 → 그대로 달아남(PC 판과 같음)
        val d = if (dir < 0) -1 else 1
        hurtN = if (age - hurtAt < HURT_GAP) hurtN + 1 else 1
        hurtAt = age
        face = -d
        // 말풍선을 보이는 동안(hold = IDLE)은 제자리 — 아파하기만
        if (hurtN < HURT_MANY || hold == Act.IDLE) {
            playReact(if (hurtN == 1 && strict("surprised") == "surprised") "surprised" else "ouch")
            return true
        }
        hurtN = 0
        val lo = room.left + half
        val hi = (room.w - half).coerceAtLeast(lo)
        var to = (x + d * body * 3f).coerceIn(lo, hi)
        if (abs(to - x) < body * 0.6f) to = (x - d * body * 3f).coerceIn(lo, hi)
        if (abs(to - x) < body * 0.3f) { playReact("ouch"); return true }
        then = null
        walkTo(to, room)
        speed = FLEE
        return true
    }

    /**
     * 찔러서 도망(데스크톱 '그만 찔러요'·도망): 땅 위면 멀리 있는 쪽 끝으로 빨리 걸어감. 갈 데가 없으면 그 자리에서 화남(없으면 시무룩)
     */
    fun flee(room: Room, half: Float, body: Float) {
        if (act !in GROUND) return
        // 말풍선을 보이는 동안(hold = IDLE)은 제자리 — hurt 와 같음(말풍선이 펫을 쫓아가지 않게)
        if (hold == Act.IDLE) { playReact("angry"); return }
        val lo = room.left + half
        val hi = (room.w - half).coerceAtLeast(lo)
        val to = if (x - lo > hi - x) lo else hi
        if (abs(to - x) < body * 0.3f) { playReact("angry"); return }
        then = null
        walkTo(to, room)
        speed = FLEE
    }

    /** 다른 펫과 마주쳐 인사: 그 쪽(dir)을 보고 반가움. 쉬거나 걷던 중일 때만 */
    fun greet(dir: Int): Boolean {
        if (act != Act.IDLE && act != Act.WALK) return false
        then = null
        face = if (dir < 0) -1 else 1
        playReact("hello")
        return true
    }

    private fun playReact(name: String) {
        react = name
        val art = strict(name) ?: "idle"
        go(Act.REACT, if (loops(art)) 2.5f else secs(art).coerceIn(1.2f, 4f))
    }

    companion object {
        private val GROUND = setOf(Act.IDLE, Act.WALK, Act.TURN, Act.SLEEP, Act.LAND, Act.REACT)
        /** 몸 높이 대비 빠르기(초당) */
        const val WALK = 0.6f
        const val CLIMB = 0.45f
        const val GRAVITY = 14f
        /** 던짐: 놓는 빠르기가 몸 높이 × 이 값(초당) 넘으면 던짐 — 100% 펫이면 약 670px/초(PC 판 650) */
        const val THROW_MIN = 4f
        /** 던지는 빠르기 한도(몸 높이 × 초당) — 약 3,700px/초(PC 판 4,200) */
        const val FLY_MAX = 22f
        /** 던진 펫이 나는 빠르기(PC 판 FLY_PACE) */
        const val FLY_PACE = 0.8f
        /** 튕김: 옆 끝 · 천장 · 바닥(콩) — 남는 빠르기 비율 */
        const val BOUNCE_WALL = 0.5f
        const val BOUNCE_CEIL = 0.35f
        const val BOUNCE_FLOOR = 0.35f
        /** 바닥에 이보다 빠르게(몸 높이 × 초당) 닿으면 콩 튐 */
        const val HOP_MIN = 5f
        /** 날다 옆 끝에 닿았을 때 벽을 잡을 몫(벽 그림이 있을 때만) */
        const val GRAB = 0.6f
        /** 맞음: 이 초 안에 또 맞으면 이어 셈 · 이만큼이면 도망 · 도망 빠르기(걷기의 배) */
        const val HURT_GAP = 5f
        const val HURT_MANY = 3
        const val FLEE = 2.2f
        /** 스스로 날기: 사이(초) · 옆으로 나는 빠르기 · 오르는 빠르기(몸 높이/초) */
        const val SOAR_GAP_MIN = 180f
        const val SOAR_GAP_MAX = 360f
        const val SOAR_SPEED = 1.6f
        const val SOAR_RISE = 2f
        /** 가고 싶은 빠르기로 다가가는 세기(초당) — 클수록 빨리 바뀜 */
        const val SOAR_EASE = 2.6f
        /** 블록: 바닥에서 다음 할 일을 고를 때 블록에 오를 몫(PC STAIR_TRY 0.3 — 폰은 좁아 조금 더) · 부술 몫 · 바닥 칸을 기어오를 몫 */
        const val BLOCK_TRY = 0.4f
        const val SMASH_TRY = 0.06f
        const val CLIMB_BLOCK = 0.4f
        /** 폴짝: 닿을 곳보다 더 솟는 높이(몸 높이의 배) · 공격 동작의 이만큼 지나면 블록이 깨짐 */
        const val LEAP_ARC = 0.35f
        const val SMASH_AT = 0.45f
        const val PLAN_LEAP = 1
        const val PLAN_CLIMB = 2
        const val PLAN_SMASH = 3
    }
}

fun Random.range(a: Float, b: Float) = if (b <= a) a else a + nextFloat() * (b - a)
