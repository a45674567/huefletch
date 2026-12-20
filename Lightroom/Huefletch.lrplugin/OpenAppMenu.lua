-- Menu item: File > Plug-in Extras > Open Huefletch
local LrTasks = import "LrTasks"
local OpenApp = require "OpenApp"

LrTasks.startAsyncTask(function()
    OpenApp.run()
end)
