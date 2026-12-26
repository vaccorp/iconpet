package kr.co.vaccorp.mypet

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.hypot
import kotlin.random.Random

/** 0.4.6: 감정 기호 · 일하기 여러 가지 · 날기(보는 쪽·부드러운 길) — PC 0.9.73 과 같은 규칙 */
class EmoteTest {
    @get:Rule val tmp = TemporaryFolder()

    // ---- 감정 기호

    @Test fun moodsMapToMarks() {
        assertEquals(Emote.Kind.HEART, Emote.kindOf("love"))
        assertEquals(Emote.Kind.HEART, Emote.kindOf("x-pet-purr"))
        assertEquals(Emote.Kind.ZZZ, Emote.kindOf("sleep"))
        assertEquals(Emote.Kind.TEAR, Emote.kindOf("sad"))
        assertEquals(Emote.Kind.BANG, Emote.kindOf("surprised"))
        assertEquals(Emote.Kind.ANGRY, Emote.kindOf("angry"))
        assertEquals(Emote.Kind.NOTE, Emote.kindOf("cheer"))
        assertEquals(Emote.Kind.NOTE, Emote.kindOf("dance"))
        assertEquals(null, Emote.kindOf("idle"))
        assertEquals(null, Emote.kindOf("x-solo-yawn"))
        assertEquals(null, Emote.kindOf(null))
        assertEquals(3, Emote.marksOf("dance", Emote.Kind.NOTE).size) // 춤은 음표가 하나 더
        assertEquals(2, Emote.marksOf("cheer", Emote.Kind.NOTE).size)
    }

    @Test fun marksShowOnceThenFadeWithinTwoSeconds() {
        val s = Emote.State()
        assertTrue(s.update("love", 1000L))
        assertFalse("같은 기분이 이어지면 다시 안 띄움", s.update("love", 1500L))
        assertFalse(s.update("love", 3000L))
        val hearts = s.draw(1000L + 300L, 100f, 50f, 1, 20f)
        assertTrue("하트 몇 개가 보임", hearts.isNotEmpty() && hearts.all { it.text == "♥" })
        assertTrue("1~2초 안에 사라짐", s.draw(1000L + 2000L, 100f, 50f, 1, 20f).isEmpty())
        assertFalse(s.active(1000L + 2000L))
    }

    @Test fun sleepRepeatsWhileAsleepAndStopsWhenAwake() {
        val s = Emote.State()
        assertTrue(s.update("sleep", 0L))
        assertFalse(s.update("sleep", 2000L))
        assertTrue("2.6초 뒤 되풀이", s.update("sleep", 2700L))
        assertTrue(s.update("sleep", 5400L))
        assertFalse(s.update("idle", 5500L))
        assertEquals(null, s.kindNow())
        assertFalse(s.update("idle", 9000L))
        assertTrue(s.draw(5600L, 100f, 50f, 1, 20f).isEmpty())
    }

    /** 오래 켜 두어도 느려지지 않게 — 자는 펫이 Zzz 때문에 쉬는 펫보다 두 배 자주 그리던 것 */
    @Test fun sleepMarkDoesNotAskForMoreFramesThanIdle() {
        val s = Emote.State()
        s.update("sleep", 0L)
        val idle = (1000f / Sprites.IDLE_FPS).toLong()
        assertEquals("자는 동안은 쉬기와 같은 간격", idle, s.gapMs(500L))
        assertEquals("되풀이를 기다리는 사이", null, s.gapMs(2500L))
        s.update("love", 3000L)
        assertEquals("한 번 나오는 하트는 예전처럼 초당 30번", 33L, s.gapMs(3100L))
        assertEquals(null, s.gapMs(3000L + 2000L))
    }

    @Test fun marksFollowFacingAndSize() {
        val a = Emote.marks(Emote.Kind.HEART, listOf("♥", "♥", "♥"), 600L, 200f, 80f, 1, 20f)
        val b = Emote.marks(Emote.Kind.HEART, listOf("♥", "♥", "♥"), 600L, 200f, 80f, -1, 20f)
        // 모두 같은 높이쯤에서 떠오르며 가운데 기준 좌우로 퍼짐 — 보는 쪽이 바뀌어도 한 줄은 그대로(가운데가 이미 그쪽으로 옮겨짐)
        assertEquals(a.size, b.size)
        val z1 = Emote.marks(Emote.Kind.ZZZ, listOf("z", "Z"), 900L, 200f, 80f, 1, 20f)
        val z2 = Emote.marks(Emote.Kind.ZZZ, listOf("z", "Z"), 900L, 200f, 80f, -1, 20f)
        assertEquals("잠 기호는 보는 쪽으로 번짐", (z1[1].x - 200f), -(z2[1].x - 200f), 0.01f)
        assertTrue("위로 떠오름", z1[0].y < 80f)
        val tear = Emote.marks(Emote.Kind.TEAR, listOf("💧"), 700L, 200f, 80f, 1, 20f)
        assertTrue("눈물은 떨어짐", tear[0].y > 80f)
        assertEquals(14f, Emote.size(60f, 14f, 24f), 0f)
        assertEquals(24f, Emote.size(900f, 14f, 24f), 0f)
        assertEquals(25.5f, Emote.size(170f, 14f, 30f), 0.01f)
        val still = Emote.marks(Emote.Kind.HEART, listOf("♥"), 700L, 200f, 80f, 1, 20f, reduced = true)
        assertEquals("줄이기면 안 떠오름", 80f, still[0].y, 0.01f)
    }

    // ---- 일하기 여러 가지

    @Test fun workAlternatesEvery20Seconds() {
        val none = listOf("walk", "x-solo-yawn")
        assertEquals("work", Motions.workArt(none, 0L))
        assertEquals("work", Motions.workArt(none, 55_000L))
        val ex = listOf("x-work-laptop", "x-work-brush", "x-pet-purr", "walk", "x-work-book")
        val seq = (0 until 8).map { Motions.workArt(ex, it * 20_000L + 5_000L) }
        assertEquals(listOf("work", "x-work-book", "work", "x-work-brush", "work", "x-work-laptop", "work", "x-work-book"), seq)
        assertEquals("work", Motions.workArt(ex, -5L))
    }

    @Test fun workExtraIsAccepted() {
        assertTrue(Motions.isExtra("x-work-laptop"))
        assertEquals("work", Motions.extraWhen("x-work-brush"))
        assertFalse(Motions.isExtra("x-nap-brush"))
    }

    // ---- 보는 쪽(view)

    @Test fun frontViewDoesNotFlip() {
        assertFalse(Motions.flips(1, "fly", "side"))
        assertTrue(Motions.flips(-1, "fly", "side"))
        assertFalse("앞모습은 안 뒤집음", Motions.flips(-1, "fly", "front"))
        assertTrue("안 적은 그림은 예전처럼", Motions.flips(-1, "fly", ""))
        assertTrue("더한 동작은 예전대로", Motions.flips(-1, "x-solo-spin", "front"))
        assertTrue("돌아서기도 예전대로", Motions.flips(-1, "turnin", "front"))
    }

    private fun packWith(extra: JSONObject.() -> Unit): Pack {
        val j = petJson(vscale = true)
        j.extra()
        val files = packFiles(j).toMutableMap()
        for (k in j.getJSONObject("motions").keys()) files[j.getJSONObject("motions").getJSONObject(k).getString("file")] = fakePng(j.getJSONObject("motions").getJSONObject(k).getInt("w") * 16, 512)
        val z = tmp.newFile("v${System.nanoTime()}.zip"); zipOf(z, files)
        return PackIo.import(z, tmp.newFolder(), "s9")
    }

    private fun add(j: JSONObject, id: String, vs: Double? = 0.5, view: String? = null) {
        j.getJSONObject("motions").put(id, JSONObject().put("file", "motions/$id.png").put("frames", 20).put("w", 200).put("cols", 16).put("fps", 16).put("loop", true).put("foot", 0.02).apply {
            if (vs != null) put("vscale", vs)
            if (view != null) put("view", view)
        })
    }

    @Test fun viewIsKeptFromMotionOrExtras() {
        val p = packWith {
            add(this, "fly", view = "side")
            add(this, "x-work-laptop")
            put("extras", org.json.JSONArray().put(JSONObject().put("id", "x-work-laptop").put("when", "work").put("view", "front")))
            add(this, "walk2".let { "sad" }, view = "wrong")
        }
        assertEquals("side", p.motions["fly"]?.view)
        assertEquals("front", p.motions["x-work-laptop"]?.view)
        assertEquals("값이 이상하면 안 적은 것", "", p.motions["sad"]?.view)
        assertEquals("", p.motions["idle"]?.view)
        val re = PackIo.load(p.dir)!!
        assertEquals("다시 읽어도 그대로", "side", re.motions["fly"]?.view)
    }

    @Test fun heldMotionsAreKeptWithoutBreakingScale() {
        val p = packWith {
            add(this, "turnin", vs = null)
            add(this, "turnout", vs = null)
            add(this, "wallplay", vs = null)
            add(this, "x-work-book")
        }
        for (m in listOf("turnin", "turnout", "wallplay", "x-work-book")) assertNotNull("$m 받음", p.motions[m])
        // 같은 배율 묶음 셈이 안 깨짐: 걷기는 쉬기와 같은 높이(vscale 0.5 → 1)
        assertEquals(1f, p.motions.getValue("walk").k, 0.001f)
        assertEquals(1.25f, p.motions.getValue("cheer").k, 0.001f)
    }

    // ---- 날기 길

    @Test fun soarPathBendsGently() {
        val room = Room(1400f, 2000f, 100f)
        val body = 170f
        val half = body * 0.35f
        var worst = 0.0
        var flights = 0
        for (seed in 1..8) {
            val b = Brain(Random(seed), { Motions.resolve(it, setOf("idle", "walk", "fly", "land"), emptyMap()) }, { 1f }, { it == "idle" || it == "walk" })
            b.place(300f, room.floor, room)
            var px = b.x; var py = b.y
            var pvx = 0f; var pvy = 0f
            var was = Act.IDLE
            var t = 0f
            while (t < 1500f) {
                b.step(1f / 30, room, half, body)
                val soaring = b.act == Act.SOAR
                if (soaring && was != Act.SOAR) flights++
                val vx = (b.x - px) * 30f; val vy = (b.y - py) * 30f
                if (soaring && was == Act.SOAR && hypot(vx, vy) > 5f && hypot(pvx, pvy) > 5f) {
                    var d = Math.toDegrees(atan2(vy.toDouble(), vx.toDouble()) - atan2(pvy.toDouble(), pvx.toDouble()))
                    while (d > 180) d -= 360; while (d < -180) d += 360
                    worst = maxOf(worst, abs(d))
                }
                px = b.x; py = b.y; pvx = vx; pvy = vy; was = b.act; t += 1f / 30
            }
        }
        assertTrue("날기가 몇 번 있었음($flights)", flights >= 8)
        assertTrue("한 걸음에 꺾인 가장 큰 각 ${worst}° — 25° 안", worst <= 25.0)
    }
}
