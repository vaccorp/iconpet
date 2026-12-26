package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Test

/** 밖에서 들어온 펫: 사람이 고른 것은 바로, 다른 앱이 보낸 것은 묻고 */
class IncomingTest {
    private fun s(pkg: String?, system: Boolean = false, browser: Boolean = false, chosen: Boolean = false) = Incoming.Sender(pkg, system, browser, chosen)

    @Test fun packFile() {
        for (p in listOf("com.google.android.documentsui", "com.android.documentsui", "com.sec.android.app.myfiles", "com.google.android.apps.nbu.files")) {
            assertEquals("$p 폰에 든 파일 앱", false, Incoming.askFile(s(p, system = true)))
            assertEquals("$p 이름만 같은 앱", true, Incoming.askFile(s(p)))
        }
        assertEquals("모르는 앱", true, Incoming.askFile(s(null)))
        assertEquals("다른 앱", true, Incoming.askFile(s("t.probe")))
        assertEquals("폰에 들었어도 파일 앱이 아니면", true, Incoming.askFile(s("com.android.shell", system = true)))
        assertEquals("브라우저의 내려받기 알림", true, Incoming.askFile(s("com.android.chrome", system = true, browser = true, chosen = true)))
    }

    @Test fun galleryLink() {
        assertEquals("폰에 든 브라우저", false, Incoming.askLink(s("com.sec.android.app.sbrowser", system = true, browser = true)))
        assertEquals("사람이 정한 기본 브라우저", false, Incoming.askLink(s("org.mozilla.firefox", browser = true, chosen = true)))
        assertEquals("브라우저인 척하는 앱", true, Incoming.askLink(s("t.probe", browser = true)))
        assertEquals("모르는 앱", true, Incoming.askLink(s(null)))
        assertEquals("다른 앱", true, Incoming.askLink(s("t.probe")))
        assertEquals("폰에 들었어도 브라우저가 아니면", true, Incoming.askLink(s("com.android.shell", system = true)))
    }
}
