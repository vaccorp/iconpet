package kr.co.vaccorp.mypet

import android.app.Activity
import android.content.Intent
import android.os.Bundle

/**
 * 사이트 갤러리 [폰 앱에 넣기](intent://pet/<id>#Intent;scheme=iconpet;…)가 여는 iconpet://pet/<id> 의 입구(0.4.5).
 * 화면 없이 주소의 id 만 걸러(Gallery.linkId) 앱 안 PetPickActivity(내보내지 않음)로 넘기고 바로 닫음 —
 * 바깥(사이트·다른 앱)이 연 것은 어느 펫도 바꾸지 못하고, 펫 더하기 화면에 바깥 값(pet 등)이 들어가지 않음.
 * 브라우저가 아닌 앱이 연 것은 그 화면이 넣기 전에 한 번 물음(Incoming).
 */
class GalleryLinkActivity : Activity() {
    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        startActivity(Intent(this, PetPickActivity::class.java).putExtra(PetPickActivity.LINK, Gallery.linkId(intent.dataString).orEmpty())
            .putExtra(PetPickActivity.ASK, Incoming.askLink(Incoming.sender(this))))
        finish()
    }
}
