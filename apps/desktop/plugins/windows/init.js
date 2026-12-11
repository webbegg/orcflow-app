// Every app's open windows, grouped by app, on a page in Settings. `plugin.json` asks for the
// "windows" permission, which is what gives `ctx` its `ListWindows`.

const ui = require("@rune/ui");

// The system's windows now: `{ windows, titles, truncated }`, or `{ error }` where there is no list.
function list(ctx) {
	try {
		return ctx.ListWindows();
	} catch (e) {
		return { error: String(e?.message ?? e) };
	}
}

// `windows` by app, apps in the order of their front-most window.
function byApp(windows) {
	const apps = new Map();
	for (const w of windows) {
		const name = w.app || "Unknown app";
		if (!apps.has(name)) apps.set(name, []);
		apps.get(name).push(w);
	}
	return [...apps].map(([name, list]) => ({ name, windows: list }));
}

const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

// "3 windows in 2 apps"; with `truncated`, "500+ windows in …", the count being a floor.
function summary(windows, truncated) {
	const count = truncated ? `${windows.length}+ windows` : plural(windows.length, "window", "windows");
	return `${count} in ${plural(byApp(windows).length, "app", "apps")}`;
}

function describe(w) {
	const state = w.onScreen ? "Showing" : "Not showing (minimized, hidden, or on another desktop)";
	return `${w.w} × ${w.h} at ${w.x}, ${w.y} · ${state}`;
}

const HIDDEN_TITLES =
	"macOS hides other apps' window titles, and the windows that aren't showing, until Sleipnir may record the screen: " +
	"System Settings › Privacy & Security › Screen & System Audio Recording.";

module.exports = {
	activate(ctx) {
		ctx.AddCommand({
			id: "windows.count",
			title: "Windows: Count open windows",
			run() {
				const s = list(ctx);
				if (s.error) {
					ctx.Toast("Couldn't list windows", s.error, { kind: "error" });
					return;
				}
				const top = byApp(s.windows)
					.slice(0, 5)
					.map((a) => `${a.name} ${a.windows.length}`)
					.join(" · ");
				ctx.Toast(summary(s.windows, s.truncated), `${top}\nSettings › Windows lists each one.`);
			},
		});

		// Read on each draw: the page draws when it opens and after each press of Refresh.
		ctx.AddSettingsPage({
			id: "list",
			title: "Windows",
			description: "Every app's open windows, front-most app first.",
			render(view) {
				const s = list(ctx);
				const refresh = ui.button({ key: "windows-refresh", label: "Refresh", onPress() {} });
				if (s.error) {
					return ui.settingsList({ key: "windows-summary" }, [
						ui.settingsRow({ id: "windows-summary", title: "Couldn't list windows", description: s.error }, refresh),
					]);
				}
				const apps = byApp(s.windows).map((app, i) =>
					ui.settingsList(
						{ key: `windows-app-${i}`, title: `${app.name} · ${app.windows.length}` },
						app.windows.map((w) =>
							ui.settingsRow({ id: `windows-${w.id}`, title: w.title || "Untitled window", description: describe(w) }),
						),
					),
				);
				const order = s.titles ? "Front to back, as macOS stacks them." : HIDDEN_TITLES;
				const note = s.truncated ? `${order} Only the front-most ${s.windows.length} are listed.` : order;
				return ui.col({ gap: 24 }, [
					ui.settingsList({ key: "windows-summary" }, [
						ui.settingsRow({ id: "windows-summary", title: summary(s.windows, s.truncated), description: note }, refresh),
					]),
					...apps,
				]);
			},
		});
	},
};
