package kr.co.vaccorp.mypet

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.SystemClock
import android.util.Log
import android.view.View
import android.widget.LinearLayout
import android.widget.ScrollView
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.Future

/**
 * 펫 더하기·바꾸기(0.4.4):
 * 움직이는 모습 격자 — 맨 앞 아이콘펫 공식 펫 최신판(서버 차례, 복댕이 먼저) · 폰에 있는 펫(받은 것·파일로 넣은 것 등).
 * 칸을 누르면 큰 모습 시트 + [키우기](폰에 더함 — 폰에 최신판이 없으면 받아서) · 퀵 메뉴 '펫 고르기'(pet 이 있으면)는 [이 펫으로 바꾸기].
 * 격자 칸 그림은 묶음(zip)이 아니라 동작 그림 한 장(쉬기 png). 인터넷이 없으면 폰에 있는 펫만 + 까닭 한 줄.
 *
 * 0.4.5:
 * 앱 안 갤러리 칸은 뺌 → [갤러리에서 가져오기] 한 단추가 우리 펫 페이지 첫 화면(iconpet.co.kr/)을 엶(Custom Tab, 없으면 브라우저).
 * 사이트 [폰 앱에 넣기]가 iconpet://pet/<id> 로 열면(GalleryLinkActivity 가 받아 넘김) 그 펫을 받아 펫으로 넣고 큰 모습 시트로 바로 보임(이미 있으면 '폰에 있음').
 */
class PetPickActivity : Activity() {
    private class Item(val name: String, val local: Pack?, val gal: Gallery.Pet?)

    companion object {
        /** 사이트에서 넘어온 펫 id(빈 값 = 못 쓰는 주소) — GalleryLinkActivity 만 실어 보냄 */
        const val LINK = "link"
        /** 넣기 전에 물을지(브라우저가 아닌 앱이 연 것) — LINK 와 같이 옴 */
        const val ASK = "ask"
    }

    private val io = Executors.newFixedThreadPool(2) // 갤러리 목록 · 넘겨 받은 펫 정보가 서로 기다리지 않게
    private val dl = Executors.newSingleThreadExecutor()
    private var job: Future<*>? = null
    private var petId: String? = null
    private lateinit var body: LinearLayout
    private var page: List<Gallery.Pet>? = null
    private var failed = false
    private var loading = true
    /** 사이트에서 iconpet://pet/<id> 로 열린 화면(펫 바꾸기가 아니라 더하기만) */
    private var link = false
    /** 맨 위 한 줄(넘겨 받는 중·못 받음) */
    private var linkNote: String? = null
    private var linkWarn = false
    /** 넣을지 묻는 중 — 화면이 다시 만들어지면(어두운 화면으로 바꿈 등) 다시 물음 */
    private var asking = false

    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        // 사이트 넘김은 GalleryLinkActivity 가 id 를 걸러 LINK 로 넘김(이 화면은 내보내지 않음) — 펫 바꾸기가 아니라 더하기만
        link = intent.hasExtra(LINK)
        petId = if (link) null else intent.getStringExtra("pet")
        val pad = Ui.dp(this, 20)
        body = Ui.col(this)
        body.setOnApplyWindowInsetsListener { v, ins ->
            val b = ins.getInsets(android.view.WindowInsets.Type.systemBars())
            v.setPadding(pad, b.top + Ui.dp(this, 16), pad, b.bottom + Ui.dp(this, 24)); ins
        }
        setContentView(ScrollView(this).apply { addView(body); isFillViewport = true })
        draw()
        loadList()
        if (link && (s == null || s.getBoolean(ASK))) {
            val id = intent.getStringExtra(LINK)?.takeIf { it.isNotEmpty() }
            if (id == null) { linkNote = tr("열 수 없는 주소예요", "This link can't be opened"); linkWarn = true; draw() }
            else if (intent.getBooleanExtra(ASK, true)) askLink(id)
            else startLink(id)
        }
    }

    override fun onResume() {
        super.onResume()
        PetService.screen(true)
    }

    override fun onStart() {
        super.onStart()
        Clips.screen(true)
    }

    override fun onStop() {
        super.onStop()
        Clips.screen(false)
    }

    override fun onPause() {
        super.onPause()
        PetService.screen(false)
    }

    override fun onDestroy() {
        io.shutdownNow()
        dl.shutdownNow()
        super.onDestroy()
    }

    /** 공식 펫 목록(갤러리 첫 쪽 — 공식 펫이 맨 앞)을 부름(io) */
    private fun loadList() {
        loading = true
        io.execute {
            val p = try { Gallery.page(0) } catch (e: Exception) { Log.i(PetWork.TAG, "공식 펫 목록 못 불러옴: ${e.message}"); null }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                loading = false
                if (p == null) failed = true else { failed = false; page = p.pets.filter { it.official } }
                draw()
            }
        }
    }

    private fun askLink(id: String) {
        asking = true
        Ui.confirmAdd(this, no = { finish() }) { asking = false; startLink(id) }
    }

    override fun onSaveInstanceState(out: Bundle) {
        super.onSaveInstanceState(out)
        out.putBoolean(ASK, asking)
    }

    /** 사이트 [폰 앱에 넣기]로 넘어온 펫: 한 마리 정보 → 큰 모습 시트에서 받아 펫으로 넣음 */
    private fun startLink(id: String) {
        linkNote = tr("펫 정보를 가져와요", "Getting the pet info"); linkWarn = false
        draw()
        io.execute {
            val g = try { Gallery.detail(id) } catch (e: Exception) {
                Log.i(PetWork.TAG, "넘겨 받은 펫 정보 못 가져옴($id): ${e.message}")
                val gone = e.message.orEmpty().startsWith("HTTP 404")
                runOnUiThread {
                    if (isDestroyed) return@runOnUiThread
                    linkWarn = true
                    linkNote = if (gone) tr("갤러리에 없는 펫이에요 — 사이트에서 다시 골라 주세요", "That pet isn't in the gallery — pick again on the site")
                        else tr("펫 정보를 못 가져왔어요 — 인터넷을 보고 사이트에서 다시 눌러 주세요", "Couldn't get the pet info — check your internet and tap again on the site")
                    draw()
                }
                return@execute
            }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                linkNote = null
                draw()
                val local = mine().firstOrNull { p -> if (g.official) Official.same(p.id, p.name, g) && Official.current(this, p.id, g) else p.id == Gallery.packId(g.id) }
                open(Item(g.name, local, g), auto = true)
            }
        }
    }

    /** 앱 안 [갤러리에서 가져오기]: 우리 펫 페이지를 Custom Tab 으로(지원 안 하는 브라우저는 그냥 브라우저 탭) */
    private fun openGallery() {
        val i = Intent(Intent.ACTION_VIEW, Uri.parse(Gallery.SITE)).addCategory(Intent.CATEGORY_BROWSABLE)
        // androidx 없이 Custom Tab: 세션 없는 EXTRA_SESSION 만 실어도 크롬 등이 앱 위 탭으로 엶(androidx CustomTabsIntent 가 하는 것과 같음)
        i.putExtras(Bundle().apply { putBinder("android.support.customtabs.extra.SESSION", null) })
        try { startActivity(i) } catch (e: ActivityNotFoundException) {
            linkWarn = true; linkNote = tr("열 브라우저가 없어요", "No browser to open it"); draw()
        }
    }

    /** 폰의 펫 묶음(같은 공식 펫 중복은 새 판 하나만) */
    private fun mine(): List<Pack> {
        val packs = PackIo.all(Store.packsRoot(this))
        val gone = PackDedupe.plan(packs.map { PackDedupe.Info(it.id, it.name, it.motions.size) }).keys
        return packs.filter { it.id !in gone }
    }

    private fun section(title: String) {
        body.addView(Ui.text(this, title, 13f, R.color.sub, bold = true), Ui.lp(top = Ui.dp(this, 22)))
    }

    private fun grid(items: List<Item>) {
        val g = Grid(this, minDp = 92, gapDp = 10)
        for (it in items) g.addView(PetUi.cell(this, it.name, parts(it)) { open(it) })
        body.addView(g, Ui.lp(top = Ui.dp(this, 10)))
    }

    private fun note(s: String) {
        body.addView(Ui.phrase(Ui.text(this, s, 13.5f, R.color.sub)), Ui.lp(top = Ui.dp(this, 10)))
    }

    /** 칸 그림: 폰에 최신판이 있으면 폰 묶음, 아니면 갤러리 쉬기 그림 한 장 */
    private fun parts(it: Item, many: Boolean = false): List<AnimView.Part> {
        it.local?.let { p -> return Clips.parts(p, many) }
        val g = it.gal ?: return emptyList()
        val u = g.cover ?: return emptyList()
        return listOf(AnimView.Part("g|${g.id}|${g.ver}|cover", Strip(g.frames, g.cols, g.rows, 0, 0, g.fps, g.loop)) { Gallery.image(cacheDir, u, g.ver) })
    }

    private fun draw() {
        body.removeAllViews()
        body.addView(Ui.text(this, if (petId == null) tr("펫 더하기", "Add pet") else tr("펫 바꾸기", "Change pet"), 22f, bold = true))
        linkNote?.let { body.addView(Ui.phrase(Ui.text(this, it, 13.5f, if (linkWarn) R.color.warn else R.color.sub)), Ui.lp(top = Ui.dp(this, 10))) }
        val mine = mine()
        val list = page
        val shown = HashSet<String>()
        if (list != null) {
            val off = ArrayList<Item>()
            for (g in list) {
                val same = mine.filter { Official.same(it.id, it.name, g) || it.id == Gallery.packId(g.id) }
                same.forEach { shown.add(it.id) }
                // 폰에 같은 판이 있으면 그것(공식 펫은 판까지 같아야 — 예전 판이면 받아서 바꿈)
                off.add(Item(g.name, same.firstOrNull { p -> Official.current(this, p.id, g) }, g))
            }
            if (off.isNotEmpty()) { section(tr("아이콘펫 공식 펫", "Official IconPet pets")); grid(off) }
        }
        body.addView(Ui.button(this, tr("갤러리에서 가져오기", "Get from the gallery")) { openGallery() }, Ui.lp(top = Ui.dp(this, 22)))
        body.addView(Ui.phrase(Ui.text(this, tr("갤러리에서 펫을 고르고 [폰 앱에 넣기]를 누르면 이 앱으로 돌아와 펫으로 들어가요", "Pick a pet in the gallery and tap [Add to the phone app] — it comes back here and is added as a pet"), 13f, R.color.sub)), Ui.lp(top = Ui.dp(this, 6)))
        val rest = mine.filter { it.id !in shown }
        if (rest.isNotEmpty()) {
            section(tr("폰에 있는 펫", "Pets on this phone"))
            grid(rest.map { Item(it.name, it, null) })
        }
        when {
            list == null && loading -> note(tr("공식 펫을 불러오는 중이에요", "Loading official pets"))
            failed -> note(tr("공식 펫을 못 불러왔어요 — 인터넷에 이어졌는지 봐 주세요", "Couldn't load official pets — check your internet connection"))
        }
    }

    /** 큰 모습 + [키우기] / [이 펫으로 바꾸기] */
    private fun open(it: Item, auto: Boolean = false) {
        val g = it.gal
        val sub = if (g != null) Gallery.sub(g, it.local != null) else PackDedupe.source(it.local!!.id)
        val sh = PetUi.sheet(this, it.name, sub, parts(it, many = true))
        // 갤러리 펫 큰 모습: 와이파이면 동작 몇 개를 더 받아 돌아가며 보임(데이터 요금이 드는 망이면 쉬기만)
        if (it.local == null && g != null && Official.unmetered(this)) io.execute {
            val extra = (try { Gallery.clips(g.id) } catch (e: Exception) { emptyList() })
                .filter { c -> c.id in Clips.SHOW && c.id != "idle" }.sortedBy { c -> Clips.SHOW.indexOf(c.id) }.take(3)
                .map { c -> AnimView.Part("g|${g.id}|${g.ver}|${c.id}", Strip(c.frames, c.cols, c.rows, 0, 0, c.fps, c.loop)) { Gallery.image(cacheDir, c.url, g.ver) } }
            runOnUiThread { if (sh.dialog.isShowing) sh.anim.add(extra) }
        }
        val label = if (petId == null) tr("키우기", "Adopt") else tr("이 펫으로 바꾸기", "Use this pet")
        val b = Ui.button(this, label, main = true) {}
        b.minHeight = Ui.dp(this, 52); b.minimumHeight = Ui.dp(this, 52)
        b.setOnClickListener { _ ->
            val have = it.local
            if (have != null) { use(have.id); sh.dialog.dismiss(); return@setOnClickListener }
            fetch(it, g ?: return@setOnClickListener, sh, b, label, auto)
        }
        sh.acts.addView(b)
        sh.dialog.setOnDismissListener { job?.cancel(true); job = null }
        // 사이트에서 넘어온 펫: 누르지 않아도 바로 — 있으면 펫으로 넣고, 없으면 받아서 넣음
        if (auto && g != null) {
            val have = it.local
            if (have != null) landed(g, have.id, sh, b) else fetch(it, g, sh, b, label, true)
        }
    }

    /** 넘겨 받은 펫이 폰에 들어옴: 아직 이 묶음을 쓰는 펫이 없으면 펫으로 더하고, 시트를 '폰에 있음' + [확인]으로 바꿈 */
    private fun landed(g: Gallery.Pet, packId: String, sh: PetUi.Sheet, b: android.widget.Button) {
        val added = Store.pets(this).none { p -> p.pack == packId }
        if (added) { Store.addPet(this, packId); PetService.start(this, PetService.A_RELOAD) }
        Log.i(PetWork.TAG, "넘겨 받은 펫: ${g.name} → $packId${if (added) " (펫으로 더함)" else " (이미 펫)"}")
        draw()
        if (isDestroyed || !sh.dialog.isShowing) return
        val p = PackIo.all(Store.packsRoot(this)).firstOrNull { it.id == packId }
        if (p != null) sh.anim.show(Clips.parts(p, true))
        sh.sub.visibility = View.VISIBLE
        sh.sub.setTextColor(getColor(R.color.sub))
        sh.sub.text = Gallery.sub(g, true) + if (added) tr(" · 펫으로 넣었어요", " · added as a pet") else ""
        b.isEnabled = true
        b.text = tr("확인", "OK")
        b.setOnClickListener { sh.dialog.dismiss(); finish() }
    }

    /** 묶음을 흘려받아(진행 표시) 넣고 바로 씀. 공식 펫은 폰의 예전 판 자리(같은 묶음 id)를 바꿈 → 그 펫의 크기·차례 그대로 */
    private fun fetch(it: Item, g: Gallery.Pet, sh: PetUi.Sheet, b: android.widget.Button, label: String, auto: Boolean = false) {
        if (job != null) return
        b.isEnabled = false
        b.text = tr("받기 시작해요", "Starting download")
        val app = applicationContext
        val root = Store.packsRoot(app)
        val old = if (g.official) PackIo.all(root).firstOrNull { p -> Official.same(p.id, p.name, g) } else null
        val id = old?.id ?: Gallery.packId(g.id)
        job = dl.submit {
            val tmp = File(app.cacheDir, "gallery-${g.id}.zip")
            try {
                var last = 0L
                Gallery.download(g, tmp) { got, total ->
                    val now = SystemClock.uptimeMillis()
                    if (now - last >= 250 || got == total) { last = now; runOnUiThread { b.text = Gallery.progress(got, total) } }
                }
                runOnUiThread { b.text = tr("넣는 중이에요", "Adding…") }
                val p = PackIo.import(tmp, root, id)
                if (g.official) Official.setVer(app, id, g.ver)
                Log.i(PetWork.TAG, "갤러리 펫 넣음: ${p.name} · ${p.motions.size}동작 → $id")
                runOnUiThread {
                    Sprites.drop(id); Clips.drop(id)
                    job = null
                    if (isDestroyed) return@runOnUiThread
                    if (auto) landed(g, id, sh, b)
                    else if (sh.dialog.isShowing) { use(id); sh.dialog.dismiss() }
                }
            } catch (e: Exception) {
                Log.w(PetWork.TAG, "갤러리 펫 못 받음(${g.id}): ${e.message}")
                val why = if (e is PackError) e.message.orEmpty() else tr("인터넷이 끊겼거나 갤러리가 답하지 않아요", "The connection dropped or the gallery didn't answer")
                runOnUiThread {
                    job = null
                    if (isDestroyed) return@runOnUiThread
                    b.isEnabled = true; b.text = label
                    sh.sub.visibility = View.VISIBLE
                    sh.sub.setTextColor(getColor(R.color.warn))
                    sh.sub.text = tr("받지 못했어요 — $why. 다시 누르면 다시 받아요", "Couldn't download — $why. Tap again to retry")
                }
            } finally {
                tmp.delete()
            }
        }
    }

    private fun use(packId: String) {
        val id = petId
        if (id == null) Store.addPet(this, packId) else Store.update(this, id) { c -> c.copy(pack = packId) }
        PetService.start(this, PetService.A_RELOAD)
        finish()
    }
}
