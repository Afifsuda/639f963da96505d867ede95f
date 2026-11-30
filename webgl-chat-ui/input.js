    // 8. NATIVE GPU TEXT INPUT, TACTILE BUTTONS & MOBILE IME BRIDGE
    // =========================================================================
    const inputState = {
        text: '',
        cachedGraphemes: [],
        placeholder: 'Ketik pesan...',
        cachedPlaceholderGraphemes: [],
        cursorIndex: 0,
        selectionStart: 0,
        selectionEnd: 0,
        selectionAnchor: 0,
        dragMode: null,
        dragPointerId: null,
        isFocused: false,
        scrollX: 0,
        lastBlinkReset: performance.now(),
        isBtnHovered: false,
        isBtnPressed: false,
        btnPressAnim: 0,
        isLeftBtnHovered: false,
        isLeftBtnPressed: false,
        leftBtnPressAnim: 0,
        activeButtonPointerId: null
    };

    function updateInputTextCache(newText) {
        inputState.text = newText;
        inputState.cachedGraphemes = splitGraphemes(newText);
    }

    const hitRegions = {
        capsuleLeftPx: 0,
        capsuleRightPx: 0,
        capsuleTopPx: 0,
        capsuleBottomPx: 0,
        textStartPx: 0,
        textEndPx: 0,
        btnCenterX: 0,
        btnCenterY: 0,
        btnRadiusPx: 0,
        leftBtnCenterX: 0,
        leftBtnCenterY: 0,
        caretX: 0,
        selectionStartX: 0,
        selectionEndX: 0,
        caretY: 0,
        handleRadius: 0,
        leftBtnRadiusPx: 0
    };

    function cursorIndexAtX(px) {
        if (!glyphAtlas || inputState.text.length === 0) return 0;
        const localX = px - hitRegions.textStartPx + inputState.scrollX;
        let x = 0;
        let offset = 0;
        for (const grapheme of inputState.cachedGraphemes) {
            const advance = glyphAtlas.getGlyph(grapheme).advance;
            if (localX < x + advance * 0.5) return offset;
            x += advance;
            offset += grapheme.length;
        }
        return inputState.text.length;
    }

    function resetCaretBlink() {
        inputState.lastBlinkReset = performance.now();
        scheduleNextCaretBlink();
    }

    function syncProxyFromState() {
        imeProxy.value = inputState.text;
        try {
            imeProxy.setSelectionRange(inputState.selectionStart, inputState.selectionEnd);
        } catch (_) {}
    }

    function focusNativeIme() {
        inputState.isFocused = true;
        resetCaretBlink();
        syncProxyFromState();
        imeProxy.focus({ preventScroll: true });
        requestRender();
    }

    function blurNativeIme() {
        inputState.isFocused = false;
        if (caretTimerId !== null) {
            clearTimeout(caretTimerId);
            caretTimerId = null;
        }
        imeProxy.blur();
        requestRender();
    }

    function submitMessage() {
        const trimmed = inputState.text.trim();
        if (!trimmed) return;

        const dpr = currentDpr || 1;
        const padX = Math.round(14 * dpr);
        const padY = Math.round(11 * dpr);
        const bubbleGapPx = Math.round(12 * dpr);
        const chatAreaWidthPx = Math.max(120, hitRegions.capsuleRightPx - hitRegions.capsuleLeftPx);
        const maxTextWidthPx = lastMaxTextWidthPx > 0
            ? lastMaxTextWidthPx
            : computeMaxTextWidthPx(chatAreaWidthPx, padX, dpr);

        const newMsg = { sender: 'me', text: trimmed };
        newMsg.cachedLayout = glyphAtlas.buildCachedLayout(trimmed, maxTextWidthPx, padX, padY);
        if (messages.length > 0) totalChatHeightPx += bubbleGapPx;
        totalChatHeightPx += newMsg.cachedLayout.heightPx;
        messages.push(newMsg);

        chatBuffersDirty = true;

        updateInputTextCache('');
        inputState.cursorIndex = 0;
        inputState.selectionStart = 0;
        inputState.selectionEnd = 0;
        inputState.scrollX = 0;

        chatScroll.targetOffsetPx = 0;
        chatScroll.offsetPx = 0;
        chatScroll.velocityPxPerMs = 0;

        syncProxyFromState();
        resetCaretBlink();
        requestRender();
    }

    imeProxy.addEventListener('input', () => {
        updateInputTextCache(imeProxy.value);
        inputState.cursorIndex = imeProxy.selectionStart ?? inputState.text.length;
        inputState.selectionStart = imeProxy.selectionStart ?? inputState.cursorIndex;
        inputState.selectionEnd = imeProxy.selectionEnd ?? inputState.cursorIndex;
        resetCaretBlink();
        requestRender();
    });

    imeProxy.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') {
            e.preventDefault();
            submitMessage();
        } else if (e.key === 'Escape') {
            blurNativeIme();
        } else {
            requestAnimationFrame(() => {
                updateInputTextCache(imeProxy.value);
                inputState.cursorIndex = imeProxy.selectionStart ?? inputState.text.length;
        inputState.selectionStart = imeProxy.selectionStart ?? inputState.cursorIndex;
        inputState.selectionEnd = imeProxy.selectionEnd ?? inputState.cursorIndex;
                resetCaretBlink();
                requestRender();
            });
        }
    });

    imeProxy.addEventListener('blur', () => {
        inputState.isFocused = false;
        if (caretTimerId !== null) {
            clearTimeout(caretTimerId);
            caretTimerId = null;
        }
        requestRender();
    });

    canvas.addEventListener('wheel', (e) => {
        e.preventDefault();
        chatScroll.velocityPxPerMs = 0;
        chatScroll.targetOffsetPx -= e.deltaY * currentDpr * 1.15;
        chatScroll.targetOffsetPx = Math.max(0, Math.min(chatScroll.maxScrollPx, chatScroll.targetOffsetPx));
        requestRender();
    }, { passive: false });

    function isPointInCircle(px, py, cx, cy, r) {
        const dx = px - cx;
        const dy = py - cy;
        return (dx * dx + dy * dy) <= (r * r);
    }

    canvas.addEventListener('pointerdown', (e) => {
        e.preventDefault();
        const px = e.clientX * currentDpr;
        const py = e.clientY * currentDpr;
        const now = performance.now();

        const inCapsule = (
            px >= hitRegions.capsuleLeftPx &&
            px <= hitRegions.capsuleRightPx &&
            py >= hitRegions.capsuleTopPx &&
            py <= hitRegions.capsuleBottomPx
        );

        if (!inCapsule) {
            chatScroll.isDragging = true;
            chatScroll.hasMoved = false;
            chatScroll.startY = py;
            chatScroll.lastY = py;
            chatScroll.targetOffsetPx = chatScroll.offsetPx;
            chatScroll.velocityPxPerMs = 0;
            chatScroll.activePointerId = e.pointerId;
            chatScroll.samples.length = 0;
            pushTouchSample(py, now);
            try { canvas.setPointerCapture(e.pointerId); } catch (_) {}
            requestRender();
            return;
        }

        if (isPointInCircle(px, py, hitRegions.leftBtnCenterX, hitRegions.leftBtnCenterY, hitRegions.leftBtnRadiusPx * 1.25)) {
            blurNativeIme();
            inputState.isLeftBtnPressed = true;
            inputState.activeButtonPointerId = e.pointerId;
            try { canvas.setPointerCapture(e.pointerId); } catch (_) {}
            requestRender();
            return;
        }

        if (isPointInCircle(px, py, hitRegions.btnCenterX, hitRegions.btnCenterY, hitRegions.btnRadiusPx * 1.25)) {
            blurNativeIme();
            inputState.isBtnPressed = true;
            inputState.activeButtonPointerId = e.pointerId;
            try { canvas.setPointerCapture(e.pointerId); } catch (_) {}
            requestRender();
            return;
        }

        if (inputState.selectionEnd > inputState.selectionStart && isPointInCircle(px, py, hitRegions.selectionStartX, hitRegions.caretY, hitRegions.handleRadius * 1.8)) {
            inputState.dragMode = "selection-start";
            inputState.selectionAnchor = inputState.selectionEnd;
            inputState.dragPointerId = e.pointerId;
            try { canvas.setPointerCapture(e.pointerId); } catch (_) {}
            focusNativeIme();
            return;
        }
        if (inputState.selectionEnd > inputState.selectionStart && isPointInCircle(px, py, hitRegions.selectionEndX, hitRegions.caretY, hitRegions.handleRadius * 1.8)) {
            inputState.dragMode = "selection-end";
            inputState.selectionAnchor = inputState.selectionStart;
            inputState.dragPointerId = e.pointerId;
            try { canvas.setPointerCapture(e.pointerId); } catch (_) {}
            focusNativeIme();
            return;
        }
        if (isPointInCircle(px, py, hitRegions.caretX, hitRegions.caretY, hitRegions.handleRadius * 1.8)) {
            inputState.dragMode = "cursor";
            inputState.dragPointerId = e.pointerId;
            try { canvas.setPointerCapture(e.pointerId); } catch (_) {}
            focusNativeIme();
            return;
        }
        const index = cursorIndexAtX(px);
        inputState.cursorIndex = index;
        inputState.selectionStart = index;
        inputState.selectionEnd = index;
        inputState.selectionAnchor = index;
        inputState.dragMode = "select";
        inputState.dragPointerId = e.pointerId;
        try { canvas.setPointerCapture(e.pointerId); } catch (_) {}
        focusNativeIme();
    }, { passive: false });

    canvas.addEventListener('pointermove', (e) => {
        const px = e.clientX * currentDpr;
        const py = e.clientY * currentDpr;

        if (inputState.dragPointerId === e.pointerId && inputState.dragMode) {
            const index = cursorIndexAtX(px);
            inputState.cursorIndex = index;
            if (inputState.dragMode === "select") {
                inputState.selectionStart = Math.min(inputState.selectionAnchor, index);
                inputState.selectionEnd = Math.max(inputState.selectionAnchor, index);
            } else if (inputState.dragMode === "selection-start") {
                inputState.selectionStart = Math.min(index, inputState.selectionAnchor);
                inputState.selectionEnd = Math.max(index, inputState.selectionAnchor);
            } else if (inputState.dragMode === "selection-end") {
                inputState.selectionStart = Math.min(inputState.selectionAnchor, index);
                inputState.selectionEnd = Math.max(inputState.selectionAnchor, index);
            } else {
                inputState.selectionStart = index;
                inputState.selectionEnd = index;
            }
            syncProxyFromState();
            resetCaretBlink();
            requestRender();
            return;
        }

        if (chatScroll.isDragging && e.pointerId === chatScroll.activePointerId) {
            const coalesced = typeof e.getCoalescedEvents === 'function' ? e.getCoalescedEvents() : null;
            if (coalesced && coalesced.length > 0) {
                for (let i = 0; i < coalesced.length; i++) {
                    const ce = coalesced[i];
                    pushTouchSample(ce.clientY * currentDpr, ce.timeStamp || performance.now());
                }
            } else {
                pushTouchSample(py, e.timeStamp || performance.now());
            }

            const rawDy = py - chatScroll.lastY;
            if (!chatScroll.hasMoved && Math.abs(py - chatScroll.startY) > 3 * currentDpr) {
                chatScroll.hasMoved = true;
            }

            if (chatScroll.hasMoved) {
                const effectiveDy = applyRubberBandResistance(chatScroll.targetOffsetPx, rawDy, chatScroll.maxScrollPx);
                chatScroll.targetOffsetPx += effectiveDy;
            }

            chatScroll.lastY = py;
            requestRender();
            return;
        }

        const overRightBtn = isPointInCircle(px, py, hitRegions.btnCenterX, hitRegions.btnCenterY, hitRegions.btnRadiusPx * 1.15);
        const overLeftBtn  = isPointInCircle(px, py, hitRegions.leftBtnCenterX, hitRegions.leftBtnCenterY, hitRegions.leftBtnRadiusPx * 1.15);

        let needsRender = false;
        if (inputState.isBtnHovered !== overRightBtn) {
            inputState.isBtnHovered = overRightBtn;
            needsRender = true;
        }
        if (inputState.isLeftBtnHovered !== overLeftBtn) {
            inputState.isLeftBtnHovered = overLeftBtn;
            needsRender = true;
        }

        if (inputState.activeButtonPointerId === e.pointerId) {
            if (inputState.isLeftBtnPressed !== overLeftBtn) {
                inputState.isLeftBtnPressed = overLeftBtn;
                needsRender = true;
            }
            if (inputState.isBtnPressed !== overRightBtn) {
                inputState.isBtnPressed = overRightBtn;
                needsRender = true;
            }
        }

        if (needsRender) requestRender();

        const overCapsule = (
            px >= hitRegions.capsuleLeftPx &&
            px <= hitRegions.capsuleRightPx &&
            py >= hitRegions.capsuleTopPx &&
            py <= hitRegions.capsuleBottomPx
        );

        canvas.style.cursor = (overRightBtn || overLeftBtn) ? 'pointer' : (overCapsule ? 'text' : 'default');
    });

    function handlePointerEnd(e) {
        if (inputState.dragPointerId === e.pointerId) {
            inputState.dragPointerId = null;
            inputState.dragMode = null;
            try { canvas.releasePointerCapture(e.pointerId); } catch (_) {}
            requestRender();
        }

        if (chatScroll.isDragging && e.pointerId === chatScroll.activePointerId) {
            const now = e.timeStamp || performance.now();
            if (!chatScroll.hasMoved) {
                chatScroll.velocityPxPerMs = 0;
                blurNativeIme();
            } else {
                chatScroll.offsetPx = chatScroll.targetOffsetPx;
                chatScroll.velocityPxPerMs = computeReleaseVelocityPxPerMs(now);
            }
            chatScroll.isDragging = false;
            chatScroll.activePointerId = null;
            chatScroll.lastFrameTime = performance.now();
            try { canvas.releasePointerCapture(e.pointerId); } catch (_) {}
            requestRender();
        }

        if (inputState.activeButtonPointerId === e.pointerId) {
            const wasRightPressed = inputState.isBtnPressed;
            inputState.isBtnPressed = false;
            inputState.isLeftBtnPressed = false;
            inputState.activeButtonPointerId = null;
            try { canvas.releasePointerCapture(e.pointerId); } catch (_) {}

            if (wasRightPressed) {
                submitMessage();
            }
            requestRender();
        }
    }

    canvas.addEventListener('pointerup', handlePointerEnd);
    canvas.addEventListener('pointercancel', handlePointerEnd);

    const THEME = {
        bgClear:          [0.957, 0.965, 0.976],
        meBubble:         [0.145, 0.388, 0.922],
        otherBubble:      [1.000, 1.000, 1.000],
        hudBadge:         [1.000, 1.000, 1.000],
        meTextColor:      [0.984, 0.988, 0.996],
        darkTextColor:    [0.118, 0.161, 0.231],
        placeholderColor: [0.392, 0.455, 0.545]
    };

    function getViewportDimensions() {
        if (window.visualViewport) {
            return {
                width: window.visualViewport.width,
                height: window.visualViewport.height
            };
        }
        return {
            width: window.innerWidth,
            height: window.innerHeight
        };
    }

    function resize() {
        const dpr = window.devicePixelRatio || 1;
        const vp = getViewportDimensions();
        const w = Math.floor(vp.width * dpr);
        const h = Math.floor(vp.height * dpr);

        if (canvas.width !== w || canvas.height !== h || currentDpr !== dpr) {
            canvas.width = w;
            canvas.height = h;
            canvas.style.width = `${vp.width}px`;
            canvas.style.height = `${vp.height}px`;
            currentDpr = dpr;

            if (!glyphAtlas || glyphAtlas.fontSize !== Math.round(15 * dpr)) {
                glyphAtlas = new GlyphAtlas(gl, Math.round(15 * dpr));
                inputState.cachedPlaceholderGraphemes = splitGraphemes(inputState.placeholder);
                perfStats.hudText = '';
                updatePerfHudText('120 MSG • IDLE 0% GPU');
                lastMaxTextWidthPx = 0;
            }
            chatBuffersDirty = true;
            requestRender();
        }
    }

    window.addEventListener('resize', resize);
    if (window.visualViewport) {
        window.visualViewport.addEventListener('resize', resize);
        window.visualViewport.addEventListener('scroll', resize);
    }

