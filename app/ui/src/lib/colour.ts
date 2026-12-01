// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// Colour maths for the theme tests: WCAG contrast, Machado 2009 CVD simulation, CIE76 ΔE.

export type Deficiency = 'none' | 'protanopia' | 'deuteranopia' | 'tritanopia'
type Vec = [number, number, number]

// Machado, Oliveira & Fernandes 2009, severity 1.0; applied to linear RGB.
const MACHADO: Record<Exclude<Deficiency, 'none'>, Vec[]> = {
  protanopia: [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
  ],
  deuteranopia: [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.01182, 0.04294, 0.968881],
  ],
  tritanopia: [
    [1.255528, -0.076749, -0.178779],
    [-0.078411, 0.930809, 0.147602],
    [0.004733, 0.691367, 0.3039],
  ],
}

const mul = (m: Vec[], v: Vec) => m.map((r) => r[0] * v[0] + r[1] * v[1] + r[2] * v[2]) as Vec

/** `#rrggbb` → linear sRGB in 0..1. */
function linear(hex: string): Vec {
  const n = /^#([0-9a-f]{6})$/i.exec(hex)
  if (!n) throw new Error(`not a #rrggbb colour: ${hex}`)
  return [0, 2, 4].map((i) => {
    const c = parseInt(n[1].slice(i, i + 2), 16) / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  }) as Vec
}

const luminance = (hex: string) => mul([[0.2126, 0.7152, 0.0722]], linear(hex))[0]

/** WCAG 2 contrast ratio, 1..21. */
export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (hi + 0.05) / (lo + 0.05)
}

/** Linear sRGB of `hex` as seen with `kind`, clamped to 0..1. */
export function simulateLinear(hex: string, kind: Deficiency): Vec {
  const rgb = linear(hex)
  return kind === 'none' ? rgb : (mul(MACHADO[kind], rgb).map((c) => Math.min(1, Math.max(0, c))) as Vec)
}

/** CIELAB (D65) of `hex` as seen with `kind`. */
export function simulate(hex: string, kind: Deficiency): Vec {
  const rgb = simulateLinear(hex, kind)
  const xyz = mul(
    [
      [0.4124564, 0.3575761, 0.1804375],
      [0.2126729, 0.7151522, 0.072175],
      [0.0193339, 0.119192, 0.9503041],
    ],
    rgb,
  )
  const white: Vec = [0.95047, 1, 1.08883]
  const [fx, fy, fz] = xyz.map((t, i) => {
    const r = t / white[i]
    return r > 216 / 24389 ? Math.cbrt(r) : (24389 / 27 * r + 16) / 116
  })
  return [116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)]
}

/** CIE76 colour difference. */
export const deltaE = (a: Vec, b: Vec) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2])
