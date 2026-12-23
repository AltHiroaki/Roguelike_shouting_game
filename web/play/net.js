"use strict";
// 端末同士の直接通信(WebRTC)。
//
// 仲介サーバーは、部屋番号から相手を探して接続情報を交換するときだけ使う。
// つながった後は切断するので、対戦中のデータは仲介サーバーを通らない。
const ArenaNet = (() => {
	// platform.rs の NetStatus と同じ番号
	const S = {
		IDLE: 0, CONNECTING: 1, WAITING: 2, OPEN: 3, CLOSED: 4,
		NOT_FOUND: 5, FULL: 6, NO_SIGNAL: 7, BLOCKED: 8,
	};
	const ROOM_PREFIX = "vector-arena-v2-";
	// 相手の部屋ができる前にリンクを開いた場合に備えて、しばらく探し続ける。
	// 仲介サーバーの「いない」という返事に1回あたり5秒ほどかかるので、合計で約30秒になる
	const FIND_RETRIES = 5;
	const RETRY_MS = 1500;
	const LINK_TIMEOUT_MS = 20000;
	const SIGNAL_TIMEOUT_MS = 15000;
	const MAX_QUEUE = 600;

	let status = S.IDLE;
	let peer = null;
	let conn = null;
	let inbox = [];
	let timers = [];
	// 閉じた後に遅れて届いた通知を無視するための番号
	let generation = 0;

	// 自前の仲介サーバーを使う場合は、読み込み前に window.ARENA_PEER_OPTIONS を設定する
	const newPeer = (id) => {
		const options = { debug: 0, ...(window.ARENA_PEER_OPTIONS || {}) };
		return id ? new Peer(id, options) : new Peer(options);
	};

	function later(ms, f) {
		const g = generation;
		timers.push(setTimeout(() => { if (g === generation) f(); }, ms));
	}

	function close() {
		generation++;
		timers.forEach(clearTimeout);
		timers = [];
		inbox = [];
		const [c, p] = [conn, peer];
		conn = peer = null;
		status = S.IDLE;
		// 退出の知らせが送り終わるまで、少し待ってから切る
		if (c || p) setTimeout(() => { if (c) c.close(); if (p) p.destroy(); }, 300);
	}

	function fail(s) {
		if (status === S.OPEN) return;
		close();
		status = s;
	}

	function attach(c, g, hosting) {
		conn = c;
		let heard = false;
		const opened = () => {
			if (g !== generation || status === S.OPEN) return;
			status = S.OPEN;
			const p = peer;
			// 経路の候補を交換し終えるのを待ってから、仲介サーバーとの接続を切る
			setTimeout(() => { if (p && !p.destroyed && status === S.OPEN) p.disconnect(); }, 15000);
		};
		c.on("open", opened);
		if (c.open) opened();
		c.on("data", (data) => {
			if (g !== generation) return;
			const bytes = data instanceof ArrayBuffer ? new Uint8Array(data)
				: ArrayBuffer.isView(data) ? new Uint8Array(data.buffer, data.byteOffset, data.byteLength) : null;
			if (!bytes) return;
			heard = true;
			inbox.push(bytes.slice());
			if (inbox.length > MAX_QUEUE) inbox.shift();
		});
		c.on("close", () => {
			if (g !== generation || conn !== c) return;
			if (heard) {
				status = S.CLOSED;
			} else if (hosting) {
				// 対戦が始まる前に相手が去った。次の人を待つ
				conn = null;
				status = S.WAITING;
			} else {
				// 何も届かないまま切られるのは、先客がいる部屋だけ
				status = S.FULL;
			}
		});
		c.on("error", () => { if (g === generation) fail(S.BLOCKED); });
	}

	function host(code) {
		close();
		const g = generation;
		status = S.CONNECTING;
		peer = newPeer(ROOM_PREFIX + code);
		const mine = peer;
		later(SIGNAL_TIMEOUT_MS, () => { if (status === S.CONNECTING) fail(S.NO_SIGNAL); });
		peer.on("open", () => { if (g === generation && status !== S.OPEN) status = S.WAITING; });
		peer.on("connection", (c) => {
			if (g !== generation || conn) {
				// 2人目以降には、満員だと伝わるように一度つないでから切る
				c.on("open", () => c.close());
				return;
			}
			attach(c, g, true);
			// 参加者が途中であきらめたら、次の人を受け付ける
			later(LINK_TIMEOUT_MS, () => { if (conn === c && !c.open) { conn = null; c.close(); } });
		});
		// リンクを送るために別のアプリへ移ると、仲介サーバーとの接続が切れることがある
		peer.on("disconnected", () => {
			if (g === generation && status !== S.OPEN) reconnect(mine, g);
		});
		peer.on("error", (e) => {
			if (g !== generation || status === S.OPEN) return;
			if (e.type === "unavailable-id" || e.type === "invalid-id") fail(S.NO_SIGNAL);
			else if (!["peer-unavailable", "network", "disconnected"].includes(e.type)) fail(e.type === "webrtc" ? S.BLOCKED : S.NO_SIGNAL);
		});
	}

	function reconnect(p, g) {
		if (g !== generation || p.destroyed || !p.disconnected || status === S.OPEN) return;
		if (document.visibilityState === "visible") {
			status = S.CONNECTING;
			p.reconnect();
		}
		later(2000, () => reconnect(p, g));
	}

	function join(code) {
		close();
		const g = generation;
		status = S.CONNECTING;
		peer = newPeer();
		later(SIGNAL_TIMEOUT_MS, () => { if (peer && !peer.open && status === S.CONNECTING) fail(S.NO_SIGNAL); });
		let tries = 0;
		const attempt = () => {
			if (g !== generation || status !== S.CONNECTING) return;
			tries++;
			const c = peer.connect(ROOM_PREFIX + code, { reliable: false, serialization: "raw" });
			if (!c) return;
			attach(c, g, false);
			later(LINK_TIMEOUT_MS, () => { if (conn === c && !c.open) fail(S.BLOCKED); });
		};
		peer.on("open", attempt);
		peer.on("error", (e) => {
			if (g !== generation || status === S.OPEN) return;
			if (e.type === "peer-unavailable") {
				conn = null;
				if (tries < FIND_RETRIES) later(RETRY_MS, attempt);
				else fail(S.NOT_FOUND);
			} else {
				fail(e.type === "webrtc" ? S.BLOCKED : S.NO_SIGNAL);
			}
		});
	}

	// ページを閉じたことを、相手にすぐ伝える
	window.addEventListener("pagehide", (e) => { if (!e.persisted && conn) conn.close(); });

	return {
		host, join, close,
		status: () => status,
		send(bytes) {
			if (status === S.OPEN && conn && conn.open) conn.send(bytes);
		},
		receive: () => inbox.shift() || null,
	};
})();
