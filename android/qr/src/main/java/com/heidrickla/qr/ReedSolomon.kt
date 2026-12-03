package com.heidrickla.qr

/** GF(256) with the QR polynomial x^8 + x^4 + x^3 + x^2 + 1, generator 2. */
internal object Gf {
    val exp = IntArray(512)
    val log = IntArray(256)

    init {
        var x = 1
        for (i in 0 until 255) {
            exp[i] = x
            log[x] = i
            x = x shl 1
            if ((x and 0x100) != 0) x = x xor 0x11d
        }
        for (i in 255 until 512) exp[i] = exp[i - 255]
    }

    fun mul(a: Int, b: Int): Int = if (a == 0 || b == 0) 0 else exp[log[a] + log[b]]
    fun inv(a: Int): Int = exp[255 - log[a]]
    fun div(a: Int, b: Int): Int = if (a == 0) 0 else exp[(log[a] + 255 - log[b]) % 255]
    fun pow(i: Int): Int = exp[((i % 255) + 255) % 255]
}

/** Reed-Solomon error correction as QR uses it: roots 2^0 .. 2^(n-1), codeword[0] the highest power. */
internal object ReedSolomon {
    /** Corrects block in place; false when it holds more errors than nsym can fix. */
    fun correct(block: IntArray, nsym: Int): Boolean {
        val syn = syndromes(block, nsym)
        if (syn.all { it == 0 }) return true

        // Berlekamp-Massey: the error locator lambda, lowest power first.
        var lambda = IntArray(nsym + 1).also { it[0] = 1 }
        var prev = IntArray(nsym + 1).also { it[0] = 1 }
        var errors = 0
        var shift = 1
        var lastDiscrepancy = 1
        for (n in 0 until nsym) {
            var d = syn[n]
            for (i in 1..errors) d = d xor Gf.mul(lambda[i], syn[n - i])
            if (d == 0) {
                shift++
                continue
            }
            val coef = Gf.div(d, lastDiscrepancy)
            val before = lambda.copyOf()
            for (i in 0..nsym - shift) {
                if (prev[i] != 0) lambda[i + shift] = lambda[i + shift] xor Gf.mul(coef, prev[i])
            }
            if (2 * errors <= n) {
                errors = n + 1 - errors
                prev = before
                lastDiscrepancy = d
                shift = 1
            } else {
                shift++
            }
        }
        if (2 * errors > nsym) return false

        // Chien search: position j carries power n-1-j; it is in error when lambda(2^-(n-1-j)) = 0.
        val n = block.size
        val positions = ArrayList<Int>()
        for (j in 0 until n) {
            if (eval(lambda, Gf.pow(-(n - 1 - j))) == 0) positions += j
        }
        if (positions.size != errors) return false

        // Forney with first root 2^0: e = X * omega(X^-1) / lambda'(X^-1).
        val omega = IntArray(nsym)
        for (k in 0 until nsym) {
            var v = 0
            for (i in 0..k) v = v xor Gf.mul(syn[k - i], lambda[i])
            omega[k] = v
        }
        for (j in positions) {
            val x = Gf.pow(n - 1 - j)
            val xInv = Gf.inv(x)
            var den = 0
            var i = 1
            while (i <= nsym) {
                den = den xor Gf.mul(lambda[i], Gf.pow(Gf.log[xInv] * (i - 1)))
                i += 2
            }
            if (den == 0) return false
            block[j] = block[j] xor Gf.mul(x, Gf.div(eval(omega, xInv), den))
        }
        return syndromes(block, nsym).all { it == 0 }
    }

    private fun syndromes(block: IntArray, nsym: Int) = IntArray(nsym) { i ->
        val root = Gf.pow(i)
        var s = 0
        for (c in block) s = Gf.mul(s, root) xor c
        s
    }

    /** Evaluates a lowest-power-first polynomial at x. */
    private fun eval(poly: IntArray, x: Int): Int {
        var v = 0
        for (i in poly.indices.reversed()) v = Gf.mul(v, x) xor poly[i]
        return v
    }
}
