package com.heidrickla.qr

/** The QR symbol layout (ISO/IEC 18004): function patterns, format, masks, codeword order, blocks and segments. */
internal object Symbol {
    private const val LEVELS = "LMQH"

    // Per level (L, M, Q, H) and version 1..40; index 0 is unused.
    private val ECC_PER_BLOCK = arrayOf(
        intArrayOf(-1, 7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30),
        intArrayOf(-1, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28),
        intArrayOf(-1, 13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30, 30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30),
        intArrayOf(-1, 17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30),
    )
    private val BLOCKS = arrayOf(
        intArrayOf(-1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25),
        intArrayOf(-1, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49),
        intArrayOf(-1, 1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29, 34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68),
        intArrayOf(-1, 1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81),
    )

    // Format data is 2 level bits (L=01, M=00, Q=11, H=10) and 3 mask bits, BCH(15,5) coded and masked.
    private val LEVEL_FROM_BITS = intArrayOf(1, 0, 3, 2)
    private val FORMAT_CODES = IntArray(32) { data ->
        var rem = data
        repeat(10) { rem = (rem shl 1) xor ((rem ushr 9) * 0x537) }
        ((data shl 10) or rem) xor 0x5412
    }

    fun decode(size: Int, dark: (Int, Int) -> Boolean): QrResult? {
        if (size < 21 || size > 177 || (size - 17) % 4 != 0) return null
        val version = (size - 17) / 4
        val format = readFormat(size, dark) ?: return null
        val level = LEVEL_FROM_BITS[format ushr 3]
        val mask = format and 7
        val codewords = readCodewords(size, version, mask, dark)
        val data = correct(codewords, version, level) ?: return null
        val bytes = Segments.parse(data, version) ?: return null
        return QrResult(bytes, version, LEVELS[level], mask)
    }

    internal fun readFormat(size: Int, dark: (Int, Int) -> Boolean): Int? {
        var first = 0
        var second = 0
        fun bit(on: Boolean, i: Int) = if (on) 1 shl i else 0
        for (i in 0..5) first = first or bit(dark(8, i), i)
        first = first or bit(dark(8, 7), 6) or bit(dark(8, 8), 7) or bit(dark(7, 8), 8)
        for (i in 9..14) first = first or bit(dark(14 - i, 8), i)
        for (i in 0..7) second = second or bit(dark(size - 1 - i, 8), i)
        for (i in 8..14) second = second or bit(dark(8, size - 15 + i), i)
        var best = -1
        var bestDistance = Int.MAX_VALUE
        for (data in 0 until 32) {
            val code = FORMAT_CODES[data]
            val d = minOf(Integer.bitCount(code xor first), Integer.bitCount(code xor second))
            if (d < bestDistance) {
                bestDistance = d
                best = data
            }
        }
        return if (bestDistance <= 3) best else null
    }

    fun alignmentPositions(version: Int): IntArray {
        if (version == 1) return IntArray(0)
        val count = version / 7 + 2
        val step = if (version == 32) 26 else (version * 4 + count * 2 + 1) / (count * 2 - 2) * 2
        val out = IntArray(count)
        out[0] = 6
        var pos = version * 4 + 17 - 7
        for (i in count - 1 downTo 1) {
            out[i] = pos
            pos -= step
        }
        return out
    }

    private fun functionModules(version: Int): BooleanArray {
        val size = version * 4 + 17
        val f = BooleanArray(size * size)
        fun mark(x0: Int, y0: Int, w: Int, h: Int) {
            for (y in y0 until y0 + h) for (x in x0 until x0 + w) f[y * size + x] = true
        }
        mark(0, 0, 9, 9)
        mark(size - 8, 0, 8, 9)
        mark(0, size - 8, 9, 8)
        mark(6, 0, 1, size)
        mark(0, 6, size, 1)
        val pos = alignmentPositions(version)
        val last = pos.size - 1
        for (i in pos.indices) for (j in pos.indices) {
            if ((i == 0 && j == 0) || (i == 0 && j == last) || (i == last && j == 0)) continue
            mark(pos[i] - 2, pos[j] - 2, 5, 5)
        }
        if (version >= 7) {
            mark(size - 11, 0, 3, 6)
            mark(0, size - 11, 6, 3)
        }
        return f
    }

    private fun rawCodewords(version: Int): Int {
        var modules = (16 * version + 128) * version + 64
        if (version >= 2) {
            val n = version / 7 + 2
            modules -= (25 * n - 10) * n - 55
            if (version >= 7) modules -= 36
        }
        return modules / 8
    }

    private fun masked(mask: Int, x: Int, y: Int): Boolean = when (mask) {
        0 -> (x + y) % 2 == 0
        1 -> y % 2 == 0
        2 -> x % 3 == 0
        3 -> (x + y) % 3 == 0
        4 -> (x / 3 + y / 2) % 2 == 0
        5 -> x * y % 2 + x * y % 3 == 0
        6 -> (x * y % 2 + x * y % 3) % 2 == 0
        else -> ((x + y) % 2 + x * y % 3) % 2 == 0
    }

    /** Reads the codewords in the zigzag order: column pairs from the right, alternating up and down. */
    private fun readCodewords(size: Int, version: Int, mask: Int, dark: (Int, Int) -> Boolean): IntArray {
        val func = functionModules(version)
        val out = IntArray(rawCodewords(version))
        val bits = out.size * 8
        var i = 0
        var right = size - 1
        while (right >= 1) {
            if (right == 6) right = 5
            val upward = ((right + 1) and 2) == 0
            for (vert in 0 until size) {
                val y = if (upward) size - 1 - vert else vert
                for (j in 0..1) {
                    val x = right - j
                    if (func[y * size + x] || i >= bits) continue
                    if (dark(x, y) != masked(mask, x, y)) out[i ushr 3] = out[i ushr 3] or (0x80 ushr (i and 7))
                    i++
                }
            }
            right -= 2
        }
        return out
    }

    /** Splits the interleaved codewords into blocks, corrects each, and returns the data codewords. */
    private fun correct(codewords: IntArray, version: Int, level: Int): ByteArray? {
        val count = BLOCKS[level][version]
        val ecc = ECC_PER_BLOCK[level][version]
        val raw = codewords.size
        val shortCount = count - raw % count
        val shortData = raw / count - ecc
        fun dataLen(b: Int) = shortData + if (b >= shortCount) 1 else 0
        val blocks = Array(count) { IntArray(dataLen(it) + ecc) }
        var k = 0
        for (i in 0..shortData) for (b in 0 until count) if (i < dataLen(b)) blocks[b][i] = codewords[k++]
        for (i in 0 until ecc) for (b in 0 until count) blocks[b][dataLen(b) + i] = codewords[k++]
        val out = java.io.ByteArrayOutputStream()
        for (b in 0 until count) {
            if (!ReedSolomon.correct(blocks[b], ecc)) return null
            for (i in 0 until dataLen(b)) out.write(blocks[b][i])
        }
        return out.toByteArray()
    }
}

/** The data bit stream: numeric, alphanumeric and byte segments; ECI and structured append are skipped. */
internal object Segments {
    private const val ALNUM = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:"

    private class Bits(private val data: ByteArray) {
        private var pos = 0
        val left: Int get() = data.size * 8 - pos

        fun read(n: Int): Int {
            require(n <= left)
            var v = 0
            repeat(n) {
                v = (v shl 1) or ((data[pos ushr 3].toInt() ushr (7 - (pos and 7))) and 1)
                pos++
            }
            return v
        }
    }

    fun parse(data: ByteArray, version: Int): ByteArray? {
        val tier = when {
            version <= 9 -> 0
            version <= 26 -> 1
            else -> 2
        }
        val out = java.io.ByteArrayOutputStream()
        val bits = Bits(data)
        try {
            while (bits.left >= 4) {
                when (bits.read(4)) {
                    0 -> break
                    1 -> {
                        var n = bits.read(intArrayOf(10, 12, 14)[tier])
                        while (n >= 3) {
                            val v = bits.read(10)
                            if (v >= 1000) return null
                            out.write(v.toString().padStart(3, '0').toByteArray())
                            n -= 3
                        }
                        if (n == 2) {
                            val v = bits.read(7)
                            if (v >= 100) return null
                            out.write(v.toString().padStart(2, '0').toByteArray())
                        } else if (n == 1) {
                            val v = bits.read(4)
                            if (v >= 10) return null
                            out.write('0'.code + v)
                        }
                    }
                    2 -> {
                        var n = bits.read(intArrayOf(9, 11, 13)[tier])
                        while (n >= 2) {
                            val v = bits.read(11)
                            if (v >= 45 * 45) return null
                            out.write(ALNUM[v / 45].code)
                            out.write(ALNUM[v % 45].code)
                            n -= 2
                        }
                        if (n == 1) {
                            val v = bits.read(6)
                            if (v >= 45) return null
                            out.write(ALNUM[v].code)
                        }
                    }
                    4 -> {
                        val n = bits.read(intArrayOf(8, 16, 16)[tier])
                        repeat(n) { out.write(bits.read(8)) }
                    }
                    7 -> {
                        val first = bits.read(8)
                        when {
                            (first and 0x80) == 0 -> Unit
                            (first and 0xc0) == 0x80 -> bits.read(8)
                            (first and 0xe0) == 0xc0 -> bits.read(16)
                            else -> return null
                        }
                    }
                    3 -> bits.read(16)
                    5 -> Unit
                    9 -> bits.read(8)
                    else -> return null
                }
            }
        } catch (e: IllegalArgumentException) {
            return null
        }
        return out.toByteArray()
    }
}
