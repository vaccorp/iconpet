package kr.co.vaccorp.mypet

import android.Manifest
import android.app.Activity
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.provider.Settings
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Toast
import java.io.File
import java.util.concurrent.Executors
import kr.co.vaccorp.mypet.Store.petsOn

/**
 * 앱 첫 화면(0.4.2):
 * 위에서부터 알람 · 펫 · 놀이터(홈 화면에 걸기 · [다닐 자리 맞추기] 한 줄 → AreaActivity) · 정보 · (광고 자리 — 지금은 비어 안 보임) · 업데이트.
 * 큰 사진 편집기는 두지 않음 — 배경 사진은 지금 폰 배경이 기본, 바꾸기는 다닐 자리 화면의 작은 [사진 바꾸기]에서만.
 * 처음 열면 지금 배경을 읽어 바탕으로(못 읽으면 사진 고르기를 바로 엶 — 안내 글 없음).
 */
/** 앱에 보이는 저작권 한 줄(PC 앱 src/config.rs COPYRIGHT 와 같은 글 — 회사 이름 없이 아이콘펫) */
const val COPYRIGHT = "© 2026 아이콘펫"
const val COPYRIGHT_EN = "© 2026 IconPet"

class MainActivity : Activity() {
    private lateinit var body: LinearLayout
    private val io = Executors.newSingleThreadExecutor()
    /** 처음 열 때 한 번: 지금 배경 읽기 → 못 읽으면 사진 고르기 */
    private var intro = false

    private val changed = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) = draw()
    }

    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        body = Ui.col(this).apply { setPadding(Ui.dp(this@MainActivity, 20), Ui.dp(this@MainActivity, 24), Ui.dp(this@MainActivity, 20), Ui.dp(this@MainActivity, 24)) }
        setContentView(ScrollView(this).apply { addView(body); isFillViewport = true })
        body.setOnApplyWindowInsetsListener { v, ins ->
            val b = ins.getInsets(android.view.WindowInsets.Type.systemBars())
            v.setPadding(Ui.dp(this, 20), b.top + Ui.dp(this, 16), Ui.dp(this, 20), b.bottom + Ui.dp(this, 24)); ins
        }
        if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED && Store.once(this, "notify")) {
            askingNotif = true
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
        }
        // 0.4.0 첫 켬(부팅 수신기가 먼저 했으면 그냥 지나감): 홈 배경 방식 · 0.2.7~0.3.0 이 꺼 둔 배경 서비스를 다시 켬
        Store.migrate040(applicationContext)
        PetWall.setEnabled(applicationContext, true)
        BootReceiver.clearWall(this)
        if (s == null && Store.takeWallIntro(applicationContext)) intro = true
        // 앱에 든 기본 펫(루키·냥키·멍키)을 넣어 둠(0.4.1) · 파일로 받은 묶음
        PetWork.builtins(this)
        PetWork.importInbox(this)
        if (s == null && intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0) handleZip(intent)
        s?.getParcelable(ASKING, android.net.Uri::class.java)?.let { askZip(it) } // 묻는 중에 화면이 다시 만들어지면(어두운 화면으로 바꿈 등) 다시 물음
        // 스스로 새 판 받기(Update.kt): 1시간마다 잡 · 앱 화면이 앞에 올 때마다 확인(onResume)
        Updater.schedule(this)
    }

    override fun onNewIntent(i: Intent) {
        super.onNewIntent(i)
        handleZip(i)
    }

    override fun onResume() {
        super.onResume()
        PetService.screen(true)
        // 새 판: 열 때마다 확인(20초 안에 본 적 없으면) · 바뀌는 상태를 이 화면의 [업데이트] 칸이 바로 보여 줌
        Updater.listener = upListen
        if (upAllow) {
            // 설정에서 '이 출처 허용'을 켜고 돌아옴 → 받아 둔 새 판을 바로(없으면 지금 받아서). 안 켜고 돌아오면 칸이 그 까닭을 그대로 보임
            upAllow = false
            if (Updater.allowed(this)) Updater.installReady(this, manual = true) else Updater.kick(this, Updater.OPEN_GAP_MS)
        } else Updater.kick(this, Updater.OPEN_GAP_MS)
        registerReceiver(changed, IntentFilter(PetService.CHANGED), RECEIVER_NOT_EXPORTED)
        // 다른 앱 위 방식(예전 판에서 고른 사람만 — 화면에서는 뺌)
        if (Store.overOn(this) && Settings.canDrawOverlays(this) && petsOn && !PetService.running) PetService.start(this)
        if (intro && !askingNotif) runIntro()
        PetWidget.updateAll(this)
        // 공식 펫 새 판(10분에 한 번까지 — 기본 펫 넣기가 끝난 뒤, 와이파이에서만 받음)
        Official.listener = offListen
        Store.dropOldLink(this)
        Official.check(this)
        draw()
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
        if (Updater.listener === upListen) Updater.listener = null
        if (Official.listener === offListen) Official.listener = null
        PetService.screen(false)
        try { unregisterReceiver(changed) } catch (_: Exception) {}
    }

    override fun onDestroy() {
        io.shutdownNow()
        super.onDestroy()
    }

    companion object {
        /** 권한 알림에서 옴(다른 앱 위 방식만) */
        const val EXTRA_FIX = "fix"
        private const val REQ_PHOTO = 41
        private const val ASKING = "asking"

        /** 지금 이 앱 창의 화면 갈래(접은 화면 n · 펼친 화면 w · 가로 l) */
        fun nowKind(a: Activity): String {
            val b = a.windowManager.currentWindowMetrics.bounds
            return CropMath.kind(b.width(), b.height())
        }

        /** 폴드(경첩 센서가 있거나 접은·펼친 화면을 다 본 폰)면 두 갈래를 따로 맞춤 */
        fun foldable(c: Context): Boolean =
            c.packageManager.hasSystemFeature("android.hardware.sensor.hinge_angle") || (WallPhoto.saw(c, "n") && WallPhoto.saw(c, "w"))
    }

    /** 알림 권한 창이 떠 있음(그 사이 다른 화면을 겹쳐 열지 않게) */
    private var askingNotif = false

    // ---- 처음 열 때: 지금 홈 배경을 바탕으로(읽을 수 있으면) → 못 읽으면 사진 고르기를 바로

    private fun runIntro() {
        intro = false
        io.execute {
            WallPhoto.adoptLegacy(applicationContext)
            val got = WallPhoto.has(applicationContext) || WallPhoto.tryCurrent(applicationContext)
            runOnUiThread {
                if (isFinishing) return@runOnUiThread
                if (got) { PetService.changed(this); draw() } else pickPhoto()
            }
        }
    }

    /** 처음 열 때 지금 배경을 못 읽었을 때만: 시스템 사진 고르기(권한 없음) */
    private fun pickPhoto() = WallPhoto.pick(this, REQ_PHOTO)

    @Deprecated("Activity 결과")
    override fun onActivityResult(code: Int, res: Int, data: Intent?) {
        super.onActivityResult(code, res, data)
        if (code != REQ_PHOTO) return
        val uri = data?.data ?: return
        io.execute {
            val ok = WallPhoto.import(applicationContext, uri)
            runOnUiThread {
                if (isFinishing) return@runOnUiThread
                if (ok) { PetService.changed(this); draw() }
                else Toast.makeText(this, tr("그 사진을 읽지 못했어요", "Couldn't read that photo"), Toast.LENGTH_SHORT).show()
            }
        }
    }

    // ---- 새 판 칸 — 0.4.2 부터 첫 화면 맨 아래

    /** [업데이트]를 눌러 설치 허용 설정 화면으로 갔다 돌아오는 중 */
    private var upAllow: Boolean
        get() = getSharedPreferences("update", MODE_PRIVATE).getBoolean("upAllow", false)
        set(v) { getSharedPreferences("update", MODE_PRIVATE).edit().putBoolean("upAllow", v).apply() }
    private var upHost: LinearLayout? = null
    private val upListen: (Updater.Note) -> Unit = { paintUpdate(it) }

    /**
     * 첫 화면 맨 아래 새 판 칸. 새 판이 있으면 큰 [업데이트] 한 단추 — 누르면 받아서 바로 설치 창까지(설치 허용이 꺼져 있으면 그 설정 화면으로).
     * 안 되면 까닭을 이 칸에 그대로 적음. 새 판이 없으면 지금 판과 확인 결과 한 줄만(되는 척 금지).
     */
    private fun paintUpdate(n: Updater.Note) {
        val h = upHost ?: return
        h.removeAllViews()
        if (!Updater.enabled(this)) return
        val busy = n.state == Updater.State.CHECKING || n.state == Updater.State.DOWNLOADING || n.state == Updater.State.INSTALLING
        val ver = Updater.available(this)
        if (ver == null) {
            val warn = n.state == Updater.State.ERROR
            val r = Ui.row(this, 10)
            val line = if (n.state == Updater.State.UPDATED) n.text else tr("판", "Version") + " ${Updater.me(this).first} · ${n.text}"
            r.addView(Ui.phrase(Ui.text(this, line, 13f, when (n.state) {
                Updater.State.ERROR -> R.color.warn
                Updater.State.UPDATED -> R.color.ok
                else -> R.color.ink2
            })), Ui.lp(0, weight = 1f))
            val b = Ui.button(this, if (warn) tr("다시 확인", "Check again") else tr("지금 확인", "Check now")) { Updater.check(this, manual = true) }
            b.isEnabled = !busy; b.alpha = if (busy) 0.5f else 1f
            r.addView(b, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT))
            h.addView(r)
            return
        }
        val card = Ui.col(this).apply {
            setPadding(Ui.dp(this@MainActivity, 16), Ui.dp(this@MainActivity, 14), Ui.dp(this@MainActivity, 16), Ui.dp(this@MainActivity, 16))
            background = GradientDrawable().apply {
                cornerRadius = Ui.dp(this@MainActivity, 14).toFloat()
                setColor(getColor(R.color.accentSoft)); setStroke(1, getColor(R.color.accent))
            }
        }
        card.addView(Ui.text(this, tr("새 판 $ver 이 있어요", "Version $ver is available"), 17f, bold = true))
        val allowed = Updater.allowed(this)
        val warn = !busy && (!allowed || n.state == Updater.State.ERROR || n.state == Updater.State.NEED_CONFIRM)
        val sub = when {
            busy -> n.text
            !allowed && Updater.autoBlocker(this) -> tr("삼성 '자동 차단'이 켜져 있어 설치를 허용할 수 없어요 — 설정 › 보안 및 개인정보 보호 › 자동 차단을 끄고 눌러 주세요", "Samsung Auto Blocker is on, so installs can't be allowed — turn it off in Settings › Security and privacy › Auto Blocker, then tap")
            !allowed -> tr("누르면 '설치 허용' 설정 화면이 열려요. 켜고 돌아오면 바로 바뀌어요", "Tap to open the 'Allow installs' setting. Turn it on and come back to update")
            n.state == Updater.State.NEED_CONFIRM -> tr("마지막으로 설치 확인 창에서 [업데이트]를 눌러 주세요", "Last step: tap [Update] in the install window")
            n.state == Updater.State.WAIT -> tr("눌러서 지금 바꾸거나, 앱 화면을 닫으면 저절로 바뀌어요", "Tap to update now, or it updates when you close the app")
            n.state == Updater.State.ERROR -> n.text
            else -> tr("누르면 받아서 바로 바꿔요 — 펫이 잠깐 사라졌다 다시 나와요", "Tap to download and update — your pet disappears for a moment")
        }
        card.addView(Ui.phrase(Ui.text(this, sub, 13.5f, if (warn) R.color.warn else R.color.ink2)), Ui.lp(top = Ui.dp(this, 4)))
        val b = Ui.button(this, when (n.state) {
            Updater.State.CHECKING, Updater.State.DOWNLOADING -> tr("받는 중…", "Downloading…")
            Updater.State.INSTALLING -> tr("바꾸는 중…", "Updating…")
            else -> tr("업데이트", "Update")
        }, main = true) { if (Updater.go(this)) upAllow = true }
        b.isEnabled = !busy; b.alpha = if (busy) 0.6f else 1f
        b.minHeight = Ui.dp(this, 52); b.minimumHeight = Ui.dp(this, 52)
        b.contentDescription = tr("새 판 $ver 으로 업데이트", "Update to version $ver")
        card.addView(b, Ui.lp(top = Ui.dp(this, 12)))
        h.addView(card)
    }

    /** 넣을지 묻는 창(잇달아 와도 하나만)과 그 묶음 */
    private var asking: android.app.AlertDialog? = null
    private var askingZip: android.net.Uri? = null

    /** 밖에서 연 펫 묶음(zip): 파일 앱에서 고른 것은 바로, 다른 앱이 보낸 것은 묻고 나서(Incoming) */
    private fun handleZip(i: Intent?) {
        val uri = i?.data ?: return
        if (i.action != Intent.ACTION_VIEW) return
        if (Incoming.askFile(Incoming.sender(this))) askZip(uri) else takeZip(uri)
    }

    private fun askZip(uri: android.net.Uri) {
        asking?.dismiss()
        askingZip = uri
        asking = Ui.confirmAdd(this, no = { askingZip = null }) { askingZip = null; takeZip(uri) }
    }

    override fun onSaveInstanceState(out: Bundle) {
        super.onSaveInstanceState(out)
        askingZip?.let { out.putParcelable(ASKING, it) }
    }

    /** 묶음을 데이터/inbox 로 옮겨 넣음 */
    private fun takeZip(uri: android.net.Uri) {
        io.execute {
            try {
                // 다 옮긴 뒤에 inbox 로: 앱을 켤 때 도는 넣기(importInbox)가 옮기던 파일을 깨진 zip 으로 보고 지우지 않게
                val name = "open-${System.currentTimeMillis()}.zip"
                val out = File(cacheDir, name)
                try {
                    val ok = contentResolver.openInputStream(uri)!!.use { inp -> out.outputStream().use { PackIo.copyMax(inp, it, PackIo.MAX_ZIP) } }
                    if (!ok) throw PackError(tr("묶음이 너무 커요(200MB 넘음)", "The pack is too big (over 200MB)"))
                    if (!out.renameTo(File(File(filesDir, "inbox").apply { mkdirs() }, name))) throw java.io.IOException("inbox")
                } catch (e: Exception) { out.delete(); throw e }
                runOnUiThread { PetService.start(this, PetService.A_IMPORT); Toast.makeText(this, tr("펫 묶음을 넣는 중이에요", "Adding the pet pack"), Toast.LENGTH_SHORT).show() }
            } catch (e: Exception) {
                val why = (e as? PackError)?.message ?: tr("묶음을 읽지 못했어요", "Couldn't read the pack")
                runOnUiThread { Toast.makeText(this, why, Toast.LENGTH_SHORT).show() }
            }
        }
    }

    // ---- 화면

    /** 지금 채우는 기둥(좁으면 body, 넓으면 왼쪽·오른쪽) */
    private lateinit var cur: LinearLayout

    private fun section(title: String, top: Int = 24) {
        cur.addView(Ui.line(this), Ui.lp(h = 1, top = Ui.dp(this, top)))
        cur.addView(Ui.text(this, title, 13f, R.color.sub, bold = true), Ui.lp(top = Ui.dp(this, 16)))
    }

    private fun draw() {
        body.removeAllViews()
        val active = PetWall.isActive(this)
        val head = Ui.row(this)
        // 머리줄 아이콘 = 앱 아이콘(런처와 같은 적응형 아이콘)
        head.addView(ImageView(this).apply { setImageResource(R.mipmap.ic_launcher); contentDescription = null }, LinearLayout.LayoutParams(Ui.dp(this, 40), Ui.dp(this, 40)))
        head.addView(Ui.text(this, getString(R.string.app_name), 22f, bold = true), Ui.lp(0, weight = 1f))
        head.addView(Ui.text(this, if (active) tr("홈 배경 걸림", "On home screen") else tr("홈 배경 안 걸림", "Not on home screen"), 13f, if (active) R.color.accent else R.color.sub, bold = true))
        body.addView(head)
        // 알람 · 펫 · 놀이터 · 정보(펼친 화면은 왼쪽 알람·펫, 오른쪽 놀이터·정보)
        val (left, right) = Ui.columns(this, body)
        cur = left
        drawAlarms(top = 20)
        drawPets()
        cur = right
        drawPlay(top = if (left !== right) 20 else 24)
        drawAbout()
        // 광고 자리 — 지금은 비어 있고 안 보임(빈 칸도 안 보임).
        // 광고를 넣을 때 이 칸(adSlot)에 넣고 VISIBLE 로
        cur = body
        adSlot = android.widget.FrameLayout(this).apply { visibility = android.view.View.GONE; contentDescription = tr("광고", "Ad") }
        body.addView(adSlot, Ui.lp(top = Ui.dp(this, 24)))
        drawSamsungTip()
        // 업데이트는 맨 아래(스스로 업데이트를 안 쓰는 빌드면 제목도 없음)
        upHost = null
        if (Updater.enabled(this)) {
            section(tr("업데이트", "Update"))
            val up = Ui.col(this)
            body.addView(up, Ui.lp(top = Ui.dp(this, 10)))
            upHost = up
            paintUpdate(Updater.note(this))
        }
    }

    /** 삼성 '두 번 눌러 화면 끄기'가 켜져 있을 때만 업데이트 위에 작은 알림 한 장(그 설정이 꺼지면 저절로 사라짐 · [닫기]로 다시 안 보임) */
    private fun drawSamsungTip() {
        if (!SamsungTip.visible(this)) return
        val card = Ui.col(this).apply {
            setPadding(Ui.dp(this@MainActivity, 14), Ui.dp(this@MainActivity, 12), Ui.dp(this@MainActivity, 14), Ui.dp(this@MainActivity, 12))
            background = GradientDrawable().apply {
                cornerRadius = Ui.dp(this@MainActivity, 14).toFloat()
                setColor(getColor(R.color.warnSoft)); setStroke(1, getColor(R.color.warn))
            }
        }
        card.addView(Ui.phrase(Ui.text(this,
            tr("홈 화면에서 펫을 두 번 누르면 화면이 꺼지는 건 삼성 '두 번 눌러 화면 끄기' 기능이에요",
                "On the home screen, the screen turning off when you double-tap a pet is Samsung's 'Double tap to turn off screen'"),
            13.5f, R.color.ink2)))
        val acts = Ui.row(this, 8)
        acts.addView(Ui.button(this, tr("바로 끄러 가기", "Go turn it off"), main = true) { SamsungGuide.go(this) }, Ui.lp(0, weight = 1f))
        acts.addView(Ui.button(this, tr("닫기", "Dismiss")) { SamsungTip.dismiss(this); draw() }, Ui.lp(0, weight = 1f))
        card.addView(acts, Ui.lp(top = Ui.dp(this, 10)))
        body.addView(card, Ui.lp(top = Ui.dp(this, 24)))
    }

    /** 나중에 광고를 넣을 칸(업데이트 바로 위) — 지금은 GONE */
    private var adSlot: android.widget.FrameLayout? = null

    // ---- 정보: 오픈소스 라이선스 한 줄 + 회사 저작권
    // 글은 빌드 때 scripts/licenses.mjs 가 만든 assets/THIRD-PARTY-NOTICES.txt

    private fun drawAbout() {
        section(tr("정보", "About"))
        cur.addView(Ui.menuRow(this, Ui.Icon.APP, tr("오픈소스 라이선스", "Open source licenses")) { showLicenses() }, Ui.lp(top = Ui.dp(this, 8)))
        cur.addView(Ui.text(this, "${getString(R.string.app_name)} ${Updater.me(this).first} · ${if (I18n.ko) COPYRIGHT else COPYRIGHT_EN}", 12f, R.color.sub), Ui.lp(top = Ui.dp(this, 8)))
    }

    private fun showLicenses() {
        val text = try { assets.open("THIRD-PARTY-NOTICES.txt").bufferedReader().use { it.readText() } } catch (e: Exception) { tr("라이선스 글을 못 읽었어요: ", "Couldn't read the licenses: ") + e.message }
        val pad = Ui.dp(this, 16)
        val tv = Ui.text(this, text, 11f, R.color.ink2).apply { typeface = android.graphics.Typeface.MONOSPACE; setTextIsSelectable(true); setPadding(pad, pad / 2, pad, pad) }
        android.app.AlertDialog.Builder(this)
            .setTitle(tr("오픈소스 라이선스", "Open source licenses"))
            .setView(ScrollView(this).apply { addView(tv) })
            .setPositiveButton(tr("닫기", "Close"), null)
            .show()
    }

    // ---- 놀이터: 펫이 노는 홈 화면 — 걸려 있지 않으면 [홈 화면에 펫 걸기] · [다닐 자리 맞추기] 한 줄(누르면 AreaActivity)

    private fun drawPlay(top: Int) {
        section(tr("놀이터", "Playground"), top = top)
        if (!PetWall.isActive(this)) {
            cur.addView(Ui.button(this, tr("홈 화면에 펫 걸기", "Put pets on home screen"), main = true) {
                if (!PetWall.apply(this)) Toast.makeText(this, tr("이 폰은 움직이는 배경을 걸 수 없어요", "This phone can't use a live wallpaper"), Toast.LENGTH_LONG).show()
            }.apply { minHeight = Ui.dp(this@MainActivity, 52); minimumHeight = Ui.dp(this@MainActivity, 52) }, Ui.lp(top = Ui.dp(this, 12)))
        }
        val custom = listOf("n", "w", "l").any { WallPhoto.area(this, it) != null }
        cur.addView(Ui.item(this, tr("다닐 자리 맞추기", "Set play area"), if (custom) tr("직접 맞춘 자리에서 놀아요", "Plays in the area you set") else tr("기본 자리(홈 화면 아래)에서 놀아요", "Plays in the default area (bottom of home screen)")) {
            startActivity(Intent(this, AreaActivity::class.java))
        }, Ui.lp(top = Ui.dp(this, 4)))
    }

    // ---- 펫(0.4.4):
    // 움직이는 모습 격자(칸에 단추·숫자 없음, 이름만 작게) · 누르면 큰 모습 시트에서 크기·지우기(한 번 묻고) · 아래 [+ 펫 더하기]

    /** 공식 펫 새 판 받는 중 한 줄(Official.note) */
    private var offNote: android.widget.TextView? = null
    private val offListen: () -> Unit = { paintOff() }

    private fun paintOff() {
        val t = offNote ?: return
        val n = Official.note
        t.text = n.orEmpty()
        t.visibility = if (n == null) android.view.View.GONE else android.view.View.VISIBLE
    }

    private fun drawPets() {
        val packs = PackIo.all(Store.packsRoot(this))
        val byId = packs.associateBy { it.id }
        val pets = Store.pets(this)
        section(if (pets.isEmpty()) tr("펫", "Pets") else tr("펫 ${pets.size}마리", "Pets · ${pets.size}"))
        if (pets.isNotEmpty()) {
            val grid = Grid(this, minDp = 92, gapDp = 10)
            for (p in pets) {
                val pack = byId[p.pack]
                grid.addView(PetUi.cell(this, pack?.name ?: tr("(그림 없음)", "(no art)"), pack?.let { Clips.parts(it, false) }.orEmpty()) { openPet(p.id) })
            }
            cur.addView(grid, Ui.lp(top = Ui.dp(this, 12)))
        }
        offNote = Ui.text(this, "", 12.5f, R.color.sub).also { cur.addView(it, Ui.lp(top = Ui.dp(this, 8))) }
        paintOff()
        if (packs.isNotEmpty()) cur.addView(Ui.button(this, tr("+ 펫 더하기", "+ Add pet")) {
            startActivity(Intent(this, PetPickActivity::class.java))
        }, Ui.lp(top = Ui.dp(this, 12)))
    }

    /** 펫 큰 모습: 움직이는 큰 모습(동작을 돌아가며) · 크기 · [지우기](한 번 묻고 — 마지막 한 마리는 못 지움, 까닭을 그 자리에) */
    private fun openPet(id: String) {
        val p = Store.pets(this).firstOrNull { it.id == id } ?: return
        val pack = PackIo.load(java.io.File(Store.packsRoot(this), p.pack))
        val name = pack?.name ?: tr("(그림 없음)", "(no art)")
        // 출처: 공식 펫 판을 아는 묶음(앱에 든·서버에서 바꾼 공식 펫)은 '아이콘펫 공식 펫'
        val from = pack?.let { if (Official.ver(this, it.id).isNotEmpty()) tr("아이콘펫 공식 펫", "Official IconPet pet") else PackDedupe.source(it.id) }.orEmpty()
        val sh = PetUi.sheet(this, name, from, pack?.let { Clips.parts(it, true) }.orEmpty())
        sh.acts.addView(PetUi.sizeRow(this, p.size) { v ->
            Store.update(this, p.id) { it.copy(size = PetConf.clampSize(v)) }
            PetService.start(this, PetService.A_SIZE, p.id)
        })
        val last = Store.pets(this).size <= 1
        // 마지막 한 마리는 지우지 않음(지워도 펫 그림이 있으면 저절로 한 마리가 다시 나옴)
        val del = Ui.button(this, tr("지우기", "Remove"), danger = true, leading = Ui.Icon.TRASH) {
            Ui.confirmRemove(this, name) {
                Store.removePet(this, p.id)
                PetService.start(this, PetService.A_RELOAD)
                sh.dialog.dismiss()
                draw()
            }
        }.apply { isEnabled = !last; alpha = if (last) 0.45f else 1f; minHeight = Ui.dp(this@MainActivity, 50); minimumHeight = Ui.dp(this@MainActivity, 50) }
        sh.acts.addView(del, Ui.lp(top = Ui.dp(this, 14)))
        if (last) sh.acts.addView(Ui.text(this, tr("펫이 한 마리뿐이라 지울 수 없어요", "You can't remove your only pet"), 12.5f, R.color.sub).apply { gravity = android.view.Gravity.CENTER }, Ui.lp(top = Ui.dp(this, 6)))
        sh.dialog.setOnDismissListener { draw() }
    }

    // ---- 알람(이 앱의 주 기능 — 첫 화면 맨 위): 펫이 알람 시간에 깨움 — 시각·요일·끄려면 누를 횟수

    private fun drawAlarms(top: Int) {
        section(tr("알람", "Alarms"), top = top)
        val alarms = Store.alarms(this)
        if (alarms.isEmpty()) cur.addView(Ui.text(this, tr("펫을 정한 횟수만큼 눌러야 꺼지는 알람이에요.", "Alarms that stop only after you tap your pet the set number of times."), 13f, R.color.sub), Ui.lp(top = Ui.dp(this, 8)))
        for (a in alarms) {
            val sw = Ui.switch(this, a.on) { v ->
                Store.putAlarm(this, a.copy(on = v)); Wake.schedule(this)
                if (v) AlarmActivity.ensureRing(this)
                draw()
            }
            cur.addView(Ui.item(this, a.time(), "${a.name} · ${Alarm.daysLabel(a.days)} · " + tr("${a.taps}번 눌러 끄기", "tap ${a.taps}× to stop"), sw) {
                startActivity(Intent(this, AlarmActivity::class.java).putExtra("id", a.id))
            }, Ui.lp(top = Ui.dp(this, 4)))
        }
        cur.addView(Ui.button(this, tr("+ 알람 더하기", "+ Add alarm")) { startActivity(Intent(this, AlarmActivity::class.java)) }, Ui.lp(top = Ui.dp(this, 12)))
    }

    override fun onRequestPermissionsResult(code: Int, p: Array<out String>, r: IntArray) {
        // 알림 권한 창이 닫힘 → 처음 열 때 할 일(배경 사진)을 이어서
        if (code == 1) { askingNotif = false; if (intro) runIntro() }
        if (code == AlarmActivity.REQ_RING && r.firstOrNull() != android.content.pm.PackageManager.PERMISSION_GRANTED) AlarmActivity.openNotes(this)
        draw()
    }
}
