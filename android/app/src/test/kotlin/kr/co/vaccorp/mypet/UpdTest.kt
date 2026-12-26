package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.security.MessageDigest

/** 스스로 새 판 받기(Update.kt)의 판 정보 읽기·받을지 판단·주소·받은 파일 확인 */
class UpdTest {
    private val cert = "d3c9e951d89439b68740fb7d4ffead82ca04f7a4b6772cdb1b270d154cfed7bf"
    private val sha = "a".repeat(64)
    private fun json(
        version: String = "0.2.7", code: Long = 12, pkg: String = "kr.co.vaccorp.mypet.mac",
        file: String = "mypet-android-0.2.7.apk", size: Long = 360_000, sha256: String = sha, c: String = cert,
    ) = """{"version":"$version","code":$code,"package":"$pkg","file":"$file","size":$size,"sha256":"$sha256","cert":"$c"}"""

    @Test fun 판정보_읽기() {
        val i = Upd.parse(json())
        assertNotNull(i)
        assertEquals("0.2.7", i!!.version)
        assertEquals(12L, i.code)
        assertEquals("kr.co.vaccorp.mypet.mac", i.pkg)
        assertEquals("mypet-android-0.2.7.apk", i.file)
        assertEquals(cert, i.cert)
        // 대문자 지문도 소문자로
        assertEquals(cert, Upd.parse(json(c = cert.uppercase()))!!.cert)
    }

    @Test fun 이상한_판정보는_받지_않음() {
        assertNull(Upd.parse("<html>로그인</html>"))
        assertNull(Upd.parse("{}"))
        assertNull(Upd.parse(json(version = "0.2")))
        assertNull(Upd.parse(json(code = 0)))
        assertNull(Upd.parse(json(pkg = "mac")))
        // 파일 이름으로 다른 경로를 가리키지 못하게
        assertEquals("iconpet-android-0.2.7.apk", Upd.parse(json(file = "iconpet-android-0.2.7.apk"))?.file) // 새 이름
        assertNull(Upd.parse(json(file = "other-android-0.2.7.apk")))
        assertNull(Upd.parse(json(file = "../mypet-android-0.2.7.apk")))
        assertNull(Upd.parse(json(file = "mypet-android-0.2.7.apk/x")))
        assertNull(Upd.parse(json(file = "other.apk")))
        assertNull(Upd.parse(json(file = "https://evil.example/mypet-android-0.2.7.apk")))
        assertNull(Upd.parse(json(size = 0)))
        assertNull(Upd.parse(json(size = Upd.MAX_APK + 1)))
        assertNull(Upd.parse(json(sha256 = "abc")))
        assertNull(Upd.parse(json(c = "zz".repeat(32))))
    }

    @Test fun 받을지_판단() {
        val i = Upd.parse(json())!!
        val pkg = "kr.co.vaccorp.mypet.mac"
        val now = 1_000_000_000_000L
        assertTrue(Upd.wanted(i, 11, pkg, cert, null, now, manual = false))
        // 같은 판·낮은 판은 안 받음
        assertFalse(Upd.wanted(i, 12, pkg, cert, null, now, manual = false))
        assertFalse(Upd.wanted(i, 13, pkg, cert, null, now, manual = true))
        // 다른 앱 이름(폰의 CI 판 kr.co.vaccorp.mypet 등)·다른 서명은 안 받음 — 깔리지 않고 덮어 깔기가 깨짐
        assertFalse(Upd.wanted(i, 11, "kr.co.vaccorp.mypet", cert, null, now, manual = true))
        assertFalse(Upd.wanted(i, 11, pkg, "b".repeat(64), null, now, manual = true))
        assertTrue(Upd.wanted(i, 11, pkg, cert.uppercase(), null, now, manual = false))
        // 같은 판을 방금 받다 안 됨 → 6시간 기다림, 사람이 누르면 바로
        val tried = "12 ${now - 60_000}"
        assertFalse(Upd.wanted(i, 11, pkg, cert, tried, now, manual = false))
        assertTrue(Upd.wanted(i, 11, pkg, cert, tried, now, manual = true))
        assertTrue(Upd.wanted(i, 11, pkg, cert, "12 ${now - Upd.RETRY_SAME_MS}", now, manual = false))
        // 다른 판을 받다 안 된 것은 이 판과 상관없음
        assertTrue(Upd.wanted(i, 11, pkg, cert, "13 ${now - 60_000}", now, manual = false))
        // 시계가 뒤로 감(미래 시각) → 기다리지 않음
        assertTrue(Upd.wanted(i, 11, pkg, cert, "12 ${now + 60_000}", now, manual = false))
        assertTrue(Upd.wanted(i, 11, pkg, cert, "엉망", now, manual = false))
    }

    @Test fun 주소() {
        // 아이콘펫 주소 먼저, GitHub 다음(PC 판 update.rs 와 같은 자리)
        assertEquals(listOf("https://iconpet.co.kr/app/releases", "https://github.com/vaccorp/mypet-releases/releases"), Upd.bases(null))
        assertEquals("https://github.com/vaccorp/mypet-releases/releases/download/android/mypet-android.json", Upd.jsonUrl(Upd.BASES[1]))
        assertEquals("https://iconpet.co.kr/app/releases/download/android/mypet-android-0.2.7.apk", Upd.apkUrl(Upd.BASES[0], Upd.parse(json())!!))
        // 시험 주소는 이 기기 안만
        assertEquals(listOf("http://127.0.0.1:8765"), Upd.bases("http://127.0.0.1:8765/"))
        assertEquals(listOf("http://localhost:8765/r"), Upd.bases("http://localhost:8765/r"))
        assertEquals(Upd.BASES, Upd.bases("http://10.0.2.2:8765"))
        assertEquals(Upd.BASES, Upd.bases("https://evil.example"))
        assertEquals(Upd.BASES, Upd.bases("http://127.0.0.1.evil.example:80"))
        assertEquals(Upd.BASES, Upd.bases(""))
    }

    @Test fun 받은_파일_확인() {
        val f = File.createTempFile("upd", ".apk")
        try {
            val body = "PK".toByteArray() + ByteArray(1000) { (it % 7).toByte() }
            f.writeBytes(body)
            val h = MessageDigest.getInstance("SHA-256").digest(body).joinToString("") { "%02x".format(it) }
            val ok = Upd.parse(json(size = body.size.toLong(), sha256 = h))!!
            assertTrue(Upd.verify(f, ok))
            assertEquals(h, Upd.sha256(f))
            // 크기·sha256·머리가 하나라도 다르면 안 씀
            assertFalse(Upd.verify(f, ok.copy(size = body.size + 1L)))
            assertFalse(Upd.verify(f, ok.copy(sha256 = sha)))
            f.writeBytes("MZ".toByteArray() + body.copyOfRange(2, body.size))
            assertFalse(Upd.verify(f, ok))
            assertFalse(Upd.verify(File(f.path + ".없음"), ok))
        } finally {
            f.delete()
        }
    }

    @Test(expected = java.io.IOException::class) fun 판정보가_너무_크면_멈춤() {
        Upd.readMax(java.io.ByteArrayInputStream(ByteArray(Upd.MAX_JSON + 10)), Upd.MAX_JSON)
    }
    @Test fun 안_된_까닭을_사람_말로() {
        assertEquals("인터넷에 닿지 못했어요", Upd.reason(java.net.UnknownHostException("iconpet.co.kr")))
        assertEquals("서버가 늦게 답했어요", Upd.reason(java.net.SocketTimeoutException("timeout")))
        assertEquals("서버가 HTTP 404를 돌려줬어요", Upd.reason(java.io.IOException("HTTP 404")))
        assertEquals("받은 크기가 다름(1 ≠ 2)", Upd.reason(java.io.IOException("받은 크기가 다름(1 ≠ 2)")))
        assertEquals("연결이 중간에 끊겼어요", Upd.reason(java.net.SocketException("Connection reset")))
        assertEquals("알 수 없는 오류예요", Upd.reason(IllegalStateException("some english detail")))
        assertEquals("알 수 없는 오류예요", Upd.reason(IllegalStateException()))
    }
}
