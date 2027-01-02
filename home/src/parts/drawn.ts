// Small pictures of things that have no photo, on 64 by 64, in flat tones: what each shows is found
// by the words in its name, else by its kind.
const p = (fill: string, d: string, more = ''): string => `<path fill="${fill}" d="${d}"${more}/>`
const c = (fill: string, x: number, y: number, r: number): string => `<circle fill="${fill}" cx="${x}" cy="${y}" r="${r}"/>`
const e = (fill: string, x: number, y: number, rx: number, ry: number): string => `<ellipse fill="${fill}" cx="${x}" cy="${y}" rx="${rx}" ry="${ry}"/>`
const r = (fill: string, x: number, y: number, w: number, h: number, round = 0): string => `<rect fill="${fill}" x="${x}" y="${y}" width="${w}" height="${h}" rx="${round}"/>`
const l = (stroke: string, d: string, wide = 2): string => `<path fill="none" stroke="${stroke}" stroke-width="${wide}" stroke-linecap="round" stroke-linejoin="round" d="${d}"/>`
const turned = (deg: number, what: string): string => `<g transform="rotate(${deg} 32 32)">${what}</g>`

const G = { dark: '#a86f12', gold: '#e7ae33', light: '#ffe08a' }
const S = { dark: '#5d6c80', steel: '#9fb0c4', light: '#e3ecf6' }

const bottle = (glass: string, shade: string, label: string, top: string): string =>
  p(glass, 'M28 6h8v12c0 4 7 6 7 14v24a4 4 0 0 1-4 4H25a4 4 0 0 1-4-4V32c0-8 7-10 7-14z') + p(shade, 'M36 18c0 4 7 6 7 14v24a4 4 0 0 1-4 4h-4V18z') +
  r(label, 21, 36, 22, 14) + r(top, 27, 4, 10, 8, 1.5) + l('#ffffff88', 'M25 31v3M25 53v3', 2)
const can = (paint: string, shade: string, mark: string): string =>
  r(paint, 19, 10, 26, 46, 4) + r(shade, 37, 10, 8, 46, 4) + e(S.light, 32, 10, 12, 3.500) + e(S.steel, 32, 10, 8, 2) + e(S.steel, 32, 56, 12, 2.500) + p(mark, 'M19 24l26 8v10L19 34z')
const cup = (paint: string, drink: string): string =>
  p(paint, 'M16 16h32l-4 40a4 4 0 0 1-4 4H24a4 4 0 0 1-4-4z') + p(drink, 'M17.500 28h29l-1.600 16H19z') + r('#f4f7fb', 13, 11, 38, 7, 3) + l('#ff6a7a', 'M36 11l5-9', 3)
const box = (front: string, side: string, top: string, mark: string): string =>
  p(front, 'M14 14h28v46H14z') + p(side, 'M42 14l9-6v46l-9 6z') + p(top, 'M14 14l9-6h28l-9 6z') + mark
const sheet = (paper: string, lines: string): string => p('#00000040', 'M17 9h28l7 7v43H17z') + p(paper, 'M14 6h28l8 8v44H14z') + p('#c3cedd', 'M42 6v8h8z') + lines
const book = (cover: string, spine: string, mark: string): string => r('#f3ead4', 18, 12, 34, 46, 2) + r(cover, 14, 8, 34, 46, 3) + r(spine, 14, 8, 7, 46, 3) + mark
const tin = (paint: string): string =>
  p(S.steel, 'M12 18h40v36a20 5 0 0 1-40 0z') + p(S.dark, 'M42 18h10v36c0 2-4 3.500-10 4.400z') + p(paint, 'M12 26h40v20H12z') + e(S.light, 32, 18, 20, 6) + e(paint, 32, 18, 16, 4.200) + l(S.light, 'M12 18C14 2 50 2 52 18', 2)
const drip = (paint: string): string => p(paint, 'M36 26h9v24a4.500 4.500 0 0 1-9 0z')

const DRAWN: Record<string, string> = {
  ring: l(G.dark, 'M32 26a15 15 0 1 0 .1 0', 8) + l(G.gold, 'M32 26a15 15 0 1 0 .1 0', 5) + p('#8fe3ff', 'M23 12h18l5 6-14 14-14-14z') + p('#dff7ff', 'M23 12h9l-5 6h-9z') + p('#4cb4e6', 'M37 18h9L32 32z'),
  coin: e(G.dark, 34, 35, 22, 22) + c(G.gold, 31, 31, 22) + l(G.light, 'M31 14a17 17 0 1 0 .1 0', 2) + p(G.dark, 'M31 19l3.500 8 8.500.800-6.500 5.700 2 8.500-7.500-4.500-7.500 4.500 2-8.500-6.500-5.700 8.500-.800z'),
  coins: e(G.dark, 24, 50, 15, 5) + r(G.dark, 9, 38, 30, 12) + e(G.gold, 24, 38, 15, 5) + l(G.gold, 'M9 44a15 5 0 0 0 30 0', 2) + e(G.dark, 41, 46, 14, 5) + r(G.dark, 27, 26, 28, 20) + l(G.gold, 'M27 40a14 5 0 0 0 28 0M27 33a14 5 0 0 0 28 0', 2) + e(G.light, 41, 26, 14, 5),
  cup: p(G.gold, 'M18 10h28c0 16-4 24-11 26v10h8l3 8H18l3-8h8V36c-7-2-11-10-11-26z') + p(G.dark, 'M37 10h9c0 16-4 24-11 26v10h8l3 8H35V36c2-4 2-14 2-26z') + l(G.gold, 'M18 15H9c0 9 4 13 11 14M46 15h9c0 9-4 13-11 14', 3) + e(G.light, 32, 10, 14, 3),
  statue: r('#5a6b80', 18, 50, 28, 8, 1) + p('#9db3a4', 'M32 6a6 6 0 0 1 5 9c7 3 8 9 7 17l-4 1 1 17H23l1-17-4-1c-1-8 0-14 7-17a6 6 0 0 1 5-9z') + p('#6d8577', 'M34 6a6 6 0 0 1 3 9c7 3 8 9 7 17l-4 1 1 17h-7z'),
  meteor: p('#5c4a44', 'M16 20l14-9 16 5 7 16-6 17-17 6-16-7-5-15z') + p('#3c2f2c', 'M46 16l7 16-6 17-17 6 11-16z') + c('#3c2f2c', 26, 26, 4) + c('#3c2f2c', 24, 41, 3) + c('#8a736b', 36, 22, 2.500) + l('#ff9b45', 'M20 33l7 3 2 7M34 30l5 5', 2),
  crystal: p('#b58cff', 'M32 4l11 14-6 42H27l-6-42z') + p('#7d4fe0', 'M32 4l11 14-6 42h-5z') + p('#dcc8ff', 'M32 4L21 18l11 4z') + p('#9a6bf2', 'M14 30l7 7 4 23H15L9 38z') + p('#7d4fe0', 'M50 28l6 9-7 23H39l4-24z'),
  phone: r('#10151d', 18, 4, 28, 56, 5) + r('#2b86ff', 20.500, 9, 23, 46, 2) + p('#7cc4ff', 'M20.500 9h23L20.500 42z') + r('#f4f9ff', 27, 50, 10, 2, 1),
  data: turned(35, r(S.steel, 25, 4, 14, 14, 1) + r(S.dark, 28, 8, 3, 4) + r(S.dark, 33, 8, 3, 4) + r('#1c6cf0', 21, 18, 22, 40, 4) + r('#0f4bb5', 36, 18, 7, 40, 4) + r('#a9d4ff', 26, 28, 9, 3, 1.500) + r('#a9d4ff', 26, 34, 6, 3, 1.500)),
  bank: turned(-12, r('#0e3f8f', 6, 16, 52, 34, 5) + p('#1c6cf0', 'M11 16h42a5 5 0 0 1 5 5v6L30 50H11a5 5 0 0 1-5-5V21a5 5 0 0 1 5-5z') + r(G.light, 13, 26, 10, 8, 1.500) + l('#cfe3ff', 'M13 42h10M27 42h10', 2.500) + c('#ff5a5a', 46, 42, 4) + c('#ffb13d', 51, 42, 4)),
  candle: p(G.gold, 'M29 30h6v20l10 4v5H19v-5l10-4z') + p(G.dark, 'M32 30h3v20l10 4v5H32z') + r('#f6f0df', 29, 14, 6, 17, 1) + p('#ffb13d', 'M32 3c4 5 4 9 0 11-4-2-4-6 0-11z') + p(G.gold, 'M22 28h20v4H22z'),
  bell: p(G.gold, 'M32 8c12 0 14 12 15 26l5 10H12l5-10C18 20 20 8 32 8z') + p(G.dark, 'M36 8.500C45 11 46 22 47 34l5 10H40c-1-14 0-27-4-35.500z') + r(G.light, 12, 42, 40, 5, 2.500) + c(G.dark, 32, 52, 5) + l(G.gold, 'M32 8V4', 4),
  spyglass: turned(-35, r('#6b4423', 6, 26, 22, 14, 2) + r(G.gold, 26, 24, 5, 18, 1) + r(G.gold, 31, 27, 16, 12, 1) + r(G.dark, 31, 34, 16, 5, 1) + r(G.light, 46, 25, 4, 16, 1) + r(G.gold, 50, 29, 9, 8, 1) + r(G.gold, 3, 24, 5, 18, 1)),
  hourglass: p('#cfe9ffaa', 'M18 10h28c0 12-10 16-10 22s10 10 10 22H18c0-12 10-16 10-22S18 22 18 10z') + p('#f0cd7a', 'M22 20h20c-3 6-8 8-8 12h-4c0-4-5-6-8-12zM19 54c1-8 8-9 13-12 5 3 12 4 13 12z') + r('#7a4b22', 14, 5, 36, 6, 2) + r('#7a4b22', 14, 53, 36, 6, 2) + l('#9a6533', 'M17 11v42M47 11v42', 3),
  flask: p(S.steel, 'M20 20c0-5 4-7 8-7h8c4 0 8 2 8 7v34a5 5 0 0 1-5 5H25a5 5 0 0 1-5-5z') + p(S.dark, 'M38 13c4 .500 6 3 6 7v34a5 5 0 0 1-5 5h-3c3-14 3-32 2-46z') + r(S.light, 28, 4, 8, 9, 2) + l(S.light, 'M25 22v28', 2.500),
  mask: p(G.gold, 'M12 10c12 5 28 5 40 0 3 24-5 42-20 49C17 52 9 34 12 10z') + p(G.dark, 'M32 13.500c7 0 14-1 20-3.500 3 24-5 42-20 49z') + p('#2a1c06', 'M18 26c5-4 9-3 11 1-3 4-8 4-11-1zM46 26c-5-4-9-3-11 1 3 4 8 4 11-1zM25 44c5 3 9 3 14 0-2 5-12 5-14 0z'),
  plate: c('#b9c6d6', 33, 34, 26) + c('#f4f7fb', 31, 31, 26) + c('#d9e3ee', 31, 31, 17) + c('#f4f7fb', 31, 31, 15.500) + l('#2b86ff', 'M31 9a22 22 0 1 0 .1 0', 2) + p('#2b86ff', 'M31 22l3 6 6 1-4.500 4.500 1 6.500-5.500-3-5.500 3 1-6.500L22 29l6-1z'),
  box: p('#9a6533', 'M10 24h44v28a4 4 0 0 1-4 4H14a4 4 0 0 1-4-4z') + p('#7a4b22', 'M10 24c0-9 6-14 12-14h20c6 0 12 5 12 14z') + r(G.gold, 10, 23, 44, 4) + r(G.gold, 27, 20, 10, 13, 2) + c('#4a2c10', 32, 26, 2) + l('#4a2c10', 'M10 40h44', 1.500),
  magazine: turned(-6, r('#00000040', 17, 7, 36, 52, 1) + r('#e8486a', 13, 5, 36, 52, 1) + r('#fff', 17, 9, 28, 7, 1) + c('#ffd2b8', 31, 31, 8) + p('#2a1a4a', 'M16 57c0-11 6-16 15-16s15 5 15 16z') + p('#3a1f12', 'M22 31c-1-12 19-12 18 0-3-5-14-5-18 0z')),
  book: book('#1c6cf0', '#0e3f8f', r('#cfe3ff', 26, 18, 16, 3, 1) + r('#cfe3ff', 26, 24, 11, 3, 1)),
  notebook: book('#3c4656', '#232a36', l('#ffce5c', 'M42 8v46', 3)) + l(S.light, 'M12 15h6M12 23h6M12 31h6M12 39h6M12 47h6', 2),
  map: p('#dfe9c8', 'M6 14l17-6v44L6 58z') + p('#c5d6a6', 'M23 8l18 6v44l-18-6z') + p('#dfe9c8', 'M41 14l17-6v44l-17 6z') + l('#4f9bd9', 'M6 40c10-8 14 2 22-6s10-14 30-10', 3) + l('#e0503f', 'M14 24l7 8 10-3 9 10', 2) + l('#e0503f', 'M42 38l6 6M48 38l-6 6', 3),
  poster: r('#f2e2bf', 13, 4, 38, 56, 1) + r('#b93a2f', 17, 9, 30, 8) + r('#4a3a2a', 21, 21, 22, 20) + c('#d9a878', 32, 28, 5) + p('#d9a878', 'M23 41c0-7 4-9 9-9s9 2 9 9z') + r('#4a3a2a', 18, 46, 28, 3) + r('#4a3a2a', 22, 52, 20, 3),
  paper: sheet('#f4f7fb', l('#8ea2bd', 'M21 24h22M21 31h22M21 38h22M21 45h13', 2.500)),
  ticket: turned(-10, p('#f2e2bf', 'M6 18h52v9a5 5 0 0 0 0 10v9H6v-9a5 5 0 0 0 0-10z') + l('#b98b3e', 'M42 20v24', 2) + r('#b93a2f', 13, 24, 22, 4) + r('#8a6a3a', 13, 32, 16, 3) + r('#8a6a3a', 13, 38, 19, 3)),
  photo: turned(-8, r('#f8fbff', 10, 6, 42, 50, 1) + r('#7cc4ff', 14, 10, 34, 32) + p('#3d8a5b', 'M14 42V32l10-9 8 8 6-5 10 9v7z') + c('#ffe08a', 40, 18, 4)),
  news: r('#00000040', 10, 11, 48, 46, 1) + r('#eef1f4', 7, 8, 48, 46, 1) + r('#2a3240', 11, 12, 40, 6) + r('#9fb0c4', 11, 22, 18, 14) + l('#8ea2bd', 'M33 23h17M33 28h17M33 33h17M12 41h38M12 46h38', 2),
  plan: r('#14509e', 7, 12, 50, 40, 1) + l('#cfe3ff', 'M14 19h22v12H26v14H14zM36 19h14v26H26M36 31h14', 2) + r('#0e3f8f', 4, 12, 6, 40, 3),
  fuel: p('#d8392f', 'M14 18h24l12 10v28a4 4 0 0 1-4 4H14a4 4 0 0 1-4-4V22a4 4 0 0 1 4-4z') + p('#9c231c', 'M40 20l10 8v28a4 4 0 0 1-4 4h-6z') + l('#9c231c', 'M17 28l16 22M33 28L17 50', 4) + r('#2a3240', 16, 9, 16, 5, 2.500) + r('#2a3240', 16, 9, 4, 10) + r('#2a3240', 28, 9, 4, 10) + p('#ffce5c', 'M44 22l8-10 5 4-8 10z'),
  oil: p('#2a3240', 'M18 22h22l8 6v28a4 4 0 0 1-4 4H18a4 4 0 0 1-4-4V26a4 4 0 0 1 4-4z') + r('#ffce5c', 24, 8, 10, 12, 2) + r('#ffce5c', 14, 34, 34, 15) + p('#2a3240', 'M31 36c4 5 5 7 5 9a5 5 0 0 1-10 0c0-2 1-4 5-9z'),
  battery: r('#1d2430', 8, 20, 48, 34, 3) + r('#39455a', 8, 20, 48, 8, 2) + r(S.steel, 14, 13, 8, 8, 1) + r(S.steel, 42, 13, 8, 8, 1) + l('#ff5a5a', 'M14 38h8M18 34v8', 3) + l('#7cc4ff', 'M42 38h8', 3) + p('#ffce5c', 'M34 30l-8 11h6l-3 9 9-12h-6z'),
  wrench: turned(45, p(S.steel, 'M26 20a11 11 0 0 1 2-16v10h8V4a11 11 0 0 1 2 16v24a11 11 0 0 1-2 16V50h-8v10a11 11 0 0 1-2-16z') + p(S.dark, 'M34 14h2V4a11 11 0 0 1 2 16v24a11 11 0 0 1-2 16V50h-2z')),
  cutter: p(S.steel, 'M30 30L18 6c-5 6-4 14 4 22zM34 30L46 6c5 6 4 14-4 22z') + c(S.dark, 32, 31, 6) + c(S.light, 32, 31, 2) + l('#d8392f', 'M28 35L16 59M36 35l12 24', 6),
  driver: turned(45, r(S.steel, 29, 28, 6, 30, 1) + p(S.light, 'M29 54h6l-1 7h-4z') + r('#ff8a2a', 24, 3, 16, 27, 6) + r('#c45d0d', 34, 3, 6, 27, 4) + l('#ffc08a', 'M28 8v16', 2)),
  radio: r('#232b38', 18, 18, 28, 42, 4) + r('#39455a', 18, 18, 7, 42, 4) + l('#39455a', 'M24 18V3', 4) + r('#9be7a8', 24, 24, 17, 10, 1.500) + l('#232b38', 'M27 29h11', 2) + l('#7d8ca3', 'M25 41h15M25 46h15M25 51h15', 2.500) + r('#ffce5c', 38, 12, 5, 7, 1),
  chip: r('#14633d', 8, 12, 48, 40, 3) + r('#1d2430', 22, 22, 20, 20, 2) + l('#9be7a8', 'M22 26h-9M22 32H13M22 38h-9M42 26h9M42 32h9M42 38h9M28 22v-6M36 22v-6M28 42v6M36 42v6', 2) + c('#ff5a5a', 32, 32, 3),
  plate_car: r('#0e3f8f', 5, 18, 54, 30, 4) + r('#f4f7fb', 7.500, 20.500, 49, 25, 2.500) + r('#ff8a2a', 7.500, 20.500, 49, 5, 2) + l('#14509e', 'M14 41V30l6 11V30M26 30v11h6M38 30h7l-5 11M50 30v11', 2.500),
  tank: r('#e8edf3', 15, 18, 34, 38, 9) + r('#b5c2d2', 39, 18, 10, 38, 8) + r('#39455a', 27, 8, 10, 9, 2) + l('#39455a', 'M22 18V9h20v9', 3) + p('#ff6a3d', 'M31 28c6 6 7 9 7 12a7 7 0 0 1-14 0c0-4 4-5 7-12z') + r(S.dark, 20, 55, 24, 4, 1),
  parachute: p('#ff6a3d', 'M4 30C4 14 16 5 32 5s28 9 28 25c-3-4-9-4-12 0-4-4-12-4-16 0-4-4-12-4-16 0-3-4-9-4-12 0z') + p('#f4f7fb', 'M16 30C16 16 24 5 32 5s16 11 16 25c-4-4-12-4-16 0-4-4-12-4-16 0z') + l('#c3cedd', 'M4 30l26 24M16 30l15 24M32 30v24M48 30L33 54M60 30L34 54', 1.500) + r('#39455a', 27, 51, 10, 9, 2),
  handbag: l('#7a2f4a', 'M21 26C21 6 43 6 43 26', 4) + p('#d8587f', 'M12 24h40l4 30a4 4 0 0 1-4 5H12a4 4 0 0 1-4-5z') + p('#a73d60', 'M42 24h10l4 30a4 4 0 0 1-4 5h-8z') + r(G.gold, 28, 34, 8, 8, 2),
  sack: p('#b08a55', 'M24 18c-12 10-16 20-16 30 0 8 6 11 24 11s24-3 24-11c0-10-4-20-16-30z') + p('#86663a', 'M40 18c12 10 16 20 16 30 0 8-6 11-20 11 8-12 8-28 4-41z') + p('#b08a55', 'M20 6c6 3 18 3 24 0l-5 12H25z') + l('#5c431f', 'M23 18h18', 4),
  lure: turned(-20, p('#3fc1a8', 'M6 32C14 18 36 18 46 32 36 46 14 46 6 32z') + p('#f4f7fb', 'M8 35c9 9 28 9 36-1-8 3-28 5-36 1z') + p('#ff6a3d', 'M44 32l13-9v18z') + c('#fff', 15, 30, 4) + c('#111', 15, 30, 2) + l('#16705f', 'M24 25c3 4 3 9 0 13M31 25c3 4 3 9 0 13', 2) + l(S.light, 'M28 43v8a5 5 0 0 0 9 2', 2.500)),
  tube: turned(40, r('#2a3240', 22, 4, 20, 56, 4) + r('#39455a', 22, 4, 7, 56, 4) + r('#7d8ca3', 21, 4, 22, 8, 2) + r('#7d8ca3', 21, 52, 22, 8, 2) + l('#ffce5c', 'M42 14v34', 2)),
  hardware: p(S.steel, 'M20 8h24l8 12-8 12H20l-8-12z') + c('#1a2230', 32, 20, 7) + p(S.dark, 'M36 8h8l8 12-8 12h-8l6-12z') + p(S.light, 'M22 38h20v6H22z') + p(S.steel, 'M27 44h10v16H27z') + l(S.dark, 'M27 49h10M27 54h10', 2),
  shopping: p('#e8c48b', 'M12 16h40v42a2 2 0 0 1-2 2H14a2 2 0 0 1-2-2z') + p('#c79b58', 'M42 16h10v42a2 2 0 0 1-2 2h-8z') + l('#8a6a3a', 'M24 24V12a8 8 0 0 1 16 0v12', 3),
  wine: bottle('#3a1526', '#210a15', '#f2e2bf', '#7d1f3b'),
  champagne: bottle('#1d5a3a', '#0f3a25', '#f0cd7a', G.gold),
  whisky: r('#c9731f', 17, 24, 30, 35, 4) + r('#8f4b0c', 38, 24, 9, 35, 4) + r('#c9731f', 27, 12, 10, 14) + r('#2a1a0a', 25, 4, 14, 10, 2) + r('#f2e2bf', 17, 34, 30, 15) + l('#8f4b0c', 'M22 39h20M25 44h14', 2),
  soda: can('#d8392f', '#9c231c', '#f4f7fb'),
  energy: can('#2aa06a', '#176743', '#d9ff6a'),
  coffee: p('#f4f7fb', 'M14 16h36l-4 41a3 3 0 0 1-3 3H21a3 3 0 0 1-3-3z') + p('#d3dce8', 'M40 16h10l-4 41a3 3 0 0 1-3 3h-6z') + p('#8a5a32', 'M15.500 28h33L47 46H17z') + r('#3a2413', 11, 10, 42, 8, 3) + r('#3a2413', 16, 5, 32, 6, 2),
  smoothie: cup('#ffd6e4', '#ff5a8c'),
  green: cup('#dcf5d0', '#64b83f'),
  protein: p('#232b38', 'M19 18h26l-3 40a3 3 0 0 1-3 2H25a3 3 0 0 1-3-2z') + r('#ff8a2a', 17, 11, 30, 8, 2) + r('#ff8a2a', 27, 4, 10, 8, 2) + r('#f4f7fb', 21, 30, 22, 14) + l('#232b38', 'M26 37h12M28 33v8M36 33v8', 2.500),
  bowl: l('#c3cedd', 'M24 14c-4-5 4-6 0-11M33 14c-4-5 4-6 0-11M42 14c-4-5 4-6 0-11', 2) + e('#ffb13d', 32, 25, 25, 8) + e('#ffd27a', 27, 24, 7, 3) + e('#e0503f', 40, 26, 4, 2) + p('#2b86ff', 'M7 26c6 7 44 7 50 0 0 16-9 30-25 30S7 42 7 26z') + p('#0f4bb5', 'M45 31c5-1 10-3 12-5 0 16-9 30-25 30 9-6 13-14 13-25z'),
  cereal: box('#ffb13d', '#c97a12', '#ffe08a', p('#b3261e', 'M18 20h20v8H18z') + e('#f4f7fb', 28, 46, 10, 7) + c('#c97a12', 25, 44, 2) + c('#c97a12', 30, 46, 2) + c('#c97a12', 32, 43, 2)),
  grain: box('#6b3d1c', '#45240d', '#8f5a30', r('#f2e2bf', 18, 24, 20, 16) + e('#45240d', 28, 32, 5, 7) + l('#f2e2bf', 'M28 26c-3 4 3 8 0 12', 1.500)),
  bread: p('#d99a4e', 'M8 30C8 18 20 14 32 14s24 4 24 16c0 5-3 7-4 8v14a4 4 0 0 1-4 4H16a4 4 0 0 1-4-4V38c-1-1-4-3-4-8z') + p('#f3cf94', 'M13 30c0-8 9-11 19-11s19 3 19 11c0 3-3 4-4 6v15H17V36c-1-2-4-3-4-6z') + l('#d99a4e', 'M24 28l6 6M34 27l6 6', 2),
  buns: e('#a8641f', 32, 44, 26, 12) + e('#d99a4e', 20, 36, 14, 12) + e('#d99a4e', 44, 36, 14, 12) + e('#e9b168', 32, 28, 15, 13) + e('#ffdfa8', 28, 22, 6, 3),
  pizza: p('#c97a2b', 'M6 16C22 6 42 6 58 16l-4 7C40 14 24 14 10 23z') + p('#ffce5c', 'M10 23c14-9 30-9 44 0L32 60z') + c('#c9302c', 25, 27, 5) + c('#c9302c', 40, 28, 5) + c('#c9302c', 32, 41, 4.500) + l('#4f9a3a', 'M31 32l3 2M23 36l3-1M39 37l-2 3', 2.500),
  donut: c('#a8641f', 33, 35, 25) + c('#e9b168', 32, 33, 25) + p('#ff7fae', 'M32 10c14 0 23 10 22 23-3 6-7 1-10 5s-8 1-12 4-8-3-12-1-9-3-10-8C10 20 19 10 32 10z') + c('#a8641f', 32, 31, 8) + c('#22304a', 32, 32.500, 6.500) + l('#fff', 'M20 21l3 2M42 19l-2 3M46 30l-4 1M18 31l4-1M34 16l-3-1', 2.500),
  waffle: r('#a8641f', 11, 13, 44, 42, 8) + r('#e9b168', 9, 10, 44, 42, 8) + l('#b97730', 'M20 11v40M31 11v40M42 11v40M10 21h42M10 31h42M10 41h42', 3) + p('#fff3c4', 'M24 22h14v11H24z'),
  apple: p('#d8392f', 'M32 20c-6-5-22-4-22 14 0 13 9 25 16 25 3 0 4-2 6-2s3 2 6 2c7 0 16-12 16-25 0-18-16-19-22-14z') + p('#9c231c', 'M42 17c7 1 12 6 12 17 0 13-9 25-16 25-2 0-3-1-4-1.500C45 48 47 30 42 17z') + l('#6b4423', 'M32 20c0-6 2-10 5-13', 3) + p('#64b83f', 'M36 13c4-7 11-7 15-5-3 6-9 8-15 5z') + e('#ff8a80', 19, 30, 3, 6),
  strawberry: p('#e0344a', 'M32 60C16 50 9 36 12 24c8-8 32-8 40 0 3 12-4 26-20 36z') + p('#a81f34', 'M44 19.500c3 1 6 2.500 8 4.500 3 12-4 26-20 36 11-13 14-27 12-40.500z') + p('#4f9a3a', 'M32 20l-14 6 4-9-8-4 12-2 6-8 6 8 12 2-8 4 4 9z') + l('#ffe08a', 'M22 32v2M32 30v2M42 32v2M27 41v2M37 41v2M32 50v2', 2.500),
  taco: p('#ffce5c', 'M4 46a28 28 0 0 1 56 0c0 5-3 6-6 6H10c-3 0-6-1-6-6z') + p('#64b83f', 'M9 30c2-8 8-8 10-13 5 2 8-5 13-4s8-1 11 4 9 4 12 13c-12-12-34-12-46 0z') + c('#e0503f', 24, 17, 4) + c('#e0503f', 41, 18, 4) + l('#d99a2e', 'M16 42l3 3M28 35l3 3M42 38l3 3M32 46l3 2', 2.500),
  pastry: p('#e9b168', 'M6 44C8 24 20 14 32 14s24 10 26 30c0 4-3 6-7 6H13c-4 0-7-2-7-6z') + p('#c0812f', 'M40 15.500C50 20 57 30 58 44c0 4-3 6-7 6H38c6-10 6-24 2-34.500z') + l('#b97730', 'M6 46l6-4 5 5 6-5 5 5 5-5 6 5 5-5 6 5 7-5', 2.500),
  steak: p('#a32732', 'M10 26c2-12 18-16 30-12s18 14 14 26-20 14-30 10S8 38 10 26z') + p('#e0596a', 'M15 27c2-8 14-11 24-8s13 11 10 19-15 10-23 7-13-10-11-18z') + l('#f7c9cf', 'M22 26c6 1 8 6 14 5M26 38c5-3 11 1 15-3', 3) + c('#f4f7fb', 21, 22, 4),
  corn: p('#f4f7fb', 'M16 28h32l-5 30a3 3 0 0 1-3 2H24a3 3 0 0 1-3-2z') + p('#d8392f', 'M22 28h7l1 32h-5zM35 28h7l-3 32h-5z') + c('#ffe08a', 20, 24, 7) + c('#ffe08a', 31, 18, 8) + c('#ffe08a', 43, 23, 7) + c('#ffce5c', 26, 27, 6) + c('#ffce5c', 37, 27, 6),
  sauce: p('#d8392f', 'M24 24h16c3 4 4 7 4 12v20a4 4 0 0 1-4 4H24a4 4 0 0 1-4-4V36c0-5 1-8 4-12z') + p('#9c231c', 'M38 24h2c3 4 4 7 4 12v20a4 4 0 0 1-4 4h-4c3-12 3-25 2-36z') + p('#2a3240', 'M28 6h8l3 18H25z') + r('#ffce5c', 20, 38, 24, 13) + p('#d8392f', 'M32 40c4 4 4 9 0 9s-4-5 0-9z'),
  snack: p('#8a4fe0', 'M14 8l4 3 5-3 4 3 5-3 5 3 4-3 5 3 4-3v48l-4-3-5 3-4-3-5 3-5-3-4 3-5-3-4 3z') + p('#5f2fb0', 'M43 9.500l3 1.500 4-3v48l-4-3-5 2.500c3-14 4-32 2-46z') + e('#ffe08a', 32, 34, 12, 9) + e('#e0a030', 32, 34, 8, 5),
  pet: p('#e8c48b', 'M10 20c-6-2-6 7 0 7l8 10c-2 7 7 8 8 1l14-8c4 6 12 0 7-4 5-5-3-12-7-5l-14 1c-3-7-11-4-9 1z') + p('#c79b58', 'M26 38l14-8c4 6 12 0 7-4-6 1-14 3-21 12z'),
  cigar: turned(-25, r('#6b3d1c', 8, 27, 42, 11, 5) + r('#45240d', 8, 33, 42, 5, 3) + r(G.gold, 34, 27, 7, 11) + r('#b8c0ca', 4, 27, 8, 11, 4) + c('#ff6a3d', 5, 32, 3)) + l('#c3cedd99', 'M8 40c-5-5 4-8 0-15', 2),
  cigarettes: r('#f4f7fb', 15, 24, 32, 36, 2) + p('#d8392f', 'M15 24h32v14L31 46 15 38z') + r('#c3cedd', 41, 24, 6, 36, 2) + r('#f4f7fb', 21, 8, 5, 18, 1) + r('#f4f7fb', 29, 5, 5, 20, 1) + r('#f4f7fb', 37, 10, 5, 16, 1) + r('#e0a45a', 21, 8, 5, 6, 1) + r('#e0a45a', 29, 5, 5, 6, 1) + r('#e0a45a', 37, 10, 5, 6, 1),
  pills: r('#ff8a2a', 18, 18, 28, 42, 4) + r('#c45d0d', 38, 18, 8, 42, 4) + r('#f4f7fb', 15, 8, 34, 11, 3) + r('#f4f7fb', 18, 30, 28, 18) + l('#d8392f', 'M32 33v12M26 39h12', 4),
  medicine: turned(40, r('#f4f7fb', 21, 4, 22, 56, 11) + p('#2b86ff', 'M21 32h22v17a11 11 0 0 1-22 0z') + l('#ffffffcc', 'M27 12v14', 3)),
  shirt: p('#2b86ff', 'M22 8c4 6 16 6 20 0l14 8-6 13-6-3v32H20V26l-6 3-6-13z') + p('#0f4bb5', 'M42 8l14 8-6 13-6-3v32h-6c2-16 3-34 4-50z'),
  make_up: r('#2a3240', 8, 30, 30, 26, 4) + r('#ff9fbd', 12, 34, 10, 8, 1) + r('#d8587f', 24, 34, 10, 8, 1) + r('#a85a3a', 12, 45, 10, 7, 1) + r('#e9b168', 24, 45, 10, 7, 1) + r(G.gold, 43, 28, 12, 28, 2) + p('#d8392f', 'M45 28V14l8-6v20z'),
  clipper: turned(25, r('#39455a', 22, 20, 20, 40, 7) + r('#232b38', 35, 20, 7, 40, 6) + r(S.light, 20, 8, 24, 12, 2) + l(S.dark, 'M24 8v6M28 8v6M32 8v6M36 8v6M40 8v6', 2) + r('#7cc4ff', 27, 28, 6, 10, 3)),
  parcel: p('#c79b58', 'M6 20l26-12 26 12v26L32 58 6 46z') + p('#a87b3c', 'M32 32l26-12v26L32 58z') + p('#e8c48b', 'M6 20l26-12 26 12-26 12z') + p('#f2e2bf', 'M16 15.500l26 12v10l6-3v-10L22 12.700z'),
  bird: p('#3f8fd9', 'M10 34c0-14 12-22 24-19 7 2 9 8 9 14 0 15-12 24-25 24 4-3 6-6 6-9-8 0-14-3-14-10z') + p('#25629e', 'M14 32c8 2 16-1 22-9 2 13-8 21-18 21-3-3-5-7-4-12z') + p('#ffb13d', 'M42 20l14 5-13 5z') + c('#fff', 36, 22, 3.500) + c('#111', 37, 22, 1.800) + l('#ffb13d', 'M22 53v6M28 51v8', 2.500),
  fish: p('#5fb3d9', 'M4 32C14 16 34 14 46 28l13-11c-3 10-3 20 0 30L46 36C34 50 14 48 4 32z') + p('#3a82a8', 'M6 35c10 9 28 9 40-1v2C34 50 14 48 6 35z') + c('#fff', 15, 29, 4) + c('#111', 15, 29, 2) + l('#3a82a8', 'M24 24c4 5 4 11 0 16', 2.500) + p('#3a82a8', 'M24 19c6-9 14-7 17-1z'),
  reptile: p('#5f9a46', 'M4 38c4-9 16-10 24-8 4-6 12-6 16 0 8 0 13 4 16 10-4 6-14 8-24 8-14 0-28-1-32-10z') + p('#3d6b2b', 'M5 41c10 4 40 5 55-1-4 6-14 8-24 8-12 0-26-1-31-7z') + l('#f4f7fb', 'M9 42l3-3 3 3 3-3 3 3 3-3 3 3', 2) + c('#ffe08a', 35, 31, 4) + c('#111', 35, 31, 1.800),
  paw: c('#a8743f', 14, 28, 7) + c('#a8743f', 26, 16, 7.500) + c('#a8743f', 40, 16, 7.500) + c('#a8743f', 51, 28, 7) + p('#a8743f', 'M32 28c10 0 18 11 18 19s-7 10-18 7c-11 3-18 1-18-7s8-19 18-19z') + p('#7c5127', 'M37 29c8 3 13 11 13 18 0 8-7 10-18 7 9-4 10-15 5-25z'),
  relic: p(G.gold, 'M24 8h16l3 8c8 6 10 14 10 22 0 12-9 20-21 20s-21-8-21-20c0-8 2-16 10-22z') + p(G.dark, 'M40 8l3 8c8 6 10 14 10 22 0 12-9 20-21 20 12-12 12-34 8-50z') + l('#7a4b0a', 'M12 34l5-5 5 5 5-5 5 5 5-5 5 5 5-5 5 5', 2.500) + r(G.light, 21, 6, 22, 5, 2),
  ingot: p(G.light, 'M18 22h28l6 8H12z') + p(G.gold, 'M12 30h40l6 18H6z') + p(G.dark, 'M52 30l6 18H30c12-3 19-9 22-18z') + l(G.dark, 'M20 37h20M18 42h16', 2.500),
  necklace: l(G.dark, 'M12 8c2 20 10 30 20 30s18-10 20-30', 4) + l(G.light, 'M12 8c2 20 10 30 20 30s18-10 20-30', 2) + c(G.gold, 32, 46, 11) + p('#8fe3ff', 'M32 38l7 8-7 9-7-9z') + p('#4cb4e6', 'M32 38l7 8-7 9z'),
  knife: turned(45, p(S.light, 'M28 4c8 4 9 20 8 32h-8z') + p(S.steel, 'M28 4v32h3V6z') + r(G.gold, 22, 35, 20, 5, 2) + r('#6b3d1c', 27, 40, 10, 19, 4) + r('#45240d', 33, 40, 4, 19, 3)),
  dial: c(G.dark, 33, 34, 26) + c(G.gold, 31, 32, 26) + c('#f2e2bf', 31, 32, 20) + l('#7a4b0a', 'M31 15v4M31 45v4M14 32h4M44 32h4', 2.500) + p('#d8392f', 'M31 32l-4-3 14-10z') + p('#2a3240', 'M31 32l4 3-14 10z') + c(G.dark, 31, 32, 2.500),
  spoon: turned(45, e(S.steel, 32, 16, 9, 12) + e(S.light, 30.500, 15, 6, 9) + r(S.steel, 29.500, 27, 5, 32, 2.500) + r(S.light, 30.500, 27, 1.500, 30)),
  key: turned(-40, l(G.gold, 'M19 32a10 10 0 1 0 .1 0', 6) + r(G.gold, 28, 19, 30, 6, 1) + r(G.dark, 28, 22.500, 30, 2.500) + r(G.gold, 46, 24, 5, 9) + r(G.gold, 54, 24, 4, 7)),
}

/** Words of a name, and what they look like; the first that fits. */
const BY_NAME: [RegExp, string][] = [
  [/^(bague|alliance|chevali)/, 'ring'], [/^doublons/, 'coins'], [/^(doublon|piece|medaill|jeton)/, 'coin'],
  [/(calice|graal|chope|coupe |trophee|gant en or|blammer)/, 'cup'], [/meteorite/, 'meteor'], [/(cristal|pierre|gemme)/, 'crystal'],
  [/(telephone|smartphone)/, 'phone'], [/(cle usb|donnees)/, 'data'], [/carte bancaire/, 'bank'], [/(chandelier|bougie)/, 'candle'], [/cloche/, 'bell'],
  [/lingot/, 'ingot'], [/(collier(?! de serrage)|chaine|bracelet|pendentif|bijoux|boucle d)/, 'necklace'], [/couteau/, 'knife'], [/(compas|cadran|astrolabe|montre)/, 'dial'], [/cuillere/, 'spoon'], [/^bol /, 'cup'],
  [/longue-vue/, 'spyglass'], [/sablier/, 'hourglass'], [/flasque/, 'flask'], [/masque/, 'mask'], [/assiette/, 'plate'],
  [/(tabatiere|coffret|boite a)/, 'box'], [/(statue|pirate|lama|ceramique|figurine|buste)/, 'statue'], [/(poisson en or)/, 'fish'],
  [/peinture/, 'paint'], [/leurre/, 'lure'], [/(carburant|essence)/, 'fuel'], [/(huile moteur|refroidissement|produits chimiques)/, 'oil'], [/batterie/, 'battery'],
  [/coupe-boulons/, 'cutter'], [/(tournevis|ouvre-portiere|crochet)/, 'driver'], [/(scanner|radio)/, 'radio'], [/(brouilleur|relais|traceur)/, 'chip'],
  [/de plaques/, 'plate_car'], [/propane/, 'tank'], [/parachute/, 'parachute'], [/sac a main/, 'handbag'], [/(engrais|litiere)/, 'sack'], [/tube a/, 'tube'],
  [/(quincaillerie|serrage)/, 'hardware'], [/(sac de courses)/, 'shopping'], [/(airbag|colis|pack d'explosifs)/, 'parcel'],
  [/champagne/, 'champagne'], [/^vin/, 'wine'], [/(whisky|cognac|tequila|vodka)/, 'whisky'], [/cafe moulu/, 'grain'], [/(cafe|cappuccino|latte|expresso)/, 'coffee'],
  [/smoothie.*vert/, 'green'], [/(smoothie|milk-shake|jus)/, 'smoothie'], [/boisson proteinee/, 'protein'], [/(boisson|fuel)/, 'energy'], [/soda/, 'soda'],
  [/(soupe|pates|macaroni|nouille|riz)/, 'bowl'], [/cereales/, 'cereal'], [/brioche/, 'buns'], [/pain/, 'bread'], [/pizza/, 'pizza'], [/(donut|beignet)/, 'donut'],
  [/gaufre/, 'waffle'], [/pomme/, 'apple'], [/fraise/, 'strawberry'], [/taco/, 'taco'], [/(empanada|amuse|chausson)/, 'pastry'], [/viande/, 'steak'], [/mais/, 'corn'],
  [/sauce/, 'sauce'], [/friandises pour/, 'pet'], [/cigare /, 'cigar'], [/cigarette/, 'cigarettes'], [/manifestick/, 'pills'],
  [/(tee-shirt|vetements)/, 'shirt'], [/maquillage/, 'make_up'], [/tondeuse/, 'clipper'], [/(cle |cles)/, 'key'],
  [/^magazine/, 'magazine'], [/^(carnet|journal de)/, 'notebook'], [/^«/, 'book'], [/^journal/, 'news'], [/(\bplan\b|\bplans\b|schema|tableau)/, 'plan'], [/^carte du show/, 'ticket'],
  [/^(carte|itineraire)$/, 'map'], [/(affiche|panneau)/, 'poster'], [/photo/, 'photo'], [/(billet|ticket|abonnement|bon$)/, 'ticket'], [/relique/, 'relic'],
  [/(document|butin)/, 'paper'],
]
const BIRDS = /(spatule|perruche|caracara|mesange|poule|coq|ara |perroquet|cardinal|moineau|aigle|faucon|hibou|chouette|buse|busard|heron|aigrette|ibis|flamant|pelican|mouette|goeland|canard|sarcelle|oie|cygne|corbeau|corneille|geai|pic |pigeon|tourterelle|colombe|dinde|dindon|vautour|urubu|balbuzard|grue|cormoran|anhinga|merle|colibri|paon|oiseau|martin|cigogne|sterne|foulque|gallinule|faisan|caille|tantale|milan|bruant|paruline|quiscale|etourneau|conure|amazone|caique|calopsitte|cacatoes)/
const FISH = /(poisson|requin|raie|thon|truite|perche|brochet|bar |achigan|saumon|silure|marlin|espadon|merou|vivaneau|barracuda|tarpon|carpe|crapet|anguille|sardine|maquereau|dorade|carangue|mulet|tilapia|bonite|voilier|lamantin|dauphin|orphie|lepisoste|amie|cobia|thazard|sebaste|flet|fletan|tambour|snook|homard|crabe|crevette)/
const REPTILES = /(alligator|crocodile|caiman|serpent|python|boa|iguane|lezard|tortue|couleuvre|crotale|vipere|mocassin|gecko|basilic|tegu|grenouille|crapaud)/
const BY_KIND: Record<string, string> = { food: 'snack', care: 'medicine', drug: 'medicine', tool: 'wrench', gem: 'relic', paper: 'paper', hunt: 'paw', story: 'parcel', gold: 'coins' }

const INKS: [RegExp, string][] = [
  [/albatre/, '#f1ede2'], [/gris/, '#8d99a8'], [/bleu/, '#2b62ff'], [/rouge/, '#d8392f'], [/noir/, '#1b2028'], [/vert/, '#3d9a4f'], [/jaune/, '#ffce3d'], [/orange/, '#ff8a2a'], [/rose/, '#ff7fae'], [/violet/, '#8a4fe0'],
  [/\bor$/, '#e7ae33'], [/argent/, '#b9c6d6'], [/bronze/, '#b87a45'], [/blanc/, '#f4f7fb'],
]
const ink = (name: string): string => INKS.find(([is]) => is.test(name))?.[1] ?? '#2b86ff'
const staks = (paint: string): string =>
  turned(8, r('#0b101a', 14, 5, 38, 54, 4) + r(paint, 12, 4, 38, 54, 4) + r('#10182a', 15, 7, 32, 34, 2) + c('#ffdcc2', 31, 19, 6.500) + p(paint, 'M18 41c0-10 5-14 13-14s13 4 13 14z') + p('#ffffff55', 'M12 30L36 4h14L12 46z') + r('#10182a', 16, 46, 30, 3, 1) + r('#10182a', 20, 51.500, 22, 2.500, 1))

const plain = (s: string): string => s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().trim()
const known = new Map<string, string>()
/** What is inside the picture, as SVG; '': there is none for it. */
export function drawn(kind: string, name: string): string {
  const id = `${kind}:${name}`
  const was = known.get(id)
  if (was !== undefined) return was
  const n = plain(name)
  const find = (): string => {
    if (kind === 'card') return staks(ink(n))
    if (kind === 'hunt') return DRAWN[BIRDS.test(n) ? 'bird' : FISH.test(n) ? 'fish' : REPTILES.test(n) ? 'reptile' : 'paw']
    const is = BY_NAME.find(([words]) => words.test(n))?.[1]
    if (is === 'paint') return tin(ink(n)) + drip(ink(n))
    return DRAWN[is ?? BY_KIND[kind] ?? (kind === 'thing' ? 'parcel' : '')] ?? ''
  }
  const made = find()
  known.set(id, made)
  return made
}
