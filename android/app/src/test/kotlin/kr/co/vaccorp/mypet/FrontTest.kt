package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 0.4.2 첫 화면 다시 짜기 단위 시험: 다닐 자리 네모 잡기(밖을 눌러도 안 바뀜) · 같은 펫 한 번만(PackDedupe) · 빼기 확인 글(을/를).
 */
class FrontTest {
    // 네모 (100,100)-(300,500), 모서리 잡는 거리 28
    private fun g(x: Float, y: Float) = AreaMath.grip(100f, 100f, 300f, 500f, x, y, 28f)

    @Test fun 다닐자리_모서리_안_밖() {
        assertEquals(0, g(105f, 104f))   // 왼위
        assertEquals(1, g(296f, 110f))   // 오른위
        assertEquals(2, g(110f, 490f))   // 왼아래
        assertEquals(3, g(320f, 515f))   // 오른아래(틀 밖이어도 손잡이 거리 안)
        assertEquals(AreaMath.GRIP_MOVE, g(200f, 300f))
        // 네모 밖 = 아무것도 안 잡음(0.4.1 은 여기서 새 네모를 그리고 손을 떼면 바로 저장해 자리가 흐트러졌음)
        assertEquals(AreaMath.GRIP_NONE, g(40f, 300f))
        assertEquals(AreaMath.GRIP_NONE, g(200f, 700f))
        assertEquals(AreaMath.GRIP_NONE, g(200f, 20f))
    }

    private fun i(id: String, name: String, n: Int) = PackDedupe.Info(id, name, n)

    @Test fun 같은_공식_펫은_새_판_하나만() {
        // 예전 판을 쓰던 폰(0.4.1): 앱에 든 냥키·루키·멍키(12동작) + 예전 판이 서버에서 받은 같은 펫(23·24동작)
        val plan = PackDedupe.plan(listOf(
            i("b-nyangky", "냥키", 12), i("s101", "냥키", 23),
            i("b-rooki", "루키", 12), i("s102", "루키", 24),
            i("b-mungky", "멍키", 12), i("s103", "멍키", 23),
            i("s104", "복댕이", 25), i("s105", "판다", 23), i("s106", "호랑이", 23), i("s107", "호롱이", 21),
        ))
        assertEquals(mapOf("b-nyangky" to "s101", "b-rooki" to "s102", "b-mungky" to "s103"), plan)
    }

    @Test fun 동작_수가_같으면_앱에_든_펫() {
        assertEquals(mapOf("s9" to "b-mungky"), PackDedupe.plan(listOf(i("b-mungky", "멍키", 12), i("s9", "멍키", 12))))
        // 기본 펫을 이미 정리했으면 받은 것끼리 — 많은 쪽
        assertEquals(mapOf("s4" to "s3"), PackDedupe.plan(listOf(i("s3", "냥키", 23), i("s4", "냥키", 12))))
    }

    @Test fun 사람이_넣은_펫과_다른_이름은_그대로() {
        // 파일로 넣은 '루키'는 사람이 따로 만든 펫일 수 있음 — 이름이 같아도 그대로
        assertTrue(PackDedupe.plan(listOf(i("b-rooki", "루키", 12), i("f1a2b", "루키", 30))).isEmpty())
        // 공식 펫이 아닌 같은 이름 둘(각자 만든 펫)도 그대로
        assertTrue(PackDedupe.plan(listOf(i("s1", "복댕이", 25), i("s2", "복댕이", 20))).isEmpty())
        assertTrue(PackDedupe.plan(listOf(i("b-rooki", "루키", 12))).isEmpty())
        assertEquals("앱에 든 펫", PackDedupe.source("b-rooki"))
        assertEquals("예전 판에서 받은 펫", PackDedupe.source("s101"))
        assertEquals("파일로 넣은 펫", PackDedupe.source("f1a2b"))
    }

    @Test fun 빼기_확인_글_받침() {
        assertEquals("냥키를", Ui.eulReul("냥키"))
        assertEquals("복댕이를", Ui.eulReul("복댕이"))
        assertEquals("판다를", Ui.eulReul("판다"))
        assertEquals("호랑이를", Ui.eulReul("호랑이"))
        assertEquals("곰돌을", Ui.eulReul("곰돌"))
        assertEquals("Max를", Ui.eulReul("Max"))
    }
}
