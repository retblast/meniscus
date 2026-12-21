/* Optional helper for Meniscus HTML mocks:
 * - Tracks global cursor light (--lx, --ly) and sea-glass pebble pointer
 *   lighting/tilt (--mx, --my, --tz, --rx, --ry) on .mn-pebble controls.
 * - Wires accessible toggle (.mn-toggle) and tab (.mn-tabs > button) state switching.
 */

let globalLightBound = false;

function motionReduced() {
	return document.body.classList.contains("reduced") ||
		document.body.classList.contains("reduced-motion");
}

export function bindPressLight(root = document) {
	if (!globalLightBound) {
		globalLightBound = true;
		const docRoot = document.documentElement;
		window.addEventListener("pointermove", (event) => {
			docRoot.style.setProperty("--lx", `${event.clientX}px`);
			docRoot.style.setProperty("--ly", `${event.clientY}px`);
		});
	}

	for (const el of root.querySelectorAll(".mn-pebble")) {
		const target = el.querySelector(":scope > .face") ?? el;
		const reset = () => {
			target.style.setProperty("--tz", "0px");
			target.style.setProperty("--rx", "0deg");
			target.style.setProperty("--ry", "0deg");
		};
		const applyTilt = (event) => {
			if (motionReduced()) return;
			const rect = el.getBoundingClientRect();
			if (rect.width === 0 || rect.height === 0) return;
			const nx = (event.clientX - rect.left) / rect.width - 0.5;
			const ny = (event.clientY - rect.top) / rect.height - 0.5;
			target.style.setProperty("--tz", "-4px");
			target.style.setProperty("--ry", `${(nx * 10).toFixed(2)}deg`);
			target.style.setProperty("--rx", `${(-ny * 10).toFixed(2)}deg`);
		};

		el.addEventListener("pointermove", (event) => {
			const rect = el.getBoundingClientRect();
			if (rect.width === 0 || rect.height === 0) return;
			const px = ((event.clientX - rect.left) / rect.width) * 100;
			const py = ((event.clientY - rect.top) / rect.height) * 100;
			target.style.setProperty("--mx", `${px}%`);
			target.style.setProperty("--my", `${py}%`);
			if (event.buttons === 1) {
				applyTilt(event);
			}
		});
		el.addEventListener("pointerdown", applyTilt);
		el.addEventListener("pointerup", reset);
		el.addEventListener("pointerleave", reset);
		el.addEventListener("pointercancel", reset);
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
