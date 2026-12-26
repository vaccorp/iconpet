package kr.co.vaccorp.mypet

import kotlin.math.abs
import kotlin.random.Random

/**
 * 홈 배경의 가상 블록(0.4.9) — 폰은 화면이 좁아 펫이 바닥에만 몰리니 올라가고 부술 발판을 둠.
 * 안드로이드 부품 없음(단위 시험 BlocksTest).
 *
 * - 다닐 자리 안에만, 아이콘만 한 블록을 넓이에 맞춰 0~4개(좁으면 2 · 보통 3 · 넓으면 4). 모두 바닥에서 떠 있음(첫 칸은 바닥에서 뛰어 닿는 높이,
 *   위 칸은 옆 블록에서 건너 오름) · 가로를 고르게 나눈 구역마다 하나 · 높이는 서로 다르게(0.4.10).
 * - 펫이 뛰어(또는 기어) 올라가 앉거나 자고, 블록 사이를 건너뛰고, 가끔 바닥에서 첫 칸 블록을 때려 부숨 → 1~2분 뒤 같은 구역 다른 자리에 톡 생김.
 * - 한 블록엔 한 마리만(올라가 있거나 가는 중) — 바닥 한 줄에 몰리지 않고 위로 퍼짐.
 * - PC 판 아이콘 계단(ui/pet.html stairEdge·STAIR_UP·STAIR_X)과 같은 규칙: 한 번에 오를 높이·가로는 펫 크기의 몫, 높이가 같거나 위로 이어진 칸으로 건너뜀.
 * 셈은 놓을 때·부술 때만(매 장면엔 시간 비교뿐). 그림은 BlockArt.
 */
class Block(val id: Int, val l: Float, val top: Float, val s: Float, val kind: Int, val level: Int) {
    val r: Float get() = l + s
    val bottom: Float get() = top + s
    val cx: Float get() = l + s / 2f
    var alive = true
        internal set
    /** 톡 생긴 때(ms, 0 = 처음부터 있던 것) · 부서진 때 · 다시 생길 때 */
    var bornAt = 0L
        internal set
    var brokeAt = 0L
        internal set
    var backAt = 0L
        internal set
    /** 놓인 가로 구역(Blocks.zones) */
    var zone = -1
        internal set
}

class Blocks(private val rnd: Random = Random.Default) {
    val list = ArrayList<Block>()
    /** 보이는 펫들의 두뇌(블록 위 마리 셈) — 배경이 펫 목록을 읽을 때 넣음 */
    var brains: List<Brain> = emptyList()
    /** 지금(ms) — 배경이 장면마다 tick 으로 넣음 */
    var now = 0L
        private set
    var size = 0f
        private set
    private var room: Room? = null
    private var body = 0f
    private var maxLv = 0
    private var nextId = 1
    private var lastSmash = -SMASH_GAP_MS
    private var key = ""

    /** 가로 구역(다닐 자리 가로를 개수만큼 고르게 나눈 칸) — 구역마다 블록 하나(0.4.10) */
    var zones = 0
        private set
    var zoneL = 0f
        private set
    var zoneW = 0f
        private set

    /**
     * 다닐 자리·블록 크기·펫 크기가 바뀌었을 때만 새로 놓음(같으면 그대로 — 펫이 앉은 블록이 사라지지 않게). 꺼져 있으면 모두 치움.
     * 0.4.10: 바닥에 닿게 두지 않음(모두 떠 있는 발판) · 가로를 고르게 나눈 구역마다 하나 · 높이는 서로 다르게.
     * 돌려줌: 새로 놓았는지
     */
    fun layout(room: Room, s: Float, body: Float, on: Boolean, now: Long = this.now, force: Boolean = false): Boolean {
        val k = if (!on) "off" else "%.0f,%.0f,%.0f,%.0f,%.0f,%.0f".format(room.left, room.top, room.w, room.floor, s, body)
        if (k == key && !force) return false
        key = k
        list.clear()
        zones = 0
        this.room = room; this.size = s; this.body = body; this.now = now
        if (!on || s <= 0f || body <= 0f) return true
        val w = room.w - room.left
        val h = room.floor - room.top
        var n = count(w, h, s)
        maxLv = levels(room, s, body)
        if (n == 0 || maxLv < 0) return true
        val margin = edge(s, body)
        val span = w - margin * 2f
        while (n > 1 && span / n < s * PITCH_MIN) n--
        if (span < s) return true
        zones = n; zoneL = room.left + margin; zoneW = span / n
        for ((i, p) in place(n, room, s).withIndex()) list.add(make(p.first, p.second, room, s).also { it.zone = i })
        return true
    }

    /** 블록 가운데가 들어갈 수 있는 x 범위(구역 안 · 다닐 자리 양 끝 안) */
    private fun zoneRange(i: Int, s: Float): Pair<Float, Float> {
        val a = maxOf(zoneL + i * zoneW, zoneL + s / 2f)
        val b = minOf(zoneL + (i + 1) * zoneW, zoneL + zones * zoneW - s / 2f)
        return a to b
    }

    /**
     * 구역마다 (왼끝, 높이 칸): 높이가 가장 여러 가지가 되는 줄(예 0·1·2)부터 해 보고, 모두 오를 수 있게(바닥에서 첫 칸 → 옆의 한 칸 위) 자리를 고름.
     * 안 되면 높이 가짓수를 줄여 감 — 끝내 안 되면 모두 첫 칸(바닥에서 바로 닿는 높이)을 구역 가운데에.
     */
    private fun place(n: Int, room: Room, s: Float): List<Pair<Float, Int>> {
        val seqs = ArrayList<IntArray>()
        fun gen(a: IntArray, i: Int) {
            if (i == n) { if (a.any { it == 0 }) seqs.add(a.copyOf()); return }
            for (lv in 0..maxLv) { a[i] = lv; gen(a, i + 1) }
        }
        gen(IntArray(n), 0)
        // 첫 칸에서 옆 구역으로 건너 모두 닿아야(오를 땐 한 칸까지, 내려가거나 같은 높이는 그냥)
        fun linked(q: IntArray): Boolean {
            val ok = BooleanArray(n) { q[it] == 0 }
            var grew = true
            while (grew) {
                grew = false
                for (i in 0 until n) if (!ok[i] && ((i > 0 && ok[i - 1] && q[i] - q[i - 1] <= 1) || (i < n - 1 && ok[i + 1] && q[i] - q[i + 1] <= 1))) { ok[i] = true; grew = true }
            }
            return ok.all { it }
        }
        val ok = seqs.filter(::linked)
        for (d in minOf(n, maxLv + 1) downTo 1) {
            val tier = ok.filter { q -> q.toSet().size == d }
            if (tier.isEmpty()) continue
            // 된 놓임새 중 가로로 가장 넓게 퍼지고 가운데가 다닐 자리 가운데에 가까운 것(한쪽에 쏠리지 않게)
            val mid = zoneL + zones * zoneW / 2f
            var best: List<Block>? = null
            var bestScore = -Float.MAX_VALUE
            repeat(TRIES) {
                val q = tier[rnd.nextInt(tier.size)]
                // 왼쪽부터: 높이가 이어지는 이웃이면 대개 건너뛸 거리 안에서 뽑음(구역 안이 먼저)
                val cx = FloatArray(n)
                for (i in 0 until n) {
                    var (a, b) = zoneRange(i, s)
                    if (i > 0) {
                        a = maxOf(a, cx[i - 1] + s * PITCH_MIN)
                        val near = minOf(b, cx[i - 1] + xMin)
                        if ((q[i] > 0 || q[i - 1] > 0) && abs(q[i] - q[i - 1]) <= 1 && near > a && rnd.nextFloat() < 0.85f) b = near
                    } else if (n > 1 && (q[0] > 0 || q[1] > 0) && rnd.nextFloat() < 0.7f) a = maxOf(a, b - s * 0.8f) // 이웃과 이어질 첫 블록은 오른쪽 끝 가까이
                    if (b < a) return@repeat
                    cx[i] = rnd.range(a, b)
                }
                val c = List(n) { Block(0, cx[it] - s / 2f, topOf(room, s, q[it]), s, 0, q[it]) }
                if (reachable(c).size != n) return@repeat
                val sc = (cx[n - 1] - cx[0]) - 1.5f * abs((cx[0] + cx[n - 1]) / 2f - mid) + rnd.nextFloat() * s * 0.2f
                if (sc > bestScore) { bestScore = sc; best = c }
            }
            best?.let { c -> return c.map { it.l to it.level } }
        }
        return List(n) { i -> zoneRange(i, s).let { (a, b) -> (a + b) / 2f - s / 2f } to 0 }
    }

    private fun make(l: Float, lv: Int, room: Room, s: Float): Block =
        Block(nextId++, l, topOf(room, s, lv), s, rnd.nextInt(2), lv)

    /** 장면마다: 시계만 넣고, 다시 생길 때가 된 블록을 다른 자리에 톡 놓음(안 바뀌면 셈 없음) */
    fun tick(now: Long): Boolean {
        this.now = now
        var changed = false
        for (i in list.indices) {
            val b = list[i]
            if (b.alive || now < b.backAt) continue
            val n = respawn(b) ?: continue
            n.bornAt = now
            list[i] = n
            changed = true
        }
        return changed
    }

    /** 부순 뒤 다시 생기거나 부서지는 짧은 효과가 남았는지(그동안 자주 그림) */
    fun animating(now: Long): Boolean = list.any {
        (it.alive && it.bornAt > 0L && now - it.bornAt in 0 until POP_MS) || (!it.alive && now - it.brokeAt in 0 until BREAK_MS)
    }

    fun get(id: Int): Block? = if (id < 0) null else list.firstOrNull { it.id == id && it.alive }

    /** 이 블록에 다른 펫이 올라가 있거나 가는 중이 MAX_ON 마리 넘는지 */
    fun taken(id: Int, me: Brain?): Boolean = brains.count { it !== me && (it.perch == id || it.goal == id) } >= MAX_ON

    /** 지금 부술 수 있나 — 한 번에 하나만 부서져 있고, 부순 지 SMASH_GAP 지남 */
    fun canSmash(): Boolean = list.isNotEmpty() && list.all { it.alive } && now - lastSmash >= SMASH_GAP_MS

    /** 부숨 → 1~2분 뒤 다른 자리에 생김. 그 위 펫은 받침이 없어져 떨어짐(Brain 이 봄) */
    fun smash(id: Int): Boolean {
        val b = get(id) ?: return false
        b.alive = false
        b.brokeAt = now
        b.backAt = now + rnd.range(BACK_MIN_MS.toFloat(), BACK_MAX_MS.toFloat()).toLong()
        lastSmash = now
        return true
    }

    /** 떨어지는 펫(가운데 x)이 이번 걸음에 위 끝을 지나 닿는 블록(가장 먼저 닿는 것). skip = 막 뛰어오른 블록 · 다른 펫이 앉은 블록은 지나침 */
    fun landOn(x: Float, prevY: Float, y: Float, skip: Int = -1, me: Brain? = null): Block? {
        var best: Block? = null
        for (b in list) {
            if (!b.alive || b.id == skip) continue
            if (brains.any { it !== me && it.perch == b.id }) continue
            if (x < b.l + b.s * EDGE_IN || x > b.r - b.s * EDGE_IN) continue
            if (prevY > b.top + 1f || y < b.top) continue
            if (best == null || b.top < best.top) best = b
        }
        return best
    }

    /** 한 번에 뛰어오를 높이·건너뛸 가로(펫 몸 높이 body) — 작은 펫도 바닥 칸·한 칸 위로는 오름 */
    fun maxUp(body: Float): Float = maxOf(body * JUMP_UP, upMin)
    fun maxX(body: Float): Float = maxOf(body * JUMP_X, xMin)

    /**
     * 다시 생김: 부서진 블록의 구역 안(구역마다 하나 그대로)에서, 다른 블록과 안 겹치고 모두 오를 수 있게 되는 (자리, 높이) 중 하나.
     * 예전과 다른 곳(한 칸 넘게 떨어지거나 높이가 다름)·다른 블록과 높이가 다른 곳을 먼저. 없으면 예전 자리, 그것도 없으면 10초 뒤 다시 봄
     */
    private fun respawn(old: Block): Block? {
        val room = room ?: return null
        val s = old.s
        val live = list.filter { it.alive }
        fun free(l: Float) = live.all { abs((l + s / 2f) - it.cx) >= s * PITCH_MIN }
        val z = old.zone.takeIf { it in 0 until zones } ?: (0 until zones).firstOrNull { i -> live.none { it.zone == i } }
        val (a, b) = if (z != null) zoneRange(z, s) else (room.left + edge(s, body) + s / 2f) to (room.w - edge(s, body) - s / 2f)
        var best = -1
        val pick = ArrayList<Pair<Float, Int>>()
        var cx = a
        while (cx <= b + 0.01f) {
            val l = cx - s / 2f
            if (free(l)) for (lv in 0..maxLv) {
                val c = Block(0, l, topOf(room, s, lv), s, 0, lv)
                if (reachable(live + c).size != live.size + 1) continue
                val d = abs(l - old.l)
                val score = (if (d > s || lv != old.level) 4 else if (d >= s * 0.3f) 2 else 0) + (if (live.none { it.level == lv }) 1 else 0)
                if (score > best) { best = score; pick.clear() }
                if (score == best) pick.add(l to lv)
            }
            cx += s * 0.25f
        }
        if (pick.isNotEmpty()) return pick[rnd.nextInt(pick.size)].let { make(it.first, it.second, room, s).also { n -> n.zone = z ?: old.zone } }
        if (free(old.l)) return make(old.l, old.level, room, s).also { it.zone = z ?: old.zone }
        old.backAt = now + 10_000L
        return null
    }

    /** 한 번에 오르는 높이·건너뛰는 가로 중 어느 펫이든 되는 만큼(작은 펫도 첫 칸·한 칸 위로는 오름) */
    private val upMin: Float get() = size * (LIFT + 0.05f) + 1f
    private val xMin: Float get() = size * PITCH_MAX * 1.15f

    /** 바닥에서 이어 오를 수 있는 블록(바닥에서 닿는 칸 → 가로로 닿는 블록 중 높이가 한 번에 오를 만한 것 → …) */
    private fun reachable(live: List<Block>): Set<Block> {
        val floor = room?.floor ?: return emptySet()
        val ok = live.filter { floor - it.top <= upMin + 0.5f }.toMutableSet()
        var grew = true
        while (grew) {
            val more = live.filter { b -> b !in ok && ok.any { abs(it.cx - b.cx) <= xMin && it.top - b.top <= upMin + 0.5f } }
            grew = more.isNotEmpty()
            ok += more
        }
        return ok
    }

    /** 부수면 위 칸이 못 오르게 되는 받침(그 위 칸 옆에 다른 받침이 없음) — 펫은 이것 말고 다른 블록을 먼저 부숨 */
    fun props(b: Block): Boolean {
        val live = list.filter { it.alive && it !== b }
        val after = reachable(live)
        return live.any { it !in after }
    }

    /** 다들 오를 수 있는지(시험) */
    fun allReachable(): Boolean { val live = list.filter { it.alive }; return reachable(live).size == live.size }

    companion object {
        const val MAX = 4
        /** 한 블록 위 마리 */
        const val MAX_ON = 1
        /** 위 칸은 한 칸(블록 한 변)의 이만큼씩 높아짐 — 펫이 한 번에 뛸 만한 계단 */
        const val STEP = 0.9f
        /** 블록 사이(가운데 거리, 한 변의 배) — 펫이 건너뛸 만큼 */
        const val PITCH_MIN = 1.2f
        const val PITCH_MAX = 1.45f
        /** PC 판 STAIR_UP·STAIR_X 와 같은 몫(몸 높이의 배) */
        const val JUMP_UP = 1.35f
        const val JUMP_X = 1.5f
        /** 펫 가운데가 블록 양끝에서 이만큼(한 변의 몫) 안이면 올라섬 */
        const val EDGE_IN = 0.1f
        const val POP_MS = 280L
        const val BREAK_MS = 650L
        const val BACK_MIN_MS = 60_000L
        const val BACK_MAX_MS = 120_000L
        /** 한 번 부순 뒤 다음 부수기까지(ms) */
        const val SMASH_GAP_MS = 90_000L

        /**
         * 넓이에 맞춘 개수: 가로 칸(한 변 기준)이 3 아래거나 세로가 1.6 아래면 0(펫 걸을 자리 먼저) · 5 아래면 2 · 10 아래면 3 · 그 위 4.
         * 넓이(가로×세로 칸)가 12 아래면 2까지
         */
        fun count(w: Float, h: Float, s: Float): Int {
            if (s <= 0f) return 0
            val cols = w / s
            val rows = h / s
            if (cols < 3f || rows < 1.6f) return 0
            val n = when {
                cols < 5f -> 2
                cols < 10f -> 3
                else -> MAX
            }
            return if (cols * rows < 12f) minOf(n, 2) else n
        }

        /** 첫 칸 위 끝이 바닥에서 한 변의 이만큼 위(아래 끝이 바닥에서 0.4 떠 있음 — 바닥에서 펫이 한 번에 뛰어 닿는 높이) */
        const val LIFT = 1.4f
        /** 자리 고르기 시도 수(놓을 때만 — 장면마다 아님) */
        const val TRIES = 600

        /** 높이 칸 k 의 위 끝(첫 칸 k=0 도 바닥에서 떠 있음) */
        fun topOf(room: Room, s: Float, lv: Int): Float = room.floor - s * (LIFT + STEP * lv)

        /** 둘 수 있는 가장 높은 칸(위에 선 펫 머리까지 다닐 자리 안, 위 칸은 둘까지). 바닥 칸도 안 되면 -1 */
        fun levels(room: Room, s: Float, body: Float): Int {
            var k = -1
            for (lv in 0..2) if (topOf(room, s, lv) - body * 1.1f >= room.top) k = lv
            return k
        }

        /** 다닐 자리 양 끝에서 비울 폭 — 벽 타는 펫·뛰는 자리 */
        fun edge(s: Float, body: Float): Float = maxOf(s * 0.6f, body * 0.75f)
    }
}
