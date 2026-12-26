package kr.co.vaccorp.mypet

import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

// 오픈소스 라이선스 글 — scripts/licenses.mjs 가 만든 assets 파일이 있고, APK 에 실리는 Kotlin 표준 라이브러리 원문이 들었는지
class LicenseTest {
    @Test fun noticesInAssets() {
        val f = File("src/main/assets/THIRD-PARTY-NOTICES.txt")
        assertTrue("없음: ${f.absolutePath}", f.isFile)
        val t = f.readText()
        assertTrue(t.contains("Kotlin 표준 라이브러리") && t.contains("Apache License") && t.contains("Version 2.0"))
        assertTrue(COPYRIGHT.startsWith("©"))
    }
}
