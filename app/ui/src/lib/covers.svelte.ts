// Copyright © 2026 Bram Van Den Ackerveken (https://github.com/ackervekenbm)
// SPDX-License-Identifier: AGPL-3.0-or-later

// The games' covers, read once each and shared by every place that shows one.
import { cover, setCover } from './api'

/** undefined: not read yet; null: none on this PC, so the drawn cover. */
export const covers = $state<Record<string, string | null | undefined>>({})
const asked = new Set<string>()

export async function loadCover(game: string, again = false) {
  if (asked.has(game) && !again) return
  asked.add(game)
  covers[game] = await cover(game).catch(() => null)
}

export const BAD_PICTURE = "That picture can't be used. Pick a JPG, PNG or WebP under 10 MB."

/** The player's own picture, cropped to 2:3 around its middle; null goes back to the original. */
export async function changeCover(game: string, file: File | null) {
  await setCover(game, file && (await crop(file)))
  await loadCover(game, true)
}

async function crop(file: File): Promise<number[]> {
  if (file.size > 10 * 1024 * 1024) throw BAD_PICTURE
  const img = await createImageBitmap(file).catch(() => {
    throw BAD_PICTURE
  })
  const [w, h] = [600, 900]
  const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h })
  const scale = Math.max(w / img.width, h / img.height)
  const [dw, dh] = [img.width * scale, img.height * scale]
  canvas.getContext('2d')!.drawImage(img, (w - dw) / 2, (h - dh) / 2, dw, dh)
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/jpeg', 0.88))
  if (!blob) throw BAD_PICTURE
  return [...new Uint8Array(await blob.arrayBuffer())]
}
