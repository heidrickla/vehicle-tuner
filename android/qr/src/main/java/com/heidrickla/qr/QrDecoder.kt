package com.heidrickla.qr

/** A decoded QR symbol. */
class QrResult(val bytes: ByteArray, val version: Int, val level: Char, val mask: Int) {
    val text: String get() = bytes.decodeToString()
}

/**
 * Finds and decodes one QR code in a luminance image, such as a camera frame's Y plane.
 * Plain JVM code with no Android types, so it is tested on the desktop JVM.
 */
object QrDecoder {
    private const val TRIPLES_TRIED = 6

    fun decode(luminance: ByteArray, width: Int, height: Int, rowStride: Int = width): QrResult? {
        val image = Binarizer.binarize(luminance, width, height, rowStride)
        for (triple in FinderPatterns.find(image).take(TRIPLES_TRIED)) {
            Detector.decode(image, triple)?.let { return it }
        }
        return null
    }

    /** Decodes a module grid already sampled from a symbol; dark(x, y) is true for a dark module. */
    fun decodeGrid(size: Int, dark: (Int, Int) -> Boolean): QrResult? = Symbol.decode(size, dark)
}
