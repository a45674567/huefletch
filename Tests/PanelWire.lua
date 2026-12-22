-- Install the Lightroom test double, exercise the panel guards, then run the wire protocol.
dofile("Tests/BasicPanel.lua")
local base = import
function import(key)
    if key == "LrLogger" then return function() return {} end end
    if key == "LrFunctionContext" or key == "LrPrefs" or key == "LrSocket"
        or key == "LrLocalization" or key == "LrSelection" or key == "LrUndo" then return {} end
    return base(key)
end

local Actions = require "Actions"
local Bridge = require "SocketBridge"
local Json = require "Json"
local function checkPing()
    local request = {kind = "ping", version = 5, id = 2001}
    assert(Actions.validate(request))
    local ok, msg, detail = Actions.run(request)
    local reply = Json.decode(Bridge.encodeAck(request.id, ok, msg, detail))
    assert(reply.accepted and reply.id == request.id and reply.version == 5)
    assert(reply.pluginVersion == require("Info").VERSION.display:match("^([^ ]+) "))
end
checkPing()
local function run(id, fields)
    local command = assert(Bridge.parseRequest(Json.encode({
        kind = "command", name = "studio", version = 5, id = id, argument = Json.encode(fields)
    })))
    assert(Actions.validate(command))
    local ok, msg, detail = Actions.run(command)
    local ack = Json.decode(Bridge.encodeAck(id, ok, msg, detail))
    assert(ack.id == id and ack.accepted, ack.message)
    return ack
end

local token = run(1, {
    op = "arm", group = "Panel", workspace = "Develop",
    controls = Json.array({"Exposure", "Contrast", "Highlights", "Shadows", "Vibrance"})
}).message:sub(5)
for i = 1, 500 do
    local value = (i % 100) / 100
    local edit = run(i * 2, {
        op = "edit", choice = "Exposure", action = "set", value = value, seq = 2 * i - 1, ticket = token
    })
    assert(edit.value == value and edit.scope == "develop" and edit.parameter == "Exposure")
    local read = run(i * 2 + 1, {op = "read", seq = 2 * i, ticket = token})
    assert(Json.decode(read.message:sub(9)).Exposure.value == value)
end
checkPing()
print("500 set/read round trips through Actions and SocketBridge codecs passed")
