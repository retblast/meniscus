/* Optional helper for Meniscus HTML mocks:
 * - Tracks pointer press-light CSS variables on .mn-pebble controls.
 * - Wires accessible toggle (.mn-toggle) and tab (.mn-tabs > button) state switching.
 */

export function bindPressLight(root = document) {
	for (const el of root.querySelectorAll(".mn-pebble")) {
		el.addEventListener("pointermove", (event) => {
			const rect = el.getBoundingClientRect();
			if (rect.width === 0 || rect.height === 0) return;
			const x = (event.clientX - rect.x) / rect.width;
			const y = (event.clientY - rect.y) / rect.height;
			const active = el.matches(":active");
			el.style.setProperty("--press-x", `${100 * x}%`);
			el.style.setProperty("--press-y", `${100 * y}%`);
			el.style.setProperty("--press-light-x", `${100 * (active ? 1 - x : x)}%`);
			el.style.setProperty("--press-light-y", `${100 * (active ? 1 - y : y)}%`);
		});
	}
}

export function bindToggles(root = document) {
	for (const toggle of root.querySelectorAll(".mn-toggle[role='switch']")) {
		toggle.addEventListener("click", () => {
			const next = toggle.getAttribute("aria-checked") !== "true";
			toggle.setAttribute("aria-checked", String(next));
		});
	}
}

export function bindTabs(root = document) {
	for (const group of root.querySelectorAll(".mn-tabs")) {
		const buttons = [...group.querySelectorAll("button")];
		buttons.forEach((button, index) => {
			button.addEventListener("click", () => {
				buttons.forEach((entry, n) => {
					const active = String(n === index);
					if (entry.hasAttribute("aria-selected")) {
						entry.setAttribute("aria-selected", active);
					} else {
						entry.setAttribute("aria-pressed", active);
					}
				});
			});
		});
	}
}
