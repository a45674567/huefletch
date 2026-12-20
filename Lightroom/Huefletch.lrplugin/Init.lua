local LrLogger = import "LrLogger"

-- The log is enabled before anything else so that a failure while loading the
-- plug-in's modules is written to Huefletch.log instead of disappearing.
local logger = LrLogger("Huefletch")
logger:enable("logfile")
logger:info("Huefletch plug-in loading")

local ok, failure = pcall(function()
    local Actions = require "Actions"
    local Bridge = require "SocketBridge"
    logger:info("Huefletch plug-in initialized (protocol " .. Actions.protocolVersion .. ")")
    Bridge.start()
    -- Huefletch follows Lightroom: started here, it quits when Lightroom quits.
    require("OpenApp").launchWithLightroom()
end)

if not ok then
    logger:error("Huefletch failed to start: " .. tostring(failure))
end
