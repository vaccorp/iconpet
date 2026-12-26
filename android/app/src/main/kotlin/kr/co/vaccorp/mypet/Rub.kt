package kr.co.vaccorp.mypet

import kotlin.math.abs
import kotlin.math.sign

/**
 * 문지르기(쓰다듬기) — 누른 채 펫 위를 좌우로 몇 번 왔다 갔다(데스크톱 ui/pet.html petting: 좌우 네 번 꺾기를 터치용으로).
 * 끌기와 가름: 위아래로 움직이거나 옆으로 몸 반 가까이 한쪽으로 가면 끌기, 그 안에서 좌우로 꺾으면 문지르기.
 * 안드로이드 부품 없음(단위 시험).
 */
class Rub {
    private var lastX = 0f
    private var dir = 0
    private var turns = 0

    fun start(x: Float) {
        lastX = x; dir = 0; turns = 0
    }

    /** 손가락 x 가 옴(minStep 보다 작은 떨림은 셈하지 않음) → 문지르기 한 번이 끝났으면 true(다음 번을 새로 셈) */
    fun move(x: Float, minStep: Float): Boolean {
        val d = x - lastX
        if (abs(d) < minStep) return false
        val nd = d.sign.toInt()
        if (dir != 0 && nd != dir) turns++
        dir = nd
        lastX = x
        if (turns >= TURNS) { turns = 0; return true }
        return false
    }

    companion object {
        /** 방향을 이만큼 꺾으면 문지른 것(왼→오→왼→오) */
        const val TURNS = 3

        /** 끌기를 시작할지: 문지르는 중이 아니고, 위아래로 slop×2 넘게(문지르며 조금 흔들리는 것은 빼고) 또는 옆으로 sideways 넘게 */
        fun drags(dx: Float, dy: Float, slop: Float, sideways: Float, rubbing: Boolean): Boolean =
            !rubbing && (abs(dy) > slop * 2f || abs(dx) > sideways)
    }
}
