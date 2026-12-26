package kr.co.vaccorp.mypet

import kotlin.math.abs

/**
 * 펫끼리 — 펫이 둘 이상일 때만.
 * - 던진 펫이 땅 위 펫의 몸을 지나가면 맞은 펫이 아파함(Brain.hurt) — 잇달아 맞으면 도망.
 * - 걷던 펫이 다른 펫 앞에 오면 둘이 마주 보고 반가워함(Brain.greet) — 같은 둘은 greetGap 초에 한 번.
 * 안드로이드 부품 없음(단위 시험). 펫마다 x = 가운데, y = 발.
 */
class Social(private val greetGap: Float = 600f, private val hitGap: Float = 0.8f) {
    data class Who(val id: String, val brain: Brain, val body: Float, val half: Float)

    private val last = HashMap<String, Float>()
    private var clock = 0f

    /** 한 박자 — 일어난 일("hit a>b", "greet a|b")을 돌려줌(기록·시험용) */
    fun step(dt: Float, list: List<Who>, room: Room): List<String> {
        clock += dt.coerceIn(0f, 0.5f)
        if (list.size < 2) return emptyList()
        val out = ArrayList<String>()
        for (a in list) for (b in list) {
            if (a === b) continue
            val ba = a.brain
            val bb = b.brain
            val dx = bb.x - ba.x
            if (ba.thrown && ba.act == Act.FALL) {
                if (!bb.onGround || abs(dx) > (a.body + b.body) * 0.3f) continue
                if (ba.y < bb.y - b.body * 0.9f || ba.y > bb.y + a.body * 0.3f) continue // 발 높이가 맞은 펫 몸 안
                val k = "hit ${a.id}>${b.id}"
                if (clock - (last[k] ?: -99f) < hitGap) continue // 한 번 지나갈 때 한 대
                last[k] = clock
                val dir = ba.flyDir.takeIf { it != 0 } ?: if (dx >= 0) 1 else -1
                if (bb.hurt(dir, room, b.half, b.body)) out += k
            } else if (ba.act == Act.WALK && (bb.act == Act.IDLE || bb.act == Act.WALK) && !ba.fleeing && !bb.fleeing) { // 도망가는 펫은 인사 안 함
                if (abs(dx) > (a.body + b.body) * 0.42f || (dx > 0) != (ba.face > 0)) continue // 가는 쪽 코앞
                if (abs(bb.y - ba.y) > minOf(a.body, b.body) * 0.5f) continue // 한쪽은 블록 위 — 높이가 다르면 지나침
                val k = "greet " + listOf(a.id, b.id).sorted().joinToString("|")
                if (clock - (last[k] ?: -greetGap) < greetGap) continue
                last[k] = clock
                val d = if (dx >= 0) 1 else -1
                ba.greet(d)
                bb.greet(-d)
                out += k
            }
        }
        return out
    }
}
