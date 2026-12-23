"use strict";
// Rust側(crates/client/src/platform.rs)から呼ばれる関数を登録し、ゲームを起動する。
(() => {
	const canvas = document.getElementById("glcanvas");
	const linkBox = document.getElementById("link-box");

	function invitedRoom() {
		const code = new URLSearchParams(location.search).get("room");
		if (!/^\d{6}$/.test(code || "")) return -1;
		// 再読み込みや、対戦後にタイトルへ戻ったときに、同じ部屋へ入り直さないようにする
		history.replaceState(null, "", location.pathname);
		return Number(code);
	}

	function showLink(url) {
		document.getElementById("link-text").value = url;
		linkBox.hidden = false;
	}
	document.getElementById("link-close").addEventListener("click", () => {
		linkBox.hidden = true;
		canvas.focus();
	});

	/** 共有画面を出せなければコピーする。戻り値は「コピーした」かどうか */
	function share(code) {
		const url = `${location.origin}${location.pathname}?room=${String(code).padStart(6, "0")}`;
		const coarse = matchMedia("(pointer: coarse)").matches;
		if (coarse && navigator.share) {
			navigator.share({ title: "VECTOR ARENA", text: "VECTOR ARENAで対戦しよう!", url })
				.catch((e) => { if (e.name !== "AbortError") showLink(url); });
			return 0;
		}
		if (navigator.clipboard) {
			navigator.clipboard.writeText(url).catch(() => showLink(url));
			return 1;
		}
		showLink(url);
		return 0;
	}

	function toggleFullscreen() {
		const root = document.documentElement;
		if (document.fullscreenElement) {
			document.exitFullscreen();
			return 1;
		}
		if (!root.requestFullscreen) return 0;
		root.requestFullscreen()
			.then(() => screen.orientation && screen.orientation.lock && screen.orientation.lock("landscape"))
			.catch(() => {});
		return 1;
	}

	const bytesAt = (ptr, len) => new Uint8Array(wasm_memory.buffer, ptr, len);

	miniquad_add_plugin({
		name: "arena",
		version: 1,
		register_plugin(imports) {
			Object.assign(imports.env, {
				arena_now: () => performance.now(),
				arena_random: () => {
					const [a, b] = crypto.getRandomValues(new Uint32Array(2));
					return a * 0x200000 + (b >>> 11);
				},
				arena_is_touch: () => (matchMedia("(pointer: coarse)").matches ? 1 : 0),
				arena_net_host: (code) => ArenaNet.host(code),
				arena_net_join: (code) => ArenaNet.join(code),
				arena_net_close: () => ArenaNet.close(),
				// 通信が禁じられた場所に置いた1ファイル版では、オンライン対戦を選べなくする
				arena_net_status: () => (window.ARENA_OFFLINE ? 9 : ArenaNet.status()),
				// メモリは後で書き換わるので、送る前に複製する
				arena_net_send: (ptr, len) => ArenaNet.send(bytesAt(ptr, len).slice()),
				arena_net_recv(ptr, cap) {
					const data = ArenaNet.receive();
					if (!data) return 0;
					const part = data.subarray(0, cap);
					bytesAt(ptr, part.length).set(part);
					return part.length;
				},
				arena_invited_room: invitedRoom,
				arena_share: share,
				arena_sound: (id) => ArenaSound.play(id),
				arena_muted: () => (ArenaSound.isMuted() ? 1 : 0),
				arena_set_muted: (on) => ArenaSound.setMuted(on !== 0),
				arena_vibrate: (ms) => { if (navigator.vibrate) navigator.vibrate(ms); },
				arena_toggle_fullscreen: toggleFullscreen,
			});
		},
		on_init() {
			document.getElementById("loading").classList.add("done");
			canvas.focus();
		},
	});

	// 右クリックはガードに使う
	canvas.addEventListener("contextmenu", (e) => e.preventDefault());
	canvas.addEventListener("mousedown", () => canvas.focus());

	// 別のウィンドウに移っている間にキーを離しても、押しっぱなしにならないようにする
	const held = new Set();
	canvas.addEventListener("keydown", (e) => held.add(e.code));
	canvas.addEventListener("keyup", (e) => held.delete(e.code));
	window.addEventListener("blur", () => {
		for (const code of [...held]) canvas.dispatchEvent(new KeyboardEvent("keyup", { code }));
		held.clear();
	});

	if (!document.createElement("canvas").getContext("webgl")) {
		document.querySelector("#loading p").textContent = "このブラウザは画面の描画機能(WebGL)に対応していません";
		return;
	}
	load("vector-arena.wasm");
})();
