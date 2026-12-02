--!strict
-- An example plugin. Copy this folder into your plugins folder (Settings › Plugins shows where),
-- give it another id, and reload it from that page after each change.

local ui = require("@rune/ui")

return {
	activate = function(ctx)
		ctx:AddCommand({
			id = "welcome.hello",
			title = "Welcome: Say hello",
			run = function()
				local name = ctx:Get("name") or "a plugin"
				ctx:Toast(`Hello from {name}`, "This toast came from plugins/welcome/init.luau.")
			end,
		})

		ctx:AddCommand({
			id = "welcome.count",
			title = "Welcome: Count",
			run = function()
				local n = (ctx:Get("count") or 0) + 1
				ctx:Set("count", n)
				if ctx:Get("announce") ~= false then
					ctx:Toast(`Counted to {n}`, "The count is saved, so it carries on after a restart.")
				end
			end,
		})

		-- A page in Settings, under "From plugins". It draws again whenever this plugin's code
		-- runs, so it always shows the saved values.
		ctx:AddSettingsPage({
			id = "settings",
			title = "Welcome",
			description = "Settings of the example plugin. Its code is in plugins/welcome/init.luau.",
			render = function(view)
				local count = ctx:Get("count") or 0
				return ui.col({ gap = 24 }, {
					ui.settingsList({}, {
						ui.settingsRow({
							id = "announce",
							title = "Announce the count",
							description = "Show a toast each time Welcome: Count runs.",
						}, ui.switch({
							key = "welcome-announce",
							checked = ctx:Get("announce") ~= false,
							onChange = function(e)
								ctx:Set("announce", e.checked)
							end,
						})),
						ui.settingsRow({
							id = "name",
							title = "Greeting",
							description = "Who Welcome: Say hello says the toast is from.",
						}, ui.segmented({
							key = "welcome-name",
							value = ctx:Get("name") or "a plugin",
							options = {
								{ id = "a plugin", label = "A plugin" },
								{ id = "Orcflow", label = "Orcflow" },
							},
							onChange = function(e)
								ctx:Set("name", e.value)
							end,
						})),
					}),
					ui.settingsList({ title = "Count" }, {
						ui.settingsRow({
							id = "count",
							title = `Counted to {count}`,
							description = "Run Welcome: Count from the command palette to add one.",
						}, ui.button({
							key = "welcome-reset",
							label = "Reset",
							disabled = count == 0,
							onPress = function()
								ctx:Set("count", nil)
								ctx:Toast("Count reset")
							end,
						})),
					}),
				})
			end,
		})
	end,
}
