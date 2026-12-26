package kr.co.vaccorp.mypet

import android.app.Notification
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification

/**
 * 앱 알림 받기(사람이 '알림 읽기'를 켜야 시스템이 붙여 줌). 고른 앱(기본 유튜브)의 새 알림만 펫 말풍선으로.
 * 알림 내용은 메모리에만 두고 보여 준 뒤 버림 — 파일·기록·폰 밖으로 보내지 않음.
 * 앱에서 '앱 알림'을 끄면 스스로 떨어짐(requestUnbind) → 시스템이 이 앱에 알림을 보내지 않음.
 */
class NotiListener : NotificationListenerService() {
    companion object {
        @Volatile var live: NotiListener? = null

        /**
         * 이 판에 '알림 읽기' 서비스가 들어 있나. 직접 까는 판(side)은 뺌 — 구글 플레이 프로텍트(강화된 사기 방지)가
         * 알림 읽기·접근성·문자 권한을 가진 앱을 브라우저·메신저·파일 앱으로 까는 것을 막음.
         * 플레이로 내는 판(play)에만 넣음.
         */
        fun bundled(c: android.content.Context) = try {
            c.packageManager.getServiceInfo(android.content.ComponentName(c, NotiListener::class.java), android.content.pm.PackageManager.ComponentInfoFlags.of(0)); true
        } catch (_: android.content.pm.PackageManager.NameNotFoundException) { false }
    }

    /** 이미 본 알림 열쇠(같은 열쇠로 고쳐 올리면 다시 알리지 않음) — 알림이 지워지면 뺌 */
    private val seen = HashSet<String>()

    override fun onListenerConnected() {
        live = this
        android.util.Log.i(PetService.TAG, "알림 읽기 붙음(켜짐=${Store.notiOn(this)})")
        if (!Store.notiOn(this)) requestUnbind()
        else activeNotifications?.forEach { seen.add(it.key) }
    }

    override fun onListenerDisconnected() {
        android.util.Log.i(PetService.TAG, "알림 읽기 떨어짐")
        if (live === this) live = null
        seen.clear()
    }

    override fun onNotificationPosted(sbn: StatusBarNotification) {
        if (!Store.notiOn(this)) return
        val n = sbn.notification
        val chosen = Store.notiApps(this)
        val ok = Notices.show(
            sbn.packageName, packageName, chosen.keys,
            ongoing = n.flags and (Notification.FLAG_ONGOING_EVENT or Notification.FLAG_FOREGROUND_SERVICE) != 0,
            groupSummary = n.flags and Notification.FLAG_GROUP_SUMMARY != 0,
            seen = sbn.key in seen,
        )
        seen.add(sbn.key)
        if (!ok) {
            // 시험 때만(setprop log.tag.mypet DEBUG): 어느 앱 알림을 걸렀는지 — 내용은 남기지 않음
            if (android.util.Log.isLoggable(PetService.TAG, android.util.Log.DEBUG)) android.util.Log.d(PetService.TAG, "알림 거름: ${sbn.packageName}")
            return
        }
        val ex = n.extras
        val title = (ex.getCharSequence(Notification.EXTRA_TITLE) ?: ex.getCharSequence(Notification.EXTRA_TEXT) ?: tr("새 알림", "New notification")).toString()
        val pi = n.contentIntent
        val head = chosen[sbn.packageName] ?: sbn.packageName
        val svc = PetService.live
        if (svc != null) svc.say(head, title, pi?.let { p -> { svc.openPending(p) } }, "app")
        else if (!Store.overOn(this)) PetWork.notifyAlert(this, head, title, pi, "app:" + sbn.key, Notices.lockScreen(n.visibility)) // 홈 배경·위젯 방식: 시스템 알림으로
        else android.util.Log.i(PetService.TAG, "말풍선 못 맡김: 펫 꺼짐")
    }

    override fun onNotificationRemoved(sbn: StatusBarNotification) {
        seen.remove(sbn.key)
    }
}
