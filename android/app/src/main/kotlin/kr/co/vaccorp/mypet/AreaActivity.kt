package kr.co.vaccorp.mypet

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Toast
import java.util.concurrent.Executors

/**
 * 다닐 자리 맞추기(0.4.2):
 * 첫 화면 놀이터의 [다닐 자리 맞추기]에서 엶. 네모를 끌어 맞추고 [저장]을 눌러야 홈 화면이 바뀜 — 그 전엔 무엇을 눌러도 그대로,
 * 저장 안 하고 나가면 고친 것은 버림. 접은·펼친 화면 고르기는 이 화면 안에서.
 * 배경 사진은 지금 폰 배경이 기본이고, 바꾸는 곳은 여기 아래 작은 [사진 바꾸기] 하나.
 */
class AreaActivity : Activity() {
    private lateinit var body: LinearLayout
    private lateinit var bar: LinearLayout
    private lateinit var edit: WallEditView
    private lateinit var save: Button
    private lateinit var reset: Button
    private val io = Executors.newSingleThreadExecutor()

    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        body = Ui.col(this).apply { setPadding(Ui.dp(context, 20), Ui.dp(context, 24), Ui.dp(context, 20), Ui.dp(context, 16)) }
        // [처음 자리로]·[저장]은 스크롤 밖 맨 아래(알람 고치기와 같은 자리) — 화면이 짧아도 늘 보임
        bar = Ui.row(this, 8).apply { setPadding(Ui.dp(context, 20), Ui.dp(context, 8), Ui.dp(context, 20), Ui.dp(context, 16)) }
        val root = Ui.col(this)
        root.addView(ScrollView(this).apply { addView(body); isFillViewport = true }, Ui.lp(h = 0, weight = 1f))
        root.addView(bar)
        root.setOnApplyWindowInsetsListener { _, ins ->
            val b = ins.getInsets(android.view.WindowInsets.Type.systemBars())
            body.setPadding(Ui.dp(this, 20), b.top + Ui.dp(this, 16), Ui.dp(this, 20), Ui.dp(this, 16))
            bar.setPadding(Ui.dp(this, 20), Ui.dp(this, 8), Ui.dp(this, 20), b.bottom + Ui.dp(this, 16)); ins
        }
        setContentView(root)

        val fold = MainActivity.foldable(this)
        val k0 = MainActivity.nowKind(this).let { if (fold && it == "l") "w" else it }
        edit = WallEditView(this, k0)
        reset = Ui.button(this, tr("처음 자리로", "Reset position")) { edit.reset() }
        save = Ui.button(this, tr("저장", "Save"), main = true) { doSave() }
        edit.onChange = { paintButtons() }
        bar.addView(reset, Ui.lp(0, weight = 1f))
        bar.addView(save, Ui.lp(0, weight = 1f))

        body.addView(Ui.text(this, tr("다닐 자리", "Roaming area"), 22f, bold = true))
        body.addView(Ui.phrase(Ui.text(this, tr("네모를 끌어 펫이 다닐 자리를 맞추고 [저장]을 누르세요. 저장하기 전엔 홈 화면이 그대로예요.", "Drag the box to set where your pet roams, then tap [Save]. Your home screen stays as is until you save."), 13f, R.color.sub)), Ui.lp(top = Ui.dp(this, 6)))
        if (fold) {
            val r = Ui.row(this, 6)
            val chips = ArrayList<Button>()
            for ((kk, label) in listOf("n" to tr("접은 화면", "Folded"), "w" to tr("펼친 화면", "Unfolded"))) {
                val chip = Ui.chip(this, label, kk == k0) {}
                chip.setOnClickListener {
                    if (edit.kind == kk) return@setOnClickListener
                    edit.switchTo(kk)
                    chips.forEachIndexed { i, b -> Ui.chipSel(this, b, i == (if (kk == "n") 0 else 1)) }
                    paintButtons()
                }
                chips.add(chip)
                r.addView(chip, Ui.lp(0, weight = 1f))
            }
            body.addView(r, Ui.lp(top = Ui.dp(this, 14)))
        }
        body.addView(edit, Ui.lp(top = Ui.dp(this, if (fold) 10 else 14)))
        // 사진 줄(작게): 사진 바꾸기 · 펫 없이 사진만 걸기(걸려 있을 때만) · 넘기면 같이 흐르기(홈 앱이 쪽 수를 알려 준 뒤에만)
        val small = Ui.row(this, 8)
        small.addView(Ui.button(this, tr("사진 바꾸기", "Change photo")) { WallPhoto.pick(this, REQ_PHOTO) }, Ui.lp(0, weight = 1f))
        if (PetWall.isActive(this)) small.addView(Ui.button(this, tr("펫 없이 사진만 걸기", "Set photo without pet")) { restore() }, Ui.lp(0, weight = 1f))
        body.addView(small, Ui.lp(top = Ui.dp(this, 14)))
        // 블록 놓기(0.4.9) — 바로 홈 화면에 반영(넘기면 같이 흐르기와 같음)
        body.addView(Ui.item(this, tr("블록 놓기", "Place blocks"), tr("다닐 자리에 벽돌·나무 상자를 몇 개 두면 펫이 올라가 놀고 가끔 부숴요", "A few bricks and crates in the roaming area for your pet to climb, sit on and sometimes break"),
            Ui.switch(this, WallPhoto.blocks(this)) { on -> WallPhoto.setBlocks(this, on); PetService.changed(this) }), Ui.lp(top = Ui.dp(this, 10)))
        if (WallPhoto.pages(this) >= 2) {
            body.addView(Ui.item(this, tr("넘기면 사진도 같이 흐르기", "Photo follows when you swipe"), tr("홈 화면 쪽을 넘길 때 사진이 조금 따라 움직여요", "The photo moves a little as you swipe between home screen pages"),
                Ui.switch(this, WallPhoto.flow(this)) { on -> WallPhoto.setFlow(this, on); PetService.changed(this) }), Ui.lp(top = Ui.dp(this, 4)))
        }
        loadPets()
        paintButtons()
    }

    override fun onResume() {
        super.onResume()
        PetService.screen(true)
    }

    override fun onPause() {
        super.onPause()
        PetService.screen(false)
    }

    override fun onDestroy() {
        io.shutdownNow()
        super.onDestroy()
    }

    private fun loadPets() {
        val byId = PackIo.all(Store.packsRoot(this)).associateBy { it.id }
        edit.load(Store.pets(this).filter { !it.hidden }.mapNotNull { byId[it.pack] })
    }

    /** [저장]은 고친 게 있을 때만 · [처음 자리로]는 지금 갈래가 기본이 아닐 때만 */
    private fun paintButtons() {
        val d = edit.dirty()
        save.isEnabled = d; save.alpha = if (d) 1f else 0.45f
        val r = edit.current() != null
        reset.isEnabled = r; reset.alpha = if (r) 1f else 0.45f
    }

    private fun doSave() {
        if (edit.save()) {
            PetService.changed(this)
            Toast.makeText(this, tr("다닐 자리를 저장했어요", "Roaming area saved"), Toast.LENGTH_SHORT).show()
        }
        finish()
    }

    @Deprecated("Activity 결과")
    override fun onActivityResult(code: Int, res: Int, data: Intent?) {
        super.onActivityResult(code, res, data)
        if (code != REQ_PHOTO) return
        val uri = data?.data ?: return
        io.execute {
            val ok = WallPhoto.import(applicationContext, uri)
            runOnUiThread {
                if (isFinishing) return@runOnUiThread
                if (ok) { PetService.changed(this); loadPets() }
                else Toast.makeText(this, tr("그 사진을 읽지 못했어요", "Couldn't read that photo"), Toast.LENGTH_SHORT).show()
            }
        }
    }

    /** 펫 없이 이 사진만 걸기: 고른 사진 그대로 보통 배경으로 — 우리 움직이는 배경은 내려감 */
    private fun restore() {
        io.execute {
            val ok = WallPhoto.restoreStatic(applicationContext)
            runOnUiThread {
                if (isFinishing) return@runOnUiThread
                Toast.makeText(this, if (ok) tr("홈 배경을 이 사진만으로 바꿨어요", "Home background is now just this photo") else tr("배경을 바꾸지 못했어요", "Couldn't change the background"), Toast.LENGTH_SHORT).show()
                if (ok) finish()
            }
        }
    }

    companion object {
        private const val REQ_PHOTO = 42
    }
}
