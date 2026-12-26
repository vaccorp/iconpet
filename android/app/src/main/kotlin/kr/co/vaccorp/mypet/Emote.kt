package kr.co.vaccorp.mypet

import kotlin.math.abs
import kotlin.math.max

/**
 * 감정 기호(PC 0.9.73 ui/pet.html EMOTE 와 같은 규칙):
 * 펫 기분이 바뀌면 머리 옆 위에 작은 기호를 1~2초 띄움 — 앱이 그림(영상엔 안 그림)이라 모든 펫에 바로 됨.
 * love·쓰다듬기 하트 · sleep Zzz(자는 동안 되풀이) · sad 눈물 · surprised ! · angry 💢 · cheer·dance 음표.
 * 안드로이드 부품 없음(단위 시험): 어느 기호를 언제 어디에 어떤 투명도·크기로 그릴지만 셈하고, 그리기는 PetView 가 함.
 */
object Emote {
    enum class Kind { HEART, ZZZ, TEAR, BANG, ANGRY, NOTE }

    /** 기호 한 종류: 글자들 · 되풀이 사이(ms, 0 = 한 번만) · 아래로 떨어지는지(눈물) */
    class Spec(val marks: List<String>, val again: Long = 0L, val fall: Boolean = false)

    val SPECS: Map<Kind, Spec> = mapOf(
        Kind.HEART to Spec(listOf("♥", "♥", "♥")),
        Kind.ZZZ to Spec(listOf("z", "Z"), again = 2600L),
        Kind.TEAR to Spec(listOf("💧"), fall = true),
        Kind.BANG to Spec(listOf("!")),
        Kind.ANGRY to Spec(listOf("💢")),
        Kind.NOTE to Spec(listOf("♪", "✦")),
    )
    private val DANCE_MARKS = listOf("♪", "♫", "✦")

    /** 이 논리 동작(기분)이 띄울 기호. 쓰다듬었을 때 더한 동작(x-pet-…)도 하트. 없으면 null */
    fun kindOf(motion: String?): Kind? = when {
        motion == null -> null
        motion == "love" || motion.startsWith("x-pet-") -> Kind.HEART
        motion == "sleep" -> Kind.ZZZ
        motion == "sad" -> Kind.TEAR
        motion == "surprised" -> Kind.BANG
        motion == "angry" -> Kind.ANGRY
        motion == "cheer" || motion == "dance" -> Kind.NOTE
        else -> null
    }

    /** 이 동작이 띄울 글자들(춤은 음표가 하나 더) */
    fun marksOf(motion: String?, kind: Kind): List<String> = if (kind == Kind.NOTE && motion == "dance") DANCE_MARKS else SPECS.getValue(kind).marks

    /** 한 번 떠오르는 데 걸리는 시간(ms) — 잠은 느리게 */
    fun durationMs(kind: Kind) = if (kind == Kind.ZZZ) 2000L else 1500L
    /** 떠오르는 기호를 그리는 간격 — 한 번 나오고 마는 것은 초당 30번, 잠은 쉬기(Sprites.IDLE_FPS)와 같은 초당 12번 */
    const val GAP_MS = 33L
    const val ZZZ_GAP_MS = (1000f / Sprites.IDLE_FPS).toLong()
    private fun delayMs(kind: Kind) = if (kind == Kind.ZZZ) 380L else 160L

    /** 글자 크기(px): 펫 크기의 0.15 배, 최소·최대 사이 */
    fun size(body: Float, minPx: Float, maxPx: Float): Float = (body * 0.15f).coerceIn(minPx, maxPx)

    /** 그릴 기호 한 개. x·y = 그릴 자리(뷰 점) · sizePx · alpha 0..1 · scale */
    data class Mark(val text: String, val kind: Kind, val x: Float, val y: Float, val sizePx: Float, val alpha: Float, val scale: Float)

    /**
     * 한 번 띄운 기호가 age(ms) 때 보일 모양. 끝났으면 빈 목록.
     * cx = 머리 옆 가운데 x · top = 머리 위 y · dir = 보는 쪽(-1·1) · fs = 글자 크기. reduced 면 안 떠오르고 제자리에서 나타났다 사라짐
     */
    fun marks(kind: Kind, texts: List<String>, ageMs: Long, cx: Float, top: Float, dir: Int, fs: Float, reduced: Boolean = false): List<Mark> {
        val spec = SPECS.getValue(kind)
        val dur = durationMs(kind)
        val out = ArrayList<Mark>()
        texts.forEachIndexed { i, m ->
            val t = (ageMs - i * delayMs(kind)).toFloat() / dur
            if (t < 0f || t >= 1f) return@forEachIndexed
            val k = if (kind == Kind.ZZZ) 0.75f + i * 0.35f else 1f - (if (texts.size > 1) abs(i - 1) * 0.15f else 0f)
            val gx = cx + dir * (if (kind == Kind.ZZZ) i * fs * 0.6f else (i - (texts.size - 1) / 2f) * fs * 0.8f)
            val gy = top - (if (kind == Kind.ZZZ) i * fs * 0.55f else 0f)
            val rise = if (spec.fall) fs * 0.9f else -fs * 1.3f
            val drift = if (kind == Kind.ZZZ) dir * fs * 0.5f else 0f
            // 0 → 0.2 나타남(작게 → 제 크기) · 0.2~0.7 떠오름 · 0.7~1 사라짐(PC 키프레임과 같음)
            val alpha = if (t < 0.2f) t / 0.2f else if (t < 0.7f) 1f else (1f - t) / 0.3f
            val scale = if (t < 0.2f) 0.6f + 0.4f * (t / 0.2f) else 1f
            var dy = 0f
            var dx = 0f
            if (!reduced) {
                if (t < 0.2f) dy = rise * 0.25f * (t / 0.2f)
                else if (t < 0.7f) { val u = (t - 0.2f) / 0.5f; dy = rise * (0.25f + 0.45f * u); dx = drift * 0.6f * u }
                else { val u = (t - 0.7f) / 0.3f; dy = rise * (0.7f + 0.3f * u); dx = drift * (0.6f + 0.4f * u) }
            }
            out += Mark(m, kind, gx + dx, gy + dy, fs * k, alpha.coerceIn(0f, 1f), scale)
        }
        return out
    }

    /** 한 번 띄운 기호가 모두 사라질 때까지(ms) */
    fun totalMs(kind: Kind, count: Int): Long = durationMs(kind) + delayMs(kind) * max(0, count - 1)

    /**
     * 펫 한 마리의 기호 상태: 기분(논리 동작)이 바뀔 때 한 번 띄우고, 같은 기분이 이어지면 다시 안 띄움(잠만 되풀이).
     * 시계는 밖에서 받음(now ms).
     */
    class State {
        private var kind: Kind? = null
        private var texts: List<String> = emptyList()
        private var motion: String? = null
        private var startAt = 0L
        private var untilAt = 0L

        /** 지금 보이는 기호가 있는지(되풀이를 기다리는 사이는 아님) */
        fun active(now: Long): Boolean = kind != null && now < untilAt

        /** 기호가 떠 있는 동안 다음에 그릴 때까지의 위(ms) — 없으면 null. 잠(Zzz)은 자는 내내 되풀이하니 쉬기와 같은 간격으로 */
        fun gapMs(now: Long): Long? = if (!active(now)) null else if (kind == Kind.ZZZ) ZZZ_GAP_MS else GAP_MS

        /** 지금 기호의 종류(시험) */
        fun kindNow(): Kind? = kind

        /** 매 걸음 부름 — 논리 동작이 바뀌었으면 새로 띄움, 잠이면 되풀이 때 다시 띄움. 새로 띄웠으면 true */
        fun update(motionNow: String?, now: Long): Boolean {
            if (motionNow == motion) {
                val k = kind ?: return false
                val again = SPECS.getValue(k).again
                if (again > 0L && now - startAt >= again) { startAt = now; untilAt = now + totalMs(k, texts.size); return true }
                return false
            }
            motion = motionNow
            val k = kindOf(motionNow)
            kind = k
            if (k == null) { texts = emptyList(); return false }
            texts = marksOf(motionNow, k)
            startAt = now
            untilAt = now + totalMs(k, texts.size)
            return true
        }

        /** 지금 그릴 것(끝났으면 빈 목록). cx·top·dir·fs 는 Emote.marks 와 같음 */
        fun draw(now: Long, cx: Float, top: Float, dir: Int, fs: Float, reduced: Boolean = false): List<Mark> {
            val k = kind ?: return emptyList()
            if (now >= untilAt) return emptyList()
            return marks(k, texts, now - startAt, cx, top, dir, fs, reduced)
        }

        fun clear() { kind = null; texts = emptyList(); motion = null; startAt = 0L; untilAt = 0L }
    }

    /** 기호가 떠오를 때 그림 위에 더 필요한 높이(px) — 창 상자를 넓힐 만큼 */
    fun headroom(fs: Float): Float = fs * 2.6f

    /** 머리 옆 가운데에서 기호가 퍼지는 가로 폭(한쪽, px) */
    fun reach(fs: Float): Float = fs * 2.6f
}
