package kr.co.vaccorp.mypet

import android.app.KeyguardManager
import android.app.WallpaperColors
import android.app.WallpaperManager
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Shader
import android.hardware.display.DisplayManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.Process
import android.os.SystemClock
import android.service.wallpaper.WallpaperService
import android.util.Log
import android.view.Choreographer
import android.view.Display
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.VelocityTracker
import android.view.ViewConfiguration
import android.view.WindowInsets
import android.view.WindowManager
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.Executors
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.random.Random

/**
 * 아이콘펫 홈 배경(라이브 배경, 0.4.0 기본 방식). 다른 앱 위 창(0.3.0)은 보안 설정에
 * 막히고, 위젯은 펫이 한자리에만 앉아 있어 이 방식으로 바꿈.
 * - 배경이라 홈 화면에서만 보이고 앱을 열면 저절로 가려짐 — '다른 앱 위'·'사용 정보' 같은 특별 권한이 하나도 없음.
 * - 바탕은 사람이 고른 자기 사진(WallPhoto, 화면 갈래마다 자르기). 쓰던 배경을 마음대로 지우지 않음.
 * - 펫은 홈 화면 전체를 다님(쪽을 넘겨도 화면에 그대로). 누르면 반응·찌르기·문지르기·끌기·던지기, 기울이면 미끄러짐.
 *   홈 앱이 배경에 손가락을 그대로 넘겨 줌(setTouchEventsEnabled) — 홈 앱도 같은 손가락을 받으니 빠르게 옆으로 쓸면 쪽 넘김으로 보고 펫을 잡지 않음.
 * - 보일 때만 움직이고 센서를 들음. 안 보이면(앱 열림·화면 꺼짐) 멈춤. 잠금 화면에서는 사진만.
 */
class PetWall : WallpaperService() {
    override fun onCreateEngine(): Engine = Eng()

    inner class Eng : Engine() {
        private val h = Handler(Looper.getMainLooper())
        private val ctx: Context get() = this@PetWall
        private var vis = false
        private var surf = false
        private var destroyed = false
        private var sw = 0
        private var sh = 0
        private var insL = 0
        private var insT = 0
        private var insR = 0
        private var insB = 0
        private var gotInsets = false
        /** 홈 앱이 알려 준 넘김 자리(0 왼쪽 끝 쪽 … 1 오른쪽 끝 쪽) · 쪽 사이(0 = 안 알려 줌) */
        private var xOff = 0.5f
        private var xStep = 0f
        var room = Room(1f, 1f, 0f)
            private set
        private var pets = listOf<WallPet>()
        private var stamp = ""
        private var lastTrim = 0L
        private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
        private val bgPaint = Paint(Paint.FILTER_BITMAP_FLAG or Paint.DITHER_FLAG)
        private val km by lazy { ctx.getSystemService(KeyguardManager::class.java) }
        private val tick = Runnable { frame() }
        /** 안 보인 지 조금 지나면 풀어 둔 그림을 놓음(정리는 그리는 중에만 돌아, 안 보이는 동안 마지막 그림이 그대로 남았음) */
        private val rest = Runnable { if (!vis) Sprites.rest(SystemClock.uptimeMillis(), inUse()) }
        /**
         * 화면 박자(vsync)에 맞춰 깨움(0.4.1 — 고치기 전: 걷기 33ms 를 바랐는데 그린 뒤부터 다시 33ms 를 세어
         * 평균 53ms·최대 129ms, 화면 박자와도 안 맞아 걸음이 들쭉날쭉). 이제 '이 장면 시작 + 기다림' 때의 화면 박자에 그림
         */
        private val choreo by lazy { Choreographer.getInstance() }
        private var vsyncAt = 0L
        private val vsync = Choreographer.FrameCallback { t -> vsyncAt = t / 1_000_000L; frame() }
        private val bubble by lazy { WallBubble(ctx) }
        private val social = Social()
        /** 다닐 자리의 가상 블록(0.4.9) — 놓기·부수기 셈은 Blocks, 그림은 BlockArt */
        private val blocks = Blocks()
        private val blockArt = BlockArt()
        private var socialAt = 0L
        /** 시험: 이 동작에 붙잡아 둠 */
        private var hold: Act? = null
        /** 그린 판 수(시험) */
        private var drawn = 0L
        /** 그리기 박자(시험 do=stats 로 새로 셈) */
        private val fs = FrameStats()

        // ---- 바탕 사진(뒤에서 풂 — 화면 크기·갈래·자르기·흐르기마다 한 장)
        private var bg: Bitmap? = null
        private var bgW = 0
        private var bgKey = ""
        private var bgWant = ""
        private var bgSrc: FloatArray? = null
        private var bgColors: WallpaperColors? = null

        // ---- 기울기
        private lateinit var tilt: TiltSensor
        private var tiltOn = true
        private var sense = 1f
        private var gx = 0f
        private var gy = 1f
        private var kickedGx = 0f
        private var kickedGy = 1f

        // ---- 손가락
        private val slop by lazy { ViewConfiguration.get(ctx).scaledTouchSlop.toFloat() }
        private val maxFling by lazy { ViewConfiguration.get(ctx).scaledMaximumFlingVelocity.toFloat() }
        private var grab: WallPet? = null
        private var dragging = false
        private var rubbing = false
        private var swiping = false
        private var downX = 0f
        private var downY = 0f
        private var downAt = 0L
        private var offX = 0f
        private var offY = 0f
        private var lastDown = 0L
        /** 마지막 손가락 알림 — 홈 앱이 손가락을 가져가 뗌·취소를 못 받으면 펫이 잡힌 채 남지 않게 */
        private var lastTouch = 0L
        private val rub = Rub()
        private var vt: VelocityTracker? = null
        private val touches = HashMap<String, WidgetPlan.Touch>()
        private val moods = HashMap<String, TapMood.State>()
        private val markPaint = android.text.TextPaint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }

        private val changed = object : BroadcastReceiver() {
            override fun onReceive(c: Context, i: Intent) {
                when (i.action) {
                    TEST -> test(i)
                    Intent.ACTION_USER_PRESENT -> frame()
                    else -> { reload(); loadBg(); frame() }
                }
            }
        }

        override fun onCreate(holder: SurfaceHolder) {
            super.onCreate(holder)
            setOffsetNotificationsEnabled(true)
            // 홈 앱이 받은 손가락을 배경에도 그대로 보냄(누르기·문지르기·끌기·던지기). 못 보내는 홈 앱은 '빈 곳 누름'(COMMAND_TAP)만
            setTouchEventsEnabled(true)
            tiltOn = Store.tiltOn(ctx)
            sense = Store.tiltSense(ctx) / 100f
            tilt = TiltSensor(ctx, h) { x, y ->
                gx = x; gy = y
                if (hypot(x - kickedGx, y - kickedGy) > 0.15f) {
                    kickedGx = x; kickedGy = y
                    if (pets.any { !it.conf.hidden && it.brain.act != Act.FALL }) frame()
                }
            }
            ctx.registerReceiver(changed, IntentFilter().apply {
                addAction(PetService.CHANGED)
                addAction(Intent.ACTION_USER_PRESENT)
                addAction(TEST)
            }, RECEIVER_NOT_EXPORTED)
            if (!isPreview) live = this
            engines.add(this)
            reload()
            Log.i(TAG, "홈 배경 켜짐${if (isPreview) "(미리 보기)" else ""}")
        }

        override fun onDestroy() {
            destroyed = true
            engines.remove(this)
            h.removeCallbacksAndMessages(null)
            choreo.removeFrameCallback(vsync)
            if (::tilt.isInitialized) tilt.setActive(false)
            try { ctx.unregisterReceiver(changed) } catch (_: Exception) {}
            vt?.recycle(); vt = null
            if (live === this) live = null
            bg = null
            blockArt.release()
            Log.i(TAG, "홈 배경 꺼짐${if (isPreview) "(미리 보기)" else ""}")
            super.onDestroy()
        }

        override fun onVisibilityChanged(v: Boolean) {
            vis = v
            h.removeCallbacks(rest)
            if (v) {
                // 안 보이는 동안 펫·사진이 바뀌었으면 다시 읽음(알림을 놓쳤어도)
                tiltOn = Store.tiltOn(ctx)
                sense = Store.tiltSense(ctx) / 100f
                if (stamp != Store.petsStamp(ctx)) reload()
                loadBg()
                frame()
            } else {
                letGo()
                stopTick()
                syncTilt(false)
                h.postDelayed(rest, REST_MS)
            }
        }

        override fun onSurfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
            super.onSurfaceChanged(holder, format, width, height)
            val was = sw to sh
            sw = width; sh = height
            surf = true
            if (!isPreview) WallPhoto.setSeen(ctx, width, height)
            measure()
            if (was != (sw to sh)) { letGo(); Log.i(TAG, "배경 크기 ${sw}×$sh(${CropMath.kind(sw, sh)})${if (isPreview) " 미리 보기" else ""}") }
            loadBg()
            frame()
        }

        override fun onSurfaceDestroyed(holder: SurfaceHolder) {
            // vis 는 그대로(표면만 다시 만들면 onVisibilityChanged 가 다시 안 옴). 표면이 다시 오면 onSurfaceChanged 가 깨움
            surf = false
            stopTick()
            super.onSurfaceDestroyed(holder)
        }

        override fun onApplyWindowInsets(insets: WindowInsets) {
            super.onApplyWindowInsets(insets)
            val b = insets.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
            insL = b.left; insT = b.top; insR = b.right; insB = b.bottom
            gotInsets = true
            measure()
        }

        override fun onOffsetsChanged(xOffset: Float, yOffset: Float, xOffsetStep: Float, yOffsetStep: Float, xPixelOffset: Int, yPixelOffset: Int) {
            val moved = abs(xOffset - xOff) > 0.0005f
            xOff = xOffset
            xStep = xOffsetStep
            if (!isPreview) WallPhoto.setPages(ctx, pagesOf(xOffsetStep))
            // 사진이 쪽과 같이 흐를 때만 다시 그림(펫은 화면에 그대로라 넘길 때마다 그릴 까닭이 없음)
            if (moved && bgW > sw) frame()
        }

        override fun onComputeColors(): WallpaperColors? = bgColors

        override fun onCommand(action: String?, x: Int, y: Int, z: Int, extras: Bundle?, resultRequested: Boolean): Bundle? {
            // 손가락을 넘겨 주지 않는 홈 앱: '빈 곳 누름'만 옴. 손가락을 받은 직후의 같은 누름은 두 번 셈하지 않음
            if (action == WallpaperManager.COMMAND_TAP && SystemClock.uptimeMillis() - lastDown > 1000L && shown()) {
                pets.lastOrNull { !it.conf.hidden && it.hit.contains(x.toFloat(), y.toFloat()) }?.let { tap(it, "빈 곳 누름") }
            }
            return super.onCommand(action, x, y, z, extras, resultRequested)
        }

        // ---- 손가락: 누르기(감정이 돌아가며) · 문지르기 · 끌기 · 던지기. 두 번·길게 누르기는 안 씀(삼성 홈이 화면 끄기·홈 편집으로 먼저 가져감)

        override fun onTouchEvent(e: MotionEvent) {
            val now = SystemClock.uptimeMillis()
            lastTouch = now
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    lastDown = now
                    grab = null; dragging = false; rubbing = false; swiping = false
                    if (!shown()) return
                    val p = pets.lastOrNull { !it.conf.hidden && it.hit.contains(e.x, e.y) } ?: return
                    grab = p
                    downX = e.x; downY = e.y; downAt = now
                    offX = e.x - p.brain.x; offY = e.y - p.brain.y
                    rub.start(e.x)
                    vt?.recycle(); vt = VelocityTracker.obtain().also { it.addMovement(e) }
                }
                MotionEvent.ACTION_MOVE -> {
                    val p = grab ?: return
                    if (swiping) return
                    vt?.addMovement(e)
                    if (!dragging) {
                        val dx = e.x - downX
                        val dy = e.y - downY
                        val side = p.body * 0.6f
                        // 누르자마자 옆으로 빠르게 쓸기 = 홈 쪽 넘기기(홈 앱도 같은 손가락을 받음) → 펫은 잡지 않음
                        if (!rubbing && now - downAt < GRAB_MS && abs(dx) > side && abs(dx) > abs(dy) * 1.5f) {
                            swiping = true
                            Log.i(TAG, "배경: 쪽 넘기기로 봄(펫 안 잡음)")
                            return
                        }
                        if (rub.move(e.x, slop / 2f)) { rubbing = true; rubbed(p) }
                        if (Rub.drags(dx, dy, slop, side, rubbing)) {
                            dragging = true
                            p.brain.grab()
                            Log.i(TAG, "배경: 끌기 ${p.pack.name}")
                        }
                    }
                    if (dragging) {
                        p.brain.dragTo(e.x - offX, e.y - offY, room, p.half, p.body.toFloat())
                        frame()
                    }
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    val p = grab ?: return
                    grab = null
                    if (dragging) {
                        dragging = false
                        var tvx = 0f
                        var tvy = 0f
                        if (e.actionMasked == MotionEvent.ACTION_UP) vt?.let { it.addMovement(e); it.computeCurrentVelocity(1000, maxFling); tvx = it.xVelocity; tvy = it.yVelocity }
                        p.brain.release(room, p.half, p.body.toFloat(), tvx, tvy)
                        Log.i(TAG, if (p.brain.thrown) "배경: 던짐 ${tvx.roundToInt()},${tvy.roundToInt()}px/초" else "배경: 놓음")
                        frame()
                    } else if (e.actionMasked == MotionEvent.ACTION_UP && !swiping && !rubbing &&
                        hypot(e.x - downX, e.y - downY) <= slop * 2 && now - downAt < ViewConfiguration.getLongPressTimeout()
                    ) tap(p, "손가락")
                    vt?.recycle(); vt = null
                }
            }
        }

        /** 손 뗌을 못 받는 때(안 보임·크기 바뀜): 놓은 것으로 침 → 떨어지거나 벽에 매달림 */
        private fun letGo() {
            val p = grab
            grab = null
            vt?.recycle(); vt = null
            if (p != null && (dragging || p.brain.act == Act.DRAG)) p.brain.release(room, p.half, p.body.toFloat())
            dragging = false
        }

        private var tapAt = 0L
        private var tapHow = ""

        /** 한 번 누름 = 다음 감정(TapMood) — 감정 동작 + 머리 위 표시. 연달아 많이 누르면 귀찮아하며 조금 비켜 감 */
        private fun tap(p: WallPet, how: String) {
            val now = SystemClock.uptimeMillis()
            // 한 번 누름이 손가락·'빈 곳 누름'(홈 앱) 두 길로 다 오면 한 번만(어느 쪽이 먼저 와도 — 손가락 알림이 늦게 오면 lastDown 막기가 안 걸렸음)
            if (how != tapHow && now - tapAt < TAP_SAME_MS) { Log.i(TAG, "배경 누름 겹침 — 한 번으로($how)"); return }
            tapAt = now; tapHow = how
            val o = TapMood.tap(now, moods[p.conf.id] ?: TapMood.State())
            moods[p.conf.id] = o.state
            if (o.annoyed) {
                p.brain.flee(room, p.half, p.body.toFloat())
                pop(p, TapMood.SAY_ANNOYED.random())
            } else p.brain.tap(o.mood.motion)
            p.showMark(o.mood.mark, now)
            Log.i(TAG, "배경 누름(${how}) ${p.pack.name}: ${o.mood.motion}(${p.pack.art(o.mood.motion)}) ${o.mood.mark}${if (o.annoyed) " 귀찮아함" else ""}")
            frame()
        }

        /** 문지름(데스크톱 쓰다듬기): 좋아함 → 20초 안에 또 문지르면 부끄럼(말) */
        private fun rubbed(p: WallPet) {
            val rx = WidgetPlan.stroke(System.currentTimeMillis(), touches[p.conf.id] ?: WidgetPlan.Touch(), { p.pack.art(it) }, { extraOf(p, it) }, { it.random() })
            touches[p.conf.id] = rx.next
            p.brain.tap(rx.art)
            rx.say?.let { pop(p, it, 2_200L) }
            Log.i(TAG, "배경 문지름 ${p.pack.name}: ${rx.kind}(${rx.art})")
            frame()
        }

        /** 공방에서 더한 그 때의 동작(반쯤만 고름) */
        private fun extraOf(p: WallPet, w: String): String? {
            val l = p.pack.motions.keys.filter { Motions.extraWhen(it) == w }
            return if (l.isNotEmpty() && Random.nextBoolean()) l.random() else null
        }

        /** 펫이 잠깐 하는 말(아야·부끄럼) — 펫 머리 위에 붙어 다님 */
        private fun pop(p: WallPet, text: String, ms: Long = 1_600L) {
            bubble.show(p.conf.id, text, SystemClock.uptimeMillis(), ms, sw)
        }

        // ---- 펫·자리

        private fun bodyOf(c: PetConf) = (PetService.BODY_DP * ctx.resources.displayMetrics.density * PetConf.clampSize(c.size) / 100f).roundToInt().coerceAtLeast(8)

        private fun measure() {
            if (sw <= 0 || sh <= 0) return
            if (!gotInsets) readInsets()
            val body = pets.maxOfOrNull { it.body }?.toFloat() ?: (PetService.BODY_DP * ctx.resources.displayMetrics.density)
            // 다닐 자리 = 사람이 앱에서 정한 네모(접은·펼친 화면 따로). 안 정했으면 기본: 상태 줄 아래 ~ 쪽 번호 점 바로 위
            // (점·독 아래로 안 내려감 — 펫이 아이콘 뒤에 숨거나, 펫을 누르려다 그 앱이 열리지 않게. 독 높이는 홈 앱이 알려 주지 않아 흔한 높이)
            val kind = CropMath.kind(sw, sh)
            if (!isPreview && gotInsets) WallPhoto.setSeenIns(ctx, kind, insL, insT, insR, insB)
            room = AreaMath.room(WallPhoto.area(ctx, kind), sw, sh, insL, insT, insR, insB, ctx.resources.displayMetrics.density, body)
            // 화면 크기보다 먼저 세운 펫은 1px 다닐 곳에서 모두 왼쪽 끝으로 몰렸음 → 크기를 알면 고르게 다시 세움.
            // 자리가 바뀌어 밖에 남은 펫은 안으로(바닥에 세움)
            for (p in pets) {
                val b = p.brain
                if (p.blind) { p.blind = false; b.place(spot(), room.floor, room) }
                else if (b.act != Act.DRAG && (b.y > room.floor + 1f || b.y < room.top || b.x < room.left + p.half - 1f || b.x > room.w - p.half + 1f))
                    b.place(b.x.coerceIn(room.left + p.half, (room.w - p.half).coerceAtLeast(room.left + p.half)), room.floor, room)
            }
            // 블록: 다닐 자리·펫 크기가 바뀌었거나 켜고 끌 때만 새로 놓음(올라선 블록이 사라지면 펫은 떨어짐)
            blocks.layout(room, BLOCK_DP * ctx.resources.displayMetrics.density, body, WallPhoto.blocks(ctx), SystemClock.uptimeMillis())
        }

        /** 창 덧대기를 아직 못 받았으면 화면 크기 정보에서 읽음(상태 줄·내비게이션 줄) */
        private fun readInsets() {
            try {
                val m = (displayContext ?: ctx).getSystemService(WindowManager::class.java)?.currentWindowMetrics ?: return
                val b = m.windowInsets.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout())
                insL = b.left; insT = b.top; insR = b.right; insB = b.bottom
            } catch (_: Exception) {}
        }

        private fun spot() = room.left + (room.w - room.left) * (0.2f + 0.6f * Random.nextFloat())

        /** 펫 목록을 다시 읽음 — 같은 펫·같은 묶음·같은 크기는 자리 그대로(크기만 바뀌면 takeOver 로 벽·높이까지 그대로) */
        private fun reload() {
            val packs = PackIo.all(Store.packsRoot(ctx)).associateBy { it.id }
            val old = pets.associateBy { it.conf.id }
            val list = ArrayList<WallPet>()
            for (c in Store.pets(ctx)) {
                val p = packs[c.pack] ?: continue
                val body = bodyOf(c)
                val prev = old[c.id]
                if (prev != null && prev.pack.id == p.id && prev.body == body && prev.pack.motions == p.motions) { prev.conf = c; list.add(prev); continue }
                val wp = WallPet(c, p, body, blocks)
                if (prev != null && prev.pack.id == p.id) { wp.brain.takeOver(prev.brain, room, body.toFloat()); wp.blind = prev.blind }
                else { wp.brain.place(spot(), room.floor, room); wp.blind = sw <= 0 || sh <= 0 }
                list.add(wp)
            }
            pets = list
            blocks.brains = list.filter { !it.conf.hidden }.map { it.brain }
            stamp = Store.petsStamp(ctx)
            if (bubble.petId != null && list.none { it.conf.id == bubble.petId }) bubble.clear()
            measure()
        }

        /** 펫을 보일 때인지: 미리 보기는 늘 · 홈은 잠금 화면이 아닐 때만(잠금 화면엔 사진만) */
        private fun shown() = vis && (isPreview || !km.isKeyguardLocked)

        // ---- 바탕 사진

        private fun loadBg() {
            if (sw <= 0 || sh <= 0 || destroyed) return
            val kind = CropMath.kind(sw, sh)
            val at = WallPhoto.at(ctx)
            val crop = WallPhoto.crop(ctx, kind)
            val flow = WallPhoto.flow(ctx)
            val key = "$at|$kind|${sw}x$sh|$crop|$flow"
            if (key == bgKey || key == bgWant) return
            bgWant = key
            val w = sw
            val hh = sh
            if (at == 0L) {
                // 사진 없음(미리 보기·사진을 지움) → 앱 바탕색 흐름
                bg = null; bgW = 0; bgSrc = null; bgKey = key
                bgColors = WallpaperColors(android.graphics.Color.valueOf(ctx.getColor(R.color.bg)), android.graphics.Color.valueOf(ctx.getColor(R.color.fill)), null)
                try { notifyColorsChanged() } catch (_: Exception) {}
                frame()
                return
            }
            decoder.execute {
                val (pw, ph) = WallPhoto.size(ctx)
                var bmp: Bitmap? = null
                var stripW = w
                var src: FloatArray? = null
                if (pw > 0 && ph > 0) {
                    val base = CropMath.src(pw, ph, w, hh, crop)
                    if (flow) {
                        // 넘기면 같이 흐름: 고른 네모 양옆 띠를 한 장으로 풀어 두고 쪽 자리만큼 옮겨 그림
                        val s = CropMath.scale(pw, ph, w, hh, CropMath.clamp(pw, ph, w, hh, crop))
                        val (sl, sr) = CropMath.strip(pw, base[0], base[2] - base[0])
                        stripW = ((sr - sl) * s).roundToInt().coerceAtLeast(w)
                        src = floatArrayOf(sl, base[1], sr, base[3])
                    } else src = base
                    bmp = WallPhoto.decode(ctx, src, stripW, hh)
                }
                val colors = try { bmp?.let { WallpaperColors.fromBitmap(it) } } catch (_: Throwable) { null }
                // 그래픽 메모리로 옮겨 앱 메모리를 비움(못 옮기면 그대로)
                val out = bmp?.let { b -> try { b.copy(Bitmap.Config.HARDWARE, false)?.also { b.recycle() } ?: b } catch (_: Throwable) { b } }
                h.post {
                    if (destroyed || bgWant != key) return@post
                    bg = out; bgW = if (out != null) stripW else 0; bgSrc = src; bgKey = key
                    if (colors != null) { bgColors = colors; try { notifyColorsChanged() } catch (_: Exception) {} }
                    Log.i(TAG, "바탕 사진 ${if (out != null) "${stripW}×$hh" else "못 풂"} (${kind}${if (flow) " 흐름" else ""})")
                    frame()
                }
            }
        }

        private fun drawBg(cv: Canvas) {
            val b = bg
            if (b != null) {
                if (bgW > sw && b.height == sh) {
                    val x = -((bgW - sw) * xOff.coerceIn(0f, 1f)).roundToInt()
                    cv.drawBitmap(b, x.toFloat(), 0f, bgPaint)
                } else if (b.width == sw && b.height == sh) cv.drawBitmap(b, 0f, 0f, null)
                // 폴드를 접고 펴는 사이(새 크기 사진을 푸는 동안)만 늘려 그림
                else cv.drawBitmap(b, null, Rect(0, 0, sw, sh), bgPaint)
            } else {
                bgPaint.shader = LinearGradient(0f, 0f, 0f, sh.toFloat(), ctx.getColor(R.color.bg), ctx.getColor(R.color.fill), Shader.TileMode.CLAMP)
                cv.drawRect(0f, 0f, sw.toFloat(), sh.toFloat(), bgPaint)
                bgPaint.shader = null
            }
        }

        // ---- 한 걸음·그리기

        private fun stopTick() {
            h.removeCallbacks(tick)
            choreo.removeFrameCallback(vsync)
        }

        /** 다음 장면: 이 장면 시작(start)에서 wait 뒤. 짧으면 그때의 화면 박자에, 길면(쉬는 펫·잠금 화면) 그냥 때맞춰 */
        private fun schedule(start: Long, wait: Long) {
            val left = start + wait - SystemClock.uptimeMillis()
            if (wait >= 300L) h.postDelayed(tick, left.coerceAtLeast(0L))
            else choreo.postFrameCallbackDelayed(vsync, (left - VSYNC_EARLY_MS).coerceAtLeast(0L))
        }

        private fun frame() {
            stopTick()
            if (destroyed || !vis || !surf || sw <= 0) { vsyncAt = 0L; return }
            // 화면 박자에서 깨면 그 박자 때(걸음이 박자마다 고르게), 손가락·센서·알림으로 깨면 지금
            val clock = SystemClock.uptimeMillis()
            val now = if (vsyncAt > 0L && clock - vsyncAt in 0L..40L) vsyncAt else clock
            vsyncAt = 0L
            // 잡은 채 손가락 소식이 3초 넘게 없으면(홈 앱이 가져가 뗌·취소가 안 옴) 그 자리에서 놓음 → 자연스럽게 내려앉음
            if (grab != null && dragging && clock - lastTouch > 3_000L) letGo()
            val show = shown()
            var wait = 500L
            if (show) {
                blocks.tick(now)
                for (p in pets) if (!p.conf.hidden) {
                    wait = min(wait, p.step(now, room, gx, gy, tiltOn, sense, hold) { frame() })
                    if (p.markLeft(now) > 0) wait = min(wait, 33L)
                    p.emoteGap(now)?.let { wait = min(wait, it) }
                }
                socialStep(now)
                if (blocks.animating(now)) wait = min(wait, 33L)
            } else socialAt = 0L
            val t0 = System.nanoTime()
            draw(now, show)
            val drawMs = (System.nanoTime() - t0) / 1e6
            if (show) pets.firstOrNull { !it.conf.hidden }?.let { p -> fs.frame(now, drawMs, wait, p.artNow(), p.drawnIdx * (p.cur?.step ?: 1), p.cur?.m?.frames ?: 0) }
            if (now - lastTrim > 20_000) { lastTrim = now; Sprites.trim(now, inUse()) }
            syncTilt(show)
            val any = pets.any { !it.conf.hidden }
            val talk = bubble.left(now)
            when {
                show && any -> schedule(now, if (talk > 0) min(wait, talk + 16) else wait)
                // 잠금 화면 뒤: 풀리면 USER_PRESENT 가 깨우지만, 못 받는 기기를 위해 2초마다 한 번 봄
                !show && !isPreview && km.isKeyguardLocked -> h.postDelayed(tick, 2000)
            }
        }

        /** 지금 그리는 그림 — 미리 보기와 홈이 함께 떠 있을 때 서로의 것을 놓지 않게 모든 엔진 것을 합침 */
        private fun inUse(): Set<Frames> = engines.flatMap { e -> e.pets.mapNotNull { it.cur } }.toSet()

        private fun socialStep(now: Long) {
            val dt = if (socialAt == 0L) 0f else (now - socialAt) / 1000f
            socialAt = now
            val list = pets.filter { !it.conf.hidden }
            if (list.size < 2) return
            for (e in social.step(dt, list.map { Social.Who(it.conf.id, it.brain, it.body.toFloat(), it.half) }, room)) Log.i(TAG, "배경 펫끼리 $e")
        }

        private fun draw(now: Long, show: Boolean) {
            val holder = surfaceHolder
            val cv = try { holder.lockHardwareCanvas() } catch (e: Exception) { null } ?: return
            try {
                drawBg(cv)
                if (show) {
                    // 블록은 펫 뒤(바닥 펫이 블록 앞을 지나감) — 보이는 펫이 있을 때만
                    if (pets.any { !it.conf.hidden }) blockArt.draw(cv, blocks, now)
                    val minTouch = Ui.dp(ctx, 48)
                    for (p in pets) if (!p.conf.hidden) p.draw(cv, now, room, paint, minTouch) else p.hit.setEmpty()
                    for (p in pets) if (!p.conf.hidden) p.drawMark(cv, now, markPaint, sw)
                    for (p in pets) if (!p.conf.hidden) p.drawEmote(cv, now, Ui.dp(ctx, 14).toFloat(), Ui.dp(ctx, 24).toFloat(), false)
                    bubble.draw(cv, pets.firstOrNull { it.conf.id == bubble.petId && !it.conf.hidden }, now, sw, insT.toFloat(), (sh - insB).toFloat())
                } else {
                    pets.forEach { it.hit.setEmpty() } // 안 보이는 펫은 누를 수 없음
                    bubble.clear()
                }
                drawn++
            } finally {
                try { holder.unlockCanvasAndPost(cv) } catch (_: Exception) {}
            }
        }

        private fun syncTilt(show: Boolean) {
            if (!::tilt.isInitialized) return
            val want = show && tiltOn && !destroyed && surf && pets.any { !it.conf.hidden }
            tilt.sensitivity = sense
            if (want) tilt.rotation = rotation()
            tilt.setActive(want)
            if (!want) { gx = 0f; gy = 1f; kickedGx = 0f; kickedGy = 1f }
        }

        private fun rotation(): Int = try {
            ctx.getSystemService(DisplayManager::class.java)?.getDisplay(Display.DEFAULT_DISPLAY)?.rotation ?: 0
        } catch (_: Exception) { 0 }

        // ---- 시험(adb root 의 알림만 — 내보내지 않은 받는 곳)

        private fun test(i: Intent) {
            if (isPreview) return
            when (i.getStringExtra("do")) {
                "hold" -> { hold = when (i.getStringExtra("act")) { "WALK" -> Act.WALK; "IDLE" -> Act.IDLE; else -> null }; Log.i(TAG, "배경 시험: 붙잡음 $hold") }
                "say" -> pets.firstOrNull { !it.conf.hidden }?.let { pop(it, i.getStringExtra("text") ?: tr("안녕하세요", "Hello"), i.getLongExtra("ms", 4000L)) }
                // 시험: 보이는 펫이 모두 그 기분 동작을 함(love·sleep·sad·surprised·angry·cheer·dance — 머리 옆 감정 기호 사진용)
                "react" -> pets.filter { !it.conf.hidden }.forEach { it.brain.tap(i.getStringExtra("react") ?: "love") }
                "x" -> onOffsetsChanged(i.getFloatExtra("x", 0.5f), 0f, i.getFloatExtra("step", 0.25f), 0f, 0, 0)
                "place" -> {
                    // 펫 하나를 화면 비율 자리(fx, 바닥)에 세움 — 끌기·던지기 시험이 펫 자리를 알게
                    val k = i.getIntExtra("pet", 0)
                    pets.getOrNull(k)?.brain?.place(room.left + (room.w - room.left) * i.getFloatExtra("fx", 0.5f), room.floor, room)
                }
                "reload" -> { reload(); loadBg() }
                // 블록 시험: 다시 놓기 · 펫 k 를 블록 j 위에 · 펫 k 가 블록 j 를 부숨(사진용)
                "blocks" -> blocks.layout(room, BLOCK_DP * ctx.resources.displayMetrics.density, pets.maxOfOrNull { it.body }?.toFloat() ?: 1f, WallPhoto.blocks(ctx), SystemClock.uptimeMillis(), force = true)
                "perch" -> blocks.list.filter { it.alive }.getOrNull(i.getIntExtra("block", 0))?.let { b -> pets.getOrNull(i.getIntExtra("pet", 0))?.brain?.perchAt(b) }
                "smash" -> blocks.list.filter { it.alive && it.level == 0 }.getOrNull(i.getIntExtra("block", 0))?.let { b ->
                    pets.getOrNull(i.getIntExtra("pet", 0))?.let { p -> p.brain.smashAt(b, room, p.half) }
                }
                "stats" -> fs.reset(SystemClock.uptimeMillis())
                "alarm" -> {
                    // 홈 배경 방식(펫 서비스 없음)에서도 알람이 제때 울리는지 — 1~2분 뒤 시험 알람
                    val t = java.time.ZonedDateTime.now().let { if (it.second > 45) it.plusMinutes(2) else it.plusMinutes(1) }
                    Store.putAlarm(ctx, Alarm(Store.newAlarmId(), t.hour, t.minute, 0, "시험 알람", i.getIntExtra("snooze", 3)))
                    Wake.schedule(ctx)
                    Log.i(TAG, "배경 시험: 알람 %02d:%02d".format(t.hour, t.minute))
                }
            }
            frame()
            Log.i(TAG, "배경 상태 " + dump())
        }

        /** 시험 출력의 소수 값: 무한대·NaN 이면 글자로(JSONObject 가 받지 않아 앱이 죽었음 — 0.4.9 블록 시험) */
        private fun Double.fin(): Any = if (isFinite()) this else toString()

        private fun dump(): String {
            val j = JSONObject()
                .put("vis", vis).put("shown", shown()).put("w", sw).put("h", sh).put("kind", CropMath.kind(sw, sh))
                .put("ins", JSONArray(listOf(insL, insT, insR, insB)))
                .put("room", JSONArray(listOf(room.left.roundToInt(), room.top.roundToInt(), room.w.roundToInt(), room.floor.roundToInt())))
                .put("xOff", xOff.toDouble().fin()).put("xStep", xStep.toDouble().fin()).put("pages", pagesOf(xStep))
                .put("bg", if (bg != null) "photo" else "grad").put("bgW", bgW)
                .put("bgSrc", bgSrc?.let { s -> JSONArray(s.map { it.roundToInt() }) } ?: JSONArray())
                .put("tilt", JSONObject().put("on", tiltOn).put("active", ::tilt.isInitialized && tilt.active).put("gx", gx.toDouble().fin()).put("gy", gy.toDouble().fin()))
                .put("drawn", drawn).put("hold", hold?.name ?: "")
                .put("fs", SystemClock.uptimeMillis().let { t -> JSONObject().put("n", fs.n).put("gapAvg", fs.gapAvg().fin()).put("gapMax", fs.gapMax).put("late", fs.late)
                    .put("drawAvg", fs.drawAvg().fin()).put("drawMax", fs.drawMax.fin()).put("fps", fs.fps(t).fin()).put("artFps", fs.artFps(t).fin()).put("skips", fs.skips).put("line", fs.line(t)) })
                .put("on", ourFlags(ctx).let { f -> listOfNotNull(if (f and WallpaperManager.FLAG_SYSTEM != 0) "home" else null, if (f and WallpaperManager.FLAG_LOCK != 0) "lock" else null).joinToString("+") })
            val a = JSONArray()
            for (p in pets) a.put(JSONObject().put("id", p.conf.id).put("name", p.pack.name).put("hidden", p.conf.hidden)
                .put("act", p.brain.act.name).put("art", p.artNow()).put("perch", p.brain.perch).put("goal", p.brain.goal).put("x", p.brain.x.roundToInt()).put("y", p.brain.y.roundToInt())
                .put("mark", p.mark ?: "").put("dx", p.drawnX).put("dy", p.drawnY).put("deg", p.drawnDeg.toDouble().fin()).put("idx", p.drawnIdx)
                .put("hit", JSONArray(listOf(p.hit.left, p.hit.top, p.hit.right, p.hit.bottom).map { it.roundToInt() }))
                .put("span", JSONArray(listOf(p.span.left, p.span.top, p.span.right, p.span.bottom).map { it.roundToInt() })))
            j.put("pets", a)
            val bl = JSONArray()
            for (b in blocks.list) bl.put(JSONObject().put("id", b.id).put("l", b.l.roundToInt()).put("t", b.top.roundToInt()).put("s", b.s.roundToInt())
                .put("lv", b.level).put("kind", b.kind).put("alive", b.alive))
            j.put("blocks", bl).put("blocksOn", WallPhoto.blocks(ctx))
            if (bubble.text != null) j.put("bubble", JSONObject().put("text", bubble.text).put("pet", bubble.petId)
                .put("box", JSONArray(listOf(bubble.box.left, bubble.box.top, bubble.box.right, bubble.box.bottom).map { it.roundToInt() })))
            return j.toString()
        }
    }

    companion object {
        private const val TAG = "mypet"
        /** 시험 알림(adb root 만 — 내보내지 않은 받는 곳) */
        const val TEST = "kr.co.vaccorp.mypet.WALL_TEST"
        /** 손가락 누름과 홈 앱의 '빈 곳 누름'이 이 안에 같이 오면 한 번 누름(ms) */
        const val TAP_SAME_MS = 600L
        /** 화면 박자 기다림을 이만큼 일찍 걸어 둠(바란 때 바로 앞 박자를 놓치지 않게, ms) */
        const val VSYNC_EARLY_MS = 6L
        /** 안 보인 뒤 이만큼 지나면 그림을 놓음(ms) — 잠깐 다른 앱을 보고 오는 동안은 다시 풀지 않게 */
        const val REST_MS = 5_000L
        /** 블록 한 변(dp) — 홈 앱 아이콘만 하게 */
        const val BLOCK_DP = 52f
        /** 누른 뒤 이 안에 옆으로 빠르게 쓸면 쪽 넘기기(ms) */
        const val GRAB_MS = 180L

        /** 지금 홈 화면에 걸린 엔진(미리 보기 아닌 것) */
        @Volatile var live: PetWall.Eng? = null
        /** 떠 있는 엔진 모두(홈·미리 보기) — 메인 스레드에서만 */
        private val engines = HashSet<PetWall.Eng>()

        private val decoder = Executors.newSingleThreadExecutor { r -> Thread({ Process.setThreadPriority(Process.THREAD_PRIORITY_BACKGROUND); r.run() }, "pet-wall") }

        /** 홈 앱이 알려 준 쪽 사이 → 쪽 수(0 = 안 알려 줌 → 1) */
        fun pagesOf(step: Float): Int = if (step <= 0f || step > 1f) 1 else ((1f / step).roundToInt() + 1).coerceIn(1, 20)

        /** 우리 라이브 배경이 걸려 있는 화면들(FLAG_SYSTEM = 홈, FLAG_LOCK = 잠금 화면)의 묶음값. 0 = 어디에도 안 걸림 */
        fun ourFlags(c: Context): Int = try {
            val wm = WallpaperManager.getInstance(c)
            fun ours(info: android.app.WallpaperInfo?) = info != null && info.packageName == c.packageName && info.serviceName == PetWall::class.java.name
            var f = 0
            if (ours(wm.wallpaperInfo)) f = f or WallpaperManager.FLAG_SYSTEM
            if (android.os.Build.VERSION.SDK_INT >= 34 && ours(wm.getWallpaperInfo(WallpaperManager.FLAG_LOCK))) f = f or WallpaperManager.FLAG_LOCK
            // 잠금 화면이 따로 배경을 두지 않고 홈 배경을 같이 쓰면(잠금 id < 0) 우리 배경이 잠금 화면에도 비침 — 시스템 창에서 '홈 화면'만 골라도 그럴 수 있음
            if (f and WallpaperManager.FLAG_SYSTEM != 0 && wm.getWallpaperId(WallpaperManager.FLAG_LOCK) < 0) f = f or WallpaperManager.FLAG_LOCK
            f
        } catch (_: Exception) {
            0
        }

        /** 홈 화면에 우리 배경이 걸렸는지 */
        fun isActive(c: Context): Boolean = ourFlags(c) and WallpaperManager.FLAG_SYSTEM != 0

        /** 0.2.7~0.3.0 이 이 서비스를 꺼 둔 기기가 있음(라이브 배경 목록에서 숨김) → 다시 켬 */
        fun setEnabled(c: Context, enabled: Boolean) {
            try {
                val pm = c.packageManager
                val cn = ComponentName(c, PetWall::class.java)
                val want = if (enabled) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DISABLED
                if (pm.getComponentEnabledSetting(cn) != want) pm.setComponentEnabledSetting(cn, want, PackageManager.DONT_KILL_APP)
            } catch (_: Exception) {}
        }

        /**
         * 시스템 확인 화면 하나(이 배경 미리 보기 + [배경화면 설정]) — 단계 안내 글 없음.
         * 그 화면이 없는 기기는 라이브 배경 목록으로. 둘 다 없으면 false
         */
        fun apply(a: android.app.Activity): Boolean {
            setEnabled(a, true)
            val i = Intent(WallpaperManager.ACTION_CHANGE_LIVE_WALLPAPER)
                .putExtra(WallpaperManager.EXTRA_LIVE_WALLPAPER_COMPONENT, ComponentName(a, PetWall::class.java))
            return try {
                a.startActivity(i); true
            } catch (_: Exception) {
                try { a.startActivity(Intent(WallpaperManager.ACTION_LIVE_WALLPAPER_CHOOSER)); true } catch (_: Exception) { false }
            }
        }
    }
}
