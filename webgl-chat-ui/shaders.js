    // =========================================================================
    // 2. SHARED SHADER MODULES (Rust / wgpu Ready)
    // =========================================================================

    const COMMON_VS = `#version 300 es
        void main() {
            float x = float((gl_VertexID & 1) << 2) - 1.0;
            float y = float((gl_VertexID & 2) << 1) - 1.0;
            gl_Position = vec4(x, y, 0.0, 1.0);
        }
    `;

    const SDF_LIB_GLSL = `
        layout(std140) uniform UiUniforms {
            vec2 u_resolution;
            float u_capsule_radius;
            float u_capsule_y;
            float u_capsule_margin;
            float u_capsule_max_half_w;
            float u_btn_padding;
            float u_btn_hover;
            float u_btn_press;
            float u_left_btn_hover;
            float u_left_btn_press;
            float u_pad0;
        };

        struct LayoutMetrics {
            vec2 uv;
            float aspect;
            float halfWidth;
            vec2 capsulePos;
            float btnRadius;
        };

        LayoutMetrics computeLayout(vec2 fragCoord) {
            LayoutMetrics m;
            m.uv = (fragCoord - 0.5 * u_resolution) / u_resolution.y;
            m.aspect = u_resolution.x / u_resolution.y;
            m.halfWidth = max(min(m.aspect * 0.5 - u_capsule_margin - u_capsule_radius, u_capsule_max_half_w), 0.0);
            m.capsulePos = vec2(0.0, u_capsule_y);
            m.btnRadius = u_capsule_radius - u_btn_padding;
            return m;
        }

        float sdCapsule(vec2 p, vec2 a, vec2 b, float r) {
            vec2 pa = p - a, ba = b - a;
            float h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
            return length(pa - ba * h) - r;
        }

        float sdCircle(vec2 p, float r) {
            return length(p) - r;
        }

        float sdUpArrow(vec2 p, float size, float thickness) {
            float dShaft = sdCapsule(p, vec2(0.0, -size), vec2(0.0, size), thickness);
            vec2 q = vec2(abs(p.x), p.y);
            float headSize = size * 0.65;
            float dHead = sdCapsule(q, vec2(0.0, size), vec2(headSize, size - headSize), thickness);
            return min(dShaft, dHead);
        }

        float sdPlus(vec2 p, float size, float thickness) {
            float dH = sdCapsule(p, vec2(-size, 0.0), vec2(size, 0.0), thickness);
            float dV = sdCapsule(p, vec2(0.0, -size), vec2(0.0, size), thickness);
            return min(dH, dV);
        }
    `;

    // =========================================================================
    // 3. RENDER PASS SHADERS (Direct-to-Backbuffer + GPU Uniform Scroll)
    // =========================================================================

    const PASS_BUBBLE_VS = `#version 300 es
        layout(location = 0) in vec4 a_rect_px;
        layout(location = 1) in vec4 a_color;

        uniform vec2 u_screen_px;
        uniform float u_scroll_y_px;

        out vec2 v_local_px;
        out vec2 v_half_size_px;
        out vec3 v_color;
        out float v_radius_px;

        void main() {
            vec2 corner = vec2(
                float((gl_VertexID == 1 || gl_VertexID == 4 || gl_VertexID == 5) ? 1 : 0),
                float((gl_VertexID == 2 || gl_VertexID == 3 || gl_VertexID == 5) ? 1 : 0)
            );

            float pad = 2.0;
            vec2 sizeWithPad = a_rect_px.zw + pad * 2.0;
            vec2 basePos = vec2(a_rect_px.x, a_rect_px.y + u_scroll_y_px);
            vec2 posPx = (basePos - pad) + corner * sizeWithPad;

            vec2 ndc = (posPx / u_screen_px) * 2.0 - 1.0;
            ndc.y = -ndc.y;

            v_half_size_px = a_rect_px.zw * 0.5;
            v_local_px = (corner * sizeWithPad - pad) - v_half_size_px;
            v_color = a_color.rgb;
            v_radius_px = a_color.a;

            gl_Position = vec4(ndc, 0.0, 1.0);
        }
    `;

    const PASS_BUBBLE_FS = `#version 300 es
        precision highp float;
        in vec2 v_local_px;
        in vec2 v_half_size_px;
        in vec3 v_color;
        in float v_radius_px;
        out vec4 outColor;

        float sdRoundedBox(vec2 p, vec2 b, float r) {
            vec2 q = abs(p) - b + r;
            return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
        }

        void main() {
            float d = sdRoundedBox(v_local_px, v_half_size_px, v_radius_px);
            float aa = fwidth(d);
            float alpha = 1.0 - smoothstep(-aa, aa, d);
            if (alpha <= 0.001) discard;
            outColor = vec4(v_color, alpha);
        }
    `;

    const PASS_TEXT_VS = `#version 300 es
        layout(location = 0) in vec4 a_rect_px;
        layout(location = 1) in vec4 a_uv_rect;
        layout(location = 2) in vec4 a_flags;

        uniform vec2 u_screen_px;
        uniform float u_scroll_y_px;

        out vec2 v_tex_uv;
        out float v_is_color;
        out float v_use_dark_text;

        void main() {
            vec2 corner = vec2(
                float((gl_VertexID == 1 || gl_VertexID == 4 || gl_VertexID == 5) ? 1 : 0),
                float((gl_VertexID == 2 || gl_VertexID == 3 || gl_VertexID == 5) ? 1 : 0)
            );

            vec2 basePos = vec2(a_rect_px.x, a_rect_px.y + u_scroll_y_px);
            vec2 posPx = basePos + corner * a_rect_px.zw;
            vec2 ndc = (posPx / u_screen_px) * 2.0 - 1.0;
            ndc.y = -ndc.y;

            v_tex_uv = mix(a_uv_rect.xy, a_uv_rect.zw, corner);
            v_is_color = a_flags.x;
            v_use_dark_text = a_flags.y;
            gl_Position = vec4(ndc, 0.0, 1.0);
        }
    `;

    const PASS_TEXT_FS = `#version 300 es
        precision highp float;
        in vec2 v_tex_uv;
        in float v_is_color;
        in float v_use_dark_text;
        uniform sampler2D u_atlas;
        uniform vec3 u_light_text_color;
        uniform vec3 u_dark_text_color;
        out vec4 outColor;

        void main() {
            vec4 texel = texture(u_atlas, v_tex_uv);
            if (texel.a <= 0.004) discard;
            vec3 glyphTint = mix(u_light_text_color, u_dark_text_color, v_use_dark_text);
            vec3 rgb = mix(glyphTint, texel.rgb, v_is_color);
            outColor = vec4(rgb, texel.a);
        }
    `;

    const PASS_INPUT_BAR_FS = `#version 300 es
        precision highp float;
        ${SDF_LIB_GLSL}
        out vec4 outColor;

        void main() {
            LayoutMetrics m = computeLayout(gl_FragCoord.xy);
            vec2 pCapsule = m.uv - m.capsulePos;

            float dCapsule = sdCapsule(pCapsule, vec2(-m.halfWidth, 0.0), vec2(m.halfWidth, 0.0), u_capsule_radius);
            float aaCapsule = fwidth(dCapsule);
            float maskCapsule = 1.0 - smoothstep(-aaCapsule, aaCapsule, dCapsule);

            vec2 keyOffset = vec2(0.0, -0.007);
            float dKeyShadow = sdCapsule(pCapsule - keyOffset, vec2(-m.halfWidth, 0.0), vec2(m.halfWidth, 0.0), u_capsule_radius * 0.98);
            float keyAlpha = exp(-max(dKeyShadow, 0.0) * 58.0) * 0.17;

            float dAmbShadow = sdCapsule(pCapsule, vec2(-m.halfWidth, 0.0), vec2(m.halfWidth, 0.0), u_capsule_radius);
            float ambAlpha = exp(-max(dAmbShadow, 0.0) * 115.0) * 0.09;

            float shadowAlpha = clamp(keyAlpha + ambAlpha, 0.0, 0.28);
            float outAlpha = maskCapsule + shadowAlpha * (1.0 - maskCapsule);
            if (outAlpha <= 0.002) discard;

            vec3 shadowColor = vec3(0.059, 0.090, 0.165);
            float borderThickness = aaCapsule * 1.15;
            float maskBorder = smoothstep(-borderThickness - aaCapsule, -borderThickness + aaCapsule, dCapsule);

            vec2 pBtn = pCapsule - vec2(m.halfWidth, 0.0);
            float btnScale = 1.0 - u_btn_press * 0.11;
            float btnRadiusScaled = m.btnRadius * btnScale;
            float dBtn = sdCircle(pBtn, btnRadiusScaled);
            float aaBtn = fwidth(dBtn);
            float maskBtn = 1.0 - smoothstep(-aaBtn, aaBtn, dBtn);

            float pressFlatten = 1.0 - u_btn_press * 0.65;
            float hoverBoost = mix(1.0, 1.25, u_btn_hover) * pressFlatten;
            vec2 btnShadowOffset = vec2(0.0, -0.0024 * hoverBoost);
            float dBtnKeyShadow = sdCircle(pBtn - btnShadowOffset, btnRadiusScaled * 0.96);
            float btnKeyAlpha = exp(-max(dBtnKeyShadow, 0.0) * 260.0) * (0.24 * hoverBoost);
            float btnAmbAlpha = exp(-max(dBtn, 0.0) * 420.0) * (0.10 * pressFlatten);
            float btnShadowAlpha = clamp(btnKeyAlpha + btnAmbAlpha, 0.0, 0.34);

            float iconSize = m.btnRadius * 0.34;
            float iconThickness = m.btnRadius * 0.046;
            float dArrow = sdUpArrow(pBtn, iconSize * btnScale, iconThickness * mix(1.0, 0.94, u_btn_press));
            float aaArrow = fwidth(dArrow);
            float maskArrow = 1.0 - smoothstep(-aaArrow, aaArrow, dArrow);

            vec2 pPlus = pCapsule - vec2(-m.halfWidth, 0.0);
            float leftActive = clamp(u_left_btn_hover * 0.45 + u_left_btn_press, 0.0, 1.0);
            float leftCircleRadius = m.btnRadius * mix(0.84, 0.94, leftActive) * (1.0 - u_left_btn_press * 0.06);
            float dLeftCircle = sdCircle(pPlus, leftCircleRadius);
            float aaLeftCircle = fwidth(dLeftCircle);
            float maskLeftCircle = (1.0 - smoothstep(-aaLeftCircle, aaLeftCircle, dLeftCircle)) * leftActive;

            float dLeftRim = abs(dLeftCircle + aaLeftCircle * 0.5) - aaLeftCircle * 0.65;
            float maskLeftRim = (1.0 - smoothstep(-aaLeftCircle, aaLeftCircle, dLeftRim)) * u_left_btn_press * 0.45;

            float plusScale = 1.0 - u_left_btn_press * 0.14;
            float dPlus = sdPlus(pPlus, iconSize * plusScale, iconThickness * mix(1.0, 0.95, u_left_btn_press));
            float aaPlus = fwidth(dPlus);
            float maskPlus = 1.0 - smoothstep(-aaPlus, aaPlus, dPlus);

            vec3 capsuleFill = vec3(1.0, 1.0, 1.0);
            vec3 borderColor = vec3(0.886, 0.910, 0.941);

            vec3 btnBaseColor = vec3(0.145, 0.388, 0.922);
            vec3 btnHoverColor = vec3(0.114, 0.306, 0.847);
            vec3 btnPressColor = vec3(0.086, 0.243, 0.725);
            vec3 btnColor = mix(btnBaseColor, btnHoverColor, u_btn_hover);
            btnColor = mix(btnColor, btnPressColor, u_btn_press);

            vec3 btnShadowTint = vec3(0.075, 0.165, 0.420);
            vec3 rightIconColor = vec3(1.0, 1.0, 1.0);

            vec3 leftBgHover = vec3(0.945, 0.961, 0.976);
            vec3 leftBgPress = vec3(0.886, 0.914, 0.945);
            vec3 leftBgColor = mix(leftBgHover, leftBgPress, u_left_btn_press);
            vec3 leftRimColor = vec3(0.796, 0.835, 0.882);

            vec3 leftIconBase = vec3(0.278, 0.333, 0.412);
            vec3 leftIconActive = vec3(0.059, 0.090, 0.165);
            vec3 leftIconColor = mix(leftIconBase, leftIconActive, leftActive);

            vec3 fgCol = mix(capsuleFill, borderColor, maskBorder);
            fgCol = mix(fgCol, leftBgColor, maskLeftCircle);
            fgCol = mix(fgCol, leftRimColor, maskLeftRim);
            fgCol = mix(fgCol, leftIconColor, maskPlus);
            fgCol = mix(fgCol, btnShadowTint, btnShadowAlpha * (1.0 - maskBtn));
            fgCol = mix(fgCol, btnColor, maskBtn);
            fgCol = mix(fgCol, rightIconColor, maskArrow);

            vec3 outRgb = (fgCol * maskCapsule + shadowColor * shadowAlpha * (1.0 - maskCapsule)) / outAlpha;
            outColor = vec4(outRgb, outAlpha);
        }
    `;

