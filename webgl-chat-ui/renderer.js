    // =========================================================================
    // 9. ON-DEMAND RENDER FUNCTION (Butter-Smooth Sub-Pixel Interpolation)
    // =========================================================================

    function drawCaretHandle(x, y, dpr) {
        const size = Math.round(12 * dpr);
        const stemH = Math.round(8 * dpr);
        gl.useProgram(bubblePipeline);
        gl.uniform2f(bubbleScreenPxLoc, canvas.width, canvas.height);
        gl.uniform1f(bubbleScrollYLoc, 0.0);
        gl.bindVertexArray(hudBubbleInstance.vao);
        gl.bindBuffer(gl.ARRAY_BUFFER, hudBubbleInstance.vbo);
        hudBubbleInstance.data[0] = x - Math.round(2 * dpr) * 0.5;
        hudBubbleInstance.data[1] = y - size * 0.5 - stemH;
        hudBubbleInstance.data[2] = Math.max(2, Math.round(2 * dpr));
        hudBubbleInstance.data[3] = stemH + size * 0.5;
        hudBubbleInstance.data[4] = 0.18;
        hudBubbleInstance.data[5] = 0.39;
        hudBubbleInstance.data[6] = 0.92;
        hudBubbleInstance.data[7] = Math.round(1 * dpr);
        gl.bufferSubData(gl.ARRAY_BUFFER, 0, hudBubbleInstance.data);
        gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, 1);
        hudBubbleInstance.data[0] = x - size * 0.5;
        hudBubbleInstance.data[1] = y - size * 0.5;
        hudBubbleInstance.data[2] = size;
        hudBubbleInstance.data[3] = size;
        hudBubbleInstance.data[7] = size * 0.5;
        gl.bufferSubData(gl.ARRAY_BUFFER, 0, hudBubbleInstance.data);
        gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, 1);
    }

    function render(nowMs) {
        rafPending = false;
        const cpuStartMs = performance.now();
        const dpr = currentDpr;

        const dtMs = chatScroll.lastFrameTime > 0
            ? Math.min(32, Math.max(1, nowMs - chatScroll.lastFrameTime))
            : 16.667;
        chatScroll.lastFrameTime = nowMs;

        // --- SPRING ANIMASI TEKAN TOMBOL KIRI (+) & KANAN (KIRIM) ---
        const springLerp = 1 - Math.exp(-0.032 * dtMs);
        const targetRightPress = inputState.isBtnPressed ? 1.0 : 0.0;
        const targetLeftPress  = inputState.isLeftBtnPressed ? 1.0 : 0.0;

        inputState.btnPressAnim += (targetRightPress - inputState.btnPressAnim) * springLerp;
        inputState.leftBtnPressAnim += (targetLeftPress - inputState.leftBtnPressAnim) * springLerp;

        if (Math.abs(targetRightPress - inputState.btnPressAnim) < 0.005) {
            inputState.btnPressAnim = targetRightPress;
        }
        if (Math.abs(targetLeftPress - inputState.leftBtnPressAnim) < 0.005) {
            inputState.leftBtnPressAnim = targetLeftPress;
        }

        const isAnimatingButtons = (
            inputState.btnPressAnim !== targetRightPress ||
            inputState.leftBtnPressAnim !== targetLeftPress
        );

        const capsuleRadiusPx = Math.round(25 * dpr);
        const capsuleRadius = capsuleRadiusPx / canvas.height;
        const bottomMarginPx = Math.round(16 * dpr);
        const capsuleY = -0.5 + (bottomMarginPx + capsuleRadiusPx) / canvas.height;

        const capsuleMargin = 0.018;
        const capsuleMaxHalfW = 0.34;
        const btnPadding = 5.5 * dpr / canvas.height;

        const aspect = canvas.width / canvas.height;
        const halfWidth = Math.max(Math.min(aspect * 0.5 - capsuleMargin - capsuleRadius, capsuleMaxHalfW), 0.0);
        const rightEdgeXNorm = halfWidth + capsuleRadius;
        const leftEdgeXNorm = -rightEdgeXNorm;

        const rightEdgePx = Math.round((rightEdgeXNorm * canvas.height) + (0.5 * canvas.width));
        const leftEdgePx  = Math.round((leftEdgeXNorm * canvas.height) + (0.5 * canvas.width));

        const capsuleCenterYPx = (0.5 - capsuleY) * canvas.height;
        const btnRadiusPx = (capsuleRadius - btnPadding) * canvas.height;
        const rightArcCenterPx = (halfWidth * canvas.height) + (0.5 * canvas.width);
        const leftArcCenterPx  = (-halfWidth * canvas.height) + (0.5 * canvas.width);

        hitRegions.capsuleLeftPx = leftEdgePx;
        hitRegions.capsuleRightPx = rightEdgePx;
        hitRegions.capsuleTopPx = capsuleCenterYPx - capsuleRadiusPx;
        hitRegions.capsuleBottomPx = capsuleCenterYPx + capsuleRadiusPx;

        hitRegions.btnCenterX = rightArcCenterPx;
        hitRegions.btnCenterY = capsuleCenterYPx;
        hitRegions.btnRadiusPx = btnRadiusPx;

        hitRegions.leftBtnCenterX = leftArcCenterPx;
        hitRegions.leftBtnCenterY = capsuleCenterYPx;
        hitRegions.leftBtnRadiusPx = btnRadiusPx;

        const textAreaLeftPx  = Math.round(leftArcCenterPx + btnRadiusPx + (8 * dpr));
        const textAreaRightPx = Math.round(rightArcCenterPx - btnRadiusPx - (10 * dpr));
        const textAreaWidthPx = Math.max(20, textAreaRightPx - textAreaLeftPx);
        hitRegions.textStartPx = textAreaLeftPx;
        hitRegions.textEndPx = textAreaRightPx;

        const padX = Math.round(14 * dpr);
        const padY = Math.round(11 * dpr);
        const bubbleGapPx = Math.round(12 * dpr);
        const cornerRadiusPx = Math.round(18 * dpr);
        const chatAreaWidthPx = Math.max(120, rightEdgePx - leftEdgePx);
        const maxTextWidthPx = computeMaxTextWidthPx(chatAreaWidthPx, padX, dpr);

        if (lastMaxTextWidthPx !== maxTextWidthPx) {
            rebuildAllMessageLayouts(maxTextWidthPx, padX, padY, bubbleGapPx);
        }

        const inputBarTopYPx = capsuleCenterYPx - capsuleRadiusPx;
        const anchorBottomYPx = Math.round(inputBarTopYPx - (16 * dpr));
        const topSafeMarginPx = Math.round(52 * dpr);

        const visibleChatHeightPx = Math.max(0, anchorBottomYPx - topSafeMarginPx);
        chatScroll.maxScrollPx = Math.max(0, totalChatHeightPx - visibleChatHeightPx);

        // --- FISIKA SCROLL: MICRO-SMOOTHING SAAT DRAG LAMBAT + FLING INERSIA ---
        let isAnimatingScroll = false;
        if (chatScroll.isDragging) {
            const dragDelta = chatScroll.targetOffsetPx - chatScroll.offsetPx;
            if (Math.abs(dragDelta) > 0.02) {
                const dragSmooth = 1 - Math.exp(-0.055 * dtMs);
                chatScroll.offsetPx += dragDelta * dragSmooth;
                isAnimatingScroll = true;
            } else {
                chatScroll.offsetPx = chatScroll.targetOffsetPx;
            }
        } else {
            const wheelDelta = chatScroll.targetOffsetPx - chatScroll.offsetPx;
            if (Math.abs(chatScroll.velocityPxPerMs) <= 0.015 && Math.abs(wheelDelta) > 0.05) {
                chatScroll.offsetPx += wheelDelta * (1 - Math.exp(-0.045 * dtMs));
                if (Math.abs(wheelDelta) < 0.08) {
                    chatScroll.offsetPx = chatScroll.targetOffsetPx;
                } else {
                    isAnimatingScroll = true;
                }
            } else {
                const isOverscrollBottom = chatScroll.offsetPx < -0.5;
                const isOverscrollTop = chatScroll.offsetPx > chatScroll.maxScrollPx + 0.5;

                if (isOverscrollBottom || isOverscrollTop) {
                    const target = isOverscrollBottom ? 0 : chatScroll.maxScrollPx;
                    const diff = target - chatScroll.offsetPx;
                    chatScroll.offsetPx += diff * (1 - Math.exp(-0.022 * dtMs));
                    chatScroll.targetOffsetPx = chatScroll.offsetPx;
                    chatScroll.velocityPxPerMs = 0;

                    if (Math.abs(diff) < 0.25) {
                        chatScroll.offsetPx = target;
                        chatScroll.targetOffsetPx = target;
                    } else {
                        isAnimatingScroll = true;
                    }
                } else if (Math.abs(chatScroll.velocityPxPerMs) > 0.01) {
                    chatScroll.offsetPx += chatScroll.velocityPxPerMs * dtMs;
                    chatScroll.targetOffsetPx = chatScroll.offsetPx;

                    const decelerationRate = 0.9972;
                    chatScroll.velocityPxPerMs *= Math.pow(decelerationRate, dtMs);

                    if (chatScroll.offsetPx < 0) {
                        chatScroll.velocityPxPerMs *= Math.pow(0.92, dtMs);
                        if (chatScroll.offsetPx < -45 * dpr) {
                            chatScroll.offsetPx = -45 * dpr;
                            chatScroll.targetOffsetPx = chatScroll.offsetPx;
                            chatScroll.velocityPxPerMs = 0;
                        }
                    } else if (chatScroll.offsetPx > chatScroll.maxScrollPx) {
                        chatScroll.velocityPxPerMs *= Math.pow(0.92, dtMs);
                        if (chatScroll.offsetPx > chatScroll.maxScrollPx + 45 * dpr) {
                            chatScroll.offsetPx = chatScroll.maxScrollPx + 45 * dpr;
                            chatScroll.targetOffsetPx = chatScroll.offsetPx;
                            chatScroll.velocityPxPerMs = 0;
                        }
                    }
                    isAnimatingScroll = true;
                } else {
                    chatScroll.velocityPxPerMs = 0;
                    chatScroll.offsetPx = Math.max(0, Math.min(chatScroll.maxScrollPx, chatScroll.offsetPx));
                    chatScroll.targetOffsetPx = chatScroll.offsetPx;
                }
            }
        }

        // --- UPLOAD STATIC CHAT VBO HANYA SAAT PESAN/UKURAN BERUBAH ---
        if (chatBuffersDirty) {
            let currentTopYPx = anchorBottomYPx - totalChatHeightPx;
            let bubbleCount = 0;
            let glyphCount = 0;

            for (let i = 0; i < messages.length; i++) {
                if (bubbleCount >= MAX_BUBBLES) break;

                const msg = messages[i];
                const item = msg.cachedLayout;
                const isMe = msg.sender === 'me';
                const bubbleLeftPx = isMe ? (rightEdgePx - item.widthPx) : leftEdgePx;
                const color = isMe ? THEME.meBubble : THEME.otherBubble;

                const bIdx = bubbleCount * 8;
                bubbleInstances.data[bIdx + 0] = bubbleLeftPx;
                bubbleInstances.data[bIdx + 1] = currentTopYPx;
                bubbleInstances.data[bIdx + 2] = item.widthPx;
                bubbleInstances.data[bIdx + 3] = item.heightPx;
                bubbleInstances.data[bIdx + 4] = color[0];
                bubbleInstances.data[bIdx + 5] = color[1];
                bubbleInstances.data[bIdx + 6] = color[2];
                bubbleInstances.data[bIdx + 7] = Math.min(cornerRadiusPx, item.heightPx * 0.45);
                bubbleCount++;

                let textCursorY = currentTopYPx + padY;
                const flagDark = isMe ? 0.0 : 1.0;

                for (let lIdx = 0; lIdx < item.lines.length; lIdx++) {
                    const lineGlyphs = item.lines[lIdx].glyphs;
                    let textCursorX = bubbleLeftPx + padX;

                    for (let cIdx = 0; cIdx < lineGlyphs.length; cIdx++) {
                        if (glyphCount >= MAX_GLYPHS) break;
                        const g = lineGlyphs[cIdx];

                        const gIdx = glyphCount * 12;
                        glyphInstances.data[gIdx + 0]  = Math.round(textCursorX);
                        glyphInstances.data[gIdx + 1]  = Math.round(textCursorY);
                        glyphInstances.data[gIdx + 2]  = g.w;
                        glyphInstances.data[gIdx + 3]  = g.h;
                        glyphInstances.data[gIdx + 4]  = g.u0;
                        glyphInstances.data[gIdx + 5]  = g.v0;
                        glyphInstances.data[gIdx + 6]  = g.u1;
                        glyphInstances.data[gIdx + 7]  = g.v1;
                        glyphInstances.data[gIdx + 8]  = g.isColor;
                        glyphInstances.data[gIdx + 9]  = flagDark;
                        glyphInstances.data[gIdx + 10] = 0.0;
                        glyphInstances.data[gIdx + 11] = 0.0;

                        textCursorX += g.advance;
                        glyphCount++;
                    }
                    textCursorY += glyphAtlas.lineHeight;
                }

                currentTopYPx += item.heightPx + bubbleGapPx;
            }

            cachedBubbleCount = bubbleCount;
            cachedGlyphCount = glyphCount;

            if (cachedBubbleCount > 0) {
                gl.bindBuffer(gl.ARRAY_BUFFER, bubbleInstances.vbo);
                gl.bufferSubData(gl.ARRAY_BUFFER, 0, bubbleInstances.data.subarray(0, cachedBubbleCount * 8));
            }
            if (cachedGlyphCount > 0) {
                gl.bindBuffer(gl.ARRAY_BUFFER, glyphInstances.vbo);
                gl.bufferSubData(gl.ARRAY_BUFFER, 0, glyphInstances.data.subarray(0, cachedGlyphCount * 12));
            }

            chatBuffersDirty = false;
        }

        // --- LAYOUT INPUT TEXT & CARET ---
        const isPlaceholder = inputState.text.length === 0;
        const activeGraphemes = isPlaceholder ? inputState.cachedPlaceholderGraphemes : inputState.cachedGraphemes;
        const caretOffsetPx = isPlaceholder
            ? 0
            : glyphAtlas.measureString(inputState.text.slice(0, inputState.cursorIndex));

        const caretMarginPx = Math.round(4 * dpr);
        if (!isPlaceholder) {
            if (caretOffsetPx - inputState.scrollX > textAreaWidthPx - caretMarginPx) {
                inputState.scrollX = caretOffsetPx - (textAreaWidthPx - caretMarginPx);
            } else if (caretOffsetPx - inputState.scrollX < 0) {
                inputState.scrollX = caretOffsetPx;
            }
        } else {
            inputState.scrollX = 0;
        }

        let inputGlyphCount = 0;
        const inputTextTopYPx = Math.round(capsuleCenterYPx - glyphAtlas.lineHeight * 0.5);
        let inputCursorX = textAreaLeftPx - inputState.scrollX;

        for (let i = 0; i < activeGraphemes.length; i++) {
            if (inputGlyphCount >= MAX_INPUT_GLYPHS - 1) break;
            const g = glyphAtlas.getGlyph(activeGraphemes[i]);

            if (inputCursorX + g.w >= textAreaLeftPx - 4 && inputCursorX <= textAreaRightPx + 4) {
                const idx = inputGlyphCount * 12;
                inputGlyphInstances.data[idx + 0]  = Math.round(inputCursorX);
                inputGlyphInstances.data[idx + 1]  = inputTextTopYPx;
                inputGlyphInstances.data[idx + 2]  = g.w;
                inputGlyphInstances.data[idx + 3]  = g.h;
                inputGlyphInstances.data[idx + 4]  = g.u0;
                inputGlyphInstances.data[idx + 5]  = g.v0;
                inputGlyphInstances.data[idx + 6]  = g.u1;
                inputGlyphInstances.data[idx + 7]  = g.v1;
                inputGlyphInstances.data[idx + 8]  = g.isColor;
                inputGlyphInstances.data[idx + 9]  = 1.0;
                inputGlyphInstances.data[idx + 10] = 0.0;
                inputGlyphInstances.data[idx + 11] = 0.0;
                inputGlyphCount++;
            }
            inputCursorX += g.advance;
        }

        const blinkElapsed = nowMs - inputState.lastBlinkReset;
        const caretX = Math.round(textAreaLeftPx + caretOffsetPx - inputState.scrollX);
        hitRegions.caretX = caretX;
        hitRegions.selectionStartX = textAreaLeftPx + glyphAtlas.measureString(inputState.text.slice(0, inputState.selectionStart)) - inputState.scrollX;
        hitRegions.selectionEndX = textAreaLeftPx + glyphAtlas.measureString(inputState.text.slice(0, inputState.selectionEnd)) - inputState.scrollX;
        hitRegions.handleRadius = Math.round(6 * dpr);
        hitRegions.caretY = Math.round(capsuleCenterYPx + glyphAtlas.lineHeight * 0.5 + 7 * dpr);
        const showCaret = inputState.isFocused && (Math.floor(blinkElapsed / 530) % 2 === 0);
        if (showCaret && inputGlyphCount < MAX_INPUT_GLYPHS) {
            const caretH = Math.round(glyphAtlas.inkHeight + 4 * dpr);
            const caretY = Math.round(capsuleCenterYPx - caretH * 0.5);
            const caretW = Math.max(1, Math.round(1.5 * dpr));

            const idx = inputGlyphCount * 12;
            inputGlyphInstances.data[idx + 0]  = caretX;
            inputGlyphInstances.data[idx + 1]  = caretY;
            inputGlyphInstances.data[idx + 2]  = caretW;
            inputGlyphInstances.data[idx + 3]  = caretH;
            inputGlyphInstances.data[idx + 4]  = glyphAtlas.solidUv.u0;
            inputGlyphInstances.data[idx + 5]  = glyphAtlas.solidUv.v0;
            inputGlyphInstances.data[idx + 6]  = glyphAtlas.solidUv.u0;
            inputGlyphInstances.data[idx + 7]  = glyphAtlas.solidUv.v0;
            inputGlyphInstances.data[idx + 8]  = 0.0;
            inputGlyphInstances.data[idx + 9]  = 1.0;
            inputGlyphInstances.data[idx + 10] = 0.0;
            inputGlyphInstances.data[idx + 11] = 0.0;
            inputGlyphCount++;
        }

        // --- UPDATE CAPSULE & BUTTON UNIFORMS ---
        uniformData[0]  = canvas.width;
        uniformData[1]  = canvas.height;
        uniformData[2]  = capsuleRadius;
        uniformData[3]  = capsuleY;
        uniformData[4]  = capsuleMargin;
        uniformData[5]  = capsuleMaxHalfW;
        uniformData[6]  = btnPadding;
        uniformData[7]  = inputState.isBtnHovered ? 1.0 : 0.0;
        uniformData[8]  = inputState.btnPressAnim;
        uniformData[9]  = inputState.isLeftBtnHovered ? 1.0 : 0.0;
        uniformData[10] = inputState.leftBtnPressAnim;
        uniformData[11] = 0.0;

        gl.bindBuffer(gl.UNIFORM_BUFFER, ubo);
        gl.bufferSubData(gl.UNIFORM_BUFFER, 0, uniformData);

        // =====================================================================
        // SINGLE-PASS DIRECT-TO-BACKBUFFER RENDERING
        // =====================================================================
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
        gl.viewport(0, 0, canvas.width, canvas.height);
        gl.clearColor(THEME.bgClear[0], THEME.bgClear[1], THEME.bgClear[2], 1.0);
        gl.clear(gl.COLOR_BUFFER_BIT);

        gl.enable(gl.BLEND);
        gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);

        if (cachedBubbleCount > 0) {
            gl.useProgram(bubblePipeline);
            gl.uniform2f(bubbleScreenPxLoc, canvas.width, canvas.height);
            gl.uniform1f(bubbleScrollYLoc, chatScroll.offsetPx);
            gl.bindVertexArray(bubbleInstances.vao);
            gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, cachedBubbleCount);
        }

        if (cachedGlyphCount > 0) {
            gl.useProgram(textPipeline);
            gl.uniform2f(textScreenPxLoc, canvas.width, canvas.height);
            gl.uniform1f(textScrollYLoc, chatScroll.offsetPx);
            gl.uniform3f(lightTextColorLoc, THEME.meTextColor[0], THEME.meTextColor[1], THEME.meTextColor[2]);
            gl.uniform3f(darkTextColorLoc, THEME.darkTextColor[0], THEME.darkTextColor[1], THEME.darkTextColor[2]);
            gl.activeTexture(gl.TEXTURE0);
            gl.bindTexture(gl.TEXTURE_2D, glyphAtlas.texture);
            gl.bindVertexArray(glyphInstances.vao);
            gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, cachedGlyphCount);
        }

        // Scissor-clipped SDF Input Bar + Shadow
        const shadowMarginPx = Math.ceil(28 * dpr);
        const barScissorX = Math.max(0, Math.floor(leftEdgePx - shadowMarginPx));
        const barScissorW = Math.min(canvas.width - barScissorX, Math.ceil((rightEdgePx - leftEdgePx) + shadowMarginPx * 2));
        const barScissorBottomY = Math.max(0, Math.floor(canvas.height - (hitRegions.capsuleBottomPx + shadowMarginPx)));
        const barScissorH = Math.min(canvas.height - barScissorBottomY, Math.ceil(capsuleRadiusPx * 2 + shadowMarginPx * 2));

        gl.enable(gl.SCISSOR_TEST);
        gl.scissor(barScissorX, barScissorBottomY, barScissorW, barScissorH);
        gl.bindVertexArray(emptyVao);
        gl.useProgram(inputBarPipeline);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        gl.disable(gl.SCISSOR_TEST);

        if (inputState.selectionEnd > inputState.selectionStart) {
            const startX = textAreaLeftPx + glyphAtlas.measureString(inputState.text.slice(0, inputState.selectionStart)) - inputState.scrollX;
            const endX = textAreaLeftPx + glyphAtlas.measureString(inputState.text.slice(0, inputState.selectionEnd)) - inputState.scrollX;
            const selX = Math.max(textAreaLeftPx, Math.round(startX));
            const selRight = Math.min(textAreaRightPx, Math.round(endX));
            if (selRight > selX) {
                hudBubbleInstance.data[0] = selX;
                hudBubbleInstance.data[1] = inputTextTopYPx;
                hudBubbleInstance.data[2] = selRight - selX;
                hudBubbleInstance.data[3] = glyphAtlas.lineHeight;
                hudBubbleInstance.data[4] = 0.28;
                hudBubbleInstance.data[5] = 0.48;
                hudBubbleInstance.data[6] = 0.95;
                hudBubbleInstance.data[7] = Math.round(3 * dpr);
                gl.enable(gl.SCISSOR_TEST);
                gl.scissor(textAreaLeftPx, Math.floor(canvas.height - hitRegions.capsuleBottomPx), textAreaWidthPx, Math.ceil(capsuleRadiusPx * 2));
                gl.useProgram(bubblePipeline);
                gl.uniform2f(bubbleScreenPxLoc, canvas.width, canvas.height);
                gl.uniform1f(bubbleScrollYLoc, 0.0);
                gl.bindVertexArray(hudBubbleInstance.vao);
                gl.bindBuffer(gl.ARRAY_BUFFER, hudBubbleInstance.vbo);
                gl.bufferSubData(gl.ARRAY_BUFFER, 0, hudBubbleInstance.data);
                gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, 1);
                gl.disable(gl.SCISSOR_TEST);
            }
        }
        if (inputGlyphCount > 0) {
            gl.enable(gl.SCISSOR_TEST);
            gl.scissor(textAreaLeftPx - 2, Math.floor(canvas.height - hitRegions.capsuleBottomPx), textAreaWidthPx + 4, Math.ceil(capsuleRadiusPx * 2));
            const inputCol = isPlaceholder ? THEME.placeholderColor : THEME.darkTextColor;
            gl.useProgram(textPipeline);
            gl.uniform2f(textScreenPxLoc, canvas.width, canvas.height);
            gl.uniform1f(textScrollYLoc, 0.0);
            gl.uniform3f(lightTextColorLoc, THEME.meTextColor[0], THEME.meTextColor[1], THEME.meTextColor[2]);
            gl.uniform3f(darkTextColorLoc, inputCol[0], inputCol[1], inputCol[2]);
            gl.activeTexture(gl.TEXTURE0);
            gl.bindTexture(gl.TEXTURE_2D, glyphAtlas.texture);
            gl.bindVertexArray(inputGlyphInstances.vao);
            gl.bindBuffer(gl.ARRAY_BUFFER, inputGlyphInstances.vbo);
            gl.bufferSubData(gl.ARRAY_BUFFER, 0, inputGlyphInstances.data.subarray(0, inputGlyphCount * 12));
            gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, inputGlyphCount);
            gl.disable(gl.SCISSOR_TEST);
        }
        if (inputState.isFocused && inputState.text.length > 0) {
            if (inputState.selectionEnd > inputState.selectionStart) {
                const startX = textAreaLeftPx + glyphAtlas.measureString(inputState.text.slice(0, inputState.selectionStart)) - inputState.scrollX;
                const endX = textAreaLeftPx + glyphAtlas.measureString(inputState.text.slice(0, inputState.selectionEnd)) - inputState.scrollX;
                drawCaretHandle(Math.round(startX), hitRegions.caretY, dpr);
                drawCaretHandle(Math.round(endX), hitRegions.caretY, dpr);
            } else {
                drawCaretHandle(hitRegions.caretX, hitRegions.caretY, dpr);
            }
        }

        const cpuWorkMs = Math.max(0.1, performance.now() - cpuStartMs);
        const statusLabel = (isAnimatingScroll || chatScroll.isDragging)
            ? `${cachedBubbleCount} MSG • SCROLL (${cpuWorkMs.toFixed(2)} ms)`
            : `${cachedBubbleCount} MSG • IDLE 0% GPU`;
        updatePerfHudText(statusLabel);

        if (perfStats.hudGlyphs.length > 0) {
            const hudPadX = Math.round(11 * dpr);
            const hudPadY = Math.round(6 * dpr);
            const hudMargin = Math.round(12 * dpr);
            const hudW = perfStats.hudTextWidthPx + hudPadX * 2;
            const hudH = glyphAtlas.lineHeight + hudPadY * 2;

            hudBubbleInstance.data[0] = hudMargin;
            hudBubbleInstance.data[1] = hudMargin;
            hudBubbleInstance.data[2] = hudW;
            hudBubbleInstance.data[3] = hudH;
            hudBubbleInstance.data[4] = THEME.hudBadge[0];
            hudBubbleInstance.data[5] = THEME.hudBadge[1];
            hudBubbleInstance.data[6] = THEME.hudBadge[2];
            hudBubbleInstance.data[7] = hudH * 0.5;

            let hudGlyphCount = 0;
            let hudCursorX = hudMargin + hudPadX;
            const hudCursorY = hudMargin + hudPadY;

            for (let i = 0; i < perfStats.hudGlyphs.length && hudGlyphCount < MAX_HUD_GLYPHS; i++) {
                const g = perfStats.hudGlyphs[i];
                const idx = hudGlyphCount * 12;
                hudGlyphInstances.data[idx + 0]  = Math.round(hudCursorX);
                hudGlyphInstances.data[idx + 1]  = Math.round(hudCursorY);
                hudGlyphInstances.data[idx + 2]  = g.w;
                hudGlyphInstances.data[idx + 3]  = g.h;
                hudGlyphInstances.data[idx + 4]  = g.u0;
                hudGlyphInstances.data[idx + 5]  = g.v0;
                hudGlyphInstances.data[idx + 6]  = g.u1;
                hudGlyphInstances.data[idx + 7]  = g.v1;
                hudGlyphInstances.data[idx + 8]  = g.isColor;
                hudGlyphInstances.data[idx + 9]  = 1.0;
                hudGlyphInstances.data[idx + 10] = 0.0;
                hudGlyphInstances.data[idx + 11] = 0.0;
                hudCursorX += g.advance;
                hudGlyphCount++;
            }

            gl.useProgram(bubblePipeline);
            gl.uniform2f(bubbleScreenPxLoc, canvas.width, canvas.height);
            gl.uniform1f(bubbleScrollYLoc, 0.0);
            gl.bindVertexArray(hudBubbleInstance.vao);
            gl.bindBuffer(gl.ARRAY_BUFFER, hudBubbleInstance.vbo);
            gl.bufferSubData(gl.ARRAY_BUFFER, 0, hudBubbleInstance.data);
            gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, 1);

            gl.useProgram(textPipeline);
            gl.uniform2f(textScreenPxLoc, canvas.width, canvas.height);
            gl.uniform1f(textScrollYLoc, 0.0);
            gl.uniform3f(lightTextColorLoc, THEME.meTextColor[0], THEME.meTextColor[1], THEME.meTextColor[2]);
            gl.uniform3f(darkTextColorLoc, THEME.darkTextColor[0], THEME.darkTextColor[1], THEME.darkTextColor[2]);
            gl.activeTexture(gl.TEXTURE0);
            gl.bindTexture(gl.TEXTURE_2D, glyphAtlas.texture);
            gl.bindVertexArray(hudGlyphInstances.vao);
            gl.bindBuffer(gl.ARRAY_BUFFER, hudGlyphInstances.vbo);
            gl.bufferSubData(gl.ARRAY_BUFFER, 0, hudGlyphInstances.data.subarray(0, hudGlyphCount * 12));
            gl.drawArraysInstanced(gl.TRIANGLES, 0, 6, hudGlyphCount);
        }

        gl.disable(gl.BLEND);

        if (isAnimatingScroll || isAnimatingButtons) {
            requestRender();
        } else if (inputState.isFocused) {
            scheduleNextCaretBlink();
        }
    }


    resize();
    requestRender();
