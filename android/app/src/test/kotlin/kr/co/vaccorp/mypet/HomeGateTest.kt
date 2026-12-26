package kr.co.vaccorp.mypet

import kr.co.vaccorp.mypet.HomeGate.Companion.DESTROYED
import kr.co.vaccorp.mypet.HomeGate.Companion.PAUSED
import kr.co.vaccorp.mypet.HomeGate.Companion.RESUMED
import kr.co.vaccorp.mypet.HomeGate.Companion.STOPPED
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 홈(런처)이 확실히 맨 위일 때만 펫이 보이는지 — 애매하면 숨김 */
class HomeGateTest {
    private val launcher = "com.sec.android.app.launcher"
    private val home = "$launcher/com.sec.android.app.launcher.activities.LauncherActivity"
    private var t = 1000L
    private fun ev(type: Int, who: String) = HomeGate.Ev(type, who.substringBefore('/'), who.substringAfter('/', ""), t++)
    private fun gate(vararg evs: Pair<Int, String>) = HomeGate(setOf(launcher)).also { g -> evs.forEach { g.feed(ev(it.first, it.second)) } }

    @Test fun hiddenUntilHomeSeen() {
        assertFalse(HomeGate(setOf(launcher)).home())
        assertFalse(HomeGate(emptySet()).also { it.feed(ev(RESUMED, home)) }.home())
        assertTrue(gate(RESUMED to home).home())
    }

    @Test fun openingAppHidesAtHomePause() {
        val g = gate(RESUMED to home)
        // 아이콘을 누름 → 런처가 먼저 멈춤(앱이 앞에 나오기 전) — 이때 이미 숨김
        g.feed(ev(PAUSED, home))
        assertFalse(g.home())
        g.feed(ev(RESUMED, "com.android.settings/.Settings"))
        assertFalse(g.home())
        assertEquals("com.android.settings", g.front())
        g.feed(ev(STOPPED, home))
        assertFalse(g.home())
    }

    @Test fun backHomeShowsAfterAppPaused() {
        val g = gate(RESUMED to home, PAUSED to home, RESUMED to "a.b/.Main", STOPPED to home)
        g.feed(ev(PAUSED, "a.b/.Main"))
        assertFalse(g.home()) // 앱은 멈췄지만 홈이 아직 앞에 안 나옴
        g.feed(ev(RESUMED, home))
        assertTrue(g.home())
        g.feed(ev(STOPPED, "a.b/.Main"))
        assertTrue(g.home())
    }

    @Test fun popupWindowOverHomeHides() {
        // 팝업 보기·작은 창: 홈과 다른 앱이 함께 앞에 있음 → 숨김
        val g = gate(RESUMED to home, RESUMED to "c.d/.Chat")
        assertFalse(g.home())
        g.feed(ev(DESTROYED, "c.d/.Chat"))
        assertTrue(g.home())
    }

    @Test fun ownScreenOverHomeHides() {
        val g = gate(RESUMED to home, PAUSED to home, RESUMED to "kr.co.vaccorp.mypet/.MenuActivity")
        assertFalse(g.home())
    }

    @Test fun settingsFallbackHomeIsNotHome() {
        // 설정 앱도 CATEGORY_HOME(FallbackHome)을 갖지만 기본 홈이 아니면 홈 목록에 넣지 않음 — 설정 위에서 숨어야 함
        val g = HomeGate(setOf(launcher))
        g.feed(ev(RESUMED, home)); g.feed(ev(PAUSED, home))
        g.feed(ev(RESUMED, "com.android.settings/.FallbackHome"))
        assertFalse(g.home())
    }

    @Test fun launcherRecreatedKeepsHome() {
        // 폴드 접고 폄: 런처 화면이 멈춤·내려감·새로 나옴
        val g = gate(RESUMED to home, PAUSED to home, STOPPED to home, DESTROYED to home)
        assertFalse(g.home())
        g.feed(ev(RESUMED, home))
        assertTrue(g.home())
    }

    @Test fun dedupSkipsRereadEvents() {
        val d = EvDedup()
        val e1 = HomeGate.Ev(RESUMED, launcher, "x", 5000)
        val e2 = HomeGate.Ev(PAUSED, launcher, "x", 5000)
        assertTrue(d.fresh(e1, 0))
        assertFalse(d.fresh(e1, 2500)) // 겹쳐 다시 읽음
        assertTrue(d.fresh(e2, 2500)) // 같은 때 다른 이벤트
        // 오래된 기억은 버려도 새 읽기 창보다 이른 것이라 다시 안 들어옴
        repeat(100) { d.fresh(HomeGate.Ev(RESUMED, "p$it", "", 9000L + it), 8000) }
        assertTrue(d.fresh(HomeGate.Ev(RESUMED, launcher, "x", 20000), 18000))
    }
}
