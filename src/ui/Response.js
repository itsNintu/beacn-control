// Display-only estimate at 48 kHz using the biquads in the W3C Audio EQ Cookbook.
// The audio signal itself never leaves the microphone for this preview.
.pragma library

function filter(type, frequency, gain, q) {
    const omega = 2 * Math.PI * frequency / 48000
    const a = Math.pow(10, gain / 40)
    const c = Math.cos(omega)
    const width = Math.sin(omega) / (2 * Math.max(0.1, q))
    const denominator = [1 + width, -2 * c, 1 - width]
    switch (type) {
    case 1: return [[(1 - c) / 2, 1 - c, (1 - c) / 2], denominator]
    case 2: return [[(1 + c) / 2, -1 - c, (1 + c) / 2], denominator]
    case 3: return [[1, -2 * c, 1], denominator]
    case 4: return [[1 + width * a, -2 * c, 1 - width * a],
                    [1 + width / a, -2 * c, 1 - width / a]]
    case 5:
    case 6: {
        const side = type === 5 ? 1 : -1
        const p = (a + 1), m = (a - 1)
        const knee = 2 * Math.sqrt(a) * width
        return [[a * (p - side * m * c + knee), 2 * a * (side * m - p * c), a * (p - side * m * c - knee)],
                [p + side * m * c + knee, -2 * (side * m + p * c), p + side * m * c - knee]]
    }
    default: return [[1,0,0],[1,0,0]]
    }
}

function magnitude(coeffs, cos, sin) {
    const real = (coeffs[0] + coeffs[2]) * cos + coeffs[1]
    const imag = (coeffs[0] - coeffs[2]) * sin
    return Math.max(1e-20, real * real + imag * imag)
}

function db(hz, filters) {
    const w = Math.PI * hz / 24000
    const cos = Math.cos(w), sin = Math.sin(w)
    let gain = 1
    for (const f of filters)
        gain *= magnitude(f[0], cos, sin) / magnitude(f[1], cos, sin)
    return 10 * Math.log(gain) / Math.LN10
}
