package com.heidrickla.qr

/** A thresholded image: true is dark. */
class BitImage(val width: Int, val height: Int, private val dark: BooleanArray) {
    operator fun get(x: Int, y: Int): Boolean = dark[y * width + x]
}

/**
 * Local thresholds from 8 by 8 blocks (the midpoint of each block's range), each averaged with its 5 by 5 block neighbourhood, so uneven
 * light across a camera frame does not wash a code out. A flat block (inside a large dark module, or
 * plain background) takes its level from its neighbours instead of its own mean.
 */
internal object Binarizer {
    private const val BLOCK = 8
    private const val MIN_RANGE = 32

    fun binarize(lum: ByteArray, width: Int, height: Int, rowStride: Int): BitImage {
        val bw = (width + BLOCK - 1) / BLOCK
        val bh = (height + BLOCK - 1) / BLOCK
        val level = Array(bh) { IntArray(bw) }
        for (by in 0 until bh) for (bx in 0 until bw) {
            var min = 255
            var max = 0
            for (y in by * BLOCK until minOf(height, by * BLOCK + BLOCK)) {
                for (x in bx * BLOCK until minOf(width, bx * BLOCK + BLOCK)) {
                    val v = lum[y * rowStride + x].toInt() and 0xff
                    if (v < min) min = v
                    if (v > max) max = v
                }
            }
            // The midpoint, not the mean: a mostly light block's mean sits high and grows dark modules.
            var avg = (min + max) / 2
            if (max - min <= MIN_RANGE) {
                // Flat: assume light unless the neighbours already seen say this level is dark.
                avg = min / 2
                if (by > 0 && bx > 0) {
                    val around = (level[by - 1][bx] + 2 * level[by][bx - 1] + level[by - 1][bx - 1]) / 4
                    if (min < around) avg = around
                }
            }
            level[by][bx] = avg
        }
        val out = BooleanArray(width * height)
        for (by in 0 until bh) for (bx in 0 until bw) {
            val cy = by.coerceIn(2, maxOf(2, bh - 3))
            val cx = bx.coerceIn(2, maxOf(2, bw - 3))
            var sum = 0
            var n = 0
            for (y in cy - 2..cy + 2) for (x in cx - 2..cx + 2) {
                if (y in 0 until bh && x in 0 until bw) {
                    sum += level[y][x]
                    n++
                }
            }
            val threshold = sum / n
            for (y in by * BLOCK until minOf(height, by * BLOCK + BLOCK)) {
                for (x in bx * BLOCK until minOf(width, bx * BLOCK + BLOCK)) {
                    out[y * width + x] = (lum[y * rowStride + x].toInt() and 0xff) <= threshold
                }
            }
        }
        return BitImage(width, height, out)
    }
}
