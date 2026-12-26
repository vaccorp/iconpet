package kr.co.vaccorp.mypet

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** 0.4.3 갤러리에서 받기: 목록 읽기(iconpet.co.kr/app/gallery 모양) · 한 줄 글 · 받는 중 글 · 묶음 id */
class GalleryTest {
    // 실제 목록과 같은 모양(판다·호랑이) + 빼야 할 것들
    private val json = """
        {"total":5,"offset":0,"next":48,"pets":[
          {"id":"upfdcf1cdv20","name":"판다","creator":"아이콘펫","source":"AI 생성으로 만들었어요","summary":"","tags":["판다"],
           "shared_at":"2026-12-16","motion_count":28,
           "cover":{"id":"idle","url":"/app/gallery/upfdcf1cdv20/motion/idle","cols":16,"rows":3,"frames":40,"fps":16,"loop":true},
           "pack_url":"/app/gallery/upfdcf1cdv20/pack.zip"},
          {"id":"upmppzxt7lug","name":"호랑이","creator":"","source":"","motion_count":28,"cover":null,
           "pack_url":"https://iconpet.co.kr/app/gallery/upmppzxt7lug/pack.zip"},
          {"id":"../etc","name":"나쁜 id","pack_url":"/app/gallery/x/pack.zip"},
          {"id":"far","name":"다른 곳","pack_url":"https://evil.example/pack.zip"},
          {"id":"noname","name":"  ","pack_url":"/app/gallery/noname/pack.zip"}
        ]}
    """.trimIndent()

    // 사이트 단추는 첫 화면, 앱이 받는 목록 주소는 그대로
    @Test fun 사이트_단추는_첫_화면() {
        assertEquals("https://iconpet.co.kr/", Gallery.SITE)
        assertEquals("https://iconpet.co.kr", Gallery.BASE)
        assertEquals("/app/gallery", Gallery.PAGE)
    }

    @Test fun 목록_읽기() {
        val p = Gallery.parse(json)
        assertEquals(5, p.total)
        assertEquals(48, p.next)
        assertEquals(listOf("판다", "호랑이"), p.pets.map { it.name })
        val panda = p.pets[0]
        assertEquals("https://iconpet.co.kr/app/gallery/upfdcf1cdv20/pack.zip", panda.pack)
        assertEquals("https://iconpet.co.kr/app/gallery/upfdcf1cdv20/motion/idle", panda.cover)
        assertEquals(16, panda.cols)
        assertEquals(3, panda.rows)
        assertEquals(28, panda.motions)
        // 보여 줄 그림이 없으면 null, 칸 수는 1
        assertNull(p.pets[1].cover)
        assertEquals(1, p.pets[1].cols)
        // 끝 쪽(next null) · 빈 목록
        assertNull(Gallery.parse("""{"total":2,"offset":0,"next":null,"pets":[]}""").next)
        assertTrue(Gallery.parse("""{"pets":[]}""").pets.isEmpty())
    }

    @Test fun 주소는_우리_갤러리만() {
        assertEquals("https://iconpet.co.kr/app/gallery/a/pack.zip", Gallery.url("/app/gallery/a/pack.zip"))
        assertNull(Gallery.url("//evil.example/x"))
        assertNull(Gallery.url("https://evil.example/app/gallery/a/pack.zip"))
        assertNull(Gallery.url(""))
        assertEquals("https://iconpet.co.kr/app/gallery?offset=48", Gallery.listUrl(48))
    }

    @Test fun 한_줄_글() {
        val p = Gallery.parse(json).pets
        assertEquals("아이콘펫 · AI 생성으로 만들었어요 · 동작 28개", Gallery.sub(p[0], have = false))
        assertEquals("✓ 폰에 있음 · 아이콘펫 · AI 생성으로 만들었어요 · 동작 28개", Gallery.sub(p[0], have = true))
        // 만든 이·출처가 비면 빼고
        assertEquals("동작 28개", Gallery.sub(p[1], have = false))
        assertEquals("받는 중 50% · 11.4/22.8MB", Gallery.progress(11_943_936, 23_887_872))
        assertEquals("받는 중 0% · 0.0/22.8MB", Gallery.progress(0, 23_887_872))
        assertEquals("받는 중 3.0MB", Gallery.progress(3_145_728, -1))
    }

    @Test fun 묶음_id와_출처() {
        assertEquals("gupfdcf1cdv20", Gallery.packId("upfdcf1cdv20"))
        assertTrue(Gallery.fromGallery("gupfdcf1cdv20"))
        assertFalse(Gallery.fromGallery("g"))
        assertFalse(Gallery.fromGallery("b-rooki"))
        assertEquals("갤러리에서 받은 펫", PackDedupe.source("gupfdcf1cdv20"))
        // 갤러리 펫은 같은 이름 정리(PackDedupe)에 들지 않음 — 사람이 고른 펫
        assertTrue(PackDedupe.plan(listOf(PackDedupe.Info("b-rooki", "루키", 12), PackDedupe.Info("gabc", "루키", 30))).isEmpty())
    }

    // 0.4.4 공식 펫 맨 앞 · 판 값 · 같은 펫 찾기 · 큰 모습 동작 · 영어 글
    private val OFF = """{"total":3,"offset":0,"next":null,"pets":[
      {"id":"upfdcf1cdv20","name":"판다","pack_url":"/app/gallery/upfdcf1cdv20/pack.zip","cover":{"url":"/app/gallery/upfdcf1cdv20/motion/idle","cols":16,"rows":3,"frames":40,"fps":16,"loop":true}},
      {"id":"refbok","name":"복댕이","official":true,"version":"2f6161d1be","pack_url":"/app/gallery/refbok/pack.zip","cover":{"url":"/app/gallery/refbok/motion/idle","cols":16,"rows":5,"frames":80,"fps":16}},
      {"id":"refrooki","name":"루키","official":true,"version":"bcfbb142b1","pack_url":"/app/gallery/refrooki/pack.zip","cover":{"url":"/app/gallery/refrooki/motion/idle","cols":16,"rows":5,"frames":80,"fps":16}}
    ]}"""

    @Test fun 공식_펫이_맨_앞_판_값() {
        val p = Gallery.parse(OFF)
        assertEquals(listOf("복댕이", "루키", "판다"), p.pets.map { it.name })
        val bok = p.pets[0]
        assertTrue(bok.official)
        assertEquals("2f6161d1be", bok.ver)
        assertEquals(80, bok.frames)
        assertEquals(16f, bok.fps)
        assertFalse(p.pets[2].official)
        assertEquals("", p.pets[2].ver)
        assertEquals(40, p.pets[2].frames)
    }

    @Test fun 폰의_같은_공식_펫() {
        val rooki = Gallery.parse(OFF).pets[1]
        assertTrue(Official.same("b-rooki", "루키", rooki))       // 앱에 든 기본 펫
        assertTrue(Official.same("s12", "루키", rooki))           // 예전 판이 받은 묶음
        assertTrue(Official.same("grefrooki", "루키", rooki))     // 갤러리에서 받은 공식 펫
        assertFalse(Official.same("f1a2b3", "루키", rooki))       // 파일로 넣은 같은 이름 펫은 사람이 따로 만든 펫
        assertFalse(Official.same("b-nyangky", "냥키", rooki))
        val panda = Gallery.parse(OFF).pets[2]
        assertFalse(Official.same("gupfdcf1cdv20", "판다", panda)) // 공식 펫이 아니면 판 바꾸기 없음
    }

    @Test fun 큰_모습_동작들() {
        val c = Gallery.parseClips("""{"pet":{"id":"refbok","motions":[
          {"id":"hello","url":"/app/gallery/refbok/motion/hello","cols":16,"rows":2,"frames":24,"fps":16,"loop":true},
          {"id":"bad","url":"https://evil.example/x.png","cols":1,"rows":1,"frames":1},
          {"id":"cheer","url":"/app/gallery/refbok/motion/cheer","cols":16,"rows":5,"frames":999,"fps":0}]}}""")
        assertEquals(listOf("hello", "cheer"), c.map { it.id })
        assertEquals(80, c[1].frames) // 칸 수보다 많으면 칸 수까지
        assertEquals(1f, c[1].fps)
    }

    @Test fun 영어_폰() {
        I18n.force = "en"
        try {
            val g = Gallery.parse(OFF).pets[2]
            assertEquals("✓ On this phone", Gallery.sub(g, true))
            assertEquals("Downloading 50% · 1.0/2.0MB", Gallery.progress(1048576, 2097152))
            assertEquals("From the gallery", PackDedupe.source("gabc"))
        } finally {
            I18n.force = null
        }
        assertEquals("갤러리에서 받은 펫", PackDedupe.source("gabc"))
    }

    // 0.4.5 사이트 [폰 앱에 넣기] → iconpet://pet/<id> · 한 마리 정보
    @Test fun 넘김_주소에서_id() {
        assertEquals("upfdcf1cdv20", Gallery.linkId("iconpet://pet/upfdcf1cdv20"))
        assertEquals("refbok", Gallery.linkId(" iconpet://pet/refbok/ "))
        assertEquals("upmppzxt7lug", Gallery.linkId("iconpet://pet/upmppzxt7lug?from=site#x"))
        assertNull(Gallery.linkId(null))
        assertNull(Gallery.linkId("iconpet://pet/"))
        assertNull(Gallery.linkId("iconpet://pet/../etc"))
        assertNull(Gallery.linkId("iconpet://pet/a/b"))
        assertNull(Gallery.linkId("iconpet://other/abc"))
        assertNull(Gallery.linkId("https://iconpet.co.kr/app/gallery/abc"))
        assertNull(Gallery.linkId("iconpet://pet/" + "a".repeat(65)))
    }

    @Test fun 한_마리_정보() {
        // 실제 /app/gallery/<id> 와 같은 모양(motions 가 따라옴)
        val g = Gallery.parseDetail("""{"pet":{"id":"upfdcf1cdv20","name":"판다","creator":"아이콘펫","source":"AI 생성으로 만들었어요","motion_count":28,
          "cover":{"id":"idle","url":"/app/gallery/upfdcf1cdv20/motion/idle","cols":16,"rows":3,"frames":40,"fps":16,"loop":true},
          "pack_url":"/app/gallery/upfdcf1cdv20/pack.zip","motions":[{"id":"idle","url":"/app/gallery/upfdcf1cdv20/motion/idle","cols":16,"rows":3}]}}""")!!
        assertEquals("upfdcf1cdv20", g.id)
        assertEquals("판다", g.name)
        assertEquals("https://iconpet.co.kr/app/gallery/upfdcf1cdv20/pack.zip", g.pack)
        assertFalse(g.official)
        val bok = Gallery.parseDetail("""{"pet":{"id":"refbok","name":"복댕이","official":true,"version":"2f6161d1be","pack_url":"/app/gallery/refbok/pack.zip"}}""")!!
        assertTrue(bok.official)
        assertEquals("2f6161d1be", bok.ver)
        // 못 쓰는 것: pet 없음 · 묶음 주소가 다른 곳 · 이름 없음
        assertNull(Gallery.parseDetail("""{"error":"not found"}"""))
        assertNull(Gallery.parseDetail("""{"pet":{"id":"x","name":"가","pack_url":"https://evil.example/p.zip"}}"""))
        assertNull(Gallery.parseDetail("""{"pet":{"id":"x","name":" ","pack_url":"/app/gallery/x/pack.zip"}}"""))
    }
}
