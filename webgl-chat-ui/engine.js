    // =========================================================================
    // 4. ENGINE SETUP
    // =========================================================================

    function createPipeline(gl, vsSrc, fsSrc, uboBlockIndex = 0) {
        const compile = (type, src) => {
            const s = gl.createShader(type);
            gl.shaderSource(s, src);
            gl.compileShader(s);
            if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
                console.error(gl.getShaderInfoLog(s));
                throw new Error('Shader compilation failed');
            }
            return s;
        };

        const prog = gl.createProgram();
        gl.attachShader(prog, compile(gl.VERTEX_SHADER, vsSrc));
        gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, fsSrc));
        gl.linkProgram(prog);

        const blockIdx = gl.getUniformBlockIndex(prog, 'UiUniforms');
        if (blockIdx !== gl.INVALID_INDEX) {
            gl.uniformBlockBinding(prog, blockIdx, uboBlockIndex);
        }

        return prog;
    }

    function createInstancedQuadBuffer(gl, maxInstances, floatsPerInstance) {
        const data = new Float32Array(maxInstances * floatsPerInstance);
        const vao = gl.createVertexArray();
        const vbo = gl.createBuffer();
        const strideBytes = floatsPerInstance * 4;

        gl.bindVertexArray(vao);
        gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
        gl.bufferData(gl.ARRAY_BUFFER, data.byteLength, gl.DYNAMIC_DRAW);

        const numAttribs = floatsPerInstance / 4;
        for (let i = 0; i < numAttribs; i++) {
            gl.enableVertexAttribArray(i);
            gl.vertexAttribPointer(i, 4, gl.FLOAT, false, strideBytes, i * 16);
            gl.vertexAttribDivisor(i, 1);
        }

        gl.bindVertexArray(null);
        return { data, vao, vbo };
    }

    const emptyVao = gl.createVertexArray();

    const MAX_BUBBLES = 1024;
    const MAX_GLYPHS = 32768;
    const MAX_INPUT_GLYPHS = 512;
    const MAX_HUD_GLYPHS = 64;

    const bubbleInstances = createInstancedQuadBuffer(gl, MAX_BUBBLES, 8);
    const glyphInstances = createInstancedQuadBuffer(gl, MAX_GLYPHS, 12);
    const inputGlyphInstances = createInstancedQuadBuffer(gl, MAX_INPUT_GLYPHS, 12);
    const hudBubbleInstance = createInstancedQuadBuffer(gl, 1, 8);
    const hudGlyphInstances = createInstancedQuadBuffer(gl, MAX_HUD_GLYPHS, 12);

    const uniformData = new Float32Array(12);
    const ubo = gl.createBuffer();
    gl.bindBuffer(gl.UNIFORM_BUFFER, ubo);
    gl.bufferData(gl.UNIFORM_BUFFER, uniformData.byteLength, gl.DYNAMIC_DRAW);
    gl.bindBufferBase(gl.UNIFORM_BUFFER, 0, ubo);

    const bubblePipeline = createPipeline(gl, PASS_BUBBLE_VS, PASS_BUBBLE_FS);
    const textPipeline = createPipeline(gl, PASS_TEXT_VS, PASS_TEXT_FS);
    const inputBarPipeline = createPipeline(gl, COMMON_VS, PASS_INPUT_BAR_FS, 0);

    gl.useProgram(bubblePipeline);
    const bubbleScreenPxLoc = gl.getUniformLocation(bubblePipeline, 'u_screen_px');
    const bubbleScrollYLoc = gl.getUniformLocation(bubblePipeline, 'u_scroll_y_px');

    gl.useProgram(textPipeline);
    const textScreenPxLoc = gl.getUniformLocation(textPipeline, 'u_screen_px');
    const textScrollYLoc = gl.getUniformLocation(textPipeline, 'u_scroll_y_px');
    const lightTextColorLoc = gl.getUniformLocation(textPipeline, 'u_light_text_color');
    const darkTextColorLoc = gl.getUniformLocation(textPipeline, 'u_dark_text_color');
    gl.uniform1i(gl.getUniformLocation(textPipeline, 'u_atlas'), 0);

    let glyphAtlas = null;
    let currentDpr = 0;

    let chatBuffersDirty = true;
    let lastMaxTextWidthPx = 0;
    let totalChatHeightPx = 0;
    let cachedBubbleCount = 0;
    let cachedGlyphCount = 0;

    // =========================================================================
    // 5. TRUE ON-DEMAND RENDER SCHEDULER
    // =========================================================================
    let rafPending = false;
    let caretTimerId = null;

    function requestRender() {
        if (!rafPending) {
            rafPending = true;
            requestAnimationFrame(render);
        }
    }

    function scheduleNextCaretBlink() {
        if (caretTimerId !== null) {
            clearTimeout(caretTimerId);
            caretTimerId = null;
        }
        if (!inputState.isFocused) return;
        const elapsed = performance.now() - inputState.lastBlinkReset;
        const msUntilToggle = 530 - (elapsed % 530);
        caretTimerId = setTimeout(() => {
            caretTimerId = null;
            requestRender();
        }, msUntilToggle + 2);
    }

