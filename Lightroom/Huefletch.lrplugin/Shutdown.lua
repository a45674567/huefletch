local LrLogger = import "LrLogger"
local Bridge = require "SocketBridge"

local logger = LrLogger("Huefletch")
logger:enable("logfile")
Bridge.stop()
logger:info("Huefletch plug-in shut down")

