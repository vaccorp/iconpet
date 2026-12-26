package kr.co.vaccorp.mypet

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.UserManager
import android.util.Log
import android.provider.Settings
import kr.co.vaccorp.mypet.Store.petsOn

/**
 * 폰을 다시 켬·앱을 새로 깖·시각/시각대가 바뀜 → 깨우기 알람을 다시 맞춤.
 * 잠금을 풀기 전(LOCKED_BOOT_COMPLETED)에도 알람은 맞춤(기기 보호 저장소). 펫은 잠금을 푼 뒤.
 * 0.4.0 기본은 홈 배경(PetWall — 상시 서비스 없음): 위젯·일정만 다시 맞추고, 예전 판에서 올라왔는데 아직 홈 배경을 안 걸었으면
 * 알림 하나(누르면 배경 사진 화면을 한 번 보여 줌 — 뒤에서 화면을 바로 띄울 수는 없음).
 * 다른 앱 위 방식(고급)을 쓰는 사람만 예전처럼 서비스로 다시 켬.
 */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        when (i.action) {
            Intent.ACTION_LOCKED_BOOT_COMPLETED, Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED,
            Intent.ACTION_TIME_CHANGED, Intent.ACTION_TIMEZONE_CHANGED -> Wake.schedule(c)
            else -> return
        }
        if (i.action != Intent.ACTION_BOOT_COMPLETED && i.action != Intent.ACTION_MY_PACKAGE_REPLACED) return
        if (!c.getSystemService(UserManager::class.java).isUserUnlocked) return
        // 스스로 새 판 받기: 새 판으로 바뀐 뒤 정리·메뉴에 한 줄, 폰을 다시 켠 뒤엔 1시간마다 확인 잡을 다시 확인
        try {
            if (i.action == Intent.ACTION_MY_PACKAGE_REPLACED) Updater.onReplaced(c) else Updater.schedule(c)
        } catch (_: Exception) {}
        val pending = goAsync()
        val app = c.applicationContext
        PetWork.io.execute {
            try {
                // 0.4.0 첫 켬: 누구나 홈 배경 방식으로(0.3.0 의 다른 앱 위 창은 삼성 보안에 막힘)
                val up = Store.migrate040(app)
                WallPhoto.adoptLegacy(app)
                PetWall.setEnabled(app, true)
                Checks.mark(app, if (i.action == Intent.ACTION_BOOT_COMPLETED) "boot" else "replaced", "받음")
                try { PetWork.installBuiltins(app) } catch (e: Throwable) { Log.w("mypet", "기본 펫 넣기 안 됨: ${e.message}") }
                if (!Store.overOn(app)) {
                    Checks.clearFix(app)
                    PetWork.ensurePets(app)
                    PetWidget.renderAllSync(app)
                    Cal.schedule(app)
                    if (i.action == Intent.ACTION_MY_PACKAGE_REPLACED && up && !PetWall.isActive(app)) notifyWall(app)
                } else if (app.petsOn && Settings.canDrawOverlays(app)) {
                    PetService.start(app)
                    PetWidget.renderAllSync(app)
                    Checks.mark(app, if (i.action == Intent.ACTION_BOOT_COMPLETED) "boot" else "replaced", "펫 켬")
                } else {
                    PetWidget.renderAllSync(app)
                    if (i.action == Intent.ACTION_BOOT_COMPLETED && app.petsOn) Checks.notifyFix(app)
                }
            } catch (_: Exception) {
            } finally {
                pending.finish()
            }
        }
    }

    companion object {
        private const val WALL_NOTE = 8420
        private const val WALL_CH = "pet_wall"

        /** 새 판으로 바뀐 뒤 한 번: 누르면 앱의 홈 배경 화면(내 사진 고르기·적용) */
        fun notifyWall(c: Context) {
            val nm = c.getSystemService(NotificationManager::class.java)
            if (!nm.areNotificationsEnabled()) return
            nm.createNotificationChannel(NotificationChannel(WALL_CH, tr("홈 배경", "Home background"), NotificationManager.IMPORTANCE_DEFAULT).apply {
                setShowBadge(false); description = tr("새 판에서 펫이 홈 배경으로 바뀌었을 때 한 번", "Shown once when the pet moves to the home background in a new version")
            })
            val open = PendingIntent.getActivity(c, WALL_NOTE, Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            val text = tr("펫이 이제 홈 배경에서 놀아요 — 눌러서 내 사진으로 걸기", "Your pet now plays on the home background. Tap to set your own photo")
            try {
                nm.notify(WALL_NOTE, Notification.Builder(c, WALL_CH)
                    .setSmallIcon(R.drawable.ic_note)
                    .setContentTitle(tr("아이콘펫", "IconPet"))
                    .setContentText(text)
                    .setAutoCancel(true)
                    .setContentIntent(open)
                    .build())
            } catch (_: Exception) {}
        }

        fun clearWall(c: Context) {
            try { c.getSystemService(NotificationManager::class.java).cancel(WALL_NOTE) } catch (_: Exception) {}
        }
    }
}
