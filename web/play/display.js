"use strict";
// 画面の細かさの上限を2倍にする。3倍の端末では見分けがつかないまま、描く量だけが2倍以上になる。
{
	const real = Object.getOwnPropertyDescriptor(window, "devicePixelRatio");
	Object.defineProperty(window, "devicePixelRatio", {
		configurable: true,
		get: () => Math.min(real && real.get ? real.get.call(window) : 1, 2),
	});
}
