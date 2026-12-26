package kr.co.vaccorp.mypet

/**
 * 홈 화면(런처)이 확실히 맨 위인지.
 * 사용 정보 이벤트 흐름(앞에 나옴·멈춤·내려감·잠금)을 차례로 넣어 지금 앞에 나와 있는 화면(resumed) 묶음을 셈 —
 * 그 묶음이 비지 않고 모두 홈 앱일 때만 '홈'. 처음(아직 아무것도 못 봄)·홈 아닌 화면이
 * 하나라도 앞에 있으면(작은 창·팝업 보기 포함) 숨김. 안드로이드 부품 없음(단위 시험).
 *
 * 예전(0.2.4~0.2.9)은 1.5초마다 '마지막으로 앞에 나온 앱' 하나만 보고, 모르면·권한이 없으면 보였음 → 앱을 열고 1.5초 넘게
 * 펫이 그 앱 위에 남고, 멈춤(PAUSED)을 안 봐서 홈이 멈춘 뒤에도 '홈'으로 셈, 설정 앱(FallbackHome)도 홈 목록에 들어감.
 */
class HomeGate(val homes: Set<String>) {
    /** 사용 정보 이벤트 하나(type = UsageEvents.Event 값, cls = 화면 이름 — 없으면 빈 값, at = 밀리초) */
    data class Ev(val type: Int, val pkg: String, val cls: String, val at: Long)

    /** 지금 앞에 나와 있는 화면("패키지/화면" → 나온 때) */
    private val resumed = LinkedHashMap<String, Long>()
    /** 홈이 앞에 나온 것을 한 번이라도 봤는지(못 봤으면 숨김) */
    private var sawHome = false

    fun feed(e: Ev) {
        val k = e.pkg + "/" + e.cls
        when (e.type) {
            RESUMED -> { resumed.remove(k); resumed[k] = e.at; if (e.pkg in homes) sawHome = true }
            PAUSED, STOPPED, DESTROYED -> resumed.remove(k)
        }
    }

    /** 홈 화면만 앞에 있음이 확실함 */
    fun home(): Boolean = sawHome && resumed.isNotEmpty() && resumed.keys.all { it.substringBefore('/') in homes }

    /** 숨긴 까닭(기록·시험용) */
    fun why(): String = when {
        homes.isEmpty() -> "홈 앱을 모름"
        !sawHome -> "아직 홈을 못 봄"
        resumed.isEmpty() -> "앞 화면 모름"
        home() -> "홈"
        else -> "앞 " + front()
    }

    /** 앞에 있는 홈 아닌 패키지 가운데 마지막에 나온 것(없으면 빈 값) */
    fun front(): String = resumed.keys.lastOrNull { it.substringBefore('/') !in homes }?.substringBefore('/') ?: ""

    companion object {
        // android.app.usage.UsageEvents.Event 값(안드로이드 10+). 잠금 화면·화면 꺼짐은 서비스가 KeyguardManager·PowerManager 로
        // 그때그때 봄(잠금 없는 폰은 잠금 풂 이벤트가 안 와서 이벤트로 셈하면 숨은 채 남음). 잠기면 홈도 멈춤(PAUSED)이라 여기서도 숨음
        const val RESUMED = 1
        const val PAUSED = 2
        const val STOPPED = 23
        const val DESTROYED = 24
    }
}

/**
 * 이벤트를 겹쳐 읽어도 한 번만 넣게(사용 정보는 이벤트를 뒤 스레드에서 적어, 앞서 읽은 끝보다 이른 때의 이벤트가 늦게 보이기도 함 —
 * 그래서 매번 MARGIN_MS 앞부터 다시 읽고 본 것은 거름).
 */
class EvDedup {
    private val seen = HashMap<String, Long>()

    /** 처음 보는 이벤트면 true. readFrom = 이번에 읽기 시작한 때(그보다 이른 기억은 버림) */
    fun fresh(e: HomeGate.Ev, readFrom: Long): Boolean {
        if (seen.size > 64) seen.values.removeAll { it < readFrom }
        return seen.put("${e.at}|${e.type}|${e.pkg}|${e.cls}", e.at) == null
    }

    companion object {
        const val MARGIN_MS = 2_500L
    }
}
