package com.heidrickla.qr

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.random.Random

/** Fixtures come from independent encoders, one pixel per module with no margin: qrencode 4.1.1, and the Rust qrcode crate 0.14.1 for those holding a pairing payload. */
class QrDecoderTest {
    private class Fixture(val file: String, val version: Int, val level: Char, val text: String) {
        val modules: Array<BooleanArray> by lazy { load(file) }
    }

    private val fixtures = File(DIR, "index.tsv").readLines().filter { it.isNotBlank() }.map {
        val (file, version, level, text) = it.split('\t', limit = 4)
        Fixture(file, version.toInt(), level.single(), text)
    }

    @Test
    fun all_160_version_and_level_fixtures_are_present() {
        assertEquals(160, fixtures.size)
        assertEquals((1..40).toSet(), fixtures.map { it.version }.toSet())
    }

    @Test
    fun every_version_and_level_decodes_from_its_module_grid() {
        val masks = HashSet<Int>()
        for (f in fixtures) {
            val grid = f.modules
            val r = QrDecoder.decodeGrid(grid.size) { x, y -> grid[y][x] }
            assertNotNull(f.file, r)
            assertEquals(f.file, f.text, r!!.text)
            assertEquals(f.file, f.version, r.version)
            assertEquals(f.file, f.level, r.level)
            masks += r.mask
        }
        assertEquals("masks seen", (0..7).toSet(), masks)
    }

    @Test
    fun every_version_decodes_from_a_rendered_camera_like_image() {
        for (f in fixtures.filter { it.level == "LMQH"[(it.version - 1) % 4] }) {
            val img = render(f.modules, scale = 4f, angle = 0.0, keystone = 0f, seed = f.version)
            val r = QrDecoder.decode(img.lum, img.width, img.height)
            assertNotNull(f.file, r)
            assertEquals(f.file, f.text, r!!.text)
        }
    }

    @Test
    fun rotated_tilted_and_noisy_images_decode() {
        val picks = fixtures.filter { it.version in setOf(1, 2, 6, 7, 10, 15) && it.level == 'M' }
        // Version 1 has no alignment pattern, so a tilt that makes a trapezoid is beyond it, as for any decoder.
        for (f in picks) for (angle in listOf(13.0, 90.0, 180.0, 241.0)) for (keystone in if (f.version > 1) listOf(0f, 0.12f) else listOf(0f)) {
            val img = render(f.modules, scale = 5f, angle = angle, keystone = keystone, seed = f.version + angle.toInt())
            val r = QrDecoder.decode(img.lum, img.width, img.height)
            assertNotNull("${f.file} at $angle degrees, keystone $keystone", r)
            assertEquals(f.text, r!!.text)
        }
    }

    @Test
    fun a_pairing_code_made_as_the_readme_says_decodes_from_its_png() {
        val png = ImageIO.read(File(DIR, "pair-sample.png"))
        val lum = ByteArray(png.width * png.height) { i -> luminance(png.getRGB(i % png.width, i / png.width)).toByte() }
        val r = QrDecoder.decode(lum, png.width, png.height)
        assertEquals(
            "console-relay:pair?relay=192.0.2.10:7300&name=pixel-obd&token=" + "0123456789abcdef".repeat(4),
            r?.text,
        )
    }

    @Test
    fun damaged_modules_are_corrected() {
        val f = fixtures.first { it.version == 4 && it.level == 'H' }
        val grid = f.modules.map { it.copyOf() }.toTypedArray()
        // Flip a few data-area modules away from the function patterns.
        for ((x, y) in listOf(12 to 12, 13 to 20, 20 to 14, 22 to 22, 11 to 25)) grid[y][x] = !grid[y][x]
        assertEquals(f.text, QrDecoder.decodeGrid(grid.size) { x, y -> grid[y][x] }?.text)
    }

    @Test
    fun an_image_without_a_code_gives_nothing() {
        val rnd = Random(7)
        val w = 320
        val h = 240
        val lum = ByteArray(w * h) { (100 + rnd.nextInt(60)).toByte() }
        assertNull(QrDecoder.decode(lum, w, h))
    }

    @Test
    fun reed_solomon_corrects_up_to_half_the_check_symbols() {
        val rnd = Random(11)
        for (nsym in listOf(7, 10, 18, 22, 30)) repeat(50) {
            val data = IntArray(rnd.nextInt(10, 120)) { rnd.nextInt(256) }
            val clean = data + rsRemainder(data, nsym)
            val block = clean.copyOf()
            val errors = rnd.nextInt(0, nsym / 2 + 1)
            for (pos in (block.indices).shuffled(rnd).take(errors)) block[pos] = block[pos] xor rnd.nextInt(1, 256)
            assertTrue("nsym $nsym with $errors errors", ReedSolomon.correct(block, nsym))
            assertArrayEquals(clean, block)
        }
    }

    @Test
    fun alignment_positions_match_the_standard_table() {
        assertArrayEquals(intArrayOf(), Symbol.alignmentPositions(1))
        assertArrayEquals(intArrayOf(6, 18), Symbol.alignmentPositions(2))
        assertArrayEquals(intArrayOf(6, 22, 38), Symbol.alignmentPositions(7))
        assertArrayEquals(intArrayOf(6, 34, 60, 86, 112, 138), Symbol.alignmentPositions(32))
        assertArrayEquals(intArrayOf(6, 30, 58, 86, 114, 142, 170), Symbol.alignmentPositions(40))
    }

    /** A stage-by-stage trace of one render, run by hand: QR_PROBE=<file>,<scale>,<angle>,<tilt>,<seed>. */
    @Test
    fun probe() {
        val spec = System.getenv("QR_PROBE")?.split(',')
        assumeTrue("QR_PROBE not set", spec != null)
        spec!!
        val f = fixtures.first { it.file == spec[0] }
        val img = render(f.modules, spec[1].toFloat(), spec[2].toDouble(), spec[3].toFloat(), spec[4].toInt())
        val bits = Binarizer.binarize(img.lum, img.width, img.height, img.width)
        for (t in FinderPatterns.find(bits).take(6)) {
            println("triple tl ${t.topLeft.x},${t.topLeft.y} tr ${t.topRight.x},${t.topRight.y} bl ${t.bottomLeft.x},${t.bottomLeft.y} m ${t.moduleSize}")
            for (size in Detector.sizes(t)) {
                val a = if (size >= 25) Detector.alignment(bits, t, size) else null
                for (br in listOf(a, null).distinct()) {
                    val grid = Detector.sample(bits, Detector.transform(t, size, br), size)
                    val format = grid?.let { g -> Symbol.readFormat(size) { x, y -> g[y * size + x] } }
                    val ok = grid?.let { g -> Symbol.decode(size) { x, y -> g[y * size + x] } }
                    println("  size $size br ${br?.x},${br?.y} format $format decoded ${ok?.text}")
                    if (grid != null && size == f.modules.size) {
                        println("  mismatches ${(0 until size * size).count { grid[it] != f.modules[it / size][it % size] }}")
                        for (y in 0 until size) println("  " + (0 until size).joinToString("") { x -> if (grid[y * size + x] != f.modules[y][x]) "X" else if (f.modules[y][x]) "#" else "." })
                    }
                }
            }
        }
    }

    private class Lum(val lum: ByteArray, val width: Int, val height: Int)

    /**
     * Draws the module grid as a camera might see it: quiet zone, scale, rotation, a perspective tilt,
     * a light gradient, a light blur and noise. The tilt is a true perspective, written here apart from the decoder's geometry.
     */
    private fun render(modules: Array<BooleanArray>, scale: Float, angle: Double, keystone: Float, seed: Int): Lum {
        val n = modules.size
        val span = (n + 8) * scale
        val side = (span * 1.5f).roundToInt()
        val c = side / 2f
        val cos = cos(Math.toRadians(angle)).toFloat()
        val sin = sin(Math.toRadians(angle)).toFloat()
        val raw = FloatArray(side * side)
        for (v in 0 until side) for (u in 0 until side) {
            // Inverse of a plane tilted about the horizontal axis: (x, y) -> c + (x - c, y - c) / w, w = 1 + t (y - c) / side.
            val dv = v - c
            val yr = dv / (1f - keystone * dv / side)
            val xr = (u - c) * (1f + keystone * yr / side)
            val mx = (cos * xr + sin * yr) / scale + n / 2f
            val my = (-sin * xr + cos * yr) / scale + n / 2f
            val dark = mx >= 0 && my >= 0 && mx < n && my < n && modules[my.toInt()][mx.toInt()]
            raw[v * side + u] = if (dark) 50f else 205f
        }
        val rnd = Random(seed)
        val out = ByteArray(side * side)
        for (v in 0 until side) for (u in 0 until side) {
            var sum = 0f
            var count = 0
            for (dv in -1..1) for (du in -1..1) {
                val uu = u + du
                val vv = v + dv
                if (uu in 0 until side && vv in 0 until side) {
                    sum += raw[vv * side + uu]
                    count++
                }
            }
            val gradient = 40f * u / side - 20f
            val value = sum / count + gradient + rnd.nextInt(-12, 13)
            out[v * side + u] = value.coerceIn(0f, 255f).toInt().toByte()
        }
        return Lum(out, side, side)
    }

    /** Check symbols of a systematic RS code with roots 2^0..2^(nsym-1), as QR uses. */
    private fun rsRemainder(data: IntArray, nsym: Int): IntArray {
        var gen = intArrayOf(1)
        for (i in 0 until nsym) {
            val next = IntArray(gen.size + 1)
            for (j in gen.indices) {
                next[j] = next[j] xor gen[j]
                next[j + 1] = next[j + 1] xor Gf.mul(gen[j], Gf.pow(i))
            }
            gen = next
        }
        val rem = IntArray(nsym)
        for (d in data) {
            val factor = d xor rem[0]
            for (i in 0 until nsym - 1) rem[i] = rem[i + 1] xor Gf.mul(gen[i + 1], factor)
            rem[nsym - 1] = Gf.mul(gen[nsym], factor)
        }
        return rem
    }

    private companion object {
        val DIR = File("src/test/resources/qr")

        fun luminance(rgb: Int): Int = ((rgb shr 16 and 0xff) * 299 + (rgb shr 8 and 0xff) * 587 + (rgb and 0xff) * 114) / 1000

        fun load(file: String): Array<BooleanArray> {
            val img: BufferedImage = ImageIO.read(File(DIR, file))
            return Array(img.height) { y -> BooleanArray(img.width) { x -> luminance(img.getRGB(x, y)) < 128 } }
        }
    }
}
