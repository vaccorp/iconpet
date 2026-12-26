package kr.co.vaccorp.mypet

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.graphics.Canvas
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.os.UserManager
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.widget.TextView
import android.window.OnBackInvokedDispatcher
import java.io.File

/**
 * 깨우기 알람 화면: 잠금 화면 위로 켜지고 펫이 크게 나옴. 펫을 정한 횟수만큼 눌러야 꺼짐(끄기 단추 없음, 뒤로 가기 막음).
 * 폰을 막 다시 켜 잠금을 풀기 전에는 펫 그림을 못 읽어 앱 얼굴 그림으로.
 */
class RingActivity : Activity() {
    private lateinit var left: TextView
    private lateinit var pic: PetPic
    private val h = Handler(Looper.getMainLooper())

    override fun onCreate(s: Bundle?) {
        super.onCreate(s)
        if (!Ringer.ringing) { Ringer.clearNote(this); return finish() }
        setShowWhenLocked(true)
        setTurnScreenOn(true)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT) { /* 펫을 눌러야 꺼짐 */ }

        val root = Ui.col(this).apply { gravity = Gravity.CENTER_HORIZONTAL }
        root.setOnApplyWindowInsetsListener { v, ins ->
            val b = ins.getInsets(android.view.WindowInsets.Type.systemBars())
            v.setPadding(Ui.dp(this, 24), b.top + Ui.dp(this, 32), Ui.dp(this, 24), b.bottom + Ui.dp(this, 40)); ins
        }
        root.addView(Ui.text(this, Ringer.time, 56f, bold = true).apply { gravity = Gravity.CENTER }, Ui.lp())
        root.addView(Ui.text(this, Ringer.name, 17f, R.color.sub).apply { gravity = Gravity.CENTER }, Ui.lp(top = Ui.dp(this, 4)))
        pic = PetPic(this) { tapped() }
        pic.contentDescription = tr("펫 — 누를 때마다 하나씩 줄어요", "Pet: each tap lowers the count by one")
        root.addView(pic, Ui.lp(h = 0, weight = 1f, top = Ui.dp(this, 16)))
        left = Ui.text(this, "", 64f, bold = true).apply { gravity = Gravity.CENTER }
        root.addView(left, Ui.lp())
        root.addView(Ui.text(this, tr("번 더 누르면 꺼져요", "more taps to turn off"), 15f, R.color.sub).apply { gravity = Gravity.CENTER }, Ui.lp())
        setContentView(root)
        left.text = Ringer.left.toString()
        loadPet()
    }

    // 울리는 중에 다른 알람이 또 울림(singleTask) → 시각·이름·남은 횟수를 새로
    override fun onNewIntent(i: android.content.Intent) { super.onNewIntent(i); setIntent(i); recreate() }

    @Deprecated("") override fun onBackPressed() { /* 펫을 눌러야 꺼짐 */ }

    override fun onResume() {
        super.onResume()
        if (!Ringer.ringing) { Ringer.clearNote(this); finish(); return }
        left.text = Ringer.left.toString()
        pic.play(true)
        // 보이는 동안: 알림은 조용히(위 띠 없음), 다른 앱 위 펫은 치움
        Ringer.shown(this, true)
        PetService.live?.cover(true)
    }

    override fun onPause() {
        super.onPause()
        if (::pic.isInitialized) pic.play(false)
        Ringer.shown(this, false)
        PetService.live?.cover(false)
    }

    override fun onDestroy() {
        h.removeCallbacksAndMessages(null)
        if (::pic.isInitialized) {
            pic.play(false)
            // 펫 서비스가 꺼져 있으면 여기서 푼 그림을 바로 놓음(켜져 있으면 서비스가 1분 뒤 정리)
            pic.pack?.let { if (!PetService.running && PetWall.live == null) Sprites.drop(it.id) } // 홈 배경 펫이 같은 그림을 쓰는 중이면 놓지 않음
        }
        super.onDestroy()
    }

    private fun loadPet() {
        val um = getSystemService(UserManager::class.java)
        if (!um.isUserUnlocked) return
        val pets = Store.pets(this)
        val c = pets.firstOrNull { !it.hidden } ?: pets.firstOrNull() ?: return
        pic.pack = PackIo.load(File(Store.packsRoot(this), c.pack))
        pic.show("cheer")
    }

    private fun tapped() {
        val n = Ringer.tap(this)
        left.text = n.coerceAtLeast(0).toString()
        if (n <= 0) {
            pic.show("cheer")
            h.postDelayed({ finish() }, 600)
        } else pic.show(if (n % 2 == 0) "surprised" else "ouch", back = "cheer")
    }
}

/** 알람 화면의 큰 펫: 풀어 둔 동작 그림을 그 동작의 fps 로 그림(화면에 보일 때만). 그림이 없으면 앱 얼굴 */
@SuppressLint("ViewConstructor")
class PetPic(c: Context, private val onTap: () -> Unit) : View(c) {
    var pack: Pack? = null
    private var art = ""
    private var back: String? = null
    private var at = 0L
    private var frames: Frames? = null
    private var playing = false
    private val face by lazy { (c.getDrawable(R.drawable.ic_face)) }
    private val px = Ui.dp(c, 220)

    private val tick = object : Runnable {
        override fun run() {
            if (!playing) return
            val f = frames
            // 울리는 동안 그림을 쓰는 중이라고 알림(펫 서비스가 1분 넘게 안 쓴 그림을 놓을 때 빠지게). 이미 놓였으면 다시 받음
            if (f != null) {
                if (f.bmps.any { it.isRecycled }) { frames = null; show(art.ifEmpty { "cheer" }, back) } else f.used = SystemClock.uptimeMillis()
            }
            invalidate()
            if (f != null && back != null && !f.m.loop && SystemClock.uptimeMillis() - at > f.m.frames * 1000L / f.m.fps) { val b = back!!; back = null; show(b) }
            postDelayed(this, if (f == null) 500 else (1000f / f.m.fps * f.step).toLong().coerceIn(33L, 500L))
        }
    }

    fun show(name: String, back: String? = null) {
        val p = pack ?: return invalidate()
        art = p.art(name)
        this.back = back
        at = SystemClock.uptimeMillis()
        val want = art
        frames = Sprites.get(p, art, px, at) { if (art == want) Sprites.get(p, want, px, SystemClock.uptimeMillis()) {}?.let { frames = it; invalidate() } } ?: frames
        invalidate()
    }

    fun play(on: Boolean) {
        playing = on
        removeCallbacks(tick)
        if (on) post(tick)
    }

    override fun onDraw(cv: Canvas) {
        val f = frames
        if (f == null) {
            val d = face ?: return
            val s = minOf(width, height, px)
            d.setBounds((width - s) / 2, (height - s) / 2, (width + s) / 2, (height + s) / 2)
            d.draw(cv)
            return
        }
        val i = f.index(SystemClock.uptimeMillis() - at)
        val b = f.bmps.getOrNull(i) ?: return
        if (b.isRecycled) return
        val ox = (width - f.fw) / 2f
        val oy = (height - f.fh) / 2f
        cv.drawBitmap(b, ox + f.dx[i], oy + f.dy[i], null)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (e.actionMasked == MotionEvent.ACTION_UP) { performClick(); onTap() }
        return true
    }

    override fun performClick(): Boolean { super.performClick(); return true }
}

