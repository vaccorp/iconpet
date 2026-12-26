package kr.co.vaccorp.mypet

import java.util.Locale

/**
 * 화면 글 언어(0.4.4) — 폰 언어를 따라감. PC 앱(ui/i18n.json)과 같은 묶음: 한국어 · 그 밖은 영어.
 * 글마다 tr("한국어", "English") 로 두 말을 나란히 적음(사전 키가 어긋날 일 없음, 자리 값은 Kotlin 문자열 그대로).
 * 앱 이름·위젯 설명처럼 시스템이 읽는 글은 res/values(영어) · res/values-ko(한국어).
 * 펫 이름·사람이 적은 글은 바꾸지 않음. 안드로이드 부품 없음(단위 시험).
 */
object I18n {
    /** 시험에서만 정해 둠(null 이면 폰 언어) */
    @Volatile var force: String? = null

    /** 지금 화면 말이 한국어인지 — 앱별 언어(안드로이드 13+)를 고르면 그 말이 Locale 기본값으로 들어옴 */
    val ko: Boolean get() = (force ?: Locale.getDefault().language) == "ko"
}

/** 화면 글 한 줄: 폰 언어가 한국어면 ko, 아니면 en */
fun tr(ko: String, en: String): String = if (I18n.ko) ko else en
