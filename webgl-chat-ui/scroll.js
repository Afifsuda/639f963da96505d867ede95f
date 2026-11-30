    // 7. SUB-PIXEL MICRO-SMOOTH & FLING SCROLL ENGINE
    // =========================================================================
    const chatScroll = {
        targetOffsetPx: 0,
        offsetPx: 0,
        maxScrollPx: 0,
        velocityPxPerMs: 0,
        isDragging: false,
        hasMoved: false,
        startY: 0,
        lastY: 0,
        lastFrameTime: 0,
        activePointerId: null,
        samples: []
    };

    function pushTouchSample(y, time) {
        const samples = chatScroll.samples;
        samples.push({ y, time });
        const cutoff = time - 110;
        while (samples.length > 2 && samples[0].time < cutoff) {
            samples.shift();
        }
    }

    function computeReleaseVelocityPxPerMs(releaseTime) {
        const samples = chatScroll.samples;
        if (samples.length < 2) return 0;

        const newest = samples[samples.length - 1];
        if (releaseTime - newest.time > 90) return 0;

        let oldest = samples[0];
        for (let i = samples.length - 2; i >= 0; i--) {
            if (newest.time - samples[i].time >= 25) {
                oldest = samples[i];
                break;
            }
        }

        const dt = newest.time - oldest.time;
        if (dt <= 4) return 0;

        const rawVel = (newest.y - oldest.y) / dt;
        const speed = Math.abs(rawVel);
        const dpr = currentDpr || 1;

        const normalizedSpeed = speed / dpr;
        let multiplier = 1.15;
        if (normalizedSpeed > 0.6) {
            multiplier = Math.min(2.65, 1.15 + (normalizedSpeed - 0.6) * 0.55);
        }

        return rawVel * multiplier;
    }

    function applyRubberBandResistance(currentOffset, dy, maxScroll) {
        if (currentOffset < 0 && dy < 0) {
            return dy * 0.32;
        }
        if (currentOffset > maxScroll && dy > 0) {
            return dy * 0.32;
        }
        return dy;
    }

    // =========================================================================
