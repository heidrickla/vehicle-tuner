package com.heidrickla.qr

import kotlin.math.abs
import kotlin.math.roundToInt

/** From three finder patterns to a sampled module grid, then to Symbol for decoding. */
internal object Detector {
    fun decode(image: BitImage, f: FinderTriple): QrResult? {
        for (size in sizes(f)) {
            val version = (size - 17) / 4
            val corners = ArrayList<Point?>()
            if (version >= 2) corners += alignment(image, f, size)
            corners += null
            for (bottomRight in corners.distinct()) {
                val transform = transform(f, size, bottomRight)
                sample(image, transform, size)?.let { grid ->
                    Symbol.decode(size) { x, y -> grid[y * size + x] }?.let { return it }
                }
            }
        }
        return null
    }

    /** Candidate symbol sizes: the estimate from the finder spacing first, then its neighbours. */
    internal fun sizes(f: FinderTriple): List<Int> {
        val across = f.topLeft.distance(f.topRight) / f.moduleSize
        val down = f.topLeft.distance(f.bottomLeft) / f.moduleSize
        val estimate = ((across + down) / 2f).roundToInt() + 7
        val base = when (estimate % 4) {
            0 -> estimate + 1
            2 -> estimate - 1
            3 -> estimate - 2
            else -> estimate
        }
        return listOf(base, base + 4, base - 4, base + 8, base - 8).filter { it in 21..177 }
    }

    /**
     * The bottom-right alignment pattern, found by matching its 5 by 5 module template at each pixel near
     * where the finders put it. A template tolerates the blur and noise that break run-length checks.
     */
    internal fun alignment(image: BitImage, f: FinderTriple, size: Int): Point? {
        val between = size - 7f
        val ux = Point((f.topRight.x - f.topLeft.x) / between, (f.topRight.y - f.topLeft.y) / between)
        val uy = Point((f.bottomLeft.x - f.topLeft.x) / between, (f.bottomLeft.y - f.topLeft.y) / between)
        // The pattern's centre is 3 modules in from the far corner of the finder centres.
        val est = Point(
            f.topLeft.x + (between - 3f) * (ux.x + uy.x),
            f.topLeft.y + (between - 3f) * (ux.y + uy.y),
        )
        for (allowance in intArrayOf(4, 8)) {
            val radius = (allowance * f.moduleSize).toInt()
            var bestScore = MIN_TEMPLATE_SCORE
            var sumX = 0f
            var sumY = 0f
            var n = 0
            for (y in (est.y.toInt() - radius)..(est.y.toInt() + radius)) {
                for (x in (est.x.toInt() - radius)..(est.x.toInt() + radius)) {
                    val score = templateScore(image, x + 0.5f, y + 0.5f, ux, uy)
                    if (score < bestScore) continue
                    if (score > bestScore) {
                        bestScore = score
                        sumX = 0f
                        sumY = 0f
                        n = 0
                    }
                    sumX += x + 0.5f
                    sumY += y + 0.5f
                    n++
                }
            }
            // The best score holds over a small plateau; its centroid is the pattern's centre.
            if (n > 0) return Point(sumX / n, sumY / n)
        }
        return null
    }

    private const val MIN_TEMPLATE_SCORE = 23

    /** How many of the 25 modules around (cx, cy) match an alignment pattern: dark centre, light ring, dark ring. */
    private fun templateScore(image: BitImage, cx: Float, cy: Float, ux: Point, uy: Point): Int {
        var score = 0
        for (j in -2..2) for (i in -2..2) {
            val px = (cx + i * ux.x + j * uy.x).toInt()
            val py = (cy + i * ux.y + j * uy.y).toInt()
            if (px < 0 || py < 0 || px >= image.width || py >= image.height) return 0
            val ring = maxOf(abs(i), abs(j))
            if (image[px, py] == (ring != 1)) score++
        }
        return score
    }

    internal fun transform(f: FinderTriple, size: Int, alignment: Point?): PerspectiveTransform {
        val far = size - 3.5f
        val (br, brModule) = if (alignment != null) {
            alignment to far - 3f
        } else {
            Point(f.topRight.x - f.topLeft.x + f.bottomLeft.x, f.topRight.y - f.topLeft.y + f.bottomLeft.y) to far
        }
        return PerspectiveTransform.quadToQuad(
            listOf(Point(3.5f, 3.5f), Point(far, 3.5f), Point(brModule, brModule), Point(3.5f, far)),
            listOf(f.topLeft, f.topRight, br, f.bottomLeft),
        )
    }

    /** Reads each module at its centre; null when the grid runs off the image. */
    internal fun sample(image: BitImage, t: PerspectiveTransform, size: Int): BooleanArray? {
        val grid = BooleanArray(size * size)
        for (y in 0 until size) for (x in 0 until size) {
            val p = t.map(x + 0.5f, y + 0.5f)
            val px = p.x.toInt()
            val py = p.y.toInt()
            if (p.x < 0 || p.y < 0 || px >= image.width || py >= image.height) return null
            grid[y * size + x] = image[px, py]
        }
        return grid
    }
}
