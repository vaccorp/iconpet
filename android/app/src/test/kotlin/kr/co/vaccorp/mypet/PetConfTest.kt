package kr.co.vaccorp.mypet

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Test

class PetConfTest {
    @Test fun sizeIsSavedAndRead() {
        val c = PetConf("p1", "rooki", size = 150)
        assertEquals(150, PetConf.of(JSONObject(c.json().toString())).size)
    }

    @Test fun oldSavesWithoutSizeAre100() {
        // 0.2.0 에서 저장한 펫(크기 칸 없음)은 그대로 100%
        val old = JSONObject().put("id", "p1").put("pack", "rooki").put("mode", "play")
        assertEquals(PetConf.SIZE_DEFAULT, PetConf.of(old).size)
    }

    @Test fun newIdSkipsUsedOnes() {
        // 같은 밀리초에 펫 둘을 더하면 id 가 같았음(에뮬레이터 시험: "모든 펫" 크기가 두 마리만 바뀜)
        val a = Store.freeId(emptySet())
        val b = Store.freeId(setOf(a))
        val c = Store.freeId(setOf(a, b))
        assertEquals(3, setOf(a, b, c).size)
    }

    @Test fun sizeStaysInRange() {
        assertEquals(PetConf.SIZE_MIN, PetConf.of(JSONObject().put("id", "a").put("pack", "b").put("size", 5)).size)
        assertEquals(PetConf.SIZE_MAX, PetConf.of(JSONObject().put("id", "a").put("pack", "b").put("size", 900)).size)
        assertEquals(120, PetConf.clampSize(120))
    }
}
