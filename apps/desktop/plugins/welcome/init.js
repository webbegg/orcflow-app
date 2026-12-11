// An example plugin. Copy this folder into your plugins folder (Settings › Plugins shows where),
// give it another id, and reload it from that page after each change. `init.ts` works too.

const ui = require("@rune/ui");

module.exports = {
	activate(ctx) {
		// The text of the sign-off field: the app keeps it while the plugin runs.
		const signoff = ctx.CreateEditor(ctx.Get("signoff") ?? "");

		function hello() {
			const name = ctx.Get("name") ?? "a plugin";
			const body = ctx.Get("signoff") || "This toast came from plugins/welcome/init.js.";
			ctx.Toast(`Hello from ${name}`, body);
		}

		ctx.AddCommand({ id: "welcome.hello", title: "Welcome: Say hello", run: hello });

		ctx.AddCommand({
			id: "welcome.count",
			title: "Welcome: Count",
			run() {
				const n = (ctx.Get("count") ?? 0) + (Number(ctx.Get("step")) || 1);
				ctx.Set("count", n);
				if (ctx.Get("announce") !== false) {
					ctx.Toast(`Counted to ${n}`, "The count is saved, so it carries on after a restart.");
				}
			},
		});

		// A page in Settings, under "From plugins". It draws again whenever this plugin's code
		// runs, so it always shows the saved values.
		ctx.AddSettingsPage({
			id: "settings",
			title: "Welcome",
			description: "Settings of the example plugin. Its code is in plugins/welcome/init.js.",
			render(view) {
				const count = ctx.Get("count") ?? 0;
				return ui.col({ gap: 24 }, [
					ui.settingsList({}, [
						ui.settingsRow(
							{
								id: "announce",
								title: "Announce the count",
								description: "Show a toast each time Welcome: Count runs.",
							},
							ui.switch({
								key: "welcome-announce",
								checked: ctx.Get("announce") !== false,
								onChange: (e) => ctx.Set("announce", e.checked),
							}),
						),
						ui.settingsRow(
							{
								id: "name",
								title: "Greeting",
								description: "Who Welcome: Say hello says the toast is from.",
							},
							ui.segmented({
								key: "welcome-name",
								value: ctx.Get("name") ?? "a plugin",
								options: [
									{ id: "a plugin", label: "A plugin" },
									{ id: "Sleipnir", label: "Sleipnir" },
								],
								onChange: (e) => ctx.Set("name", e.value),
							}),
						),
						ui.settingsRow(
							{
								id: "signoff",
								title: "Sign-off",
								description: "The line under the hello. Saved as you type.",
							},
							ui.field({
								key: "welcome-signoff",
								editor: signoff,
								placeholder: "See you soon",
								onChange: (e) => ctx.Set("signoff", e.text),
							}),
						),
					]),
					ui.settingsList({ title: "Count" }, [
						ui.settingsRow(
							{
								id: "step",
								title: "Step",
								description: "How much Welcome: Count adds each time.",
							},
							ui.select({
								key: "welcome-step",
								label: "Step",
								value: ctx.Get("step") ?? "1",
								options: [
									{ value: "1", label: "One" },
									{ value: "5", label: "Five" },
									{ value: "10", label: "Ten" },
								],
								onChange: (e) => ctx.Set("step", e.value),
							}),
						),
						ui.settingsRow(
							{
								id: "count",
								title: `Counted to ${count}`,
								description: "Run Welcome: Count from the command palette to add a step.",
							},
							ui.button({
								key: "welcome-reset",
								label: "Reset",
								disabled: count === 0,
								onPress() {
									ctx.Set("count", null);
									ctx.Toast("Count reset");
								},
							}),
						),
					]),
				]);
			},
			// Optional: controls at the end of the page's header. The app keys the root node
			// it gets, so the button sits in a row to keep its own key.
			renderActions() {
				return ui.row({ gap: 8 }, [ui.button({ key: "welcome-hello", label: "Say hello", onPress: hello })]);
			},
		});
	},
};
