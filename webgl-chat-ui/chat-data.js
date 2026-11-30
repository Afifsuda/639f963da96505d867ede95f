    // =========================================================================
    // 6. TELEMETRY HUD & 120 DUMMY MESSAGES
    // =========================================================================
    const perfStats = {
        hudText: '120 MSG • IDLE 0% GPU',
        hudGlyphs: [],
        hudTextWidthPx: 0
    };

    function updatePerfHudText(text) {
        if (!glyphAtlas || perfStats.hudText === text) return;
        perfStats.hudText = text;
        const glyphs = perfStats.hudGlyphs;
        glyphs.length = text.length;
        let width = 0;
        for (let i = 0; i < text.length; i++) {
            const g = glyphAtlas.getGlyph(text[i]);
            glyphs[i] = g;
            width += g.advance;
        }
        perfStats.hudTextWidthPx = Math.ceil(width);
    }

    const sampleDialogues = [
        { sender: 'other', text: 'Ini pesan riwayat lama di bagian paling atas buat tes scroll panjang 📜' },
        { sender: 'me', text: 'Oke sip, coba kita isi 120 bubble chat sekaligus pakai WebGL2 instanced rendering!' },
        { sender: 'other', text: 'Sekarang bubble otomatis menyesuaikan lebar teks pendek maupun panjang, termasuk kata tanpa spasi seperti aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa!' },
        { sender: 'me', text: 'Jadi tidak akan pernah meluber keluar layar meskipun diketik panjang banget!' },
        { sender: 'other', text: 'Scroll lambat juga pakai sub-pixel micro-smoothing agar bebas jitter digitizer layar sentuh ⚡' },
        { sender: 'me', text: 'Dan pas berhenti meluncur, render loop langsung tidur total (0% GPU/CPU) 🔋' },
        { sender: 'other', text: 'Arsitektur seperti ini identik 1:1 dengan wgpu::RenderPass dan winit::ControlFlow::Wait di Rust 🦀' },
        { sender: 'me', text: 'Tombol kiri (+) dan tombol kirim sekarang punya efek tekan pegas taktil yang responsif ✨' },
        { sender: 'other', text: 'Coba ketik teks panjang atau kata panjang tanpa spasi sekarang 🚀' },
        { sender: 'me', text: 'Gas! Bubble bakal otomatis wrap rapi sesuai batas layar 🔥' }
    ];

    const messages = [];
    for (let i = 1; i <= 120; i++) {
        const template = sampleDialogues[(i - 1) % sampleDialogues.length];
        messages.push({
            sender: template.sender,
            text: `#${i} — ${template.text}`
        });
    }

    function computeMaxTextWidthPx(chatAreaWidthPx, padX, dpr) {
        // Maksimal lebar bubble adalah 74% dari lebar kolom chat (atau 250dp di desktop)
        const maxBubblePx = Math.min(Math.floor(chatAreaWidthPx * 0.74), Math.round(250 * dpr));
        return Math.max(Math.round(80 * dpr), maxBubblePx - padX * 2);
    }

    function rebuildAllMessageLayouts(maxTextWidthPx, padX, padY, bubbleGapPx) {
        let totalH = 0;
        for (let i = 0; i < messages.length; i++) {
            const msg = messages[i];
            msg.cachedLayout = glyphAtlas.buildCachedLayout(msg.text, maxTextWidthPx, padX, padY);
            totalH += msg.cachedLayout.heightPx;
            if (i > 0) totalH += bubbleGapPx;
        }
        totalChatHeightPx = totalH;
        lastMaxTextWidthPx = maxTextWidthPx;
        chatBuffersDirty = true;
    }

    // =========================================================================
