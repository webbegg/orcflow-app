--!strict
-- An example plugin. Copy this folder into your plugins folder (Settings › Plugins shows where),
-- give it another id, and reload it from that page after each change.

return {
	activate = function(ctx)
		ctx:AddCommand({
			id = "welcome.hello",
			title = "Welcome: Say hello",
			run = function()
				ctx:Toast("Hello from a plugin", "This toast came from plugins/welcome/init.luau.")
			end,
		})

		ctx:AddCommand({
			id = "welcome.count",
			title = "Welcome: Count",
			run = function()
				local n = (ctx:Get("count") or 0) + 1
				ctx:Set("count", n)
				ctx:Toast(`Counted to {n}`, "The count is saved, so it carries on after a restart.")
			end,
		})
	end,
}
