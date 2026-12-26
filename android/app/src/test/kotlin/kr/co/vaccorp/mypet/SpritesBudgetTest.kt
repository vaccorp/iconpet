package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** 풀어 둔 그림 합계 상한 — 넘으면 오래된 것부터, 쓰는 중인 것은 빼고 놓음 */
class SpritesBudgetTest {
    private fun e(key: String, bytes: Long, used: Long, inUse: Boolean = false) = SpritesBudget.Entry(key, bytes, used, inUse)

    @Test fun overBudgetDropsOldestFirst() {
        val list = listOf(e("a", 40, 300), e("b", 40, 100), e("c", 40, 200))
        assertEquals(listOf("b"), SpritesBudget.pickDrops(list, 100))
        assertEquals(listOf("b", "c"), SpritesBudget.pickDrops(list, 50))
    }

    @Test fun inUseAndJustAddedAreKept() {
        val list = listOf(e("a", 40, 100, inUse = true), e("b", 40, 200), e("new", 40, 50, inUse = true))
        assertEquals(listOf("b"), SpritesBudget.pickDrops(list, 100))
    }

    @Test fun onlyInUseOverBudgetDropsNothing() {
        val list = listOf(e("a", 80, 100, inUse = true), e("b", 80, 200, inUse = true))
        assertTrue(SpritesBudget.pickDrops(list, 100).isEmpty())
    }

    @Test fun restKeepsOnlyWhatIsDrawnOrJustUsed() {
        // 안 보인 지 5초: 지금 그리던 a 와 알람 화면이 방금 쓴 d 만 남고 나머지는 합계와 상관없이 놓음
        val list = listOf(e("a", 40, 1_000, inUse = true), e("b", 40, 1_000), e("c", 1, 500), e("d", 40, 5_900))
        assertEquals(listOf("b", "c"), SpritesBudget.pickRest(list, 6_000, 3_000))
        assertTrue(SpritesBudget.pickRest(listOf(e("a", 40, 0, inUse = true)), 99_000, 3_000).isEmpty())
    }

    @Test fun withinBudgetDropsNothing() {
        val list = listOf(e("a", 40, 100), e("b", 40, 200))
        assertTrue(SpritesBudget.pickDrops(list, 100).isEmpty())
    }

    @Test fun oneMotionFitsTheMemoryItMayUse() {
        val mb = 1024L * 1024
        // 보통 펫(220×256 칸 80장, 250% 크기)은 그대로
        assertEquals(1, SpritesBudget.stepWithin(1, 80, 541L * 630 * 4, 256 * mb))
        assertEquals(2, SpritesBudget.stepWithin(2, 80, 541L * 630 * 4, 256 * mb))
        // 넓고 낮은 칸(2048×16)을 252 높이로 늘린 240장 — 다 풀면 7GB 넘음 → 들어갈 만큼만
        val cell = 32256L * 252 * 4
        val step = SpritesBudget.stepWithin(1, 240, cell, 256 * mb)
        assertTrue("$step", (240 + step - 1) / step * cell <= 256 * mb)
        // 칸 하나도 안 들어가면 풀지 않음
        assertEquals(0, SpritesBudget.stepWithin(1, 1, 300 * mb, 256 * mb))
    }
}
