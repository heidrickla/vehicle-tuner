package com.heidrickla.qr

import kotlin.math.hypot

class Point(val x: Float, val y: Float) {
    fun distance(o: Point): Float = hypot(x - o.x, y - o.y)
}

/** A plane homography, built from four point pairs (the unit square method). */
internal class PerspectiveTransform private constructor(
    private val a11: Float, private val a21: Float, private val a31: Float,
    private val a12: Float, private val a22: Float, private val a32: Float,
    private val a13: Float, private val a23: Float, private val a33: Float,
) {
    fun map(x: Float, y: Float): Point {
        val d = a13 * x + a23 * y + a33
        return Point((a11 * x + a21 * y + a31) / d, (a12 * x + a22 * y + a32) / d)
    }

    private fun adjoint() = PerspectiveTransform(
        a22 * a33 - a23 * a32, a23 * a31 - a21 * a33, a21 * a32 - a22 * a31,
        a13 * a32 - a12 * a33, a11 * a33 - a13 * a31, a12 * a31 - a11 * a32,
        a12 * a23 - a13 * a22, a13 * a21 - a11 * a23, a11 * a22 - a12 * a21,
    )

    private fun times(o: PerspectiveTransform) = PerspectiveTransform(
        a11 * o.a11 + a21 * o.a12 + a31 * o.a13,
        a11 * o.a21 + a21 * o.a22 + a31 * o.a23,
        a11 * o.a31 + a21 * o.a32 + a31 * o.a33,
        a12 * o.a11 + a22 * o.a12 + a32 * o.a13,
        a12 * o.a21 + a22 * o.a22 + a32 * o.a23,
        a12 * o.a31 + a22 * o.a32 + a32 * o.a33,
        a13 * o.a11 + a23 * o.a12 + a33 * o.a13,
        a13 * o.a21 + a23 * o.a22 + a33 * o.a23,
        a13 * o.a31 + a23 * o.a32 + a33 * o.a33,
    )

    companion object {
        /** Maps the quadrilateral src (four corners in order) onto dst. */
        fun quadToQuad(src: List<Point>, dst: List<Point>): PerspectiveTransform =
            squareToQuad(dst).times(squareToQuad(src).adjoint())

        private fun squareToQuad(q: List<Point>): PerspectiveTransform {
            val (p0, p1, p2, p3) = q
            val dx3 = p0.x - p1.x + p2.x - p3.x
            val dy3 = p0.y - p1.y + p2.y - p3.y
            if (dx3 == 0f && dy3 == 0f) {
                return PerspectiveTransform(
                    p1.x - p0.x, p2.x - p1.x, p0.x,
                    p1.y - p0.y, p2.y - p1.y, p0.y,
                    0f, 0f, 1f,
                )
            }
            val dx1 = p1.x - p2.x
            val dx2 = p3.x - p2.x
            val dy1 = p1.y - p2.y
            val dy2 = p3.y - p2.y
            val den = dx1 * dy2 - dx2 * dy1
            val a13 = (dx3 * dy2 - dx2 * dy3) / den
            val a23 = (dx1 * dy3 - dx3 * dy1) / den
            return PerspectiveTransform(
                p1.x - p0.x + a13 * p1.x, p3.x - p0.x + a23 * p3.x, p0.x,
                p1.y - p0.y + a13 * p1.y, p3.y - p0.y + a23 * p3.y, p0.y,
                a13, a23, 1f,
            )
        }
    }
}
