package kr.co.vaccorp.mypet

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapRegionDecoder
import android.graphics.Rect
import android.graphics.Typeface
import android.graphics.drawable.Drawable
import android.os.Bundle
import android.os.SystemClock
import android.util.Log
import java.io.File
import android.text.Editable
import android.text.TextWatcher
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView
import android.graphics.drawable.GradientDrawable
import java.util.concurrent.Executors

/**
 * 고르기 화면: mode=app(누르면 열 앱 — 맨 위 '놀기만') · mode=pack(펫 그림 — pet 이 없으면 새 펫) ·
 * mode=noti(알림을 알려 줄 앱) · mode=rule(앱에 따라 숨기기 — 맨 위 '홈 화면').
 * 앱 목록은 홈 화면에 아이콘이 있는 앱만(QUERY_ALL_PACKAGES 없이 <queries> 로).
 */
class PickActivity : Activity() {
    /** kind: ROW 누르는 줄 · HEAD 칸 제목 · NOTE 안내 한 줄(못 누름). gal 이 있으면 갤러리 펫, more 는 '더 보기'가 불러올 자리 */
    private data class Item(
        val key: String, val label: String, var sub: String = "", var icon: Drawable? = null, var thumb: Bitmap? = null,
        val kind: Int = ROW, val gal: Gallery.Pet? = null, val more: Int = 0,
    )

    private companion object {
        val ON get() = tr("✓ 새 알림을 펫이 알려 줘요", "✓ Your pet tells you new notifications")
        val PICKED get() = tr("✓ 골랐어요", "✓ Selected")
        const val ROW = 0
        const val HEAD = 1
        const val NOTE = 2
        const val WAIT = "#gallery-note"
        const val MORE = "#gallery-more"
    }

    private val all = ArrayList<Item>()
    private val shown = ArrayList<Item>()
    private lateinit var adapter: BaseAdapter
    private val io = Executors.newSingleThreadExecutor()
    /** 갤러리 묶음 받기(대표 그림 불러오기와 따로 — 그림을 다 불러올 때까지 기다리지 않게) */
    private val dl = Executors.newSingleThreadExecutor()
    private var busy: Item? = null
    private var petId: String? = null
    private lateinit var mode: String

    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        mode = intent.getStringExtra("mode") ?: "app"
        petId = intent.getStringExtra("pet")
        // 펫 고르기는 움직이는 모습 격자로(0.4.4)
        if (mode == "pack") { startActivity(android.content.Intent(this, PetPickActivity::class.java).putExtras(intent)); finish(); return }
        val pad = Ui.dp(this, 20)
        val root = Ui.col(this).apply { setPadding(pad, pad, pad, 0) }
        root.setOnApplyWindowInsetsListener { v, ins ->
            val b = ins.getInsets(android.view.WindowInsets.Type.systemBars() or android.view.WindowInsets.Type.ime())
            v.setPadding(pad, b.top + Ui.dp(this, 16), pad, b.bottom); ins
        }
        val title = when {
            mode == "noti" -> tr("알림을 펫이 알려 줄 앱", "Apps your pet tells you about")
            mode == "rule" -> if (Store.appRule(this).mode == AppRule.ONLY) tr("펫이 보일 앱", "Apps where your pet shows") else tr("펫이 숨을 앱", "Apps where your pet hides")
            else -> tr("누르면 열 앱", "App to open on tap")
        }
        root.addView(Ui.text(this, title, 22f, bold = true))
        // 펫 고르기: 어디서 오는 펫인지(0.4.2) — 목록 안 칸 제목 '폰에 있는 펫'·'갤러리에서 받기'(loadPacks)
        val search = EditText(this).apply {
            hint = tr("앱 이름 찾기", "Search apps")
            textSize = 15f
            isSingleLine = true
            setPadding(Ui.dp(this@PickActivity, 14), 0, Ui.dp(this@PickActivity, 14), 0)
            minHeight = Ui.dp(this@PickActivity, 44)
            background = GradientDrawable().apply { cornerRadius = Ui.dp(this@PickActivity, 10).toFloat(); setStroke(1, getColor(R.color.line)) }
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(e: Editable?) = filter(e?.toString().orEmpty())
            })
        }
        root.addView(search, Ui.lp(top = Ui.dp(this, 12)))
        val list = ListView(this).apply { divider = android.graphics.drawable.ColorDrawable(getColor(R.color.line)); dividerHeight = 1; isVerticalScrollBarEnabled = true }
        adapter = object : BaseAdapter() {
            override fun getCount() = shown.size
            override fun getItem(p: Int) = shown[p]
            override fun getItemId(p: Int) = p.toLong()
            override fun getViewTypeCount() = 2
            override fun getItemViewType(p: Int) = if (shown[p].kind == ROW) 0 else 1
            // 칸 제목·안내는 못 누르고 위아래 줄도 안 그음
            override fun areAllItemsEnabled() = false
            override fun isEnabled(p: Int) = shown[p].kind == ROW
            override fun getView(p: Int, v: View?, parent: ViewGroup): View =
                if (shown[p].kind == ROW) row(shown[p], v as LinearLayout?) else line(shown[p], p, v as TextView?)
        }
        list.adapter = adapter
        list.setOnItemClickListener { _, _, p, _ -> pick(shown[p]) }
        root.addView(list, Ui.lp(h = 0, weight = 1f, top = Ui.dp(this, 8)))
        setContentView(root)
        loadApps()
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
        dl.shutdownNow()
        super.onDestroy()
    }

    /** 칸 제목(HEAD) · 안내 한 줄(NOTE) */
    private fun line(it: Item, p: Int, reuse: TextView?): View {
        val t = reuse ?: TextView(this).apply { setTextColor(getColor(R.color.sub)) }
        val d = Ui.dp(this, 1)
        if (it.kind == HEAD) {
            t.textSize = 13f
            t.typeface = Typeface.DEFAULT_BOLD
            t.setPadding(0, if (p == 0) 6 * d else 22 * d, 0, 6 * d)
        } else {
            t.textSize = 14f
            t.typeface = Typeface.DEFAULT
            t.setPadding(0, 10 * d, 0, 10 * d)
        }
        t.text = it.label
        return t
    }

    private fun row(it: Item, reuse: LinearLayout?): View {
        val r = reuse ?: Ui.row(this, 14).apply {
            minimumHeight = Ui.dp(this@PickActivity, 60)
            addView(ImageView(this@PickActivity), LinearLayout.LayoutParams(Ui.dp(this@PickActivity, 40), Ui.dp(this@PickActivity, 40)))
            val t = Ui.col(this@PickActivity)
            t.addView(Ui.text(this@PickActivity, "", 16f))
            t.addView(Ui.text(this@PickActivity, "", 13f, R.color.sub))
            addView(t, Ui.lp(0, weight = 1f))
        }
        val img = r.getChildAt(0) as ImageView
        val t = r.getChildAt(1) as LinearLayout
        if (it.key.isNotEmpty() && !it.key.startsWith("@") && it.icon == null) it.icon = try { packageManager.getApplicationIcon(it.key) } catch (e: Exception) { null }
        when {
            it.thumb != null -> img.setImageBitmap(it.thumb)
            it.icon != null -> img.setImageDrawable(it.icon)
            else -> img.setImageResource(R.drawable.ic_face)
        }
        (t.getChildAt(0) as TextView).text = it.label
        (t.getChildAt(1) as TextView).apply { text = it.sub; visibility = if (it.sub.isEmpty()) View.GONE else View.VISIBLE }
        return r
    }

    private fun filter(q: String) {
        shown.clear()
        shown.addAll(if (q.isBlank()) all else all.filter { it.key.isEmpty() || it.key.startsWith("@") || it.label.contains(q.trim(), ignoreCase = true) })
        adapter.notifyDataSetChanged()
    }

    private fun loadApps() {
        val chosen = if (mode == "rule") Store.appRule(this).apps else Store.notiApps(this)
        if (mode == "app") all.add(Item("", tr("놀기만", "Just play"), tr("앱을 열지 않고 돌아다니며 놀아요", "Wanders around without opening an app")))
        if (mode == "rule") all.add(Item(AppRule.HOME, tr("홈 화면", "Home screen"), if (AppRule.HOME in chosen) PICKED else tr("앱을 모두 닫고 홈 화면이 보일 때", "When all apps are closed and the home screen shows")))
        filter("")
        io.execute {
            val pm = packageManager
            val apps = pm.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)
                .filter { it.activityInfo.packageName != packageName }
                .map { Item(it.activityInfo.packageName, it.loadLabel(pm).toString()) }
                .distinctBy { it.key }
                .sortedBy { it.label }
                .let { l0 ->
                    if (mode != "noti" && mode != "rule") l0
                    else (l0 + chosen.filterKeys { k -> !k.startsWith("@") && l0.none { it.key == k } }.map { (k, v) -> Item(k, v) })
                        .onEach { it.sub = if (it.key in chosen) (if (mode == "rule") PICKED else ON) else "" }.sortedBy { if (it.key in chosen) 0 else 1 }
                }
            runOnUiThread { all.addAll(apps); filter("") }
        }
    }

    private fun pick(it: Item) {
        use(it)
    }

    private fun use(it: Item) {
        if (mode == "rule") {
            val r = Store.appRule(this)
            val m = r.apps.toMutableMap()
            if (m.remove(it.key) == null) m[it.key] = it.label
            Store.setAppRule(this, r.copy(apps = m))
            it.sub = if (it.key in m) PICKED else if (it.key == AppRule.HOME) tr("앱을 모두 닫고 홈 화면이 보일 때", "When all apps are closed and the home screen shows") else ""
            adapter.notifyDataSetChanged()
            if (PetService.running) PetService.start(this, PetService.A_APPS)
            return
        }
        if (mode == "noti") {
            val m = Store.notiApps(this).toMutableMap()
            if (m.remove(it.key) == null) m[it.key] = it.label
            Store.setNotiApps(this, m)
            it.sub = if (it.key in m) ON else ""
            adapter.notifyDataSetChanged()
            return
        }
        val id = petId ?: return finish()
        Store.update(this, id) { c -> if (it.key.isEmpty()) c.copy(mode = "play", app = "", appLabel = "") else c.copy(mode = "app", app = it.key, appLabel = it.label) }
        PetService.start(this, PetService.A_RELOAD)
        finish()
    }
}
