"use strict";
// 効果音。音声ファイルを使わず、その場で波形を合成する。
const ArenaSound = (() => {
	const MUTE_KEY = "vector-arena-muted";
	let ctx = null;
	let master = null;
	let noise = null;
	let muted = false;
	try {
		muted = localStorage.getItem(MUTE_KEY) === "1";
	} catch { /* 保存が禁止された環境でも遊べるようにする */ }

	// ブラウザは、画面に触れるまで音を鳴らせない
	function unlock() {
		if (!ctx) {
			const Ctx = window.AudioContext || window.webkitAudioContext;
			if (!Ctx) return;
			ctx = new Ctx();
			master = ctx.createDynamicsCompressor();
			master.connect(ctx.destination);
			noise = ctx.createBuffer(1, ctx.sampleRate / 2, ctx.sampleRate);
			const data = noise.getChannelData(0);
			for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
		}
		if (ctx.state !== "running") ctx.resume().catch(() => {});
	}
	for (const type of ["pointerup", "touchend", "mousedown", "keydown"]) {
		window.addEventListener(type, unlock, { capture: true, passive: true });
	}

	function envelope(volume, at, length) {
		const g = ctx.createGain();
		g.gain.setValueAtTime(volume, at);
		g.gain.exponentialRampToValueAtTime(0.0001, at + length);
		g.connect(master);
		return g;
	}
	function tone(type, from, to, length, volume, delay = 0) {
		const at = ctx.currentTime + delay;
		const o = ctx.createOscillator();
		o.type = type;
		o.frequency.setValueAtTime(from, at);
		o.frequency.exponentialRampToValueAtTime(to, at + length);
		o.connect(envelope(volume, at, length));
		o.start(at);
		o.stop(at + length);
	}
	function hiss(cutoff, length, volume) {
		const at = ctx.currentTime;
		const s = ctx.createBufferSource();
		s.buffer = noise;
		const f = ctx.createBiquadFilter();
		f.type = "lowpass";
		f.frequency.value = cutoff;
		s.connect(f);
		f.connect(envelope(volume, at, length));
		s.start(at);
		s.stop(at + length);
	}
	const melody = (notes, step, type, volume) =>
		notes.forEach((f, i) => tone(type, f, f, step * 1.8, volume, i * step));

	// 並びは crates/client/src/platform.rs の Sound と同じ
	const sounds = [
		/* Click     */ () => tone("square", 660, 880, 0.05, 0.05),
		/* Shot      */ () => { tone("square", 720, 180, 0.09, 0.07); hiss(3500, 0.05, 0.08); },
		/* EnemyShot */ () => tone("square", 420, 120, 0.09, 0.05),
		/* Hit       */ () => { tone("triangle", 900, 300, 0.09, 0.22); hiss(2500, 0.06, 0.12); },
		/* Hurt      */ () => { tone("sawtooth", 220, 60, 0.18, 0.18); hiss(900, 0.14, 0.25); },
		/* Blocked   */ () => tone("triangle", 1500, 1100, 0.08, 0.14),
		/* Guard     */ () => tone("sine", 380, 900, 0.16, 0.16),
		/* Bounce    */ () => tone("sine", 1200, 900, 0.03, 0.04),
		/* Reload    */ () => { tone("square", 500, 500, 0.03, 0.05); tone("square", 750, 750, 0.04, 0.05, 0.06); },
		/* Teleport  */ () => tone("sine", 200, 1800, 0.22, 0.14),
		/* TheWorld  */ () => { tone("sawtooth", 900, 50, 0.6, 0.16); hiss(600, 0.45, 0.2); },
		/* Knockout  */ () => { tone("sawtooth", 300, 30, 0.7, 0.22); hiss(1400, 0.5, 0.4); },
		/* Tick      */ () => tone("square", 440, 440, 0.09, 0.07),
		/* Go        */ () => tone("square", 880, 880, 0.3, 0.09),
		/* Pick      */ () => melody([523, 659, 784], 0.07, "triangle", 0.16),
		/* Win       */ () => melody([523, 659, 784, 1047, 784, 1047], 0.12, "triangle", 0.2),
		/* Lose      */ () => melody([392, 330, 262, 196], 0.18, "triangle", 0.18),
		/* Explosion */ () => { tone("sawtooth", 160, 40, 0.25, 0.14); hiss(1100, 0.28, 0.3); },
		/* Freeze    */ () => melody([1976, 1568, 2349], 0.05, "sine", 0.12),
		/* LastStand */ () => { melody([262, 392, 523], 0.06, "square", 0.08); hiss(700, 0.3, 0.2); },
		/* Graze     */ () => tone("sine", 1600, 2200, 0.05, 0.07),
	];
	const last = new Float64Array(sounds.length);

	return {
		play(id) {
			if (muted || !ctx || ctx.state !== "running" || !sounds[id]) return;
			// 弾幕で同じ音が重なり、割れるのを防ぐ
			if (ctx.currentTime - last[id] < 0.035) return;
			last[id] = ctx.currentTime;
			sounds[id]();
		},
		isMuted: () => muted,
		setMuted(on) {
			muted = on;
			try {
				localStorage.setItem(MUTE_KEY, on ? "1" : "0");
			} catch { /* 保存できなくても、この場では切り替わる */ }
		},
	};
})();
