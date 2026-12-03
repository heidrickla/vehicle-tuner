package com.heidrickla.qr

import kotlin.math.abs

/** Three finder patterns in symbol order, with the module size they were measured at. */
internal class FinderTriple(val topLeft: Point, val topRight: Point, val bottomLeft: Point, val moduleSize: Float)

private class Candidate(var x: Float, var y: Float, var size: Float, var count: Int = 1) {
    fun near(cx: Float, cy: Float, s: Float): Boolean =
        abs(cy - y) <= s && abs(cx - x) <= s && (abs(s - size) <= 1f || abs(s - size) <= size)

    fun merge(cx: Float, cy: Float, s: Float) {
        val n = count + 1
        x = (count * x + cx) / n
        y = (count * y + cy) / n
        size = (count * size + s) / n
        count = n
    }
}

/**
 * Finds the 1:1:3:1:1 finder patterns by row scans, confirms each across the column and the row
 * through its centre, and offers the triples that best form a symbol's corner, best first.
 */
internal object FinderPatterns {
    private const val MAX_MODULES = 177
    private const val TOP_CANDIDATES = 8
    private val NUDGES = listOf(0, -1, 1, -2, 2)

    fun find(image: BitImage): List<FinderTriple> {
        val found = ArrayList<Candidate>()
        val step = maxOf(1, minOf(3, (3 * image.height) / (4 * MAX_MODULES)))
        val runs = IntArray(5)
        var y = step - 1
        while (y < image.height) {
            runs.fill(0)
            var state = 0
            for (x in 0 until image.width) {
                if (image[x, y]) {
                    if ((state and 1) == 1) state++
                    runs[state]++
                } else if ((state and 1) == 0) {
                    if (state == 4) {
                        if (ratioOk(runs)) {
                            consider(image, runs, x, y, found)
                            runs.fill(0)
                            state = 0
                        } else {
                            // The shift counts this white pixel as the first of run 3.
                            shift(runs)
                            state = 3
                        }
                    } else {
                        state++
                        runs[state]++
                    }
                } else {
                    runs[state]++
                }
            }
            if (state == 4 && ratioOk(runs)) consider(image, runs, image.width, y, found)
            y += step
        }
        return triples(found)
    }

    private fun shift(runs: IntArray) {
        runs[0] = runs[2]
        runs[1] = runs[3]
        runs[2] = runs[4]
        runs[3] = 1
        runs[4] = 0
    }

    fun ratioOk(runs: IntArray): Boolean {
        var total = 0
        for (r in runs) {
            if (r == 0) return false
            total += r
        }
        if (total < 7) return false
        val module = total / 7f
        val allowed = module / 2f
        return abs(module - runs[0]) < allowed && abs(module - runs[1]) < allowed &&
            abs(3f * module - runs[2]) < 3f * allowed &&
            abs(module - runs[3]) < allowed && abs(module - runs[4]) < allowed
    }

    private fun consider(image: BitImage, runs: IntArray, endX: Int, row: Int, found: MutableList<Candidate>) {
        val total = runs.sum()
        val cx0 = endX - runs[4] - runs[3] - runs[2] / 2f
        // A single noisy pixel can break one line through the pattern, so neighbouring lines are tried too.
        val down = NUDGES.firstNotNullOfOrNull { crossCheck(image, cx0.toInt() + it, row, runs[2], total, vertical = true) } ?: return
        val cy = down.center
        val across = NUDGES.firstNotNullOfOrNull { crossCheck(image, cx0.toInt(), cy.toInt() + it, runs[2], total, vertical = false) } ?: return
        val cx = across.center
        val size = across.total / 7f
        val existing = found.firstOrNull { it.near(cx, cy, size) }
        if (existing != null) existing.merge(cx, cy, size) else found += Candidate(cx, cy, size)
    }

    private class Run(val center: Float, val total: Int)

    /** Re-measures the pattern along the column or row through (x, y); returns the centre on that axis. */
    private fun crossCheck(image: BitImage, x: Int, y: Int, maxCount: Int, originalTotal: Int, vertical: Boolean): Run? {
        val limit = if (vertical) image.height else image.width
        val start = if (vertical) y else x
        fun dark(i: Int) = if (vertical) image[x, i] else image[i, y]
        if (x !in 0 until image.width || y !in 0 until image.height) return null
        val runs = IntArray(5)
        var i = start
        while (i >= 0 && dark(i)) { runs[2]++; i-- }
        if (i < 0) return null
        while (i >= 0 && !dark(i) && runs[1] <= maxCount) { runs[1]++; i-- }
        if (i < 0 || runs[1] > maxCount) return null
        while (i >= 0 && dark(i) && runs[0] <= maxCount) { runs[0]++; i-- }
        if (runs[0] > maxCount) return null
        i = start + 1
        while (i < limit && dark(i)) { runs[2]++; i++ }
        if (i == limit) return null
        while (i < limit && !dark(i) && runs[3] < maxCount) { runs[3]++; i++ }
        if (i == limit || runs[3] >= maxCount) return null
        while (i < limit && dark(i) && runs[4] < maxCount) { runs[4]++; i++ }
        if (runs[4] >= maxCount) return null
        val total = runs.sum()
        if (5 * abs(total - originalTotal) >= 2 * originalTotal) return null
        if (!ratioOk(runs)) return null
        return Run(i - runs[4] - runs[3] - runs[2] / 2f, total)
    }

    private fun triples(found: List<Candidate>): List<FinderTriple> {
        val top = found.sortedByDescending { it.count }.take(TOP_CANDIDATES)
        val scored = ArrayList<Pair<Float, FinderTriple>>()
        for (i in top.indices) for (j in i + 1 until top.size) for (k in j + 1 until top.size) {
            val t = order(top[i], top[j], top[k]) ?: continue
            scored += t
        }
        return scored.sortedBy { it.first }.map { it.second }
    }

    /** Puts three candidates in symbol order and scores how square a corner they make; null if they cannot be one. */
    private fun order(a: Candidate, b: Candidate, c: Candidate): Pair<Float, FinderTriple>? {
        val sizes = listOf(a.size, b.size, c.size)
        if (sizes.max() > 1.6f * sizes.min()) return null
        val pa = Point(a.x, a.y)
        val pb = Point(b.x, b.y)
        val pc = Point(c.x, c.y)
        val ab = pa.distance(pb)
        val bc = pb.distance(pc)
        val ac = pa.distance(pc)
        // The corner pattern is opposite the longest side.
        val (corner, p, q) = when {
            bc >= ab && bc >= ac -> Triple(pa, pb, pc)
            ac >= ab && ac >= bc -> Triple(pb, pa, pc)
            else -> Triple(pc, pa, pb)
        }
        val l1 = corner.distance(p)
        val l2 = corner.distance(q)
        val hyp = p.distance(q)
        val module = sizes.average().toFloat()
        if (minOf(l1, l2) < 7f * module) return null
        val legs = abs(l1 - l2) / maxOf(l1, l2)
        val square = abs(hyp * hyp - (l1 * l1 + l2 * l2)) / (hyp * hyp)
        if (legs > 0.5f || square > 0.5f) return null
        // In image coordinates (y down) the top-right pattern is clockwise from the top-left one.
        val cross = (p.x - corner.x) * (q.y - corner.y) - (p.y - corner.y) * (q.x - corner.x)
        val (topRight, bottomLeft) = if (cross > 0) p to q else q to p
        return (legs + square) to FinderTriple(corner, topRight, bottomLeft, module)
    }
}
