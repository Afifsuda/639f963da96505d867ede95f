    const canvas = document.getElementById('glCanvas');
    const imeProxy = document.getElementById('imeProxy');
    const gl = canvas.getContext('webgl2', {
        antialias: false,
        alpha: false,
        depth: false,
        stencil: false,
        powerPreference: 'high-performance'
    });

    if (!gl) {
        alert('Browser Anda tidak mendukung WebGL2.');
        throw new Error('WebGL2 tidak didukung');
    }

    const graphemeSegmenter = typeof Intl !== 'undefined' && Intl.Segmenter
        ? new Intl.Segmenter('id', { granularity: 'grapheme' })
        : null;

    function splitGraphemes(str) {
        if (!str) return [];
        if (graphemeSegmenter) {
            return Array.from(graphemeSegmenter.segment(str), s => s.segment);
        }
        return Array.from(str);
    }

    const emojiRegex = /\p{Extended_Pictographic}/u;
    function isColorEmoji(grapheme) {
        return emojiRegex.test(grapheme);
    }

    // =========================================================================
    // 1. COLOR GLYPH ATLAS (RGBA8: Teks Monokrom + Color Emoji)
    // =========================================================================
    class GlyphAtlas {
        constructor(gl, fontSizePx = 15) {
            this.gl = gl;
            this.fontSize = fontSizePx;
            this.fontFamily = '-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Apple Color Emoji", "Segoe UI Emoji", "Noto Color Emoji", sans-serif';
            this.fontString = `400 ${fontSizePx}px ${this.fontFamily}`;
            this.lineHeight = Math.ceil(fontSizePx * 1.42);
            this.atlasSize = 1024;
            this.glyphs = new Map();

            this.offscreen = document.createElement('canvas');
            this.offscreen.width = this.atlasSize;
            this.offscreen.height = this.atlasSize;
            this.ctx = this.offscreen.getContext('2d', { willReadFrequently: true });

            this.ctx.font = this.fontString;
            const sampleMetrics = this.ctx.measureText('Hg');
            const actualAscent = sampleMetrics.actualBoundingBoxAscent || Math.ceil(fontSizePx * 0.78);
            const actualDescent = sampleMetrics.actualBoundingBoxDescent || Math.ceil(fontSizePx * 0.22);
            const inkHeight = actualAscent + actualDescent;

            this.topLeading = Math.max(0, (this.lineHeight - inkHeight) * 0.5);
            this.inkHeight = Math.ceil(inkHeight);

            this.cursorX = 4;
            this.cursorY = 4;
            this.rowHeight = 0;

            this.texture = gl.createTexture();
            gl.bindTexture(gl.TEXTURE_2D, this.texture);
            gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
            gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, this.atlasSize, this.atlasSize, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
            gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);

            gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([255, 255, 255, 255]));
            this.solidUv = { u0: 0.5 / this.atlasSize, v0: 0.5 / this.atlasSize };

            for (let c = 32; c <= 126; c++) {
                this.getGlyph(String.fromCharCode(c));
            }
        }

        getGlyph(grapheme) {
            let glyph = this.glyphs.get(grapheme);
            if (glyph) return glyph;

            const ctx = this.ctx;
            ctx.font = this.fontString;
            const metrics = ctx.measureText(grapheme);
            const isEmoji = isColorEmoji(grapheme);
            const advance = Math.max(1, Math.ceil(metrics.width));
            const pad = 3;
            const cellW = advance + pad * 2;
            const cellH = this.lineHeight + pad * 2;

            if (this.cursorX + cellW >= this.atlasSize) {
                this.cursorX = 4;
                this.cursorY += this.rowHeight + 2;
                this.rowHeight = 0;
            }

            ctx.clearRect(this.cursorX, this.cursorY, cellW, cellH);

            ctx.font = this.fontString;
            ctx.textBaseline = 'top';
            ctx.fillStyle = '#ffffff';
            ctx.fillText(grapheme, this.cursorX + pad, this.cursorY + pad + this.topLeading);

            const imgData = ctx.getImageData(this.cursorX, this.cursorY, cellW, cellH).data;

            const gl = this.gl;
            gl.bindTexture(gl.TEXTURE_2D, this.texture);
            gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
            gl.texSubImage2D(
                gl.TEXTURE_2D, 0,
                this.cursorX, this.cursorY, cellW, cellH,
                gl.RGBA, gl.UNSIGNED_BYTE, imgData
            );

            glyph = {
                u0: (this.cursorX + pad) / this.atlasSize,
                v0: (this.cursorY + pad) / this.atlasSize,
                u1: (this.cursorX + pad + advance) / this.atlasSize,
                v1: (this.cursorY + pad + this.lineHeight) / this.atlasSize,
                w: advance,
                h: this.lineHeight,
                advance: metrics.width,
                isColor: isEmoji ? 1.0 : 0.0
            };

            this.glyphs.set(grapheme, glyph);
            this.cursorX += cellW + 2;
            this.rowHeight = Math.max(this.rowHeight, cellH);

            return glyph;
        }

        measureString(str) {
            let w = 0;
            for (const g of splitGraphemes(str)) {
                w += this.getGlyph(g).advance;
            }
            return w;
        }

        // Dynamic Word-Wrap + Character-Level Break untuk kata/URL panjang tanpa spasi
        buildCachedLayout(text, maxWidthPx, padX, padY) {
            const lines = [];
            const spaceGlyph = this.getGlyph(' ');
            const paragraphs = text.split(/\r?\n/);

            for (let pIdx = 0; pIdx < paragraphs.length; pIdx++) {
                const para = paragraphs[pIdx];
                if (para === '') {
                    lines.push({ glyphs: [], width: 0 });
                    continue;
                }

                const words = para.split(' ');
                let currentGlyphs = [];
                let currentWidth = 0;

                for (let wIdx = 0; wIdx < words.length; wIdx++) {
                    const word = words[wIdx];
                    if (word === '') {
                        // Pertahankan spasi ganda jika ada dan masih muat
                        if (currentGlyphs.length > 0 && currentWidth + spaceGlyph.advance <= maxWidthPx) {
                            currentGlyphs.push(spaceGlyph);
                            currentWidth += spaceGlyph.advance;
                        }
                        continue;
                    }

                    const wordGraphemes = splitGraphemes(word);
                    const wordGlyphs = new Array(wordGraphemes.length);
                    let wordWidth = 0;
                    for (let i = 0; i < wordGraphemes.length; i++) {
                        const g = this.getGlyph(wordGraphemes[i]);
                        wordGlyphs[i] = g;
                        wordWidth += g.advance;
                    }

                    const needsSpace = currentGlyphs.length > 0;
                    const addedWidth = (needsSpace ? spaceGlyph.advance : 0) + wordWidth;

                    if (currentWidth + addedWidth <= maxWidthPx) {
                        if (needsSpace) {
                            currentGlyphs.push(spaceGlyph);
                            currentWidth += spaceGlyph.advance;
                        }
                        for (let i = 0; i < wordGlyphs.length; i++) {
                            currentGlyphs.push(wordGlyphs[i]);
                        }
                        currentWidth += wordWidth;
                    } else if (wordWidth <= maxWidthPx) {
                        // Kata utuh muat di baris baru -> pindahkan baris sekarang
                        if (currentGlyphs.length > 0) {
                            lines.push({ glyphs: currentGlyphs, width: currentWidth });
                        }
                        currentGlyphs = wordGlyphs;
                        currentWidth = wordWidth;
                    } else {
                        // Kata tunggal lebih lebar dari maxWidthPx -> pecah per karakter/grapheme
                        if (currentGlyphs.length > 0) {
                            lines.push({ glyphs: currentGlyphs, width: currentWidth });
                            currentGlyphs = [];
                            currentWidth = 0;
                        }
                        for (let i = 0; i < wordGlyphs.length; i++) {
                            const g = wordGlyphs[i];
                            if (currentWidth + g.advance > maxWidthPx && currentGlyphs.length > 0) {
                                lines.push({ glyphs: currentGlyphs, width: currentWidth });
                                currentGlyphs = [g];
                                currentWidth = g.advance;
                            } else {
                                currentGlyphs.push(g);
                                currentWidth += g.advance;
                            }
                        }
                    }
                }

                if (currentGlyphs.length > 0) {
                    lines.push({ glyphs: currentGlyphs, width: currentWidth });
                }
            }

            if (lines.length === 0) {
                lines.push({ glyphs: [], width: 0 });
            }

            let maxLineWidth = 0;
            for (let i = 0; i < lines.length; i++) {
                if (lines[i].width > maxLineWidth) {
                    maxLineWidth = lines[i].width;
                }
            }

            const minTextWidth = Math.ceil(this.measureString('a'));
            const clampedTextWidth = Math.max(minTextWidth, Math.min(maxWidthPx, Math.ceil(maxLineWidth)));

            return {
                lines,
                widthPx: clampedTextWidth + padX * 2,
                heightPx: (lines.length * this.lineHeight) + padY * 2
            };
        }
    }

