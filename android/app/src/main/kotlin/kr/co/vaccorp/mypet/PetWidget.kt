package kr.co.vaccorp.mypet

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.hardware.display.DisplayManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.util.DisplayMetrics
import android.util.Log
import android.view.View
import android.widget.RemoteViews
import java.util.concurrent.ConcurrentHashMap
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sqrt

/**
 * 홈 화면 위젯의 순수 배치·크기·프레임·누르기 계산 — 안드로이드 뷰 의존성 없음(JVM 단위 시험 WidgetTest).
 */
object WidgetPlan {
    const val MAX_SLOTS = 4
    const val PAD_PX = 4
    private val SUB_MOTIONS = listOf("hello", "look", "cheer", "walk", "think", "dance", "love", "shy")

    data class Step(val art: String, val frame: Int, val shiftRatio: Float = 0f, val flip: Boolean = false)
    data class RawSpan(val extL: Float, val extR: Float, val extUp: Float, val extDown: Float, val offsetX: Float = 0f)
    data class Placement(val scale: Float, val centerX: Float, val footY: Float)

    /** 위젯 가로 폭(dp)에 나란히 들어갈 최대 펫 수(1..4) */
    fun maxCols(widthDp: Int): Int = (widthDp.coerceAtLeast(48) / 80).coerceIn(1, MAX_SLOTS)

    /** 숨기지 않은 펫 목록에서 이 위젯이 맡을 펫들을 고름(위젯이 여러 개면 차례로 나눠 맡음) */
    fun pickPets(visible: List<PetConf>, maxCols: Int, widgetIndex: Int, widgetCount: Int): List<PetConf> {
        if (visible.isEmpty()) return emptyList()
        val limit = maxCols.coerceIn(1, MAX_SLOTS)
        if (visible.size <= limit) return visible
        val start = if (widgetCount >= 2) ((widgetIndex.coerceAtLeast(0) * limit) % visible.size) else 0
        return (0 until limit).map { k -> visible[(start + k) % visible.size] }
    }

    /** 앱 설정의 펫 크기(50~250%)와 위젯 칸 크기를 함께 반영한 목표 몸 높이(px) */
    fun targetBodyPx(cw: Int, ch: Int, sizePercent: Int): Float {
        val ref = min(cw * 0.82f, ch * 0.72f)
        return (ref * (PetConf.clampSize(sizePercent) / 100f)).coerceAtLeast(16f)
    }

    /**
     * 그림 배율(<= 1): 원본 칸 그림 점보다 크게 그리지 않음(maxUp = 원본 점 하나가 칸에서 몇 점이 되는지 — 1 넘으면 원본 그대로 그리고
     * 런처가 늘림) · 칸 하나 점 수 한도(런처 메모리). 0.2.8 은 이 자리에 '칸 260점 상한'이 있어 큰 칸에서 원본을 버렸음
     */
    fun outScale(cw: Int, ch: Int, maxUp: Float, maxPx: Int): Float {
        var o = if (maxUp > 1f) 1f / maxUp else 1f
        val area = cw.toFloat() * ch
        if (area * o * o > maxPx) o = sqrt(maxPx / area)
        return o.coerceIn(0.05f, 1f)
    }

    /** n 칸을 고르게 뽑은 칸 번호 */
    fun samples(frames: Int, n: Int): List<Int> {
        val f = frames.coerceAtLeast(1)
        val k = n.coerceAtLeast(1)
        return (0 until k).map { s -> (s * f / k).coerceIn(0, f - 1) }
    }

    /** 쉬기 사이에 섞는 보조 동작 후보(그 펫에 있는 것) */
    fun subMotions(motions: Map<String, Motion>): List<String> = SUB_MOTIONS.filter { it in motions && it != "idle" }

    /** 한 주기에 돌릴 프레임 차례(쉬기 + 보조 동작 하나 — seed 로 고름) */
    fun pickSequence(motions: Map<String, Motion>, seed: Int, wideSlot: Boolean): List<Step> =
        pickSequence(motions, subMotions(motions).let { if (it.isEmpty()) null else it[abs(seed) % it.size] }, wideSlot)

    /** 한 주기에 돌릴 프레임 차례(쉬기 6칸 + 보조 동작 sub 6칸). sub 가 없으면 쉬기만 고르게 뽑음 */
    fun pickSequence(motions: Map<String, Motion>, sub: String?, wideSlot: Boolean): List<Step> {
        val idle = motions["idle"] ?: motions.values.firstOrNull() ?: return emptyList()
        val subM = sub?.let { motions[it] }
        if (subM == null || sub == idle.name) {
            val n = idle.frames.coerceIn(1, 10)
            return samples(idle.frames, n).map { Step(idle.name, it) }
        }
        val out = ArrayList<Step>(12)
        for (f in samples(idle.frames, 6)) out += Step(idle.name, f)
        val walkShift = wideSlot && sub == "walk"
        val shifts = floatArrayOf(0f, 0.06f, 0.12f, 0.12f, 0.06f, 0f)
        for ((s, f) in samples(subM.frames, 6).withIndex()) {
            out += Step(art = sub, frame = f, shiftRatio = if (walkShift) shifts[s] else 0f, flip = walkShift && s >= 3)
        }
        return out
    }

    /**
     * 모든 프레임에 똑같은 배율(scale <= 1)과 똑같은 기준점(centerX, footY)을 잡아
     * 펫 크기가 도중에 튀지 않고 머리·발·양옆이 한 점도 잘리지 않게 맞춤.
     */
    fun fitPlacement(cw: Int, ch: Int, pad: Int, spans: List<RawSpan>): Placement {
        if (spans.isEmpty()) return Placement(1f, cw / 2f, (ch - pad).toFloat())
        val maxL = spans.maxOf { it.extL - it.offsetX }.coerceAtLeast(1f)
        val maxR = spans.maxOf { it.extR + it.offsetX }.coerceAtLeast(1f)
        val maxUp = spans.maxOf { it.extUp }.coerceAtLeast(1f)
        val maxDown = spans.maxOf { it.extDown }.coerceAtLeast(0f)
        val availW = (cw - pad * 2).coerceAtLeast(8).toFloat()
        val availH = (ch - pad * 2).coerceAtLeast(8).toFloat()
        val scale = minOf(1f, availW / (maxL + maxR), availH / (maxUp + maxDown))
        val footY = ch - pad - maxDown * scale
        val loX = pad + maxL * scale
        val hiX = (cw - pad - maxR * scale).coerceAtLeast(loX)
        val centerX = (cw / 2f).coerceIn(loX, hiX)
        return Placement(scale, centerX, footY)
    }

    /** 앱을 열 펫(아이콘 펫)이면 그 패키지, 놀기만 펫이면 빈 글(누르면 반응) */
    fun clickTarget(pet: PetConf): String = if (pet.mode == "app" && pet.app.isNotEmpty()) pet.app else ""

    // ---- 누르기 — 데스크톱 펫(ui/pet.html tap·poke·stroked)과 같은 차례

    /** 이 안에 또 누르면 찌르기. 데스크톱은 0.7초인데 위젯은 누름이 런처·방송을 거쳐 늦게 와서 넉넉히 */
    const val POKE_GAP_MS = 1_300L
    /** 홈 화면 위 펫(손가락이 펫 창에 바로 닿음) — 데스크톱과 같은 0.7초 */
    const val POKE_GAP_DIRECT_MS = 700L
    /** 반가움·좋아함 뒤 이 안에 다시(천천히) 누르면 쓰다듬은 것으로 — 위젯은 문지르기를 못 받아 데스크톱 쓰다듬기 대신 */
    const val PET_GAP_MS = 20_000L

    data class Touch(val at: Long = 0L, val pokes: Int = 0, val lovedAt: Long = 0L)
    enum class Kind { HELLO, LOVE, SHY, SURPRISED, OUCH, FLEE }
    data class Reaction(val kind: Kind, val art: String, val say: String?, val next: Touch)

    val SAY_OUCH: List<String> get() = if (I18n.ko) listOf("아야!", "앗, 간지러워요", "왜요~?", "히잉") else listOf("Ouch!", "Hey, that tickles!", "What~?", "Hmph")
    val SAY_FLEE: List<String> get() = if (I18n.ko) listOf("그만 찔러요~", "히잉, 도망갈래요!", "아파요, 저리 갈래요") else listOf("Stop poking~", "Hmph, I'm running away!", "That hurts, I'm leaving")
    val SAY_SHY: List<String> get() = if (I18n.ko) listOf("헤헤, 부끄러워요", "자꾸 쓰다듬으면 부끄러워요~", "히히, 간지러워요") else listOf("Hehe, I'm shy", "Petting me so much makes me shy~", "Hehe, that tickles")

    /**
     * 누름 한 번 → 반응. art(이름) = 그 펫의 그림(없으면 대신 쓰는 것), extra(언제) = 공방에서 더한 그 때의 동작(반쯤만 고름, 없으면 null).
     *  · 처음(또는 20초 넘어) 누름: 반가움(hello)
     *  · 1.3초 안에 또 누름(찌르기): 놀람 → 아야(말) → 아야(말) → 그만 찔러요(말)·반대쪽으로 도망
     *  · 반응이 끝난 뒤 20초 안에 다시 누름(쓰다듬기 대신): 좋아함 → 20초 안에 또 그러면 부끄럼(말)
     */
    fun react(
        now: Long, t: Touch, art: (String) -> String, extra: (String) -> String?, pick: (List<String>) -> String,
        /** 홈 화면 위 펫(손가락이 바로 닿음): 데스크톱처럼 0.7초 · 다시 누르기는 쓰다듬기 대신이 아님(문지르기가 따로 있음) */
        pokeGap: Long = POKE_GAP_MS, retapPets: Boolean = true,
    ): Reaction {
        val gap = now - t.at
        if (t.at > 0L && gap in 0 until pokeGap) {
            val n = t.pokes + 1
            return when {
                n == 1 -> Reaction(Kind.SURPRISED, extra("poke") ?: art("surprised"), null, Touch(now, n, t.lovedAt))
                n < 4 -> Reaction(Kind.OUCH, art("ouch"), pick(SAY_OUCH), Touch(now, n, t.lovedAt))
                else -> Reaction(Kind.FLEE, art("walk"), pick(SAY_FLEE), Touch(now, 0, t.lovedAt))
            }
        }
        if (retapPets && t.at > 0L && gap in 0 until PET_GAP_MS) return stroke(now, t, art, extra, pick)
        return Reaction(Kind.HELLO, extra("hello") ?: art("hello"), null, Touch(now, 0, t.lovedAt))
    }

    /** 쓰다듬음(홈 화면 위 펫은 문지르기, 위젯은 천천히 다시 누르기): 좋아함 → 20초 안에 또 그러면 부끄럼(말) */
    fun stroke(now: Long, t: Touch, art: (String) -> String, extra: (String) -> String?, pick: (List<String>) -> String): Reaction =
        if (t.lovedAt > 0L && now - t.lovedAt < PET_GAP_MS) Reaction(Kind.SHY, art("shy"), pick(SAY_SHY), Touch(now, 0, 0L))
        else Reaction(Kind.LOVE, extra("pet") ?: art("love"), null, Touch(now, 0, now))

    /** 반응 한 바퀴 길이(ms)·칸 사이(ms): 동작 길이를 1.2~2.6초로(데스크톱 flash 1.4~2.6초) */
    fun reactTiming(frames: Int, fps: Float, n: Int): Pair<Long, Int> {
        val secs = (frames / fps.coerceAtLeast(1f)).coerceIn(1.2f, 2.6f)
        val iv = (secs * 1000f / n.coerceAtLeast(1)).roundToInt().coerceIn(80, 300)
        return iv.toLong() * n to iv
    }

    // ---- 기울기(위젯 방식): 칸 안 왼쪽 끝 · 가운데 · 오른쪽 끝

    /** 거른 화면 중력(gx 오른쪽+, gy 아래+) → 펫이 갈 쪽: 1 오른쪽 끝, -1 왼쪽 끝, 0 그대로(평평하거나 거꾸로) */
    fun tiltDir(gx: Float, gy: Float): Int = when {
        gy < -0.3f -> 0
        gx >= 0.25f -> 1
        gx <= -0.25f -> -1
        else -> 0
    }

    /** from → to 로 걸어가는 n 칸의 더 옮기는 몫(배치 전 점): 처음 0, 끝 (to-from)·maxShift/scale */
    fun moveOffsets(n: Int, from: Float, to: Float, maxShift: Float, scale: Float): List<Float> {
        val total = (to - from) * maxShift / scale.coerceAtLeast(0.001f)
        val k = (n - 1).coerceAtLeast(1)
        return (0 until n).map { i -> total * i / k }
    }
}

/**
 * 홈 화면 위젯: 사용자 배경화면을 전혀 건드리지 않고 투명 위젯 칸 안에서 ViewFlipper 로 펫 동작을 돌림.
 * 홈 화면이 보일 때만 런처의 ViewFlipper 가 프레임을 넘기고, 화면이 꺼지거나 다른 앱을 열면 스스로 멈춤(배터리 절약).
 * 펫을 누르면 그 자리에서 반응(반가움·찌르기·쓰다듬기 대신 다시 누르기), 앱은 오른쪽 위 작은 단추로 엶(아이콘 펫은 정한 앱).
 */
class PetWidget : AppWidgetProvider() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == ACT_TAP) { onTap(context, intent); return }
        if (intent.action == ACT_HELLO) {
            // 돌아다니는 펫 방식의 위젯 칸을 누름 → 홈 화면의 펫이 반가워함(설정을 열지 않음). 이 앱이 만든 누르기만
            if (intent.getStringExtra(EXTRA_KEY) == tapKey(context.applicationContext)) PetService.live?.hello()
            return
        }
        super.onReceive(context, intent)
    }

    override fun onDeleted(context: Context, appWidgetIds: IntArray) {
        appWidgetIds.forEach { shown.remove(it) }
    }

    override fun onUpdate(context: Context, appWidgetManager: AppWidgetManager, appWidgetIds: IntArray) {
        val pending = goAsync()
        val app = context.applicationContext
        PetWork.io.execute {
            try {
                PetWork.ensurePets(app)
                renderIds(app, appWidgetManager, appWidgetIds)
                // 홈 배경·위젯 방식에선 상시 서비스가 없으니 30분마다 오는 이 갱신에 얹어 일정 알림 다시 맞춤
                if (!Store.overOn(app)) Cal.schedule(app)
            } finally {
                // 새 판 확인도 얹음(3시간 간격 — 폰이 잠든 앱의 1시간 잡을 미뤄도 이 길이 하나 더).
                // 이 갱신을 붙잡는 건 8초까지만(판 정보 1KB 확인) — 받기·설치가 더 걸려도 그건 따로 이어 감
                val done = java.util.concurrent.atomic.AtomicBoolean(false)
                val finish = { if (done.compareAndSet(false, true)) runCatching { pending.finish() } }
                main.postDelayed({ finish() }, 8_000L)
                try { Updater.kick(app, Updater.WIDGET_GAP_MS) { finish() } } catch (e: Throwable) { finish() }
            }
        }
    }

    override fun onAppWidgetOptionsChanged(context: Context, appWidgetManager: AppWidgetManager, appWidgetId: Int, newOptions: Bundle) {
        val pending = goAsync()
        val app = context.applicationContext
        PetWork.io.execute {
            try {
                PetWork.ensurePets(app)
                renderIds(app, appWidgetManager, intArrayOf(appWidgetId))
            } finally {
                pending.finish()
            }
        }
    }

    override fun onRestored(context: Context, oldWidgetIds: IntArray?, newWidgetIds: IntArray?) {
        super.onRestored(context, oldWidgetIds, newWidgetIds)
        updateAll(context)
    }

    /**
     * 펫을 누름 → 그 자리에서 반응(설정을 열지 않음). 방송은 반응을 걸자마자(늦어도 0.4초) 놓음 — 반응이 끝날 때까지 붙잡으면
     * 안드로이드가 다음 누름을 그 뒤에야 넘겨줘 빨리 눌러도(찌르기) 2초씩 벌어졌음. 되돌리기는 앱이 잠들기(약 10초) 전에 끝남(2.6초 안).
     */
    private fun onTap(c: Context, i: Intent) {
        val petId = i.getStringExtra(EXTRA_PET) ?: return
        val app = c.applicationContext
        // 위젯 받는 곳은 런처 때문에 내보내져 있음 → 이 앱이 만든 누르기(열쇠 든 것)만 받음
        if (i.getStringExtra(EXTRA_KEY) != tapKey(app)) return
        val pending = goAsync()
        // 누른 때(그림을 그리느라 뒤 스레드가 밀려도 찌르기 사이는 누른 때로 잼)
        val at = System.currentTimeMillis()
        // 기울기: 누른 지금(사람이 위젯을 만진 때)만 안드로이드가 뒤에서 센서 서비스를 켜게 해 줌 → 1분 동안 들음.
        // 위젯 방식일 때만 — 홈 배경 방식(0.4.0 기본)의 위젯은 가만히 + 누르면 반응만(기울기는 홈 배경 펫이 받음, 알림 띄우는 서비스 안 켬)
        if (Store.widgetOn(app) && Store.tiltOn(app) && TiltSensor.present(app)) WidgetTilt.start(app)
        // 처음 그리는 반응 그림(수백 ms)이 다음 누름을 막지 않게: 그리기가 끝나거나 0.4초 지나면 놓음(먼저 오는 쪽)
        val done = java.util.concurrent.atomic.AtomicBoolean(false)
        val finish = { if (done.compareAndSet(false, true)) runCatching { pending.finish() } }
        main.postDelayed({ finish() }, 400L)
        PetWork.io.execute {
            try {
                tap(app, petId, at)
            } catch (e: Throwable) {
                Log.w(PetWork.TAG, "위젯 반응 못 함: ${e.message}")
            } finally {
                finish()
            }
        }
    }

    /** 위젯 한 칸에 지금 보이는 것(쉬기 차례 대신 잠깐 보이는 반응·걷기) */
    class Show(val tag: String, val frames: List<WidgetArt.Frame>, val pos: Float, val intervalMs: Int, val say: String?)

    /** 지난번 그릴 때 이 펫이 쓴 묶음·배치(누르기·기울기가 같은 배율로 그리게) */
    class Seen(val pack: Pack, val lay: WidgetArt.Layout)

    companion object {
        const val ACT_TAP = "kr.co.vaccorp.mypet.WIDGET_TAP"
        /** 돌아다니는 펫 방식의 위젯 칸을 누름 → 홈 화면 펫이 반가워함 */
        const val ACT_HELLO = "kr.co.vaccorp.mypet.WIDGET_HELLO"
        const val EXTRA_PET = "pet"
        private const val EXTRA_KEY = "k"
        private val SLOTS = intArrayOf(R.id.slot_0, R.id.slot_1, R.id.slot_2, R.id.slot_3)
        private val FLIPS = intArrayOf(R.id.flip_0, R.id.flip_1, R.id.flip_2, R.id.flip_3)
        private val BUBBLES = intArrayOf(R.id.bubble_0, R.id.bubble_1, R.id.bubble_2, R.id.bubble_3)
        /** 칸마다 쉬기 차례의 칸 사이(ms) — 펫끼리 박자가 같지 않게 조금씩 다르게(레이아웃 기본값과 같음) */
        private val main = Handler(Looper.getMainLooper())

        /** 펫 id → 잠깐 보이는 것 · 누름 기록 · 바뀔 때마다 오르는 번호(늦게 온 되돌리기가 새 반응을 덮지 않게) */
        private val over = ConcurrentHashMap<String, Show>()
        private val touches = ConcurrentHashMap<String, WidgetPlan.Touch>()
        private val gens = ConcurrentHashMap<String, Int>()
        /** 위젯 id → (펫 id → 지난번 묶음·배치) */
        private val shown = ConcurrentHashMap<Int, Map<String, Seen>>()

        fun ids(c: Context): IntArray = try {
            AppWidgetManager.getInstance(c).getAppWidgetIds(ComponentName(c, PetWidget::class.java))
        } catch (_: Exception) {
            IntArray(0)
        }

        fun count(c: Context): Int = ids(c).size

        private val queued = java.util.concurrent.atomic.AtomicBoolean(false)

        /** 뒤 스레드에서 모든 활성 위젯을 새로 그림 — 크기 [+]를 빨리 눌러도 줄 선 것은 한 번으로 합침 */
        fun updateAll(c: Context) {
            val app = c.applicationContext
            if (!queued.compareAndSet(false, true)) return
            PetWork.io.execute {
                queued.set(false)
                try { renderAllSync(app) } catch (e: Throwable) { Log.w(PetWork.TAG, "위젯 새로 그리기 실패: ${e.message}") }
            }
        }

        /** 이미 뒤 스레드에 있을 때 바로 모든 위젯을 그림 */
        fun renderAllSync(c: Context) {
            val mgr = AppWidgetManager.getInstance(c)
            val all = mgr.getAppWidgetIds(ComponentName(c, PetWidget::class.java))
            if (all.isNotEmpty()) renderIds(c, mgr, all)
            WidgetArt.clean(c, shown.values.flatMap { m -> m.values.map { it.lay.key } }.toSet())
        }

        /** 누르기 열쇠(앱마다 무작위 · 한 번 만들어 계속 씀) */
        private fun tapKey(c: Context): String {
            val p = c.getSharedPreferences("widget_play", Context.MODE_PRIVATE)
            p.getString("tapKey", null)?.let { return it }
            val k = java.util.UUID.randomUUID().toString().replace("-", "")
            p.edit().putString("tapKey", k).commit()
            return k
        }

        // ---- 칸 안 자리(-1 왼쪽 끝 · 0 가운데 · 1 오른쪽 끝) — 기울기·도망으로 바뀌고 앱을 다시 켜도 이어 감
        private fun posPrefs(c: Context) = c.getSharedPreferences("widget_play", Context.MODE_PRIVATE)
        fun pos(c: Context, petId: String): Float = posPrefs(c).getFloat("pos_$petId", 0f).coerceIn(-1f, 1f)
        private fun setPos(c: Context, petId: String, v: Float) = posPrefs(c).edit().putFloat("pos_$petId", v.coerceIn(-1f, 1f)).apply()

        private fun renderIds(c: Context, mgr: AppWidgetManager, targetIds: IntArray) {
            val allSorted = mgr.getAppWidgetIds(ComponentName(c, PetWidget::class.java)).sorted()
            val packs = PackIo.all(Store.packsRoot(c)).associateBy { it.id }
            val visible = Store.pets(c).filter { !it.hidden && it.pack in packs }
            for (id in targetIds) {
                try {
                    val idx = allSorted.indexOf(id).coerceAtLeast(0)
                    val rv = buildRemoteViews(c, mgr, id, idx, allSorted.size, visible, packs)
                    mgr.updateAppWidget(id, rv)
                } catch (e: Throwable) {
                    Log.w(PetWork.TAG, "위젯 #$id 그리기 실패: ${e.message}")
                }
            }
        }

        /** 런처가 알려 준 위젯 크기(dp, 지금 방향) */
        private fun widgetDp(c: Context, mgr: AppWidgetManager, id: Int): Pair<Int, Int> {
            val o = try { mgr.getAppWidgetOptions(id) } catch (_: Exception) { Bundle.EMPTY }
            val land = c.resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
            val minW = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 140)
            val maxW = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH, minW)
            val minH = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 140)
            val maxH = o.getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, minH)
            val w = ((if (land) maxW else minW).takeIf { it > 0 } ?: 140).coerceAtLeast(48)
            val h = ((if (land) minH else maxH).takeIf { it > 0 } ?: 140).coerceAtLeast(48)
            return w to h
        }

        /** 이 폰 화면들 가운데 가장 큰 밀도(폴드 겉 화면·안 화면) — 앱이 마지막에 본 화면 밀도만 쓰면 다른 화면에서 늘어나 흐려짐 */
        private fun density(c: Context): Float {
            var d = c.resources.displayMetrics.density
            try {
                c.getSystemService(DisplayManager::class.java).displays.forEach { dsp ->
                    val m = DisplayMetrics()
                    @Suppress("DEPRECATION") dsp.getRealMetrics(m)
                    if (m.density > d) d = m.density
                }
            } catch (_: Exception) {}
            return d
        }

        private fun mainPi(c: Context, reqCode: Int): PendingIntent {
            val i = Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            return PendingIntent.getActivity(c, reqCode, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        }

        /** 놀기만 펫: 누르면 이 위젯에 방송(반응) · 아이콘 펫: 정한 앱을 엶(앱을 못 찾으면 반응) */
        private fun petClickPi(c: Context, reqCode: Int, pet: PetConf): PendingIntent {
            val pkg = WidgetPlan.clickTarget(pet)
            val launch = if (pkg.isNotEmpty()) c.packageManager.getLaunchIntentForPackage(pkg) else null
            if (launch != null) {
                launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_RESET_TASK_IF_NEEDED)
                return PendingIntent.getActivity(c, reqCode, launch, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            }
            val i = Intent(c, PetWidget::class.java).setAction(ACT_TAP).putExtra(EXTRA_PET, pet.id).putExtra(EXTRA_KEY, tapKey(c))
            return PendingIntent.getBroadcast(c, reqCode, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        }

        /**
         * 쉴 때는 한 장 정지(띄엄띄엄 뽑은 쉬기·보조 동작을 초당 6장으로 돌리고, 다시 그릴 때마다 처음부터 돌아
         * 떨려 보였음). 누르면 잠깐 반응하고 다시 이 한 장으로.
         */
        private fun stillShow(pack: Pack, pos: Float): Show {
            val idle = pack.motions["idle"] ?: pack.motions.values.firstOrNull()
            return Show("still", if (idle == null) emptyList() else listOf(WidgetArt.Frame(idle.name, 0)), pos, 60_000, null)
        }

        private fun buildRemoteViews(
            c: Context,
            mgr: AppWidgetManager,
            id: Int,
            widgetIdx: Int,
            widgetCount: Int,
            visible: List<PetConf>,
            packs: Map<String, Pack>,
        ): RemoteViews {
            val rv = RemoteViews(c.packageName, R.layout.pet_widget)
            val (wDp, hDp) = widgetDp(c, mgr, id)
            // 다른 앱 위 펫 방식(고급): 같은 펫을 위젯과 홈 화면에 두 번 보이지 않게 위젯은 펫 대신 작은 칸 하나.
            // 누르면 펫이 돌고 있으면 홈 화면 펫이 반가워하고(설정을 열지 않음), 꺼져 있으면 앱을 엶. 홈 배경 방식(기본)은 위젯에 펫이 그대로
            if (Store.overOn(c)) {
                for (s in 0 until WidgetPlan.MAX_SLOTS) {
                    rv.removeAllViews(FLIPS[s])
                    rv.setViewVisibility(SLOTS[s], View.GONE)
                }
                rv.setViewVisibility(R.id.widget_row, View.GONE)
                rv.setViewVisibility(R.id.widget_open, View.GONE)
                rv.setViewVisibility(R.id.widget_empty, View.VISIBLE)
                // 사용 정보 접근이 없으면 펫은 늘 숨어 있음 — '돌아다녀요'라고 하지 않음(되는 척 금지). 누르면 앱이 그 설정 화면을 엶
                val usage = AppWatch.allowed(c)
                val live = PetService.running && packs.isNotEmpty() && usage
                rv.setTextViewText(R.id.widget_empty_text, when {
                    packs.isEmpty() -> tr("눌러서 펫 받기", "Tap to get a pet")
                    live -> tr("펫은 홈 화면을 돌아다녀요", "The pet roams your home screen")
                    PetService.running && !usage -> tr("'사용 정보 접근'을 켜면 펫이 나와요 — 눌러서 켜기", "Turn on 'Usage access' to show the pet. Tap to turn on")
                    else -> tr("눌러서 펫 켜기", "Tap to turn on the pet")
                })
                val pi = if (live) PendingIntent.getBroadcast(c, id * 10 + 7,
                    Intent(c, PetWidget::class.java).setAction(ACT_HELLO).putExtra(EXTRA_KEY, tapKey(c)),
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE) else mainPi(c, id * 10 + 8)
                rv.setOnClickPendingIntent(R.id.widget_empty, pi)
                rv.setOnClickPendingIntent(R.id.widget_root, pi)
                shown.remove(id)
                Log.i(PetWork.TAG, "위젯 #$id: ${wDp}x${hDp}dp · 돌아다니는 펫 칸(${if (live) "누르면 반가움" else "누르면 앱"})")
                return rv
            }
            val chosen = WidgetPlan.pickPets(visible, WidgetPlan.maxCols(wDp), widgetIdx, widgetCount)
            // 앱 여는 작은 단추(오른쪽 위) — 펫을 누르면 앱이 아니라 펫이 반응
            rv.setOnClickPendingIntent(R.id.widget_open, mainPi(c, id * 10 + 9))
            if (chosen.isEmpty()) {
                for (s in 0 until WidgetPlan.MAX_SLOTS) {
                    rv.removeAllViews(FLIPS[s])
                    rv.setViewVisibility(SLOTS[s], View.GONE)
                }
                rv.setViewVisibility(R.id.widget_row, View.GONE)
                rv.setViewVisibility(R.id.widget_open, View.GONE)
                rv.setViewVisibility(R.id.widget_empty, View.VISIBLE)
                rv.setTextViewText(R.id.widget_empty_text, if (packs.isEmpty()) tr("눌러서 펫 받기", "Tap to get a pet") else tr("눌러서 펫 보이기", "Tap to show the pet"))
                val pi = mainPi(c, id * 10 + 8)
                rv.setOnClickPendingIntent(R.id.widget_empty, pi)
                rv.setOnClickPendingIntent(R.id.widget_root, pi)
                shown.remove(id)
                Log.i(PetWork.TAG, "위젯 #$id: ${wDp}x${hDp}dp · 빈 상태(묶음 ${packs.size})")
                return rv
            }

            rv.setViewVisibility(R.id.widget_empty, View.GONE)
            rv.setViewVisibility(R.id.widget_row, View.VISIBLE)
            rv.setViewVisibility(R.id.widget_open, View.VISIBLE)
            // 빈 상태에서 걸어 둔 '누르면 앱'을 떼어 냄(같은 꼴을 다시 쓰는 런처는 예전 누르기를 그대로 들고 있음)
            rv.setOnClickPendingIntent(R.id.widget_root, null)

            val dens = density(c)
            val cw = (wDp * dens / chosen.size).roundToInt().coerceAtLeast(48)
            val ch = (hDp * dens).roundToInt().coerceAtLeast(48)
            val summary = ArrayList<String>(chosen.size)
            val seen = HashMap<String, Seen>()

            for (s in 0 until WidgetPlan.MAX_SLOTS) {
                val slotId = SLOTS[s]
                val flipId = FLIPS[s]
                rv.removeAllViews(flipId)
                rv.setViewVisibility(BUBBLES[s], View.GONE)
                if (s >= chosen.size) {
                    rv.setViewVisibility(slotId, View.GONE)
                    continue
                }
                val pet = chosen[s]
                val pack = packs.getValue(pet.pack)
                rv.setViewVisibility(slotId, View.VISIBLE)
                val lay = WidgetArt.layout(c, pack, cw, ch, pet.size)
                seen[pet.id] = Seen(pack, lay)
                val p = if (lay.maxShift >= 8f) pos(c, pet.id) else 0f
                val show = over[pet.id] ?: stillShow(pack, p)
                val names = WidgetArt.files(c, pack, lay, show.tag, show.frames, show.pos, show.say)
                if (names.isEmpty()) {
                    val fr = RemoteViews(c.packageName, R.layout.pet_widget_frame)
                    fr.setImageViewResource(R.id.frame_img, R.drawable.ic_face)
                    rv.addView(flipId, fr)
                } else {
                    for (n in names) {
                        val fr = RemoteViews(c.packageName, R.layout.pet_widget_frame)
                        fr.setImageViewUri(R.id.frame_img, WidgetArt.uri(c, n))
                        rv.addView(flipId, fr)
                    }
                }
                rv.setInt(flipId, "setFlipInterval", show.intervalMs)
                // 말풍선은 칸 그림 안에 머리 위로 그려 넣음(예전 글 칸은 칸 맨 위에 붙어 머리와 떨어져 보였음) — 읽어 주기에는 글로
                val appPet = pet.mode == "app" && pet.app.isNotEmpty()
                rv.setContentDescription(slotId, "${pack.name} · " + (show.say?.let { "\"$it\" · " } ?: "") +
                    if (appPet) tr("누르면 ${pet.appLabel.ifEmpty { tr("앱", "app") }} 열기", "Tap to open ${pet.appLabel.ifEmpty { tr("앱", "app") }}") else tr("누르면 반응해요", "Reacts when tapped"))
                rv.setOnClickPendingIntent(slotId, petClickPi(c, id * 10 + s, pet))
                summary += "${pack.name}:${pet.size}%:$lay:${names.size}칸" + if (show.tag == "still") "" else "(${show.tag})"
            }
            shown[id] = seen
            Log.i(PetWork.TAG, "위젯 #$id: ${wDp}x${hDp}dp · 밀도 ${"%.2f".format(dens)} · ${summary.joinToString(" / ")}")
            return rv
        }

        /** 이 펫이 지금 보이는 위젯 id 들과 묶음·배치 */
        private fun where(petId: String): List<Pair<Int, Seen>> = shown.entries.mapNotNull { (wid, m) -> m[petId]?.let { wid to it } }

        private fun renderWidgets(c: Context, ids: Collection<Int>) {
            if (ids.isEmpty()) return
            val mgr = AppWidgetManager.getInstance(c)
            val live = mgr.getAppWidgetIds(ComponentName(c, PetWidget::class.java)).toSet()
            renderIds(c, mgr, ids.filter { it in live }.distinct().toIntArray())
        }

        /** 잠깐 보이는 것을 걸고, ms 뒤 (그 사이 새 것이 안 왔으면) 떼고 다시 그림. after 는 뗄 때 먼저 할 일 */
        private fun play(c: Context, petId: String, show: Show, ms: Long, after: (() -> Unit)? = null) {
            val g = (gens[petId] ?: 0) + 1
            gens[petId] = g
            over[petId] = show
            renderWidgets(c, where(petId).map { it.first })
            main.postDelayed({
                PetWork.io.execute {
                    if (gens[petId] != g) return@execute
                    over.remove(petId)
                    after?.invoke()
                    renderWidgets(c, where(petId).map { it.first })
                }
            }, ms)
        }

        private fun extraOf(pack: Pack, w: String): String? {
            val l = pack.motions.keys.filter { Motions.extraWhen(it) == w }
            return if (l.isNotEmpty() && Math.random() < 0.5) l.random() else null
        }

        /** 누름 하나 처리(뒤 스레드, now = 누른 때) → 반응이 보이는 시간(ms) */
        fun tap(c: Context, petId: String, now: Long = System.currentTimeMillis()): Long {
            var at = where(petId).firstOrNull()?.second
            if (at == null) {
                renderAllSync(c)
                at = where(petId).firstOrNull()?.second ?: return 0L
            }
            val pack = at.pack
            val lay = at.lay
            val rx = WidgetPlan.react(now, touches[petId] ?: WidgetPlan.Touch(), { pack.art(it) }, { extraOf(pack, it) }, { it.random() })
            touches[petId] = rx.next
            val p = if (lay.maxShift >= 8f) pos(c, petId) else 0f
            if (rx.kind == WidgetPlan.Kind.FLEE && lay.maxShift >= 8f) {
                // 반대쪽 끝으로 쪼르르(데스크톱 '그만 찔러요'·도망)
                val to = if (p <= 0f) 1f else -1f
                val ms = move(c, petId, pack, lay, p, to, "flee", rx.say)
                Log.i(PetWork.TAG, "위젯 반응 ${pack.name}: ${rx.kind}(${pack.art("walk")}) ${rx.say ?: ""} → ${if (to > 0) "오른쪽" else "왼쪽"} 끝으로")
                return ms
            }
            // 칸이 좁아 도망갈 데가 없으면 그 자리에서 화남(없으면 시무룩)
            val art = if (rx.kind == WidgetPlan.Kind.FLEE) pack.art("angry") else rx.art
            val m = pack.motions[art] ?: pack.motions[pack.art("idle")] ?: return 0L
            val n = WidgetArt.REACT_FRAMES
            val (ms, iv) = WidgetPlan.reactTiming(m.frames, m.fps, n)
            val frames = WidgetPlan.samples(m.frames, n).map { WidgetArt.Frame(m.name, it) }
            play(c, petId, Show("r_${m.name}", frames, p, iv, rx.say), ms)
            Log.i(PetWork.TAG, "위젯 반응 ${pack.name}: ${rx.kind}(${m.name}) ${rx.say ?: ""}")
            return ms
        }

        /** from → to 로 걸어감(말풍선 say). 다 가면 자리를 to 로 정하고 쉬기 차례로 */
        private fun move(c: Context, petId: String, pack: Pack, lay: WidgetArt.Layout, from: Float, to: Float, why: String, say: String?): Long {
            val walk = pack.motions[pack.art("walk")] ?: return 0L
            val n = WidgetArt.MOVE_FRAMES
            val offs = WidgetPlan.moveOffsets(n, from, to, lay.maxShift, lay.pl.scale)
            val flip = to < from
            val frames = WidgetPlan.samples(walk.frames, n).mapIndexed { i, f -> WidgetArt.Frame(walk.name, f, offs[i], flip) }
            val iv = 150
            val ms = iv.toLong() * n
            val tag = "m_${why}_${(from * 100).roundToInt()}_${(to * 100).roundToInt()}".replace("-", "m")
            // 다 걸은 뒤 곧바로 떼어 냄(걷는 그림이 처음으로 돌아가지 않게) → 자리를 to 로
            play(c, petId, Show(tag, frames, from, iv, say), ms) { setPos(c, petId, to) }
            return ms
        }

        /** 기울기 쪽(WidgetTilt): 보이는 놀기만 펫을 그 끝으로 걸려 보냄. 칸이 좁아 못 가면 그쪽을 보고 제자리 걸음 */
        fun slide(c: Context, dir: Int) {
            if (dir == 0) return
            val to = dir.toFloat()
            val pets = Store.pets(c).associateBy { it.id }
            val done = ArrayList<String>()
            val all = HashMap<String, Seen>()
            shown.values.forEach { all.putAll(it) }
            for ((petId, seen) in all) {
                val conf = pets[petId] ?: continue
                if (WidgetPlan.clickTarget(conf).isNotEmpty()) continue
                if (seen.lay.maxShift < 8f) {
                    val walk = seen.pack.motions[seen.pack.art("walk")] ?: continue
                    val frames = WidgetPlan.samples(walk.frames, WidgetArt.MOVE_FRAMES).map { WidgetArt.Frame(walk.name, it, 0f, dir < 0) }
                    play(c, petId, Show("t_${if (dir < 0) "l" else "r"}", frames, 0f, 150, null), 150L * WidgetArt.MOVE_FRAMES)
                    done += "${seen.pack.name}(칸이 좁아 제자리)"
                    continue
                }
                val p = pos(c, petId)
                if (p != to) {
                    move(c, petId, seen.pack, seen.lay, p, to, "tilt", null)
                    done += "${seen.pack.name} 끝으로"
                }
            }
            Log.i(PetWork.TAG, "위젯 기울기 ${if (dir > 0) "오른쪽" else "왼쪽"} → ${if (done.isEmpty()) "이미 그쪽 끝" else done.joinToString()}")
        }
    }
}
